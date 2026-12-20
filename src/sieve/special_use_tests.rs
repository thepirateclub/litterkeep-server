//! RFC 8579 special-use: gating, specialuse_exists и fileinto :specialuse.

use super::mailbox_queries_stub::StubMailboxQueries;
use super::*;

fn catalog() -> StubMailboxQueries {
    StubMailboxQueries::default()
        .with_special_use("Sent", "\\Sent")
        .with_special_use("Archive", "\\Archive")
}

fn run(script: &str, queries: &mut StubMailboxQueries) -> DeliveryPlan {
    let parsed = parse(script).expect("valid script");
    execute_with_context(&parsed, &[], 0, "", "", None, queries).expect("execute")
}

#[test]
fn special_use_capability_and_arguments_are_validated() {
    assert!(parse("require \"special-use\"; keep;").is_ok());
    assert!(parse("if specialuse_exists \"\\\\Archive\" { keep; }").is_err());
    assert!(
        parse("require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Fallback\";")
            .is_ok()
    );
    for source in [
        "require \"special-use\"; if specialuse_exists \"\\\\bad attr\" { keep; }",
        "require \"special-use\"; if specialuse_exists \"../Mailbox\" \"\\\\Archive\" { keep; }",
        "require \"special-use\"; if specialuse_exists \"Archive\" \"/private/\" { keep; }",
        "require [\"fileinto\"]; fileinto :specialuse \"\\\\Archive\" \"Fallback\";",
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"Archive\" \"Fallback\";",
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" :specialuse \"\\\\Sent\" \"Fallback\";",
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\${kind}\" \"Fallback\";",
        "require [\"fileinto\", \"special-use\", \"variables\"]; fileinto :specialuse \"\\\\${environment.kind}\" \"Fallback\";",
    ] {
        assert!(parse(source).is_err(), "accepted invalid script: {source}");
    }
    assert!(
        parse("require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\All\" \"Fallback\";")
            .is_ok()
    );
    assert!(
        parse("require [\"fileinto\", \"special-use\", \"variables\"]; fileinto :specialuse \"\\\\${kind}\" \"Fallback\";")
            .is_ok()
    );
}

#[test]
fn specialuse_exists_parses_optional_mailbox_and_lists() {
    let mut queries = catalog();
    let wildcard_attr = run(
        "require [\"special-use\"]; if specialuse_exists \"\\\\Sent\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(wildcard_attr.discard);

    let named = run(
        "require [\"special-use\"]; if specialuse_exists \"Sent\" \"\\\\Sent\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(named.discard);

    let listed = run(
        "require [\"special-use\"]; if specialuse_exists \"Sent\" [\"\\\\sent\"] { discard; } else { keep; }",
        &mut queries,
    );
    assert!(listed.discard);

    let mismatched = run(
        "require [\"special-use\"]; if specialuse_exists \"Sent\" \"\\\\Archive\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(mismatched.keep);

    let missing_mailbox = run(
        "require [\"special-use\"]; if specialuse_exists \"Missing\" \"\\\\Archive\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(missing_mailbox.keep);

    let any_required = run(
        "require [\"special-use\"]; if specialuse_exists [\"\\\\Sent\", \"\\\\Archive\"] { discard; } else { keep; }",
        &mut queries,
    );
    assert!(any_required.discard);

    let any_missing = run(
        "require [\"special-use\"]; if specialuse_exists [\"\\\\Sent\", \"\\\\Junk\"] { discard; } else { keep; }",
        &mut queries,
    );
    assert!(any_missing.keep);

    let unknown_attr = run(
        "require [\"special-use\"]; if specialuse_exists \"\\\\Important\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(unknown_attr.keep);
}

#[test]
fn specialuse_exists_expands_variables_and_rejects_invalid_results() {
    let mut queries = catalog();
    let expanded = run(
        "require [\"special-use\", \"variables\"]; set \"kind\" \"\\\\Archive\"; if specialuse_exists \"${kind}\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(expanded.discard);

    let expanded_mailbox = run(
        "require [\"special-use\", \"variables\"]; set \"box\" \"Sent\"; if specialuse_exists \"${box}\" \"\\\\Sent\" { discard; } else { keep; }",
        &mut queries,
    );
    assert!(expanded_mailbox.discard);

    let invalid = parse(
        "require [\"special-use\", \"variables\"]; set \"kind\" \"bad\"; if specialuse_exists \"${kind}\" { keep; }",
    )
    .expect("valid script");
    assert_eq!(
        execute_with_context(&invalid, &[], 0, "", "", None, &mut queries).map(|_| ()),
        Err(ExecutionError::VariableRuntime)
    );
}

#[test]
fn fileinto_special_use_selects_catalog_mailbox_and_prefers_default() {
    let mut queries = catalog().with_special_use("Archive2", "\\Archive");
    let found = run(
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Fallback\";",
        &mut queries,
    );
    let folder = found.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Archive");
    assert_eq!(folder.special_use, None);

    let preferred = run(
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Archive2\";",
        &mut queries,
    );
    assert_eq!(preferred.folder_names(), vec!["Archive2"]);

    let first = run(
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Missing\";",
        &mut queries,
    );
    assert_eq!(first.folder_names(), vec!["Archive"]);
}

#[test]
fn fileinto_special_use_falls_back_to_default_and_validates_variables() {
    let mut empty = StubMailboxQueries::default();
    let fallback = run(
        "require [\"fileinto\", \"mailbox\", \"special-use\"]; fileinto :specialuse \"\\\\Important\" :create \"Fallback\";",
        &mut empty,
    );
    let folder = fallback.folders.first().expect("planned folder");
    assert_eq!(folder.name, "Fallback");
    assert!(folder.create);
    assert_eq!(folder.special_use.as_deref(), Some("\\Important"));

    let mut queries = catalog();
    let expanded_attribute = run(
        "require [\"fileinto\", \"special-use\", \"variables\"]; set \"kind\" \"\\\\Archive\"; fileinto :specialuse \"${kind}\" \"Fallback\";",
        &mut queries,
    );
    assert_eq!(expanded_attribute.folder_names(), vec!["Archive"]);

    let expanded_default = run(
        "require [\"fileinto\", \"special-use\", \"variables\"]; set \"box\" \"Fallback\"; fileinto :specialuse \"\\\\Important\" \"${box}\";",
        &mut queries,
    );
    assert_eq!(expanded_default.folder_names(), vec!["Fallback"]);
    assert_eq!(
        expanded_default
            .folders
            .first()
            .and_then(|folder| folder.special_use.as_deref()),
        Some("\\Important")
    );

    let invalid_attribute = parse(
        "require [\"fileinto\", \"special-use\", \"variables\"]; set \"kind\" \"bad\"; fileinto :specialuse \"${kind}\" \"Fallback\";",
    )
    .expect("valid script");
    assert_eq!(
        execute_with_context(&invalid_attribute, &[], 0, "", "", None, &mut queries).map(|_| ()),
        Err(ExecutionError::VariableRuntime)
    );

    let invalid_default = parse(
        "require [\"fileinto\", \"special-use\", \"variables\"]; set \"box\" \"../bad\"; fileinto :specialuse \"\\\\Important\" \"${box}\";",
    )
    .expect("valid script");
    assert_eq!(
        execute_with_context(&invalid_default, &[], 0, "", "", None, &mut queries).map(|_| ()),
        Err(ExecutionError::VariableRuntime)
    );
}
