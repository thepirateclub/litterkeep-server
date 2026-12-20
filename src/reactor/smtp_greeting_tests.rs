//! Проверки рекламирования SMTP extensions и принятия их MAIL параметров.
use super::*;

/// BINARYMIME рекламируется вместе с уже реализованным CHUNKING.
#[test]
fn ehlo_advertises_binarymime_with_chunking() {
    let mut session = smtp_session();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(10).any(|part| part == b"BINARYMIME"));
    assert!(session.output.windows(8).any(|part| part == b"CHUNKING"));
}

/// SMTPUTF8 рекламируется только вместе с обязательной поддержкой 8BITMIME.
#[test]
fn ehlo_advertises_smtputf8_and_8bitmime() {
    let mut session = smtp_session();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(8).any(|part| part == b"SMTPUTF8"));
    assert!(session.output.windows(8).any(|part| part == b"8BITMIME"));
}

/// RFC 3461 capability рекламируется после EHLO.
#[test]
fn ehlo_advertises_dsn_extension() {
    let mut session = smtp_session();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(7).any(|part| part == b"250-DSN"));
}

/// MAIL/RCPT DSN параметры проходят ESMTP policy и попадают в typed envelope.
#[test]
fn dsn_parameters_survive_accepted_esmtp_transaction() {
    let mut session = smtp_session();
    session.smtp_greeting = smtp::GreetingMode::Extended;
    let mail = smtp::parse("MAIL FROM:<alice@test> RET=HDRS ENVID=id+20x\r\n").expect("DSN MAIL");
    let recipient = smtp::parse("RCPT TO:<bob@test> NOTIFY=FAILURE ORCPT=rfc822;bob@test\r\n")
        .expect("DSN RCPT");
    assert!(requirement(&mut session, &mail).is_none());
    assert!(requirement(&mut session, &recipient).is_none());

    let smtp::Command::MailWithDsn(mail, mail_dsn) = mail else {
        panic!("MAIL DSN parameters must remain typed");
    };
    super::super::smtp_protocol::apply_mail(&mut session, mail, Some(mail_dsn))
        .expect("accept MAIL");
    let SmtpState::Command(transaction) = &mut session.smtp else {
        panic!("MAIL leaves the SMTP transaction open");
    };
    let smtp::Command::RcptWithDsn(recipient) = recipient else {
        panic!("RCPT DSN parameters must remain typed");
    };
    transaction
        .accept_typed_recipient(recipient)
        .expect("accept RCPT");
    let envelope = transaction.take_envelope();
    assert_eq!(envelope.dsn.mail.envelope_id, Some(b"id x".to_vec()));
    assert_eq!(
        envelope.dsn.mail.return_content,
        Some(smtp::ReturnContent::Headers)
    );
    let accepted = envelope.dsn.recipients.first().expect("recipient metadata");
    assert!(matches!(
        accepted.dsn.notify,
        Some(smtp::NotifyPolicy::Conditions(_))
    ));
    assert_eq!(
        accepted
            .dsn
            .original_recipient
            .as_ref()
            .map(|value| value.address.as_slice()),
        Some(b"bob@test".as_slice())
    );
}

/// HELO без ESMTP остаётся без RFC 3461 параметров.
#[test]
fn dsn_parameters_still_require_ehlo() {
    let mut session = smtp_session();
    session.smtp_greeting = smtp::GreetingMode::Basic;
    let command = smtp::parse("MAIL FROM:<alice@test> ENVID=queue-9\r\n").expect("DSN MAIL");

    assert!(requirement(&mut session, &command).is_some());
    assert!(session.output.windows(3).any(|part| part == b"555"));
}

/// Поддержанный RFC 3030 параметр проходит greeting gate без мутации envelope.
#[test]
fn binarymime_mail_is_accepted_after_ehlo() {
    let mut session = smtp_session();
    session.smtp_greeting = smtp::GreetingMode::Extended;
    let command =
        smtp::parse("MAIL FROM:<alice@test> BODY=BINARYMIME\r\n").expect("RFC 3030 MAIL syntax");

    assert!(requirement(&mut session, &command).is_none());
    assert!(matches!(session.smtp, SmtpState::Command(_)));
}

/// Входящий MX не рекламирует AUTH и отклоняет команду AUTH.
#[test]
fn inbound_mx_does_not_offer_authentication() {
    let mut session = smtp_session();
    session.smtp_role = SmtpRole::Inbound;
    session.output.clear();
    ehlo(&mut session).expect("EHLO reply");
    assert!(!session.output.windows(10).any(|part| part == b"AUTH PLAIN"));
    let command = smtp::parse("AUTH PLAIN AGFsaWNlAHNlY3JldA==\r\n").expect("AUTH syntax");
    let reply = requirement(&mut session, &command).expect("rejection");
    reply.expect("push reply");
    assert!(session.output.windows(3).any(|part| part == b"502"));
}

/// Submission по неявному TLS рекламирует AUTH PLAIN.
#[test]
fn submission_still_advertises_authentication() {
    let mut session = smtp_session_with(Some(test_tls_config()), None);
    session.smtp_role = SmtpRole::Submission;
    session.output.clear();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(10).any(|part| part == b"AUTH PLAIN"));
}

/// Общий listener рекламирует AUTH только после TLS, до TLS предлагает STARTTLS.
#[test]
fn combined_role_offers_auth_after_tls_and_starttls_before() {
    let mut session = smtp_session_with(Some(test_tls_config()), None);
    session.smtp_role = SmtpRole::Combined;
    session.output.clear();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(10).any(|part| part == b"AUTH PLAIN"));
    let mut plain = smtp_session_with(None, Some(test_tls_config()));
    plain.smtp_role = SmtpRole::Combined;
    plain.output.clear();
    ehlo(&mut plain).expect("EHLO reply");
    assert!(plain.output.windows(8).any(|part| part == b"STARTTLS"));
    assert!(!plain.output.windows(10).any(|part| part == b"AUTH PLAIN"));
}

/// Plaintext submission без TLS не рекламирует AUTH и не принимает его.
#[test]
fn plaintext_submission_never_offers_authentication() {
    let mut session = smtp_session();
    session.smtp_role = SmtpRole::Submission;
    session.output.clear();
    ehlo(&mut session).expect("EHLO reply");
    assert!(!session.output.windows(10).any(|part| part == b"AUTH PLAIN"));
    let command = smtp::parse("AUTH PLAIN AGFsaWNlAHNlY3JldA==\r\n").expect("AUTH syntax");
    assert!(requirement(&mut session, &command).is_none());
    super::super::smtp_auth::require_encryption(&mut session)
        .expect("encryption gate")
        .expect("push reply");
    assert!(session.output.windows(3).any(|part| part == b"538"));
}

/// Plaintext submission со STARTTLS рекламирует только upgrade, не AUTH.
#[test]
fn starttls_submission_offers_upgrade_without_authentication() {
    let mut session = smtp_session_with(None, Some(test_tls_config()));
    session.smtp_role = SmtpRole::Submission;
    session.output.clear();
    ehlo(&mut session).expect("EHLO reply");
    assert!(session.output.windows(8).any(|part| part == b"STARTTLS"));
    assert!(!session.output.windows(10).any(|part| part == b"AUTH PLAIN"));
}

/// Greeting не рекламируется, пока не получен вердикт хука на приёме соединения.
#[test]
fn greeting_waits_for_the_connect_hook_verdict() {
    let mut session = smtp_session();
    session.pending = Some(Pending::HookConnect);
    session.send_greeting_if_ready().expect("deferred greeting");
    assert!(session.output.is_empty());
    session.pending = None;
    session.send_greeting_if_ready().expect("greeting");
    assert!(session.output.starts_with(b"220 "));
}

/// Создаёт реальный неблокирующий socket для владельца SMTP session.
fn smtp_session() -> Session {
    smtp_session_with(None, None)
}

/// Создаёт SMTP session с выбранными TLS режимами транспорта.
fn smtp_session_with(
    tls_config: Option<std::sync::Arc<rustls::ServerConfig>>,
    starttls_config: Option<std::sync::Arc<rustls::ServerConfig>>,
) -> Session {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind test socket");
    let client = std::net::TcpStream::connect(listener.local_addr().expect("local address"))
        .expect("connect test socket");
    let (server, _) = listener.accept().expect("accept test socket");
    drop(client);
    Session::new(Kind::Smtp, server, 1, tls_config, starttls_config).expect("create SMTP session")
}

/// Готовит настоящий rustls ServerConfig с самоподписанным сертификатом.
fn test_tls_config() -> std::sync::Arc<rustls::ServerConfig> {
    let certificate = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()])
        .expect("self-signed TLS test certificate");
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(rustls::pki_types::PrivatePkcs8KeyDer::from(
        certificate.signing_key.serialize_der(),
    ));
    let config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.cert.der().clone()], key)
        .expect("TLS server config");
    std::sync::Arc::new(config)
}
