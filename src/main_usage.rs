//! Единый фактический CLI usage без логики выполнения команд.

use litterkeep_server::{PRODUCT, VERSION};

pub(crate) fn print() {
    println!("{PRODUCT} {VERSION}\n");
    println!("Usage:");
    println!("  litterkeep-server init --data-dir <data-dir>");
    println!(
        "  litterkeep-server user add <address> --data-dir <data-dir> --password-file <path> [--quota <bytes>] [--must-change]"
    );
    println!("  litterkeep-server user list --data-dir <data-dir>");
    println!("  litterkeep-server user delete <address> --data-dir <data-dir>");
    println!(
        "  litterkeep-server user passwd <address> --data-dir <data-dir> --password-file <path>"
    );
    println!("  litterkeep-server user enable|disable <address> --data-dir <data-dir>");
    println!("  litterkeep-server user quota <address> <bytes> --data-dir <data-dir>");
    println!(
        "  litterkeep-server domain add <name> --data-dir <data-dir> [--primary] [--peer] [--catch-all <address>]"
    );
    println!("  litterkeep-server domain list --data-dir <data-dir>");
    println!("  litterkeep-server domain remove <name> --data-dir <data-dir>");
    println!("  litterkeep-server alias add <address> <target> --data-dir <data-dir>");
    println!("  litterkeep-server alias list --data-dir <data-dir>");
    println!("  litterkeep-server alias remove <address> --data-dir <data-dir>");
    println!("  litterkeep-server dkim-record <key.pem> <selector> <domain>");
    println!(
        "  litterkeep-server dkim-sign <key.pem> <selector> <domain> <message-file> <output-file>"
    );
    println!("  litterkeep-server init-smtputf8-test --data-dir <data-dir>");
    println!(
        "  litterkeep-server seed <smtp> <imap> <server-name> <ca.der> <account> <password-file> <bob-password-file> <qa-password-file>"
    );
    println!(
        "  litterkeep-server import-maildir --maildir <path> --account <address> --data-dir <data-dir> [--journal <id>] [--dry-run]"
    );
    println!(
        "  litterkeep-server import-mailcow --vmail <path> --data-dir <data-dir> [--aliases <tsv>] --passwords-out <path> [--quota <bytes>] [--dry-run]"
    );
    println!("  litterkeep-server check --data-dir <data-dir>");
    println!("  litterkeep-server backup --data-dir <data-dir> --output <backup-dir>");
    println!("  litterkeep-server restore --backup <backup-dir> --data-dir <data-dir>");
    println!("  litterkeep-server deliver <address> <sender> <recipient> <message-file>");
    println!(
        "  litterkeep-server deliver-tls <address> <server-name> <ca.der> <sender> <recipient> <message-file>"
    );
    println!("  litterkeep-server queue-drain <data-dir> <peer-address> [limit]");
    println!("  litterkeep-server queue-drain <data-dir> --mx [limit]");
    println!("  litterkeep-server sieve-errors <data-dir> <account>");
    println!("  litterkeep-server mailbox-ids <data-dir> <account>");
    println!("  litterkeep-server runtime <stats|tasks|resources> --data-dir <data-dir>");
    println!(
        "  litterkeep-server runtime <health|metrics|tls-reload|shutdown> --data-dir <data-dir>"
    );
    println!("  litterkeep-server runtime inspect <task-id> --data-dir <data-dir>");
    println!("  litterkeep-server runtime cancel <task-id> --data-dir <data-dir>");
    println!("  litterkeep-server runtime backup <backup-dir> --data-dir <data-dir>");
    println!(
        "  litterkeep-server serve-poppassd-tls [address] [data-dir] <certificate.der> <key.der>"
    );
    println!("  litterkeep-server serve-mx [smtp-address] [data-dir]");
    println!(
        "  litterkeep-server serve-mx-starttls [smtp-address] [data-dir] <certificate.der> <key.der>"
    );
    println!("  litterkeep-server serve [smtp-address] [imap-address] [data-dir]");
    println!("  litterkeep-server serve-tls [smtp] [imap] [data-dir] <certificate.der> <key.der>");
    println!(
        "  litterkeep-server serve-starttls [smtp] [imap] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-starttls [smtp] [imap] [pop3] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-pop3-starttls [pop3] [data-dir] <certificate.der> <key.der>"
    );
    println!("  litterkeep-server serve-pop3-tls [pop3] [data-dir] <certificate.der> <key.der>");
    println!(
        "  litterkeep-server serve-managesieve-starttls [address] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-mail-starttls [smtp] [imap] [pop3] [sieve] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-mail-tls [smtp] [imap] [pop3] [sieve] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-mail-outbound-starttls [smtp] [imap] [pop3] [sieve] [peer] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-mail-outbound-mx-starttls [smtp] [imap] [pop3] [sieve] [data-dir] <certificate.der> <key.der>"
    );
    println!(
        "  litterkeep-server serve-all-mail-outbound-tls-starttls <smtp> <imap> <pop3> <sieve> <peer> <peer-name> <peer-ca.der> <data-dir> <certificate.der> <key.der>"
    );
    println!("  litterkeep-server help");
    println!("  litterkeep-server version");
}
