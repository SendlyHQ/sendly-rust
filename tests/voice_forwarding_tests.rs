mod common;

use common::{create_test_client, setup_mock_server};
use sendly::{
    CallForwarding, Error, IdempotentRequestOptions, SetVoiceForwardingRequest,
    VoiceForwardingCallerId, VoiceMode,
};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, ResponseTemplate};

const NUMBER_ID: &str = "5f0c1c2e-2a44-4d4b-9d51-0a9b0f6f4a11";
const PHONE: &str = "+15555550188";
const ENCODED_PHONE: &str = "%2B15555550188";

fn forwarding_json() -> Value {
    json!({
        "object": "voice_forwarding",
        "numberId": NUMBER_ID,
        "phoneNumber": PHONE,
        "active": true,
        "forwardTo": "+15555550199",
        "ringTimeoutSecs": 20,
        "callerId": "caller",
        "voicemail": { "enabled": true, "greeting": null },
        "missedCallText": { "enabled": true, "body": null },
        "createdAt": "2026-12-01T10:00:00.000Z",
        "updatedAt": "2026-12-01T10:00:00.000Z"
    })
}

#[tokio::test]
async fn test_get_forwarding() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/voice/numbers/{}/forwarding", ENCODED_PHONE)))
        .respond_with(ResponseTemplate::new(200).set_body_json(forwarding_json()))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let fwd = client
        .voice()
        .numbers()
        .get_forwarding(PHONE)
        .await
        .expect("get_forwarding");

    assert_eq!(fwd.forward_to, "+15555550199");
    assert!(fwd.active);
    assert_eq!(fwd.ring_timeout_secs, 20);
    assert_eq!(fwd.caller_id, VoiceForwardingCallerId::Caller);
    assert!(fwd.voicemail.enabled);
    assert!(fwd.voicemail.greeting.is_none());
    assert!(fwd.missed_call_text.enabled);
}

#[tokio::test]
async fn test_set_forwarding_sends_only_what_is_set() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("PUT"))
        .and(path(format!("/voice/numbers/{}/forwarding", NUMBER_ID)))
        .and(header("Idempotency-Key", "fwd-1"))
        .and(body_json(json!({
            "forwardTo": "+15555550199",
            "ringTimeoutSecs": 20,
            "callerId": "number",
            "missedCallText": { "enabled": true }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(forwarding_json()))
        .expect(1)
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    client
        .voice()
        .numbers()
        .set_forwarding_with_options(
            NUMBER_ID,
            SetVoiceForwardingRequest::new("+15555550199")
                .ring_timeout_secs(20)
                .caller_id(VoiceForwardingCallerId::Number)
                .missed_call_text(true),
            IdempotentRequestOptions::new().idempotency_key("fwd-1"),
        )
        .await
        .expect("set_forwarding");
}

#[tokio::test]
async fn test_set_forwarding_requires_forward_to() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());

    let err = client
        .voice()
        .numbers()
        .set_forwarding(NUMBER_ID, SetVoiceForwardingRequest::new(" "))
        .await
        .expect_err("blank forward_to");
    assert!(matches!(err, Error::Validation { .. }));
    let received = mock_server.received_requests().await.unwrap_or_default();
    assert!(received.is_empty());
}

#[tokio::test]
async fn test_delete_forwarding_returns_the_number() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("DELETE"))
        .and(path(format!("/voice/numbers/{}/forwarding", ENCODED_PHONE)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": NUMBER_ID,
            "object": "voice_number",
            "phoneNumber": PHONE,
            "voiceEnabled": true,
            "voiceMode": "ring_dashboard",
            "agentId": null,
            "ratePerMinute": { "inbound": 2, "outbound": 2, "agent": 10 }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let number = client
        .voice()
        .numbers()
        .delete_forwarding(PHONE)
        .await
        .expect("delete_forwarding");

    assert_eq!(number.voice_mode, VoiceMode::RingDashboard);
    assert_eq!(VoiceMode::Forward.as_str(), "forward");
}

#[tokio::test]
async fn test_forwarding_not_enabled() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/voice/numbers/{}/forwarding", NUMBER_ID)))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "forwarding_not_enabled",
            "message": "Call forwarding isn't switched on for this workspace."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client
        .voice()
        .numbers()
        .get_forwarding(NUMBER_ID)
        .await
        .expect_err("404");
    assert_eq!(err.code(), Some("forwarding_not_enabled"));
}

#[test]
fn test_forward_mode_and_call_forwarding_deserialize() {
    let mode: VoiceMode = serde_json::from_value(json!("forward")).expect("mode");
    assert_eq!(mode, VoiceMode::Forward);

    let forwarding: CallForwarding = serde_json::from_value(json!({
        "to": "+15555550199",
        "outcome": "no_answer",
        "voicemailTaken": true,
        "missedCallText": { "status": "skipped", "reason": "opted_out", "messageId": null }
    }))
    .expect("forwarding");
    assert!(forwarding.voicemail_taken);
    assert_eq!(
        forwarding
            .missed_call_text
            .and_then(|t| t.reason)
            .as_deref(),
        Some("opted_out")
    );
}
