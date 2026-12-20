//! RFC 5232 `imap4flags` и RFC 5490 `mailbox` в bounded executor.

use super::{execute, execute_with_context};
use crate::sieve::mailbox_queries_stub::StubMailboxQueries;
use crate::sieve::parse;

#[test]
fn flag_actions_mutate_the_current_state_before_explicit_keep() {
    let script = parse(
        "require \"imap4flags\"; setflag \"\\\\Seen\"; addflag \"$Invoice\"; removeflag \"\\\\Seen\"; keep;",
    )
    .expect("valid imap4flags script");
    let plan = execute(&script, &[], 0).expect("execute");

    assert!(plan.keep);
    assert_eq!(plan.keep_flags.names(), vec!["$INVOICE".to_owned()]);
}

#[test]
fn keep_and_fileinto_flags_replace_the_current_state() {
    let fileinto = parse(
        "require [\"imap4flags\", \"fileinto\"]; setflag \"\\\\Seen\"; fileinto :flags [\"\\\\Flagged\", \"$Invoice\"] \"Invoices\";",
    )
    .expect("valid fileinto flags");
    let plan = execute(&fileinto, &[], 0).expect("execute");

    assert!(!plan.keep);
    let folder = plan.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Invoices");
    assert!(!folder.create);
    assert_eq!(
        folder.flags.names(),
        vec!["\\Flagged".to_owned(), "$INVOICE".to_owned()]
    );

    let kept = parse("require \"imap4flags\"; setflag \"\\\\Seen\"; keep :flags \"$Kept\";")
        .expect("valid keep flags");
    let plan = execute(&kept, &[], 0).expect("execute keep");

    assert!(plan.keep);
    assert_eq!(plan.keep_flags.names(), vec!["$KEPT".to_owned()]);
}

#[test]
fn hasflag_reads_the_current_flag_state() {
    let all = parse(
        "require \"imap4flags\"; setflag \"\\\\Seen\"; if hasflag :is \"\\\\Seen\" { keep; } else { discard; }",
    )
    .expect("valid hasflag script");
    let plan = execute(&all, &[], 0).expect("execute");
    assert!(plan.keep);
    assert!(!plan.discard);

    let any = parse(
        "require \"imap4flags\"; setflag \"\\\\Seen\"; if hasflag :contains [\"\\\\Flagged\", \"\\\\Seen\"] { keep; } else { discard; }",
    )
    .expect("valid hasflag contains script");
    assert!(execute(&any, &[], 0).expect("execute").keep);

    let missing =
        parse("require \"imap4flags\"; if hasflag :is \"\\\\Seen\" { keep; } else { discard; }")
            .expect("valid hasflag script without flags");
    assert!(execute(&missing, &[], 0).expect("execute").discard);
}

#[test]
fn flag_actions_require_the_imap4flags_capability_and_valid_names() {
    assert!(parse("setflag \"\\\\Seen\";").is_err());
    assert!(parse("require \"fileinto\"; fileinto \"Invoices\" :flags \"\\\\Seen\";").is_err());
    assert!(parse("if hasflag \"\\\\Seen\" { keep; }").is_err());
    assert!(parse("require \"imap4flags\"; setflag \"bad flag\";").is_err());
    assert!(parse("require \"imap4flags\"; setflag \"\\\\Unknown\";").is_err());
}

#[test]
fn fileinto_create_requires_the_mailbox_capability_and_is_planned() {
    assert!(parse("require \"fileinto\"; fileinto :create \"Projects\";").is_err());

    let script = parse("require [\"fileinto\", \"mailbox\"]; fileinto :create \"Projects/2026\";")
        .expect("valid create script");
    let plan = execute(&script, &[], 0).expect("execute");
    let folder = plan.folders.first().expect("planned folder");

    assert_eq!(folder.name, "Projects/2026");
    assert!(folder.create);
}

#[test]
fn mailboxexists_uses_the_supplied_resolver() {
    let script = parse(
        "require [\"mailbox\", \"fileinto\"]; if mailboxexists \"Archive\" { fileinto \"Archive\"; } else { discard; }",
    )
    .expect("valid mailboxexists script");

    let mut existing_catalog = StubMailboxQueries::default().with_folder("Archive");
    let existing = execute_with_context(&script, &[], 0, "", "", None, &mut existing_catalog)
        .expect("execute existing");
    assert_eq!(existing.folder_names(), vec!["Archive"]);
    assert!(!existing.keep);

    let mut empty_catalog = StubMailboxQueries::default();
    let missing = execute_with_context(&script, &[], 0, "", "", None, &mut empty_catalog)
        .expect("execute missing");
    assert!(missing.folders.is_empty());
    assert!(missing.discard);
}

#[test]
fn mailboxexists_requires_the_mailbox_capability() {
    assert!(parse("if mailboxexists \"Archive\" { keep; }").is_err());
}
