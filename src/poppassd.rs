//! Протокол POPPASSD: смена пароля по POP3-подобному диалогу без ввода-вывода.
//!
//! Модуль не знает про сокеты и TLS: он разбирает строки и решает, какой ответ
//! отдать. Проверка старого пароля и публикация нового делегируются
//! [`PasswordChanger`], поэтому состояние диалога тестируется без каталога
//! данных и без сети.

#[cfg(target_os = "linux")]
#[path = "poppassd/listener.rs"]
pub mod listener;

use crate::accounts::{Accounts, AuthOutcome};
use crate::admin::Admin;
use crate::registry::Registry;
use std::io;
use std::path::{Path, PathBuf};

/// Верхняя граница одной строки команды, включая CRLF.
pub const MAX_LINE: usize = 512;
/// Число неудачных попыток входа, после которого сессия закрывается.
pub const MAX_FAILURES: u32 = 3;
/// Минимальная длина нового пароля в октетах.
pub const MIN_PASSWORD: usize = 8;
/// Максимальная длина нового пароля в октетах.
pub const MAX_PASSWORD: usize = 256;

/// Приветствие после завершения TLS handshake.
pub const GREETING: &str = "+OK poppassd ready\r\n";

/// Владелец проверки и смены пароля.
pub trait PasswordChanger {
    /// Проверяет текущий пароль учётной записи.
    fn verify(&mut self, user: &str, password: &[u8]) -> io::Result<bool>;
    /// Публикует новый пароль и снимает требование смены.
    fn change(&mut self, user: &str, password: &[u8]) -> io::Result<()>;
}

/// Смена пароля через тот же слой, что и CLI `user passwd`.
///
/// Учётная запись обязана существовать в реестре и быть включённой: пароль
/// legacy-ключа без записи реестра через POPPASSD не меняется.
pub struct AdminChanger {
    root: PathBuf,
}

impl AdminChanger {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    /// Возвращает адрес учётной записи реестра по протокольному логину.
    fn managed_address(&self, user: &str) -> io::Result<Option<String>> {
        let accounts = Accounts::open(&self.root)?;
        let Some(key) = accounts.resolve(user) else {
            return Ok(None);
        };
        let registry = Registry::load(&self.root)?;
        Ok(registry
            .account_by_key(&key)
            .filter(|account| account.enabled)
            .map(|account| account.address.clone()))
    }
}

impl PasswordChanger for AdminChanger {
    fn verify(&mut self, user: &str, password: &[u8]) -> io::Result<bool> {
        if self.managed_address(user)?.is_none() {
            return Ok(false);
        }
        let accounts = Accounts::open(&self.root)?;
        // Учётная запись с временным паролем должна менять его именно здесь,
        // поэтому MustChangePassword принимается как успешная проверка.
        Ok(matches!(
            accounts.authenticate_outcome(user, password)?,
            AuthOutcome::Accepted | AuthOutcome::MustChangePassword
        ))
    }

    fn change(&mut self, user: &str, password: &[u8]) -> io::Result<()> {
        let Some(address) = self.managed_address(user)? else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account is not managed by this server",
            ));
        };
        Admin::open(&self.root)?.set_password(&address, password, true)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum State {
    AwaitUser,
    AwaitPassword,
    Authenticated,
    Finished,
}

/// Состояние одного диалога смены пароля.
#[derive(Debug)]
pub struct Session {
    state: State,
    user: Option<String>,
    failures: u32,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            state: State::AwaitUser,
            user: None,
            failures: 0,
        }
    }

    /// Сообщает, что диалог завершён и соединение нужно закрыть.
    pub fn is_done(&self) -> bool {
        self.state == State::Finished
    }

    /// Обрабатывает одну строку команды и возвращает полный wire-ответ.
    pub fn line(&mut self, line: &[u8], changer: &mut dyn PasswordChanger) -> String {
        if line.len() > MAX_LINE {
            self.state = State::Finished;
            return reply(false, "command line too long");
        }
        let Ok(text) = std::str::from_utf8(line) else {
            return reply(false, "command is not utf8");
        };
        let text = text.trim_end_matches(['\r', '\n']);
        if text.contains('\0') {
            return reply(false, "command contains a nul octet");
        }
        let (verb, argument) = match text.split_once(' ') {
            Some((verb, argument)) => (verb, argument.trim_start()),
            None => (text, ""),
        };
        match verb.to_ascii_uppercase().as_str() {
            "QUIT" => {
                self.state = State::Finished;
                reply(true, "bye")
            }
            "USER" => self.user_command(argument),
            "PASS" => self.pass_command(argument, changer),
            "NEWPASS" => self.newpass_command(argument, changer),
            _ => reply(false, "unknown command"),
        }
    }

    fn user_command(&mut self, argument: &str) -> String {
        if self.state != State::AwaitUser {
            return reply(false, "user already supplied");
        }
        if argument.is_empty() {
            return reply(false, "user name is required");
        }
        self.user = Some(argument.to_owned());
        self.state = State::AwaitPassword;
        reply(true, "send PASS")
    }

    fn pass_command(&mut self, argument: &str, changer: &mut dyn PasswordChanger) -> String {
        match self.state {
            State::AwaitUser => reply(false, "USER required"),
            // Второй PASS после входа трактуется как новый пароль: так работает
            // исторический вариант протокола без команды NEWPASS.
            State::Authenticated => self.newpass_command(argument, changer),
            State::AwaitPassword | State::Finished => {
                let Some(user) = self.user.clone() else {
                    return reply(false, "USER required");
                };
                if argument.is_empty() {
                    return reply(false, "password is required");
                }
                match changer.verify(&user, argument.as_bytes()) {
                    Ok(true) => {
                        self.state = State::Authenticated;
                        reply(true, "send NEWPASS")
                    }
                    Ok(false) => self.reject(),
                    Err(_) => {
                        self.state = State::Finished;
                        reply(false, "service error")
                    }
                }
            }
        }
    }

    fn newpass_command(&mut self, argument: &str, changer: &mut dyn PasswordChanger) -> String {
        if self.state != State::Authenticated {
            return reply(false, "authenticate first");
        }
        let Some(user) = self.user.clone() else {
            return reply(false, "USER required");
        };
        if argument.len() < MIN_PASSWORD || argument.len() > MAX_PASSWORD {
            return reply(false, "password length is out of range");
        }
        match changer.change(&user, argument.as_bytes()) {
            Ok(()) => {
                self.state = State::Finished;
                reply(true, "password changed")
            }
            Err(_) => {
                self.state = State::Finished;
                reply(false, "password change failed")
            }
        }
    }

    /// Отказывает без раскрытия причины и закрывает сессию по лимиту попыток.
    fn reject(&mut self) -> String {
        self.failures += 1;
        self.user = None;
        self.state = State::AwaitUser;
        if self.failures >= MAX_FAILURES {
            self.state = State::Finished;
            return reply(false, "too many failed attempts");
        }
        reply(false, "authentication failed")
    }
}

fn reply(ok: bool, text: &str) -> String {
    match ok {
        true => format!("+OK {text}\r\n"),
        false => format!("-ERR {text}\r\n"),
    }
}

#[cfg(test)]
#[path = "poppassd/tests.rs"]
mod tests;
