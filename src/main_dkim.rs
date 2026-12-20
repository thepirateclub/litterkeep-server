//! CLI печати публичной DKIM-записи DNS по приватному ключу.

use litterkeep_server::dkim::Signer;
use std::path::Path;
use std::{env, process::ExitCode};

/// Подписывает файл сообщения и сохраняет результат в выходной файл.
pub(crate) fn sign() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let (Some(key), Some(selector), Some(domain), Some(input), Some(output)) = (
        arguments.next(),
        arguments.next(),
        arguments.next(),
        arguments.next(),
        arguments.next(),
    ) else {
        super::usage();
        return ExitCode::from(2);
    };
    if arguments.next().is_some() {
        super::usage();
        return ExitCode::from(2);
    }
    let signer = match Signer::load(&selector, &domain, Path::new(&key)) {
        Ok(signer) => signer,
        Err(error) => {
            eprintln!("dkim key error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let message = match std::fs::read(&input) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("message read error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let signed = match signer.sign(&message) {
        Ok(signed) => signed,
        Err(error) => {
            eprintln!("dkim sign error: {error}");
            return ExitCode::FAILURE;
        }
    };
    match std::fs::write(&output, signed) {
        Ok(()) => {
            println!("DKIM sign ok selector={} domain={}", selector, domain);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("message write error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Печатает TXT-запись для публикации ключа выбранного селектора.
pub(crate) fn record() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let (Some(key), Some(selector), Some(domain)) =
        (arguments.next(), arguments.next(), arguments.next())
    else {
        super::usage();
        return ExitCode::from(2);
    };
    if arguments.next().is_some() {
        super::usage();
        return ExitCode::from(2);
    }
    match Signer::load(&selector, &domain, Path::new(&key)) {
        Ok(signer) => {
            println!(
                "{}._domainkey.{} TXT \"{}\"",
                signer.selector(),
                signer.domain(),
                signer.dns_record()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("dkim key error: {error}");
            ExitCode::FAILURE
        }
    }
}
