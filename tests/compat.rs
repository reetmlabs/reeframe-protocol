//! Peers on different versions of this crate must keep talking. These tests
//! decode new messages with a stand-in for an older `Message` type.

use reeframe_protocol::{read_message, write_message, Message};
use serde::Deserialize;

/// A cut-down older `Message` that knows neither `access_revoked` nor
/// `session_list`.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum OlderMessage {
    Ping,
    Pong,
    SessionClose {
        session_id: String,
        reason: String,
    },
    #[serde(other)]
    Unknown,
}

fn access_revoked() -> Message {
    Message::AccessRevoked {
        user_id: "6d2b8f4e-1c3a-4e7b-9f0d-5a8c2e1b7d34".into(),
        revoked_at: 1_767_090_000,
    }
}

/// Splits a buffer of length-prefixed frames the way an older peer reads them.
fn frames(mut buffer: &[u8]) -> Vec<&[u8]> {
    let mut frames = Vec::new();
    while !buffer.is_empty() {
        let len = u32::from_be_bytes(buffer[..4].try_into().unwrap()) as usize;
        frames.push(&buffer[4..4 + len]);
        buffer = &buffer[4 + len..];
    }
    frames
}

#[test]
fn an_older_peer_reads_access_revoked_as_unknown_over_websocket() {
    let older: OlderMessage = serde_json::from_str(&access_revoked().to_json()).unwrap();
    assert_eq!(older, OlderMessage::Unknown);
}

// An unknown message must not desync the stream: the frames after it still
// decode.
#[tokio::test]
async fn an_older_peer_reads_access_revoked_as_unknown_over_quic() {
    let mut buffer = Vec::new();
    write_message(&mut buffer, &access_revoked()).await.unwrap();
    write_message(
        &mut buffer,
        &Message::SessionClose {
            session_id: "s1".into(),
            reason: "access revoked".into(),
        },
    )
    .await
    .unwrap();
    write_message(&mut buffer, &Message::Ping).await.unwrap();

    let older: Vec<OlderMessage> = frames(&buffer)
        .into_iter()
        .map(|body| serde_json::from_slice(body).unwrap())
        .collect();
    assert_eq!(
        older,
        [
            OlderMessage::Unknown,
            OlderMessage::SessionClose {
                session_id: "s1".into(),
                reason: "access revoked".into(),
            },
            OlderMessage::Ping,
        ]
    );
}

// A newer Coordinator may add fields to access_revoked; this version must
// still read the fields it knows.
#[tokio::test]
async fn extra_fields_on_access_revoked_are_ignored() {
    let body = br#"{"type":"access_revoked","user_id":"6d2b8f4e-1c3a-4e7b-9f0d-5a8c2e1b7d34","revoked_at":1767090000,"cause":"sign_out"}"#;
    let mut frame = (body.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(body);

    let mut reader = frame.as_slice();
    assert_eq!(
        read_message(&mut reader).await.unwrap(),
        Some(access_revoked())
    );
    assert_eq!(
        Message::from_json(std::str::from_utf8(body).unwrap()).unwrap(),
        access_revoked()
    );
}

fn session_list() -> Message {
    Message::SessionList {
        session_ids: vec!["0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10".into()],
    }
}

#[test]
fn an_older_coordinator_reads_session_list_as_unknown_over_websocket() {
    let older: OlderMessage = serde_json::from_str(&session_list().to_json()).unwrap();
    assert_eq!(older, OlderMessage::Unknown);
}

// The backend sends session_list first on a new QUIC connection, so an older
// Coordinator must skip it and still read the ping behind it.
#[tokio::test]
async fn an_older_coordinator_reads_session_list_as_unknown_over_quic() {
    let mut buffer = Vec::new();
    write_message(&mut buffer, &session_list()).await.unwrap();
    write_message(&mut buffer, &Message::Ping).await.unwrap();

    let older: Vec<OlderMessage> = frames(&buffer)
        .into_iter()
        .map(|body| serde_json::from_slice(body).unwrap())
        .collect();
    assert_eq!(older, [OlderMessage::Unknown, OlderMessage::Ping]);
}
