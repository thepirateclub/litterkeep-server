//! RFC 5429 reject и ereject: capability, validation и execution boundary.

use super::ast::{Action, Capability, Command, Script};
use super::*;

#[test]
fn reject_and_ereject_require_their_own_capability() {
    assert!(parse("reject \"no\";").is_err());
    assert!(parse("ereject \"no\";").is_err());
    assert!(parse("require \"reject\"; reject \"no\";").is_ok());
    assert!(parse("require \"ereject\"; ereject \"no\";").is_ok());
    assert!(parse("require \"ereject\"; reject \"no\";").is_err());
    assert!(parse("require \"reject\"; ereject \"no\";").is_err());
}

#[test]
fn reject_reason_must_be_one_utf8_string() {
    assert!(parse("require \"reject\"; reject;").is_err());
    assert!(parse("require \"reject\"; reject \"open;").is_err());
    assert!(parse_octets(b"require \"reject\"; reject \"bad \xff\";").is_err());
    assert!(parse("require [\"reject\", \"encoded-character\"]; reject \"${hex:FF}\";").is_err());
    assert!(parse("require \"reject\"; reject \"отказ\";").is_ok());
}

#[test]
fn reject_is_limited_to_one_action_and_forbids_vacation() {
    assert!(parse("require \"reject\"; reject \"one\"; reject \"two\";").is_err());
    assert!(parse("require [\"reject\", \"ereject\"]; reject \"one\"; ereject \"two\";").is_err());
    assert!(
        parse("require [\"ereject\", \"vacation\"]; if true { ereject \"no\"; } else { vacation \"away\"; }")
            .is_err()
    );
    assert!(
        parse("require [\"reject\", \"vacation-seconds\"]; reject \"no\"; vacation :seconds 3600 \"away\";")
            .is_err()
    );
    assert!(parse("require \"vacation\"; vacation \"away\";").is_ok());
}

#[test]
fn reject_checks_variable_namespaces_and_expands_reason() {
    assert!(
        parse("require [\"reject\", \"variables\"]; reject \"${environment.domain}\";").is_err()
    );
    let script = parse(
        "require [\"ereject\", \"variables\"]; set \"who\" \"user\"; ereject \"blocked ${who}\";",
    )
    .expect("valid dynamic ereject");
    let plan = execute(&script, &[], 0).expect("execute");
    assert_eq!(
        plan.reject,
        Some(PlannedReject {
            reason: "blocked user".to_owned(),
            extended: true,
        })
    );
}

#[test]
fn non_utf8_expanded_reason_fails_at_runtime() {
    let script = parse_octets(
        b"require [\"ereject\", \"variables\"]; set \"bad\" \"A\xff\"; ereject \"${bad}\";",
    )
    .expect("binary variable value is deferred to runtime");
    assert_eq!(
        execute(&script, &[], 0),
        Err(ExecutionError::VariableRuntime)
    );
}

#[test]
fn reject_cancels_delivery_actions_before_and_after_it() {
    let script = parse(
        "require [\"fileinto\", \"reject\"]; fileinto \"Archive\"; redirect \"peer@example.test\"; reject \"policy\"; fileinto \"Other\"; keep; discard;",
    )
    .expect("valid reject script");
    let plan = execute(&script, &[], 0).expect("execute");
    assert!(!plan.keep);
    assert!(!plan.discard);
    assert!(plan.folders.is_empty());
    assert!(plan.redirects.is_empty());
    assert!(plan.vacations.is_empty());
    assert_eq!(
        plan.reject,
        Some(PlannedReject {
            reason: "policy".to_owned(),
            extended: false,
        })
    );
}

#[test]
fn second_reject_in_constructed_ast_is_rejected_by_executor() {
    let script = Script {
        requires: vec![Capability::Reject],
        commands: vec![
            Command::Action(Action::Reject(b"one".to_vec())),
            Command::Action(Action::Reject(b"two".to_vec())),
        ],
    };
    assert_eq!(execute(&script, &[], 0), Err(ExecutionError::RejectLimit));
    assert_eq!(
        ExecutionError::from_code("reject-limit"),
        Some(ExecutionError::RejectLimit)
    );
    assert_eq!(ExecutionError::RejectLimit.code(), "reject-limit");
}
