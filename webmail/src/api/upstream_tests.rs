use super::*;
use crate::api::test_state;
use crate::imap::Status;
use crate::imap::peer_support::client_with;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

fn io_error(kind: io::ErrorKind) -> ImapError {
    ImapError::Io(io::Error::new(kind, "socket"))
}

#[test]
fn command_failure_answers_timeout_immediately_and_retries_a_plain_break() {
    assert_eq!(
        command_failure(io_error(io::ErrorKind::TimedOut), false),
        CommandFailure::Failed(ApiError::GatewayTimeout)
    );
    assert_eq!(
        command_failure(io_error(io::ErrorKind::WouldBlock), true),
        CommandFailure::Failed(ApiError::GatewayTimeout)
    );
    assert_eq!(
        command_failure(io_error(io::ErrorKind::ConnectionReset), false),
        CommandFailure::Retry
    );
    assert_eq!(
        command_failure(io_error(io::ErrorKind::ConnectionReset), true),
        CommandFailure::Failed(ApiError::Unauthorized)
    );
    assert_eq!(
        command_failure(
            ImapError::Rejected {
                status: Status::No,
                text: "nonexistent mailbox".to_owned(),
            },
            false,
        ),
        CommandFailure::Failed(ApiError::NotFound)
    );
}

#[tokio::test]
async fn timed_out_command_answers_504_without_reconnecting() {
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let session = state.sessions.get(&id).expect("session");
    let (client, handle) = client_with("");
    *session.imap.lock().expect("imap slot") = Some(client);
    let result = with_client(&state, &session, |client| {
        client.execute("NOOP").map(|_| ())
    })
    .await;
    assert_eq!(result, Err(ApiError::GatewayTimeout));
    assert!(session.imap.lock().expect("imap slot").is_none());
    drop(session);
    handle.join().expect("thread");
}
