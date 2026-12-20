//! Типизированные сообщения bounded-канала между reactor и владельцем store.

use super::imap_append::ImapAppendResult;
#[path = "dsn_message.rs"]
mod dsn_message;
pub use dsn_message::{DsnRequest, DsnResponse};
#[path = "smtp_delivery.rs"]
mod smtp_delivery;
use crate::mail_flags::{FlagMutation, MessageFlags};
use crate::store::{MailboxSnapshot, ResolvedMailbox, SubscriptionSnapshot};
pub use smtp_delivery::SmtpDeliveryRequest;
use std::io;

/// Отчёт RFC 9208 одного quota root в октетах.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuotaReport {
    pub usage_bytes: u64,
    pub limit_bytes: u64,
}

#[derive(Debug)]
pub enum Request {
    ScramVerifier(super::sasl_lookup::ScramVerifierRequest),
    ScramSha256Verifier(super::sasl_lookup::ScramSha256VerifierRequest),
    Authenticate {
        request_id: u64,
        username: String,
        password: Vec<u8>,
    },
    ValidateRecipient {
        request_id: u64,
        mailbox: String,
    },
    Append {
        request_id: u64,
        mailbox: String,
        bytes: Vec<u8>,
        metadata: crate::store::AppendMetadata,
    },
    /// Атомарно разрешает mailbox и публикует полный IMAP APPEND batch.
    ImapAppend {
        request_id: u64,
        account: String,
        mailbox: String,
        messages: Vec<(Vec<u8>, crate::store::AppendMetadata)>,
    },
    AppendMany(Box<SmtpDeliveryRequest>),
    Read {
        request_id: u64,
        mailbox: String,
    },
    UpdateFlags {
        request_id: u64,
        mailbox: String,
        uids: Vec<u64>,
        mutation: FlagMutation,
        flags: MessageFlags,
        keywords: std::collections::BTreeSet<crate::mail_flags::KeywordFlag>,
    },
    CreateFolder {
        request_id: u64,
        account: String,
        name: String,
        special_use: Option<crate::store::SpecialUse>,
    },
    RenameFolder {
        request_id: u64,
        account: String,
        old_name: String,
        new_name: String,
    },
    DeleteFolder {
        request_id: u64,
        account: String,
        name: String,
    },
    ListFolders {
        request_id: u64,
        account: String,
    },
    ResolveFolder {
        request_id: u64,
        account: String,
        name: String,
    },
    ReadFolder {
        request_id: u64,
        account: String,
        name: String,
    },
    SelectFolder {
        request_id: u64,
        account: String,
        name: String,
    },
    SetSubscription {
        request_id: u64,
        account: String,
        name: String,
        subscribed: bool,
    },
    ListSubscriptions {
        request_id: u64,
        account: String,
        include_status: bool,
        include_size: bool,
    },
    Expunge {
        request_id: u64,
        mailbox: String,
        uids: Vec<u64>,
    },
    /// RFC 5464: значения entry одного существующего mailbox.
    GetMetadata {
        request_id: u64,
        account: String,
        mailbox: String,
        entries: Vec<String>,
    },
    /// RFC 5464: запись и удаление entry одного существующего mailbox.
    SetMetadata {
        request_id: u64,
        account: String,
        mailbox: String,
        changes: Vec<(String, Option<Vec<u8>>)>,
    },
    /// RFC 9208: квота владельца и, для GETQUOTAROOT, существование mailbox.
    Quota {
        request_id: u64,
        account: String,
        mailbox: Option<String>,
    },
    Copy {
        request_id: u64,
        source: String,
        destination: String,
        uids: Vec<u64>,
    },
    Move {
        request_id: u64,
        source: String,
        destination: String,
        uids: Vec<u64>,
    },
    SievePut {
        request_id: u64,
        account: String,
        name: String,
        source: String,
    },
    SieveList {
        request_id: u64,
        account: String,
    },
    SieveSetActive {
        request_id: u64,
        account: String,
        name: Option<String>,
    },
    SieveGet {
        request_id: u64,
        account: String,
        name: String,
    },
    SieveDelete {
        request_id: u64,
        account: String,
        name: String,
    },
    SieveRename {
        request_id: u64,
        account: String,
        old: String,
        new: String,
    },
    SieveHaveSpace {
        request_id: u64,
        account: String,
        name: String,
        size: u64,
    },
    SieveCheck {
        request_id: u64,
        source: String,
    },
    /// Консультация хука в потоке владельца Store без блокировки реактора.
    Hook {
        request_id: u64,
        point: crate::hooks::Point,
        envelope: crate::hooks::Envelope,
    },
    /// Публикует failure или local SUCCESS DSN через одного владельца Store.
    Dsn(DsnRequest),
    /// Снимает согласованную копию каталога данных, пока владелец Store не пишет.
    Backup {
        request_id: u64,
        destination: std::path::PathBuf,
    },
    OutboundPending {
        request_id: u64,
    },
    /// Получает лишь ограниченную пачку due jobs у владельца Store.
    OutboundDue {
        request_id: u64,
        now_epoch: u64,
        limit: usize,
    },
    OutboundBlob {
        request_id: u64,
        delivery: crate::queue::OwnedDelivery,
    },
    OutboundTransition {
        request_id: u64,
        delivery: crate::queue::OwnedDelivery,
        state: crate::queue::State,
    },
}
#[derive(Debug)]
pub enum Response {
    ScramVerifier(super::sasl_lookup::ScramVerifierResponse),
    ScramSha256Verifier(super::sasl_lookup::ScramSha256VerifierResponse),
    Authenticated {
        request_id: u64,
        result: io::Result<bool>,
    },
    RecipientValidated {
        request_id: u64,
        accepted: bool,
    },
    Appended {
        request_id: u64,
        result: io::Result<u64>,
    },
    ImapAppended {
        request_id: u64,
        result: io::Result<ImapAppendResult>,
    },
    Read {
        request_id: u64,
        result: io::Result<MailboxSnapshot>,
    },
    FlagsUpdated {
        request_id: u64,
        result: io::Result<MailboxSnapshot>,
    },
    FolderCreated {
        request_id: u64,
        result: io::Result<crate::store::FolderInfo>,
    },
    FolderMutated {
        request_id: u64,
        result: io::Result<()>,
    },
    Folders {
        request_id: u64,
        result: io::Result<Vec<crate::store::FolderInfo>>,
    },
    FolderResolved {
        request_id: u64,
        result: io::Result<String>,
    },
    FolderRead {
        request_id: u64,
        result: io::Result<ResolvedMailbox>,
    },
    FolderSelected {
        request_id: u64,
        result: io::Result<ResolvedMailbox>,
    },
    SubscriptionSet {
        request_id: u64,
        result: io::Result<()>,
    },
    Subscriptions {
        request_id: u64,
        result: io::Result<SubscriptionSnapshot>,
    },
    Expunged {
        request_id: u64,
        result: io::Result<Vec<u64>>,
    },
    /// Значения запрошенных entry в порядке запроса.
    Metadata {
        request_id: u64,
        result: io::Result<Vec<(String, Vec<u8>)>>,
    },
    /// Запись либо удаление entry завершены.
    MetadataSet {
        request_id: u64,
        result: io::Result<()>,
    },
    /// Отчёт квоты; None означает, что квота владельца не настроена.
    Quota {
        request_id: u64,
        result: io::Result<Option<QuotaReport>>,
    },
    Copied {
        request_id: u64,
        result: io::Result<Vec<u64>>,
    },
    Moved {
        request_id: u64,
        result: io::Result<Vec<u64>>,
    },
    SieveStored {
        request_id: u64,
        result: io::Result<crate::store::ScriptInfo>,
    },
    SieveScripts {
        request_id: u64,
        result: io::Result<Vec<crate::store::ScriptInfo>>,
    },
    SieveSource {
        request_id: u64,
        result: io::Result<(u64, String)>,
    },
    SieveMutated {
        request_id: u64,
        result: io::Result<()>,
    },
    SieveSpace {
        request_id: u64,
        result: io::Result<bool>,
    },
    /// Решение фильтра, полученное без доступа реактора к сокету.
    Hook {
        request_id: u64,
        outcome: crate::hooks::Outcome,
    },
    /// Постоянный либо временный отказ доставки с проверенным SMTP-кодом.
    DeliveryRefused {
        request_id: u64,
        code: u16,
        reason: String,
    },
    /// Завершение local Store DSN-публикации; None означает внешнюю цель.
    Dsn(DsnResponse),
    /// Копия снята и проверена либо копирование отклонено.
    Backup {
        request_id: u64,
        result: io::Result<crate::maintenance::BackupReport>,
    },
    OutboundPending {
        request_id: u64,
        result: io::Result<Vec<crate::queue::OwnedDelivery>>,
    },
    OutboundDue {
        request_id: u64,
        result: io::Result<Vec<crate::queue::OwnedDelivery>>,
    },
    OutboundBlob {
        request_id: u64,
        result: io::Result<Vec<u8>>,
    },
    OutboundTransitioned {
        request_id: u64,
        result: io::Result<()>,
    },
}
