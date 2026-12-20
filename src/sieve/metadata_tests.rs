//! RFC 5490 mboxmetadata: capability gating и bounded evaluation tests.

use super::mailbox_queries_stub::StubMailboxQueries;
use super::*;

fn run_condition(script: &str, queries: &mut StubMailboxQueries) -> DeliveryPlan {
    let parsed = parse(script).expect("valid script");
    execute_with_context(&parsed, &[], 0, "", "", None, queries).expect("execute")
}

#[test]
fn metadata_tests_require_the_mboxmetadata_capability() {
    assert!(parse("if metadata \"INBOX\" \"/private/kind\" \"v\" { keep; }").is_err());
    assert!(parse("if metadataexists \"INBOX\" [\"/private/kind\"] { keep; }").is_err());
    assert!(
        parse("require \"mboxmetadata\"; if metadata \"INBOX\" \"/private/kind\" \"v\" { keep; }")
            .is_ok()
    );
    assert!(
        parse("require \"mboxmetadata\"; if metadataexists \"INBOX\" [\"/private/kind\", \"/shared/label\"] { keep; }")
            .is_ok()
    );
}

#[test]
fn metadata_tests_validate_annotation_and_match_arguments() {
    for source in [
        "require \"mboxmetadata\"; if metadata \"INBOX\" \"/public/kind\" \"v\" { keep; }",
        "require \"mboxmetadata\"; if metadata \"INBOX\" \"/private/\" \"v\" { keep; }",
        "require \"mboxmetadata\"; if metadata \"INBOX\" \"/private/a*\" \"v\" { keep; }",
        "require \"mboxmetadata\"; if metadataexists \"INBOX\" [] { keep; }",
        "require \"mboxmetadata\"; if metadataexists \"INBOX\" [\"/public/kind\"] { keep; }",
        "require \"mboxmetadata\"; if metadata :unknown \"INBOX\" \"/private/kind\" \"v\" { keep; }",
        "require \"mboxmetadata\"; if metadata \"../INBOX\" \"/private/kind\" \"v\" { keep; }",
        "require \"mboxmetadata\"; if metadata \"INBOX\" \"/private/kind\" [] { keep; }",
    ] {
        assert!(parse(source).is_err(), "accepted invalid script: {source}");
    }
}

#[test]
fn metadata_dynamic_comparator_requires_variables() {
    assert!(
        parse("require \"mboxmetadata\"; if metadata :comparator \"${cmp}\" \"INBOX\" \"/private/kind\" \"v\" { keep; }")
            .is_err()
    );
    assert!(
        parse("require [\"mboxmetadata\", \"variables\"]; if metadata :comparator \"${cmp}\" \"INBOX\" \"/private/kind\" \"v\" { keep; }")
            .is_ok()
    );
}

#[test]
fn metadata_default_is_matches_by_ascii_case_and_requires_existing_value() {
    let mut catalog = StubMailboxQueries::default()
        .with_folder("INBOX")
        .with_annotation("INBOX", "/private/kind", b"Invoice");
    let matched = run_condition(
        "require [\"mboxmetadata\", \"fileinto\"]; if metadata \"INBOX\" \"/private/kind\" \"INVOICE\" { fileinto \"Invoices\"; }",
        &mut catalog,
    );
    assert_eq!(matched.folder_names(), vec!["Invoices"]);

    let mut missing_value = StubMailboxQueries::default().with_folder("INBOX");
    let plan = run_condition(
        "require [\"mboxmetadata\"]; if metadata \"INBOX\" \"/private/kind\" \"\" { discard; } else { keep; }",
        &mut missing_value,
    );
    assert!(plan.keep);

    let mut orphan =
        StubMailboxQueries::default().with_annotation("INBOX", "/private/kind", b"Invoice");
    let plan = run_condition(
        "require [\"mboxmetadata\"]; if metadata \"INBOX\" \"/private/kind\" \"invoice\" { discard; } else { keep; }",
        &mut orphan,
    );
    assert!(plan.keep);
}

#[test]
fn metadata_supports_contains_and_octet_comparator() {
    let mut catalog = StubMailboxQueries::default()
        .with_folder("INBOX")
        .with_annotation("INBOX", "/private/uri", b"AUTO-Replies-On@Example.test");
    let contains = run_condition(
        "require [\"mboxmetadata\"]; if metadata :contains \"INBOX\" \"/private/uri\" [\"nomatch\", \"replies-on\"] { discard; } else { keep; }",
        &mut catalog,
    );
    assert!(contains.discard);
    let octet_case = run_condition(
        "require [\"mboxmetadata\"]; if metadata :is :comparator \"i;octet\" \"INBOX\" \"/private/uri\" \"auto-replies-on@example.test\" { discard; } else { keep; }",
        &mut catalog,
    );
    assert!(octet_case.keep);
}

#[test]
fn metadataexists_requires_every_annotation_of_an_existing_mailbox() {
    let script = "require [\"mboxmetadata\"]; if metadataexists \"INBOX\" [\"/private/a\", \"/shared/b\"] { discard; } else { keep; }";
    let mut complete = StubMailboxQueries::default()
        .with_folder("INBOX")
        .with_annotation("INBOX", "/private/a", b"1")
        .with_annotation("INBOX", "/shared/b", b"");
    assert!(run_condition(script, &mut complete).discard);

    let mut partial = StubMailboxQueries::default()
        .with_folder("INBOX")
        .with_annotation("INBOX", "/private/a", b"1");
    assert!(run_condition(script, &mut partial).keep);

    let mut missing_mailbox = StubMailboxQueries::default()
        .with_annotation("INBOX", "/private/a", b"1")
        .with_annotation("INBOX", "/shared/b", b"");
    assert!(run_condition(script, &mut missing_mailbox).keep);
}

#[test]
fn metadata_matches_updates_captures_and_expands_variable_names() {
    let mut catalog = StubMailboxQueries::default()
        .with_folder("INBOX")
        .with_annotation("INBOX", "/private/kind", b"invoice");
    let captured = run_condition(
        "require [\"fileinto\", \"mboxmetadata\", \"variables\"]; if metadata :matches \"INBOX\" \"/private/kind\" \"inv*ice\" { fileinto \"Folder-${1}\"; }",
        &mut catalog,
    );
    assert_eq!(captured.folder_names(), vec!["Folder-o"]);

    let expanded = run_condition(
        "require [\"mboxmetadata\", \"variables\"]; set \"box\" \"INBOX\"; set \"entry\" \"/private/kind\"; if metadata :is \"${box}\" \"${entry}\" \"invoice\" { discard; } else { keep; }",
        &mut catalog,
    );
    assert!(expanded.discard);
}

#[test]
fn metadata_runtime_rejects_invalid_expanded_annotation_and_skips_unsafe_mailbox() {
    let mut catalog = StubMailboxQueries::default().with_folder("INBOX");
    let invalid_annotation = parse(
        "require [\"mboxmetadata\", \"variables\"]; set \"entry\" \"/public/x\"; if metadata \"INBOX\" \"${entry}\" \"on\" { keep; }",
    )
    .expect("valid script");
    assert_eq!(
        execute_with_context(&invalid_annotation, &[], 0, "", "", None, &mut catalog).map(|_| ()),
        Err(ExecutionError::VariableRuntime)
    );

    let unsafe_mailbox = parse(
        "require [\"mboxmetadata\", \"variables\"]; set \"box\" \"../escape\"; if metadata \"${box}\" \"/private/flag\" \"on\" { discard; } else { keep; }",
    )
    .expect("valid script");
    let plan =
        execute_with_context(&unsafe_mailbox, &[], 0, "", "", None, &mut catalog).expect("execute");
    assert!(plan.keep);
}
