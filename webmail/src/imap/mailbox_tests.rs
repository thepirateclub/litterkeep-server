use super::*;
use crate::imap::ImapError;
use crate::imap::Status;
use crate::imap::peer_support::client_with;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn list_mailboxes_parses_list_and_status() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "* STATUS \"INBOX\" (MESSAGES 12 UNSEEN 3)\r\n",
        "* LIST (\\Sent) \"/\" \"Sent\"\r\n",
        "* STATUS \"Sent\" (MESSAGES 4 UNSEEN 0)\r\n",
        "W2 OK LIST completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let mailboxes = client.list_mailboxes().expect("list");
    assert_eq!(
        mailboxes,
        vec![
            Mailbox {
                name: "INBOX".to_owned(),
                attributes: vec!["\\Inbox".to_owned()],
                messages: Some(12),
                unseen: Some(3),
            },
            Mailbox {
                name: "Sent".to_owned(),
                attributes: vec!["\\Sent".to_owned()],
                messages: Some(4),
                unseen: Some(0),
            },
        ]
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 LIST \"\" \"*\" RETURN (SPECIAL-USE STATUS (MESSAGES UNSEEN))\r\n",
        )
    );
}

#[test]
fn list_mailboxes_handles_missing_status_and_literal_name() {
    let script = concat!(
        "* LIST (\\Drafts) \"/\" \"Drafts\"\r\n",
        "* LIST (\\Trash) \"/\" {5}\r\n",
        "Trash\r\n",
        "* STATUS \"Trash\" (MESSAGES 0 UNSEEN 0)\r\n",
        "W2 OK LIST completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let mailboxes = client.list_mailboxes().expect("list");
    assert_eq!(mailboxes.len(), 2);
    assert_eq!(mailboxes[0].name, "Drafts");
    assert_eq!(mailboxes[0].messages, None);
    assert_eq!(mailboxes[0].unseen, None);
    assert_eq!(mailboxes[1].name, "Trash");
    assert_eq!(mailboxes[1].attributes, vec!["\\Trash".to_owned()]);
    assert_eq!(mailboxes[1].messages, Some(0));
    assert_eq!(mailboxes[1].unseen, Some(0));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn list_mailboxes_reports_rejected_command() {
    let script = "W2 NO LIST failed\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.list_mailboxes().expect_err("rejected");
    assert!(matches!(
        error,
        ImapError::Rejected {
            status: Status::No,
            ..
        }
    ));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn select_readonly_parses_state_and_quotes_name() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "* FLAGS (\\Seen)\r\n",
        "* 12 EXISTS\r\n",
        "* 0 RECENT\r\n",
        "* OK [UIDVALIDITY 7] UIDs valid\r\n",
        "* OK [UIDNEXT 42] Predicted next UID\r\n",
        "W2 OK [READ-ONLY] EXAMINE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let selected = client.select_readonly("My \"Box\"").expect("select");
    assert_eq!(
        selected,
        Selected {
            exists: 12,
            uidvalidity: 7,
            uidnext: 42,
        }
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", r#"W2 EXAMINE "My \"Box\"""#, "\r\n",)
    );
}

#[test]
fn select_readonly_requires_complete_state() {
    let script = concat!("* 3 EXISTS\r\n", "W2 OK [READ-ONLY] EXAMINE completed\r\n",);
    let (mut client, handle) = client_with(script);
    let error = client.select_readonly("INBOX").expect_err("incomplete");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn select_opens_the_mailbox_for_writing() {
    let script = concat!(
        "* FLAGS (\\Seen \\Deleted)\r\n",
        "* 5 EXISTS\r\n",
        "* 0 RECENT\r\n",
        "* OK [UIDVALIDITY 9] UIDs valid\r\n",
        "* OK [UIDNEXT 6] Predicted next UID\r\n",
        "W2 OK [READ-WRITE] SELECT completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let selected = client.select("INBOX").expect("select");
    assert_eq!(
        selected,
        Selected {
            exists: 5,
            uidvalidity: 9,
            uidnext: 6,
        }
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 SELECT \"INBOX\"\r\n")
    );
}
