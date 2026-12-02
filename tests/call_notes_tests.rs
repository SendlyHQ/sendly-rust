mod common;

use common::{create_test_client, setup_mock_server};
use sendly::{CreateVoiceAgentRequest, Error, UpdateVoiceAgentRequest, VoiceAgentHandoverInput};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CALL_ID: &str = "6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f";
const AGENT_ID: &str = "3c4d5e6f-7081-4293-a4b5-c6d7e8f90a1b";

fn notes_json() -> Value {
    json!({
        "object": "call_summary",
        "callId": CALL_ID,
        "status": "ready",
        "summary": "The caller asked to move their cleaning to Friday.",
        "callerIntent": "Reschedule a cleaning.",
        "outcome": "Request taken.",
        "nextSteps": ["Move the booking", "Text the caller"],
        "sentiment": "positive",
        "followUpAt": null,
        "failureReason": null,
        "completedAt": "2026-12-01T15:04:05.000Z"
    })
}

fn agent_json() -> Value {
    json!({
        "id": AGENT_ID,
        "object": "voice_agent",
        "name": "Front desk",
        "enabled": true,
        "voice": "ashley",
        "language": "en-US",
        "greeting": "Thanks for calling",
        "instructions": "Answer questions.",
        "tools": { "sendSms": false, "transferTo": null },
        "handover": { "enabled": true, "number": "+15555550142", "whenToHandOver": "billing" },
        "canSendSms": false,
        "callsHandled": 0,
        "avgDurationSecs": 0,
        "createdAt": "2026-12-01T15:00:00.000Z",
        "updatedAt": "2026-12-01T15:00:00.000Z"
    })
}

async fn body_of_request(mock_server: &MockServer, index: usize) -> Value {
    let requests = mock_server
        .received_requests()
        .await
        .expect("request recording is enabled");
    serde_json::from_slice(&requests.get(index).expect("request at index").body)
        .expect("request body is JSON")
}

#[tokio::test]
async fn test_summary_reads_the_notes() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}/summary", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(notes_json()))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let notes = client.calls().summary(CALL_ID).await.expect("summary");

    assert_eq!(notes.status, "ready");
    assert_eq!(
        notes.caller_intent.as_deref(),
        Some("Reschedule a cleaning.")
    );
    assert_eq!(notes.next_steps.len(), 2);
    assert_eq!(notes.sentiment.as_deref(), Some("positive"));
}

#[tokio::test]
async fn test_summary_requires_an_id() {
    let client = create_test_client("http://127.0.0.1:9");
    let err = client.calls().summary(" ").await.unwrap_err();
    assert!(matches!(err, Error::Validation { .. }));
}

#[tokio::test]
async fn test_summary_not_enabled_is_not_found() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}/summary", CALL_ID)))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "call_summaries_not_enabled",
            "message": "Call summaries aren't switched on for this workspace yet."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client.calls().summary(CALL_ID).await.unwrap_err();
    assert!(matches!(err, Error::NotFound { .. }));
    assert_eq!(err.code(), Some("call_summaries_not_enabled"));
}

#[tokio::test]
async fn test_get_reads_summary_and_handover() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": CALL_ID,
            "object": "call",
            "kind": "pstn",
            "direction": "inbound",
            "status": "completed",
            "handledBy": "agent",
            "from": "+15555550123",
            "to": "+15555550188",
            "startedAt": "2026-12-01T15:00:00.000Z",
            "durationSecs": 60,
            "creditsCharged": 2,
            "billing": "metered",
            "summary": notes_json(),
            "handover": {
                "to": "+15555550142",
                "status": "connected",
                "reason": "Asked for a person",
                "briefing": "Wants to reschedule",
                "failureReason": null,
                "acceptedBy": "keypad",
                "startedAt": "2026-12-01T15:00:00.000Z",
                "connectedAt": "2026-12-01T15:00:20.000Z"
            }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client.calls().get(CALL_ID).await.expect("get");

    assert_eq!(call.summary.expect("summary").status, "ready");
    let handover = call.handover.expect("handover");
    assert_eq!(handover.status, "connected");
    assert_eq!(handover.accepted_by.as_deref(), Some("keypad"));
}

#[tokio::test]
async fn test_call_summaries_get_and_update() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/voice/call-summaries"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "object": "voice_call_summary_settings", "enabled": false }),
            ),
        )
        .mount(&mock_server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/voice/call-summaries"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "object": "voice_call_summary_settings", "enabled": true })),
        )
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    assert!(
        !client
            .voice()
            .call_summaries()
            .get()
            .await
            .expect("get")
            .enabled
    );
    assert!(
        client
            .voice()
            .call_summaries()
            .update(true)
            .await
            .expect("update")
            .enabled
    );
    assert_eq!(
        body_of_request(&mock_server, 1).await,
        json!({ "enabled": true })
    );
}

#[tokio::test]
async fn test_agent_handover_create_update_and_clear() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/voice/agents"))
        .respond_with(ResponseTemplate::new(201).set_body_json(agent_json()))
        .mount(&mock_server)
        .await;
    Mock::given(method("PATCH"))
        .and(path(format!("/voice/agents/{}", AGENT_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(agent_json()))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let agent = client
        .voice()
        .agents()
        .create(
            CreateVoiceAgentRequest::new("Front desk").handover(
                VoiceAgentHandoverInput::new()
                    .enabled(true)
                    .number("+15555550142")
                    .when_to_hand_over("billing"),
            ),
        )
        .await
        .expect("create");
    client
        .voice()
        .agents()
        .update(
            AGENT_ID,
            UpdateVoiceAgentRequest::new().handover(VoiceAgentHandoverInput::new().clear_number()),
        )
        .await
        .expect("update");
    client
        .voice()
        .agents()
        .update(AGENT_ID, UpdateVoiceAgentRequest::new().clear_handover())
        .await
        .expect("clear");

    let handover = agent.handover.expect("handover");
    assert!(handover.enabled);
    assert_eq!(handover.when_to_hand_over, "billing");
    assert_eq!(
        body_of_request(&mock_server, 0).await["handover"],
        json!({ "enabled": true, "number": "+15555550142", "whenToHandOver": "billing" })
    );
    assert_eq!(
        body_of_request(&mock_server, 1).await,
        json!({ "handover": { "number": null } })
    );
    assert_eq!(
        body_of_request(&mock_server, 2).await,
        json!({ "handover": null })
    );
}
