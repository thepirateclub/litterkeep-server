use crate::imap::peer_support::client_with;
use crate::imap::{ImapError, Status};

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn store_flags_sends_add_and_remove_silently() {
    let script = concat!("W2 OK STORE completed\r\n", "W3 OK STORE completed\r\n",);
    let (mut client, handle) = client_with(script);
    client
        .store_flags(7, &["\\Seen".to_owned()], &["\\Flagged".to_owned()])
        .expect("store");
    client.store_flags(7, &[], &[]).expect("no-op");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID STORE 7 +FLAGS.SILENT (\\Seen)\r\n",
            "W3 UID STORE 7 -FLAGS.SILENT (\\Flagged)\r\n",
        )
    );
}

#[test]
fn store_flags_rejects_malformed_flag_names() {
    let (mut client, handle) = client_with("");
    let error = client
        .store_flags(7, &["\\Seen \\Deleted".to_owned()], &[])
        .expect_err("flag");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    assert_eq!(text(handle.join().expect("thread")), "W1 CAPABILITY\r\n");
}

#[test]
fn move_message_sends_uid_move() {
    let script = "W2 OK [COPYUID 1 7 3] MOVE completed\r\n";
    let (mut client, handle) = client_with(script);
    client.move_message(7, "Archive/2026").expect("move");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 UID MOVE 7 \"Archive/2026\"\r\n",)
    );
}

#[test]
fn append_waits_for_continuation_and_returns_uid() {
    let script = concat!(
        "+ Ready for literal data\r\n",
        "W2 OK [APPENDUID 1 5] APPEND completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let uid = client
        .append(
            "Sent",
            &["\\Seen".to_owned()],
            b"Subject: x\r\n\r\nbody\r\n",
        )
        .expect("append");
    assert_eq!(uid, 5);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 APPEND \"Sent\" (\\Seen) {20}\r\n",
            "Subject: x\r\n\r\nbody\r\n",
            "\r\n",
        )
    );
}

#[test]
fn append_without_flags_omits_flag_list() {
    let script = concat!("+ go\r\n", "W2 OK [APPENDUID 1 9] APPEND completed\r\n",);
    let (mut client, handle) = client_with(script);
    let uid = client.append("Drafts", &[], b"x").expect("append");
    assert_eq!(uid, 9);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 APPEND \"Drafts\" {1}\r\n", "x\r\n",)
    );
}

#[test]
fn append_reports_rejection_before_continuation() {
    let script = "W2 NO [TRYCREATE] mailbox does not exist\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.append("Missing", &[], b"x").expect_err("rejected");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::No, ref text }
            if text == "[TRYCREATE] mailbox does not exist"
    ));
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 APPEND \"Missing\" {1}\r\n",)
    );
}

#[test]
fn append_requires_appenduid_response() {
    let script = concat!("+ go\r\n", "W2 OK APPEND completed\r\n",);
    let (mut client, handle) = client_with(script);
    let error = client.append("Drafts", &[], b"x").expect_err("no uid");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn expunge_sends_command_and_ignores_expunge_lines() {
    let script = concat!("* 1 EXPUNGE\r\n", "W2 OK EXPUNGE completed\r\n",);
    let (mut client, handle) = client_with(script);
    client.expunge().expect("expunge");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 EXPUNGE\r\n",)
    );
}

#[test]
fn expunge_message_adds_the_deleted_flag_before_expunge() {
    let script = concat!("W2 OK STORE completed\r\n", "W3 OK EXPUNGE completed\r\n",);
    let (mut client, handle) = client_with(script);
    client.expunge_message(7).expect("expunge message");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID STORE 7 +FLAGS.SILENT (\\Deleted)\r\n",
            "W3 EXPUNGE\r\n",
        )
    );
}
