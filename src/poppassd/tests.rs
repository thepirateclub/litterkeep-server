//! Тесты диалога POPPASSD и смены пароля через слой Admin.

use super::{AdminChanger, GREETING, MAX_FAILURES, MAX_LINE, PasswordChanger, Session};
use crate::admin::Admin;
use crate::registry::DomainKind;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Уникальный временный каталог одного теста.
fn temporary(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("litterkeep-poppassd-{name}-{nanos}-{unique}"))
}

/// Сменщик пароля без каталога данных для проверки самого диалога.
#[derive(Default)]
struct Fake {
    password: String,
    changed: Option<String>,
    verify_error: bool,
}

impl PasswordChanger for Fake {
    fn verify(&mut self, user: &str, password: &[u8]) -> io::Result<bool> {
        if self.verify_error {
            return Err(io::Error::other("broken"));
        }
        Ok(user == "bob@example.test" && password == self.password.as_bytes())
    }

    fn change(&mut self, user: &str, password: &[u8]) -> io::Result<()> {
        if user != "bob@example.test" {
            return Err(io::Error::other("unknown"));
        }
        self.password = String::from_utf8(password.to_vec()).expect("utf8");
        self.changed = Some(self.password.clone());
        Ok(())
    }
}

/// Прогоняет диалог по списку строк и собирает ответы.
fn run(session: &mut Session, changer: &mut Fake, lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .map(|line| session.line(line.as_bytes(), changer))
        .collect()
}

#[test]
fn greeting_is_fixed_and_session_starts_awaiting_user() {
    assert_eq!(GREETING, "+OK poppassd ready\r\n");
    let session = Session::new();
    assert!(!session.is_done());
}

#[test]
fn successful_dialogue_changes_the_password_and_finishes() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    let replies = run(
        &mut session,
        &mut changer,
        &[
            "USER bob@example.test\r\n",
            "PASS old-password\r\n",
            "NEWPASS brand-new-password\r\n",
        ],
    );
    assert_eq!(replies[0], "+OK send PASS\r\n");
    assert_eq!(replies[1], "+OK send NEWPASS\r\n");
    assert_eq!(replies[2], "+OK password changed\r\n");
    assert_eq!(changer.changed.as_deref(), Some("brand-new-password"));
    assert!(session.is_done());
}

#[test]
fn second_pass_after_login_is_treated_as_the_new_password() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    let replies = run(
        &mut session,
        &mut changer,
        &[
            "user bob@example.test",
            "pass old-password",
            "PASS another-password",
        ],
    );
    assert_eq!(replies[2], "+OK password changed\r\n");
    assert_eq!(changer.changed.as_deref(), Some("another-password"));
}

#[test]
fn wrong_password_is_rejected_without_disclosing_the_account() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    let replies = run(
        &mut session,
        &mut changer,
        &["USER bob@example.test\r\n", "PASS wrong-password\r\n"],
    );
    assert_eq!(replies[1], "-ERR authentication failed\r\n");
    // После отказа имя сбрасывается, поэтому диалог начинается заново.
    assert_eq!(
        session.line(b"PASS old-password\r\n", &mut changer),
        "-ERR USER required\r\n"
    );
}

#[test]
fn session_closes_after_the_failure_limit() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    for _ in 0..MAX_FAILURES - 1 {
        run(
            &mut session,
            &mut changer,
            &["USER bob@example.test\r\n", "PASS wrong\r\n"],
        );
        assert!(!session.is_done());
    }
    let replies = run(
        &mut session,
        &mut changer,
        &["USER bob@example.test\r\n", "PASS wrong\r\n"],
    );
    assert_eq!(replies[1], "-ERR too many failed attempts\r\n");
    assert!(session.is_done());
}

#[test]
fn command_order_and_arguments_are_enforced() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    assert_eq!(
        session.line(b"PASS old-password\r\n", &mut changer),
        "-ERR USER required\r\n"
    );
    assert_eq!(
        session.line(b"NEWPASS new-password\r\n", &mut changer),
        "-ERR authenticate first\r\n"
    );
    assert_eq!(
        session.line(b"USER \r\n", &mut changer),
        "-ERR user name is required\r\n"
    );
    assert_eq!(
        session.line(b"USER bob@example.test\r\n", &mut changer),
        "+OK send PASS\r\n"
    );
    assert_eq!(
        session.line(b"USER bob@example.test\r\n", &mut changer),
        "-ERR user already supplied\r\n"
    );
    assert_eq!(
        session.line(b"NOOP\r\n", &mut changer),
        "-ERR unknown command\r\n"
    );
}

#[test]
fn new_password_length_is_bounded() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        ..Fake::default()
    };
    run(
        &mut session,
        &mut changer,
        &["USER bob@example.test\r\n", "PASS old-password\r\n"],
    );
    assert_eq!(
        session.line(b"NEWPASS short\r\n", &mut changer),
        "-ERR password length is out of range\r\n"
    );
    assert_eq!(changer.changed, None);
    assert!(!session.is_done());
}

#[test]
fn oversize_and_malformed_lines_are_refused() {
    let mut session = Session::new();
    let mut changer = Fake::default();
    let long = vec![b'A'; MAX_LINE + 1];
    assert_eq!(
        session.line(&long, &mut changer),
        "-ERR command line too long\r\n"
    );
    assert!(session.is_done());

    let mut session = Session::new();
    assert_eq!(
        session.line(b"USER bob\0@example.test\r\n", &mut changer),
        "-ERR command contains a nul octet\r\n"
    );
    assert_eq!(
        session.line(&[0xff, 0xfe, b'\r', b'\n'], &mut changer),
        "-ERR command is not utf8\r\n"
    );
}

#[test]
fn quit_finishes_the_session() {
    let mut session = Session::new();
    let mut changer = Fake::default();
    assert_eq!(session.line(b"QUIT\r\n", &mut changer), "+OK bye\r\n");
    assert!(session.is_done());
}

#[test]
fn changer_error_closes_the_session_without_leaking_details() {
    let mut session = Session::new();
    let mut changer = Fake {
        password: "old-password".to_owned(),
        verify_error: true,
        ..Fake::default()
    };
    let replies = run(
        &mut session,
        &mut changer,
        &["USER bob@example.test\r\n", "PASS old-password\r\n"],
    );
    assert_eq!(replies[1], "-ERR service error\r\n");
    assert!(session.is_done());
}

#[test]
fn admin_changer_verifies_and_rotates_a_managed_account() {
    let root = temporary("admin");
    {
        let mut admin = Admin::open(&root).expect("admin");
        admin
            .put_domain("example.test", DomainKind::Owned, true, None)
            .expect("domain");
        admin
            .add_account("bob@example.test", b"old-password", 0, true)
            .expect("account");
    }
    let mut changer = AdminChanger::new(&root);
    assert!(
        changer
            .verify("bob@example.test", b"old-password")
            .expect("verify")
    );
    assert!(
        !changer
            .verify("bob@example.test", b"wrong")
            .expect("verify")
    );
    assert!(
        !changer
            .verify("nobody@example.test", b"old-password")
            .expect("verify")
    );
    changer
        .change("bob@example.test", b"brand-new-password")
        .expect("change");
    assert!(
        changer
            .verify("bob@example.test", b"brand-new-password")
            .expect("verify new")
    );
    assert!(
        !changer
            .verify("bob@example.test", b"old-password")
            .expect("old")
    );
    let registry = crate::registry::Registry::load(&root).expect("registry");
    let account = registry
        .account("bob@example.test")
        .expect("account record");
    assert!(!account.must_change_password);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn admin_changer_refuses_a_disabled_account() {
    let root = temporary("disabled");
    {
        let mut admin = Admin::open(&root).expect("admin");
        admin
            .put_domain("example.test", DomainKind::Owned, true, None)
            .expect("domain");
        admin
            .add_account("bob@example.test", b"old-password", 0, false)
            .expect("account");
        admin
            .set_enabled("bob@example.test", false)
            .expect("disable");
    }
    let mut changer = AdminChanger::new(&root);
    assert!(
        !changer
            .verify("bob@example.test", b"old-password")
            .expect("verify")
    );
    assert!(
        changer
            .change("bob@example.test", b"brand-new-password")
            .is_err()
    );
    let _ = fs::remove_dir_all(root);
}
