//! CLI-граница администрирования доменов, учётных записей и алиасов.
//!
//! Секреты читаются только из файла и никогда не передаются в argv и не
//! печатаются. Изменения применяются к каталогу данных, поэтому сервер должен
//! быть остановлен: его владелец держит собственный снимок реестра.

use litterkeep_server::admin::Admin;
use litterkeep_server::registry::DomainKind;
use std::path::Path;
use std::{env, process::ExitCode};

/// Разбирает подкоманду и выполняет её без доступа к Store.
pub(crate) fn run() -> ExitCode {
    // Первое слово после имени программы уже разобрано в main.rs как группа
    // команд user, domain или alias, поэтому разбор начинается с него.
    let arguments: Vec<String> = env::args().skip(1).collect();
    let Some(command) = arguments.first().map(String::as_str) else {
        return invalid();
    };
    let rest = &arguments[1..];
    let outcome = match command {
        "user" => user(rest),
        "domain" => domain(rest),
        "alias" => alias(rest),
        _ => return invalid(),
    };
    match outcome {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{command} error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn user(arguments: &[String]) -> Result<String, String> {
    let (action, positional, flags) = split(arguments)?;
    let data = data_directory(&flags)?;
    if !super::prepare_data(&data) {
        return Err("configuration error".to_owned());
    }
    let mut admin = Admin::open(&data).map_err(text)?;
    match (action.as_str(), positional.as_slice()) {
        ("add", [address]) => {
            let password = password_file(&flags)?;
            let quota = optional_u64(&flags, "--quota")?.unwrap_or(0);
            let must_change = flags.iter().any(|flag| flag == "--must-change");
            let account = admin
                .add_account(address, password.as_bytes(), quota, must_change)
                .map_err(text)?;
            Ok(format!(
                "USER add ok address={} must_change={} quota={}",
                account.address, account.must_change_password, account.quota_bytes
            ))
        }
        ("list", []) => {
            let listing = admin.listing();
            let mut lines = Vec::new();
            for account in listing.accounts {
                lines.push(format!(
                    "USER address={} key={} enabled={} must_change={} quota={}",
                    account.address,
                    account.key,
                    account.enabled,
                    account.must_change_password,
                    account.quota_bytes
                ));
            }
            Ok(match lines.is_empty() {
                true => "USER list empty".to_owned(),
                false => lines.join("\n"),
            })
        }
        ("delete", [address]) => {
            admin.remove_account(address).map_err(text)?;
            Ok(format!("USER delete ok address={address}"))
        }
        ("passwd", [address]) => {
            let password = password_file(&flags)?;
            admin
                .set_password(address, password.as_bytes(), true)
                .map_err(text)?;
            Ok(format!("USER passwd ok address={address}"))
        }
        ("enable", [address]) => {
            admin.set_enabled(address, true).map_err(text)?;
            Ok(format!("USER enable ok address={address}"))
        }
        ("disable", [address]) => {
            admin.set_enabled(address, false).map_err(text)?;
            Ok(format!("USER disable ok address={address}"))
        }
        ("quota", [address, bytes]) => {
            let quota = bytes.parse::<u64>().map_err(|_| "quota is not a number")?;
            admin.set_quota(address, quota).map_err(text)?;
            Ok(format!("USER quota ok address={address} quota={quota}"))
        }
        _ => Err("expected user add|list|delete|passwd|enable|disable|quota".to_owned()),
    }
}

fn domain(arguments: &[String]) -> Result<String, String> {
    let (action, positional, flags) = split(arguments)?;
    let data = data_directory(&flags)?;
    if !super::prepare_data(&data) {
        return Err("configuration error".to_owned());
    }
    let mut admin = Admin::open(&data).map_err(text)?;
    match (action.as_str(), positional.as_slice()) {
        ("add", [name]) => {
            let kind = match flags.iter().any(|flag| flag == "--peer") {
                true => DomainKind::Peer,
                false => DomainKind::Owned,
            };
            let primary = flags.iter().any(|flag| flag == "--primary");
            let catch_all = option(&flags, "--catch-all");
            let domain = admin
                .put_domain(name, kind, primary, catch_all.as_deref())
                .map_err(text)?;
            Ok(format!(
                "DOMAIN add ok name={} kind={:?} primary={} catch_all={}",
                domain.name,
                domain.kind,
                domain.primary,
                domain.catch_all.unwrap_or_else(|| "none".to_owned())
            ))
        }
        ("list", []) => {
            let listing = admin.listing();
            let mut lines = Vec::new();
            for domain in listing.domains {
                lines.push(format!(
                    "DOMAIN name={} kind={:?} primary={} catch_all={}",
                    domain.name,
                    domain.kind,
                    domain.primary,
                    domain.catch_all.unwrap_or_else(|| "none".to_owned())
                ));
            }
            Ok(lines.join("\n"))
        }
        ("remove", [name]) => {
            let removed = admin.remove_domain(name).map_err(text)?;
            Ok(format!("DOMAIN remove ok name={name} removed={removed}"))
        }
        _ => Err("expected domain add|list|remove".to_owned()),
    }
}

fn alias(arguments: &[String]) -> Result<String, String> {
    let (action, positional, flags) = split(arguments)?;
    let data = data_directory(&flags)?;
    if !super::prepare_data(&data) {
        return Err("configuration error".to_owned());
    }
    let mut admin = Admin::open(&data).map_err(text)?;
    match (action.as_str(), positional.as_slice()) {
        ("add", [address, target]) => {
            let alias = admin.add_alias(address, target).map_err(text)?;
            Ok(format!(
                "ALIAS add ok address={} target={}",
                alias.address, alias.target
            ))
        }
        ("list", []) => {
            let listing = admin.listing();
            let mut lines = Vec::new();
            for alias in listing.aliases {
                lines.push(format!(
                    "ALIAS address={} target={}",
                    alias.address, alias.target
                ));
            }
            Ok(match lines.is_empty() {
                true => "ALIAS list empty".to_owned(),
                false => lines.join("\n"),
            })
        }
        ("remove", [address]) => {
            let removed = admin.remove_alias(address).map_err(text)?;
            Ok(format!(
                "ALIAS remove ok address={address} removed={removed}"
            ))
        }
        _ => Err("expected alias add|list|remove".to_owned()),
    }
}

/// Отделяет действие, позиционные аргументы и флаги.
fn split(arguments: &[String]) -> Result<(String, Vec<String>, Vec<String>), String> {
    let mut positional = Vec::new();
    let mut flags = Vec::new();
    let mut action = None;
    let mut index = 0;
    while index < arguments.len() {
        let value = &arguments[index];
        if value.starts_with("--") {
            flags.push(value.clone());
            if matches!(
                value.as_str(),
                "--data-dir" | "--password-file" | "--quota" | "--catch-all"
            ) {
                let Some(next) = arguments.get(index + 1) else {
                    return Err(format!("{value} expects a value"));
                };
                flags.push(next.clone());
                index += 1;
            }
        } else if action.is_none() {
            action = Some(value.clone());
        } else {
            positional.push(value.clone());
        }
        index += 1;
    }
    match action {
        Some(action) => Ok((action, positional, flags)),
        None => Err("missing action".to_owned()),
    }
}

fn option(flags: &[String], name: &str) -> Option<String> {
    flags
        .iter()
        .position(|flag| flag == name)
        .and_then(|index| flags.get(index + 1))
        .cloned()
}

fn optional_u64(flags: &[String], name: &str) -> Result<Option<u64>, String> {
    match option(flags, name) {
        Some(value) => value
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("{name} is not a number")),
        None => Ok(None),
    }
}

fn data_directory(flags: &[String]) -> Result<String, String> {
    option(flags, "--data-dir").ok_or_else(|| "--data-dir is required".to_owned())
}

/// Читает первую строку файла пароля, не раскрывая секрет в выводе.
fn password_file(flags: &[String]) -> Result<String, String> {
    let path =
        option(flags, "--password-file").ok_or_else(|| "--password-file is required".to_owned())?;
    let text = std::fs::read_to_string(Path::new(&path))
        .map_err(|error| format!("password file error: {error}"))?;
    let password = text
        .lines()
        .next()
        .map(|line| line.trim_end_matches(['\r', '\n']).to_owned())
        .unwrap_or_default();
    match password.is_empty() {
        true => Err("password file is empty".to_owned()),
        false => Ok(password),
    }
}

fn text(error: std::io::Error) -> String {
    error.to_string()
}

fn invalid() -> ExitCode {
    super::usage();
    ExitCode::from(2)
}
