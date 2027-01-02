use serde::{Deserialize, Serialize};

use crate::IceServer;

/// A control channel message, tagged by `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// Sent by the backend to keep the connection alive.
    Ping,
    /// The Coordinator's answer to `ping`.
    Pong,
    /// Sent by the Coordinator right after a WebSocket connects. `nonce` is
    /// `NONCE_LEN` random bytes, base64url without padding.
    Challenge { nonce: String },
    /// The backend's answer to `challenge`. Both fields are base64url without
    /// padding: the Ed25519 public key, in the same form as at enrollment, and
    /// the Ed25519 signature over `auth_payload`.
    Auth {
        public_key: String,
        signature: String,
    },
    /// Sent by the Coordinator once `auth` checked out.
    AuthOk,
    /// Sent by the Coordinator to start a WebRTC session. `session_id` is a
    /// UUID the Coordinator picks, and `site_token` is a Coordinator-signed
    /// site JWT with `aud` set to the backend's id, which the backend verifies.
    /// An offer for a session the backend already runs is an ICE restart: the
    /// backend answers or refuses it, and a refusal leaves the session running.
    SessionOffer {
        session_id: String,
        sdp: String,
        ice_servers: Vec<IceServer>,
        site_token: String,
    },
    /// The backend's answer to `session_offer`. The SDP already holds all of
    /// the backend's ICE candidates, so the backend sends no candidates itself.
    SessionAnswer { session_id: String, sdp: String },
    /// An ICE candidate of the client, relayed by the Coordinator while the
    /// client trickles them.
    SessionCandidate {
        session_id: String,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_mline_index: Option<u32>,
    },
    /// Ends a session. Either side may send it.
    SessionClose { session_id: String, reason: String },
    /// Sent by the backend when it cannot start or keep a session. `code` is
    /// machine-readable, see [`crate::session_error`]; `message` is for humans.
    SessionError {
        session_id: String,
        code: String,
        message: String,
    },
    /// Sent by the backend once on every new control connection, before any
    /// other message: right after `auth_ok` on WSS, first on QUIC. It lists
    /// every session the backend runs for this Coordinator, in any state, so
    /// both sides agree on which sessions exist after a reconnect. An empty
    /// list means none. The backend leaves it out if it does not fit in one
    /// frame, because a partial list would make the Coordinator drop sessions.
    SessionList { session_ids: Vec<String> },
    /// Sent by the Coordinator when a user's access ends: sign-out on one
    /// device or everywhere, disabled, deleted, or role changed. The backend
    /// rejects every site token with `sub == user_id` and
    /// `iat <= revoked_at`, so a token issued in the same second also counts
    /// as revoked.
    AccessRevoked {
        /// The user's UUID, equal to `sub` in that user's site tokens.
        user_id: String,
        /// When access ended, in Unix seconds.
        revoked_at: i64,
    },
    /// Any type this version does not know. Ignored, so either side can add
    /// message types without breaking the other.
    #[serde(other)]
    Unknown,
}

impl Message {
    /// Encodes the message as one WebSocket text frame. WSS carries no length
    /// prefix, since the WebSocket frame already delimits the message.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a message always serializes")
    }

    /// Decodes one WebSocket text frame. An unknown `type` gives
    /// [`Message::Unknown`], like on QUIC.
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Both sides parse this JSON, so a rename here would break deployed peers.
    #[test]
    fn ping_and_pong_have_a_fixed_wire_form() {
        assert_eq!(
            serde_json::to_string(&Message::Ping).unwrap(),
            r#"{"type":"ping"}"#
        );
        assert_eq!(
            serde_json::to_string(&Message::Pong).unwrap(),
            r#"{"type":"pong"}"#
        );
    }

    #[test]
    fn login_messages_have_a_fixed_wire_form() {
        assert_eq!(
            serde_json::to_string(&Message::Challenge {
                nonce: "n0nce".into()
            })
            .unwrap(),
            r#"{"type":"challenge","nonce":"n0nce"}"#
        );
        assert_eq!(
            serde_json::to_string(&Message::Auth {
                public_key: "pk".into(),
                signature: "sig".into()
            })
            .unwrap(),
            r#"{"type":"auth","public_key":"pk","signature":"sig"}"#
        );
        assert_eq!(
            serde_json::to_string(&Message::AuthOk).unwrap(),
            r#"{"type":"auth_ok"}"#
        );
    }

    #[test]
    fn json_helpers_round_trip_and_ignore_unknown_types() {
        let auth = Message::Auth {
            public_key: "pk".into(),
            signature: "sig".into(),
        };
        assert_eq!(Message::from_json(&auth.to_json()).unwrap(), auth);
        assert_eq!(
            Message::from_json(r#"{"type":"from_the_future","x":1}"#).unwrap(),
            Message::Unknown
        );
    }

    #[test]
    fn session_offer_has_a_fixed_wire_form() {
        let offer = Message::SessionOffer {
            session_id: "0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10".into(),
            sdp: "v=0\r\n".into(),
            ice_servers: vec![
                IceServer {
                    urls: vec!["stun:stun.example.com:3478".into()],
                    username: None,
                    credential: None,
                },
                IceServer {
                    urls: vec!["turn:turn.example.com:3478".into()],
                    username: Some("user".into()),
                    credential: Some("secret".into()),
                },
            ],
            site_token: "jwt".into(),
        };
        assert_eq!(
            offer.to_json(),
            r#"{"type":"session_offer","session_id":"0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10","sdp":"v=0\r\n","ice_servers":[{"urls":["stun:stun.example.com:3478"]},{"urls":["turn:turn.example.com:3478"],"username":"user","credential":"secret"}],"site_token":"jwt"}"#
        );
    }

    #[test]
    fn session_answer_has_a_fixed_wire_form() {
        let answer = Message::SessionAnswer {
            session_id: "s1".into(),
            sdp: "v=0\r\n".into(),
        };
        assert_eq!(
            answer.to_json(),
            r#"{"type":"session_answer","session_id":"s1","sdp":"v=0\r\n"}"#
        );
    }

    #[test]
    fn session_candidate_has_a_fixed_wire_form() {
        let candidate = Message::SessionCandidate {
            session_id: "s1".into(),
            candidate: "candidate:1 1 udp 2122260223 192.0.2.1 54400 typ host".into(),
            sdp_mid: Some("0".into()),
            sdp_mline_index: Some(0),
        };
        assert_eq!(
            candidate.to_json(),
            r#"{"type":"session_candidate","session_id":"s1","candidate":"candidate:1 1 udp 2122260223 192.0.2.1 54400 typ host","sdp_mid":"0","sdp_mline_index":0}"#
        );
    }

    #[test]
    fn session_candidate_without_mid_and_index_has_nulls() {
        let candidate = Message::SessionCandidate {
            session_id: "s1".into(),
            candidate: "candidate:1".into(),
            sdp_mid: None,
            sdp_mline_index: None,
        };
        let json = r#"{"type":"session_candidate","session_id":"s1","candidate":"candidate:1","sdp_mid":null,"sdp_mline_index":null}"#;
        assert_eq!(candidate.to_json(), json);
        // A peer that leaves the fields out means the same.
        assert_eq!(
            Message::from_json(
                r#"{"type":"session_candidate","session_id":"s1","candidate":"candidate:1"}"#
            )
            .unwrap(),
            candidate
        );
    }

    #[test]
    fn session_close_has_a_fixed_wire_form() {
        let close = Message::SessionClose {
            session_id: "s1".into(),
            reason: "client left".into(),
        };
        assert_eq!(
            close.to_json(),
            r#"{"type":"session_close","session_id":"s1","reason":"client left"}"#
        );
    }

    #[test]
    fn session_error_has_a_fixed_wire_form() {
        let error = Message::SessionError {
            session_id: "s1".into(),
            code: "too_many_sessions".into(),
            message: "limit of 4 reached".into(),
        };
        assert_eq!(
            error.to_json(),
            r#"{"type":"session_error","session_id":"s1","code":"too_many_sessions","message":"limit of 4 reached"}"#
        );
    }

    fn access_revoked() -> Message {
        Message::AccessRevoked {
            user_id: "6d2b8f4e-1c3a-4e7b-9f0d-5a8c2e1b7d34".into(),
            revoked_at: 1_767_090_000,
        }
    }

    const ACCESS_REVOKED_JSON: &str = r#"{"type":"access_revoked","user_id":"6d2b8f4e-1c3a-4e7b-9f0d-5a8c2e1b7d34","revoked_at":1767090000}"#;

    #[test]
    fn access_revoked_has_a_fixed_wire_form() {
        assert_eq!(access_revoked().to_json(), ACCESS_REVOKED_JSON);
        assert_eq!(
            Message::from_json(ACCESS_REVOKED_JSON).unwrap(),
            access_revoked()
        );
    }

    #[tokio::test]
    async fn access_revoked_survives_the_quic_framing() {
        let mut buffer = Vec::new();
        crate::write_message(&mut buffer, &access_revoked())
            .await
            .unwrap();
        assert_eq!(&buffer[4..], ACCESS_REVOKED_JSON.as_bytes());

        let mut reader = buffer.as_slice();
        assert_eq!(
            crate::read_message(&mut reader).await.unwrap(),
            Some(access_revoked())
        );
        assert_eq!(crate::read_message(&mut reader).await.unwrap(), None);
    }

    #[test]
    fn session_list_has_a_fixed_wire_form() {
        let list = Message::SessionList {
            session_ids: vec![
                "0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10".into(),
                "a2b94d1e-7f3c-4b8a-9e6d-1c5f0a3b2e47".into(),
            ],
        };
        let json = r#"{"type":"session_list","session_ids":["0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10","a2b94d1e-7f3c-4b8a-9e6d-1c5f0a3b2e47"]}"#;
        assert_eq!(list.to_json(), json);
        assert_eq!(Message::from_json(json).unwrap(), list);
    }

    // An empty list is meaningful: the backend runs no sessions.
    #[test]
    fn an_empty_session_list_is_an_empty_array() {
        let empty = Message::SessionList {
            session_ids: Vec::new(),
        };
        let json = r#"{"type":"session_list","session_ids":[]}"#;
        assert_eq!(empty.to_json(), json);
        assert_eq!(Message::from_json(json).unwrap(), empty);
    }

    #[tokio::test]
    async fn session_list_survives_the_quic_framing() {
        let list = Message::SessionList {
            session_ids: vec!["0b6f7c3e-4c1a-4f0e-9a51-2d3c1f6b8e10".into()],
        };
        let mut buffer = Vec::new();
        crate::write_message(&mut buffer, &list).await.unwrap();
        assert_eq!(&buffer[4..], list.to_json().as_bytes());

        let mut reader = buffer.as_slice();
        assert_eq!(crate::read_message(&mut reader).await.unwrap(), Some(list));
        assert_eq!(crate::read_message(&mut reader).await.unwrap(), None);
    }
}
