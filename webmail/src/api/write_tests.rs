use super::filters::filters_response;
use super::flags::{DeletePlan, delete_plan};
use super::send::{AttachmentRequest, MessageRequest, outgoing_from};
use crate::error::ApiError;
use crate::sieve::SieveScript;
fn request(content: &str) -> MessageRequest {
    MessageRequest {
        to: vec!["bob@litterkeep.test".to_owned()],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: "Report".to_owned(),
        text: "Body".to_owned(),
        in_reply_to: Some("<parent@litterkeep.test>".to_owned()),
        references: vec!["<root@litterkeep.test>".to_owned()],
        attachments: vec![AttachmentRequest {
            filename: "a.txt".to_owned(),
            media_type: "text/plain".to_owned(),
            content: content.to_owned(),
        }],
    }
}
#[test]
fn attachment_base64_is_decoded_into_outgoing() {
    let outgoing =
        outgoing_from(request("aGVsbG8="), "alice@litterkeep.test", 1024, true).expect("outgoing");
    assert_eq!(outgoing.from, "alice@litterkeep.test");
    assert_eq!(outgoing.to, vec!["bob@litterkeep.test".to_owned()]);
    assert_eq!(
        outgoing.in_reply_to.as_deref(),
        Some("<parent@litterkeep.test>")
    );
    assert_eq!(
        outgoing.references,
        vec!["<root@litterkeep.test>".to_owned()]
    );
    assert_eq!(outgoing.attachments[0].filename, "a.txt");
    assert_eq!(outgoing.attachments[0].media_type, "text/plain");
    assert_eq!(outgoing.attachments[0].bytes, b"hello".to_vec());
}
#[test]
fn invalid_attachment_base64_is_rejected() {
    let error = outgoing_from(request("not base64!"), "alice@litterkeep.test", 1024, true)
        .expect_err("base64");
    assert!(matches!(error, ApiError::BadRequest(_)));
}
#[test]
fn oversized_attachment_is_rejected() {
    let error =
        outgoing_from(request("aGVsbG8="), "alice@litterkeep.test", 4, true).expect_err("limit");
    assert!(matches!(error, ApiError::PayloadTooLarge));
}
#[test]
fn draft_without_recipients_is_accepted() {
    let mut strict = request("aGVsbG8=");
    strict.to.clear();
    let mut draft = request("aGVsbG8=");
    draft.to.clear();
    assert!(matches!(
        outgoing_from(strict, "alice@litterkeep.test", 1024, true),
        Err(ApiError::BadRequest(_))
    ));
    assert!(outgoing_from(draft, "alice@litterkeep.test", 1024, false).is_ok());
}
#[test]
fn delete_plan_moves_from_normal_mailbox_and_expunges_in_trash() {
    assert_eq!(delete_plan("INBOX"), DeletePlan::MoveToTrash);
    assert_eq!(delete_plan("Archive"), DeletePlan::MoveToTrash);
    assert_eq!(delete_plan("Trash"), DeletePlan::Expunge);
    assert_eq!(delete_plan("trash"), DeletePlan::Expunge);
}
#[test]
fn filters_without_scripts_have_no_active_script() {
    let value = serde_json::to_value(filters_response(Vec::new(), None)).expect("json");
    assert_eq!(value, serde_json::json!({"scripts": [], "active": null}));
}
#[test]
fn filters_response_embeds_active_script_source() {
    let scripts = vec![
        SieveScript {
            name: "main".to_owned(),
            active: true,
        },
        SieveScript {
            name: "backup".to_owned(),
            active: false,
        },
    ];
    let value =
        serde_json::to_value(filters_response(scripts, Some("keep;".to_owned()))).expect("json");
    assert_eq!(
        value,
        serde_json::json!({
            "scripts": [{"name": "main", "active": true}, {"name": "backup", "active": false}],
            "active": {"name": "main", "source": "keep;"}
        })
    );
}
