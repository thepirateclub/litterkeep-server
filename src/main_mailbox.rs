//! Offline CLI для чтения серверных RFC 8474 MAILBOXID каталога папок.

use crate::usage;
use std::env;
use std::process::ExitCode;

/// Печатает имя папки и её MAILBOXID в стабильном TSV-профиле.
pub(crate) fn ids() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let Some(data_dir) = arguments.next() else {
        usage();
        return ExitCode::from(2);
    };
    let Some(account) = arguments.next() else {
        usage();
        return ExitCode::from(2);
    };
    if arguments.next().is_some() {
        usage();
        return ExitCode::from(2);
    }
    if !std::path::Path::new(&data_dir)
        .join("format-version")
        .is_file()
    {
        eprintln!("mailbox id data directory is not initialized");
        return ExitCode::FAILURE;
    }
    let mut store = match litterkeep_server::store::Store::open(data_dir) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("mailbox id open error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let folders = match store.folders(&account) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("mailbox id read error: {error}");
            return ExitCode::FAILURE;
        }
    };
    for line in id_report(&account, &folders) {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

fn id_report(account: &str, folders: &[litterkeep_server::store::FolderInfo]) -> Vec<String> {
    let mut lines = vec!["folder\tmailboxid".to_owned()];
    for folder in folders {
        lines.push(format!(
            "{}\t{}",
            folder.name,
            litterkeep_server::mailbox_id::for_folder(account, folder.id)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::id_report;
    use litterkeep_server::store::{FolderInfo, SpecialUse};

    #[test]
    fn report_lists_folder_names_with_server_mailbox_ids() {
        let folders = [
            FolderInfo {
                id: 1,
                name: "INBOX".to_owned(),
                special_use: Some(SpecialUse::Inbox),
            },
            FolderInfo {
                id: 2,
                name: "Archive".to_owned(),
                special_use: Some(SpecialUse::Archive),
            },
        ];
        assert_eq!(
            id_report("bob", &folders),
            [
                "folder\tmailboxid",
                "INBOX\tM626f62_1",
                "Archive\tM626f62_2",
            ]
        );
    }
}
