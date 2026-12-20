//! Построение атомарного delivery plan поверх Sieve и durable Store.

use super::{Store, append::SieveAppend};
use crate::sieve;
use std::collections::{HashMap, HashSet};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

/// Описание Sieve-отказа одного SMTP RCPT в порядке envelope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RecipientRejection {
    pub recipient_index: usize,
    pub reason: String,
    pub extended: bool,
}

/// Результат локальной Sieve-доставки всех SMTP recipients.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum SieveDeliveryOutcome {
    /// Все recipients отказались и допустим SMTP-отказ: ничего не записано.
    Refused { rejections: Vec<RecipientRejection> },
    /// Письмо принято; перечисленные recipients получили отказ и нуждаются в DSN.
    Accepted {
        transaction_id: u64,
        rejected: Vec<RecipientRejection>,
    },
}

/// Подготовленный vacation response до durable queue publication.
struct GeneratedVacation {
    account: String,
    sender: String,
    identity: String,
    recipient: String,
    payload: Vec<u8>,
    now_epoch: u64,
    interval_seconds: u64,
}

impl Store {
    /// Строит планы всех recipients до первой записи mailbox journal.
    ///
    /// Active source читается вместе с его версией у единственного Store owner,
    /// поэтому доставка не может увидеть частично заменённый script. Redirect
    /// записывается queue job до той же global commit точки, что и mailbox link.
    pub fn deliver_sieve_many(
        &mut self,
        accounts: &[String],
        envelope_sender: &str,
        envelope_recipients: &[String],
        raw: &[u8],
    ) -> io::Result<u64> {
        self.deliver_sieve_many_with_dsn(accounts, envelope_sender, envelope_recipients, raw, None)
    }

    /// Сохраняет DSN envelope вместе с общей transaction ID local delivery.
    pub(crate) fn deliver_sieve_many_with_dsn(
        &mut self,
        accounts: &[String],
        envelope_sender: &str,
        envelope_recipients: &[String],
        raw: &[u8],
        smtp_dsn: Option<&crate::smtp::DsnEnvelope>,
    ) -> io::Result<u64> {
        Self::single_transaction(self.deliver_sieve_many_outcome(
            accounts,
            envelope_sender,
            envelope_recipients,
            raw,
            smtp_dsn,
        )?)
    }

    /// Возвращает типизированный исход, включая RFC 5429 reject по recipients.
    pub(crate) fn deliver_sieve_many_outcome(
        &mut self,
        accounts: &[String],
        envelope_sender: &str,
        envelope_recipients: &[String],
        raw: &[u8],
        smtp_dsn: Option<&crate::smtp::DsnEnvelope>,
    ) -> io::Result<SieveDeliveryOutcome> {
        if accounts.len() != envelope_recipients.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "recipient envelope count mismatch",
            ));
        }
        if !accounts
            .iter()
            .zip(envelope_recipients)
            .all(|(account, address)| {
                crate::local_route::local_recipient(address).as_deref() == Some(account)
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "recipient envelope does not match local mailbox",
            ));
        }
        if let Some(envelope) = smtp_dsn
            && !smtp_dsn_validation::matches(envelope, envelope_sender, envelope_recipients)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "DSN envelope does not match SMTP transaction",
            ));
        }
        self.deliver_sieve_many_validated(
            accounts,
            envelope_sender,
            envelope_recipients,
            raw,
            smtp_dsn,
        )
    }

    /// Обёртка без SMTP-канала: отказ Sieve становится io-ошибкой.
    fn single_transaction(outcome: SieveDeliveryOutcome) -> io::Result<u64> {
        match outcome {
            SieveDeliveryOutcome::Accepted {
                transaction_id,
                rejected,
            } if rejected.is_empty() => Ok(transaction_id),
            SieveDeliveryOutcome::Accepted { .. } | SieveDeliveryOutcome::Refused { .. } => {
                Err(io::Error::other("sieve rejected recipient"))
            }
        }
    }

    /// Продолжает delivery после проверки границ typed SMTP envelope.
    fn deliver_sieve_many_validated(
        &mut self,
        accounts: &[String],
        envelope_sender: &str,
        envelope_recipients: &[String],
        raw: &[u8],
        smtp_dsn: Option<&crate::smtp::DsnEnvelope>,
    ) -> io::Result<SieveDeliveryOutcome> {
        let headers = planning::delivery_headers(raw);
        let mut mailboxes = Vec::new();
        let mut metadata = Vec::new();
        let mut outbound = Vec::new();
        let mut outbound_origins = Vec::new();
        let mut diagnostics = Vec::new();
        let mut vacation_responses = Vec::new();
        let mut success_recipient_indices = Vec::new();
        let mut recipient_indices_by_account: HashMap<&str, Vec<usize>> = HashMap::new();
        for (recipient_index, account) in accounts.iter().enumerate() {
            recipient_indices_by_account
                .entry(account.as_str())
                .or_default()
                .push(recipient_index);
        }
        let mut rejected_by_index = vec![None; accounts.len()];
        let mut evaluated = HashSet::with_capacity(accounts.len());
        for (account, envelope_to) in accounts.iter().zip(envelope_recipients) {
            if !evaluated.insert(account.as_str()) {
                continue;
            }
            let (plan, diagnostic) = planning::delivery_plan(
                self,
                account,
                &headers,
                raw,
                envelope_sender,
                envelope_to,
            )?;
            if let Some(value) = diagnostic {
                diagnostics.push(value);
            }
            if let Some(reject) = plan.reject.as_ref() {
                let indices = recipient_indices_by_account
                    .get(account.as_str())
                    .ok_or_else(|| io::Error::other("local recipient group disappeared"))?;
                for index in indices {
                    rejected_by_index[*index] = Some(reject.clone());
                }
                continue;
            }
            if success_recipients::has_mailbox_target(plan.keep, plan.folders.len()) {
                success_recipient_indices.extend(success_recipients::requested_for_account(
                    account,
                    accounts,
                    envelope_recipients,
                    smtp_dsn,
                ));
            }
            for recipient in plan.redirects {
                outbound.push((envelope_sender.to_owned(), recipient));
                let origins = recipient_indices_by_account
                    .get(account.as_str())
                    .ok_or_else(|| io::Error::other("local recipient group disappeared"))?
                    .clone();
                outbound_origins.push(origins);
            }
            for action in plan.vacations {
                if let Some(response) =
                    prepare_vacation(account, envelope_sender, envelope_to, &headers, &action)?
                {
                    vacation_responses.push(response);
                }
            }
            if plan.keep {
                mailboxes.push(self.resolve_folder(account, "INBOX")?);
                metadata.push(append_metadata(&plan.keep_flags));
            }
            for folder in plan.folders {
                if folder.create && !self.folder_exists(account, &folder.name) {
                    match folder
                        .special_use
                        .as_deref()
                        .and_then(super::SpecialUse::parse_attribute)
                    {
                        Some(special) => {
                            self.create_special_folder(account, &folder.name, special)?;
                        }
                        None => {
                            self.create_folder(account, &folder.name)?;
                        }
                    }
                }
                mailboxes.push(self.resolve_folder(account, &folder.name)?);
                metadata.push(append_metadata(&folder.flags));
            }
        }
        let rejected: Vec<RecipientRejection> = rejected_by_index
            .into_iter()
            .enumerate()
            .filter_map(|(index, value)| {
                value.map(|reject| RecipientRejection {
                    recipient_index: index,
                    reason: reject.reason,
                    extended: reject.extended,
                })
            })
            .collect();
        let all_rejected = !accounts.is_empty()
            && rejected.len() == accounts.len()
            && rejected
                .iter()
                .all(|item| item.extended || item.reason.is_ascii());
        if all_rejected {
            return Ok(SieveDeliveryOutcome::Refused {
                rejections: rejected,
            });
        }
        let mut transaction_id = match (mailboxes.is_empty(), outbound.is_empty()) {
            (true, true) => None,
            _ => Some(self.append_many_with_sieve_and_success(SieveAppend {
                mailboxes: &mailboxes,
                raw,
                outbound: &outbound,
                diagnostics: &diagnostics,
                smtp_dsn,
                outbound_origins: &outbound_origins,
                dsn_success_recipient_indices: &success_recipient_indices,
                mailbox_metadata: &metadata,
            })?),
        };
        for response in vacation_responses {
            let result = self.enqueue_vacation_response(super::VacationResponseRequest {
                account: &response.account,
                sender: &response.sender,
                response_identity: &response.identity,
                recipient: &response.recipient,
                raw: &response.payload,
                now_epoch: response.now_epoch,
                interval_seconds: response.interval_seconds,
            });
            let result = match result {
                Ok(result) => result,
                Err(error) => {
                    // Исходное письмо уже committed: ошибка автоответа не должна
                    // заставлять SMTP-клиента повторять доставку исходного письма.
                    eprintln!("Sieve vacation response was not queued: {error}");
                    continue;
                }
            };
            if let super::VacationResponseResult::Queued {
                transaction_id: queued,
            } = result
            {
                transaction_id.get_or_insert(queued);
            }
        }
        Ok(SieveDeliveryOutcome::Accepted {
            transaction_id: transaction_id.unwrap_or_default(),
            rejected,
        })
    }
}

#[path = "sieve_delivery/planning.rs"]
mod planning;
#[path = "sieve_delivery/smtp_dsn_validation.rs"]
pub(super) mod smtp_dsn_validation;
#[path = "sieve_delivery/success_recipients.rs"]
mod success_recipients;

/// Переводит флаги Sieve-плана в durable метаданные одной mailbox link.
fn append_metadata(flags: &sieve::FlagSet) -> crate::store::AppendMetadata {
    crate::store::AppendMetadata {
        flags: flags.system,
        keywords: flags.keywords.clone(),
        internal_date: crate::mail_date::MailDate::now(),
    }
}

/// Подготавливает только допустимый vacation response с обратным путём.
fn prepare_vacation(
    account: &str,
    envelope_sender: &str,
    envelope_recipient: &str,
    headers: &[(String, String)],
    action: &sieve::VacationAction,
) -> io::Result<Option<GeneratedVacation>> {
    if !sieve::may_respond(envelope_sender, headers) {
        return Ok(None);
    }
    if !sieve::personal_message(envelope_recipient, &action.addresses, headers) {
        return Ok(None);
    }
    let recipient = match crate::redirect_policy::Recipient::parse(envelope_sender) {
        Ok(address) => address.canonical(),
        Err(_) => return Ok(None),
    };
    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let identity = sieve::response_identity(action)?;
    let payload =
        sieve::build_vacation_response(action, envelope_recipient, &recipient, headers, now_epoch)?;
    Ok(Some(GeneratedVacation {
        account: account.to_owned(),
        sender: recipient,
        identity,
        recipient: envelope_sender.to_owned(),
        payload,
        now_epoch,
        interval_seconds: sieve::effective_seconds(action.interval),
    }))
}
