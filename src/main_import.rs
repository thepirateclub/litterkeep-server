//! CLI импорта почты из Maildir и раскладки mailcow.
//!
//! Сервер должен быть остановлен: импортёр открывает Store как единственный
//! writer. Режим `--dry-run` не открывает ни Store, ни Admin и ничего не пишет
//! в каталог данных. Временные пароли пишутся только в файл, никогда в argv и
//! никогда в stdout.

use litterkeep_server::admin::Admin;
use litterkeep_server::importer::journal::Journal;
use litterkeep_server::importer::mailcow;
use litterkeep_server::importer::{
    ImportOptions, ImportReport, import_maildir, import_sieve_directory, plan_maildir,
    plan_sieve_directory,
};
use litterkeep_server::registry::{DomainKind, Registry};
use litterkeep_server::store::Store;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Разбирает подкоманду импорта и выполняет её.
pub(crate) fn run() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let Some(command) = arguments.first().map(String::as_str) else {
        return ExitCode::from(2);
    };
    let flags = match parse_flags(&arguments[1..]) {
        Ok(flags) => flags,
        Err(error) => {
            eprintln!("import error: {error}");
            return ExitCode::from(2);
        }
    };
    let outcome = match command {
        "import-maildir" => maildir(&flags),
        "import-mailcow" => mailcow_import(&flags),
        _ => Err("expected import-maildir or import-mailcow".to_owned()),
    };
    match outcome {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("import error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Значения флагов без позиционных аргументов.
#[derive(Default)]
struct Flags {
    values: Vec<(String, Option<String>)>,
}

impl Flags {
    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(flag, _)| flag == name)
            .and_then(|(_, value)| value.as_deref())
    }

    fn required(&self, name: &str) -> Result<&str, String> {
        self.value(name)
            .ok_or_else(|| format!("missing required flag {name}"))
    }

    fn dry_run(&self) -> bool {
        self.values.iter().any(|(flag, _)| flag == "--dry-run")
    }

    fn quota(&self) -> Result<u64, String> {
        match self.value("--quota") {
            Some(value) => value
                .parse::<u64>()
                .map_err(|_| "--quota is not a number".to_owned()),
            None => Ok(0),
        }
    }
}

const VALUE_FLAGS: [&str; 8] = [
    "--data-dir",
    "--account",
    "--maildir",
    "--journal",
    "--vmail",
    "--aliases",
    "--passwords-out",
    "--quota",
];

fn parse_flags(arguments: &[String]) -> Result<Flags, String> {
    let mut flags = Flags::default();
    let mut index = 0;
    while index < arguments.len() {
        let value = &arguments[index];
        if !value.starts_with("--") {
            return Err(format!("unexpected argument {value}"));
        }
        if value == "--dry-run" {
            flags.values.push((value.clone(), None));
            index += 1;
            continue;
        }
        if !VALUE_FLAGS.contains(&value.as_str()) {
            return Err(format!("unknown flag {value}"));
        }
        let Some(next) = arguments.get(index + 1) else {
            return Err(format!("{value} expects a value"));
        };
        flags.values.push((value.clone(), Some(next.clone())));
        index += 2;
    }
    Ok(flags)
}

fn prepare(flags: &Flags) -> Result<String, String> {
    let data = flags.required("--data-dir")?.to_owned();
    if !super::prepare_data(&data) {
        return Err("configuration error".to_owned());
    }
    Ok(data)
}

/// Готовит только лимиты процесса, не трогая каталог данных и журнал.
///
/// Режим dry-run обязан оставаться без записи: полный `prepare` может открыть
/// файл журнала и установить DKIM, хуки и TLS, поэтому здесь читается только
/// конфигурация и ставятся лимиты.
fn prepare_readonly(flags: &Flags) -> Result<String, String> {
    let data = flags.required("--data-dir")?.to_owned();
    let path = match std::env::var_os(litterkeep_server::config::CONFIG_ENV) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => Path::new(&data).join(litterkeep_server::config::CONFIG_FILE_NAME),
    };
    if let Some(configuration) = litterkeep_server::config::load_optional(&path).map_err(text)? {
        litterkeep_server::limits::install(configuration.limits).map_err(text)?;
    }
    Ok(data)
}

fn report_lines(prefix: &str, report: ImportReport) -> Vec<String> {
    vec![format!(
        "{prefix} folders={} created={} renamed={} messages={} skipped={} oversize={} bytes={} unknown_flags={} encrypted={} compressed={} sieve={} sieve_rejected={}",
        report.folders,
        report.folders_created,
        report.folders_renamed,
        report.messages,
        report.skipped,
        report.oversize,
        report.bytes,
        report.unknown_flag_letters,
        report.encrypted,
        report.compressed,
        report.sieve_scripts,
        report.sieve_rejected
    )]
}

/// Импортирует один Maildir в уже существующую учётную запись.
fn maildir(flags: &Flags) -> Result<Vec<String>, String> {
    let data = match flags.dry_run() {
        true => prepare_readonly(flags)?,
        false => prepare(flags)?,
    };
    let address = flags.required("--account")?.to_owned();
    let source = PathBuf::from(flags.required("--maildir")?);
    let registry = Registry::load(&data).map_err(text)?;
    let account = registry
        .account(&address)
        .ok_or_else(|| format!("account {address} does not exist"))?
        .key
        .clone();
    let options = ImportOptions::new(flags.dry_run());
    if options.dry_run {
        let report = plan_maildir(&source, options).map_err(text)?;
        return Ok(report_lines("IMPORT dry-run", report));
    }
    let id = flags.value("--journal").unwrap_or(&address);
    let mut journal = Journal::open(Path::new(&data), id).map_err(text)?;
    let mut store = Store::open(&data).map_err(text)?;
    let report =
        import_maildir(&mut store, &account, &source, &mut journal, options).map_err(text)?;
    Ok(report_lines("IMPORT", report))
}

/// Переносит домены, учётные записи, алиасы, письма и Sieve из mailcow.
fn mailcow_import(flags: &Flags) -> Result<Vec<String>, String> {
    let data = match flags.dry_run() {
        true => prepare_readonly(flags)?,
        false => prepare(flags)?,
    };
    let vmail = PathBuf::from(flags.required("--vmail")?);
    let layout = mailcow::discover(&vmail).map_err(text)?;
    let options = ImportOptions::new(flags.dry_run());
    let mut lines = Vec::new();
    lines.push(format!(
        "IMPORT layout domains={} accounts={} dry_run={}",
        layout.domains.len(),
        layout.accounts.len(),
        options.dry_run
    ));
    if options.dry_run {
        let mut total = ImportReport::default();
        for account in &layout.accounts {
            let mut report = plan_maildir(&account.maildir, options).map_err(text)?;
            if let Some(sieve) = account.sieve.as_deref() {
                plan_sieve_directory(sieve, &mut report).map_err(text)?;
            }
            lines.extend(report_lines(
                &format!("IMPORT dry-run address={}", account.address),
                report,
            ));
            total.absorb(report);
        }
        lines.extend(report_lines("IMPORT dry-run total", total));
        return Ok(lines);
    }
    let quota = flags.quota()?;
    let mut credentials: Vec<(String, String)> = Vec::new();
    let existing = Registry::load(&data).map_err(text)?;
    let missing = layout
        .accounts
        .iter()
        .filter(|account| existing.account(&account.address).is_none())
        .count();
    if missing > 0 && flags.value("--passwords-out").is_none() {
        return Err(format!(
            "{missing} accounts would be created: --passwords-out is required to store their temporary passwords"
        ));
    }
    let mut aliases_added = 0_usize;
    let mut aliases_skipped = 0_usize;
    {
        let mut admin = Admin::open(&data).map_err(text)?;
        for domain in &layout.domains {
            if admin
                .listing()
                .domains
                .iter()
                .any(|item| item.name == *domain)
            {
                continue;
            }
            admin
                .put_domain(domain, DomainKind::Owned, false, None)
                .map_err(text)?;
        }
        for account in &layout.accounts {
            if admin
                .listing()
                .accounts
                .iter()
                .any(|item| item.address == account.address)
            {
                continue;
            }
            let password = generate_password()?;
            admin
                .add_account(&account.address, password.as_bytes(), quota, true)
                .map_err(text)?;
            credentials.push((account.address.clone(), password));
        }
        if let Some(path) = flags.value("--aliases") {
            for (address, target) in mailcow::read_aliases(Path::new(path)).map_err(text)? {
                match admin.add_alias(&address, &target) {
                    Ok(_) => aliases_added += 1,
                    // Внешние и уже существующие цели не должны обрывать перенос.
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::AlreadyExists | io::ErrorKind::InvalidInput
                        ) =>
                    {
                        aliases_skipped += 1;
                        lines.push(format!(
                            "IMPORT alias skipped address={address} target={target} reason={error}"
                        ));
                    }
                    Err(error) => return Err(text(error)),
                }
            }
        }
        if let Some(path) = flags.value("--passwords-out") {
            publish_credentials(Path::new(path), &credentials).map_err(text)?;
        }
    }
    lines.push(format!(
        "IMPORT accounts_created={} aliases_added={aliases_added} aliases_skipped={aliases_skipped}",
        credentials.len()
    ));
    let registry = Registry::load(&data).map_err(text)?;
    let mut store = Store::open(&data).map_err(text)?;
    let mut total = ImportReport::default();
    for account in &layout.accounts {
        let Some(record) = registry.account(&account.address) else {
            lines.push(format!(
                "IMPORT skip address={} reason=missing-account",
                account.address
            ));
            continue;
        };
        let mut journal = Journal::open(Path::new(&data), &record.key).map_err(text)?;
        let mut report = import_maildir(
            &mut store,
            &record.key,
            &account.maildir,
            &mut journal,
            options,
        )
        .map_err(text)?;
        if let Some(sieve) = account.sieve.as_deref() {
            import_sieve_directory(
                &mut store,
                &record.key,
                sieve,
                account.active_sieve.as_deref(),
                options,
                &mut report,
            )
            .map_err(text)?;
        }
        lines.extend(report_lines(
            &format!("IMPORT address={}", account.address),
            report,
        ));
        total.absorb(report);
    }
    lines.extend(report_lines("IMPORT total", total));
    Ok(lines)
}

/// Генерирует временный пароль переносимой учётной записи.
fn generate_password() -> Result<String, String> {
    let random = rustls::crypto::ring::default_provider().secure_random;
    let mut bytes = [0_u8; 20];
    random
        .fill(&mut bytes)
        .map_err(|_| "secure password generation failed".to_owned())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Публикует временные пароли в новый файл, отказывая перезаписи.
fn publish_credentials(path: &Path, credentials: &[(String, String)]) -> io::Result<()> {
    if credentials.is_empty() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = secret_file(path)?;
    for (address, password) in credentials {
        writeln!(file, "{address}\t{password}")?;
    }
    file.sync_all()
}

#[cfg(target_os = "linux")]
fn secret_file(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(target_os = "linux"))]
fn secret_file(path: &Path) -> io::Result<std::fs::File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

fn text(error: io::Error) -> String {
    error.to_string()
}
