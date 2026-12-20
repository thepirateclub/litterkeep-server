//! RFC 9042 mailboxid: gating, mailboxidexists и fileinto :mailboxid.

use super::mailbox_queries_stub::StubMailboxQueries;
use super::*;

const ARCHIVE_ID: &str = "M626f62_6";
const REVIEWS_ID: &str = "M626f62_9";

fn catalog() -> StubMailboxQueries {
    StubMailboxQueries::default()
        .with_mailbox_id(ARCHIVE_ID, "Archive")
        .with_mailbox_id(REVIEWS_ID, "Reviews")
}

fn run(script: &str, queries: &mut StubMailboxQueries) -> DeliveryPlan {
    let parsed = parse(script).expect("valid script");
    execute_with_context(&parsed, &[], 0, "", "", None, queries).expect("execute")
}

#[test]
fn mailboxid_capability_and_arguments_are_validated() {
    assert!(parse("require \"mailboxid\"; keep;").is_ok());
    assert!(parse("require \"mailboxid\"; if mailboxidexists \"Mabc\" { keep; }").is_ok());
    assert!(
        parse("require \"mailboxid\"; if mailboxidexists [\"Mabc\", \"Mdef\"] { keep; }").is_ok()
    );
    assert!(
        parse("require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"Mabc\" \"Fallback\";")
            .is_ok()
    );
    assert!(
        parse("require [\"fileinto\", \"mailboxid\", \"variables\"]; set \"id\" \"Mabc\"; fileinto :mailboxid \"${id}\" \"Fallback\";")
            .is_ok()
    );
    let long = format!(
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"{}\" \"Fallback\";",
        "a".repeat(255)
    );
    assert!(parse(&long).is_ok());
    for source in [
        "if mailboxidexists \"Mabc\" { keep; }",
        "require [\"fileinto\"]; fileinto :mailboxid \"Mabc\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"bad id\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"a.b\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"отказ\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"Mabc\" :mailboxid \"Mdef\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\", \"special-use\"]; fileinto :mailboxid \"Mabc\" :specialuse \"\\\\Archive\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"${id}\" \"Fallback\";",
        "require [\"fileinto\", \"mailboxid\", \"variables\"]; fileinto :mailboxid \"${environment.id}\" \"Fallback\";",
        "require \"mailboxid\"; if mailboxidexists \"bad id\" { keep; }",
        "require \"mailboxid\"; if mailboxidexists [\"Mabc\", \"a.b\"] { keep; }",
    ] {
        assert!(parse(source).is_err(), "accepted invalid script: {source}");
    }
    let too_long = format!(
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"{}\" \"Fallback\";",
        "a".repeat(256)
    );
    assert!(parse(&too_long).is_err());
}

#[test]
fn mailboxidexists_requires_every_existing_identifier() {
    let mut queries = catalog();
    let single = run(
        "require \"mailboxid\"; if mailboxidexists \"M626f62_6\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(single.discard);
    let listed = run(
        "require \"mailboxid\"; if mailboxidexists [\"M626f62_6\", \"M626f62_9\"] { discard; } else { keep; }",
        &mut queries,
    );
    assert!(listed.discard);
    let missing = run(
        "require \"mailboxid\"; if mailboxidexists \"M626f62_404\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(missing.keep);
    let partial = run(
        "require \"mailboxid\"; if mailboxidexists [\"M626f62_6\", \"M626f62_404\"] { discard; } else { keep; }",
        &mut queries,
    );
    assert!(partial.keep);
    let expanded = run(
        "require [\"mailboxid\", \"variables\"]; set \"id\" \"M626f62_6\"; if mailboxidexists \"${id}\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(expanded.discard);
    let invalid_expanded = run(
        "require [\"mailboxid\", \"variables\"]; set \"id\" \"bad id\"; if mailboxidexists \"${id}\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(invalid_expanded.keep);
}

#[test]
fn fileinto_mailboxid_selects_mailbox_and_falls_back() {
    let mut queries = catalog();
    let matched = run(
        "require [\"fileinto\", \"mailboxid\"]; fileinto :mailboxid \"M626f62_6\" \"Other\";",
        &mut queries,
    );
    let folder = matched.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Archive");
    assert!(!folder.create);
    assert_eq!(folder.special_use, None);
    assert!(!matched.keep);
    let missing = run(
        "require [\"fileinto\", \"mailbox\", \"mailboxid\"]; fileinto :mailboxid \"Mmissing\" :create \"Projects\";",
        &mut queries,
    );
    let folder = missing.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Projects");
    assert!(folder.create);
    let existing = run(
        "require [\"fileinto\", \"mailbox\", \"mailboxid\"]; fileinto :mailboxid \"M626f62_6\" :create \"Projects\";",
        &mut queries,
    );
    let folder = existing.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Archive");
    assert!(!folder.create);
    let copy = run(
        "require [\"fileinto\", \"mailboxid\", \"copy\"]; fileinto :mailboxid \"M626f62_6\" :copy \"Other\";",
        &mut queries,
    );
    assert!(copy.keep);
    let expanded = run(
        "require [\"fileinto\", \"mailboxid\", \"variables\"]; set \"id\" \"M626f62_9\"; fileinto :mailboxid \"${id}\" \"Other\";",
        &mut queries,
    );
    assert_eq!(expanded.folder_names(), vec!["Reviews"]);
    let invalid_expanded = run(
        "require [\"fileinto\", \"mailboxid\", \"variables\"]; set \"id\" \"bad id\"; fileinto :mailboxid \"${id}\" \"Fallback\";",
        &mut queries,
    );
    assert_eq!(invalid_expanded.folder_names(), vec!["Fallback"]);
}
