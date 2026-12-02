mod common;

use common::{create_test_client, setup_mock_server, TEST_API_KEY};
use regex::Regex;
use sendly::webhooks::Webhooks;
use sendly::{
    CallBilling, CallConnectTarget, CallConnectType, CallConsent, CallConsentType, CallDirection,
    CallHandledBy, CallKind, CallRecordingStatus, CallStatus, CallTranscriptSpeaker,
    CallTransferFailureReason, CallTransferStatus, ClickToCallRequest, CreateCallRequest, Error,
    IdempotentRequestOptions, ListCallsOptions, ScheduleCallRequest, TransferCallRequest,
    VoiceAgentKind,
};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, header_exists, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AUTO_KEY_PATTERN: &str =
    r"^sendly-rust-retry-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$";

const CALL_ID: &str = "6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f";
const AGENT_ID: &str = "3c4d5e6f-7081-4293-a4b5-c6d7e8f90a1b";

fn call_json(status: &str) -> Value {
    json!({
        "id": CALL_ID,
        "object": "call",
        "kind": "pstn",
        "direction": "outbound",
        "status": status,
        "handledBy": "agent",
        "agentId": AGENT_ID,
        "from": "+15555550188",
        "to": "+15555550123",
        "callerName": "Front Desk",
        "calleeName": "+15555550123",
        "startedAt": "2026-09-12T14:03:11.000Z",
        "answeredAt": null,
        "endedAt": null,
        "durationSecs": 0,
        "creditsCharged": 0,
        "billing": "metered",
        "hangupClass": null,
        "recordingStatus": null,
        "metadata": { "crmId": "lead_8812" }
    })
}

async fn idempotency_key_of_request(mock_server: &MockServer, index: usize) -> Option<String> {
    let name = wiremock::http::HeaderName::from_string("idempotency-key".to_string()).unwrap();
    let requests = mock_server
        .received_requests()
        .await
        .expect("request recording is enabled");
    requests
        .get(index)
        .expect("request at index")
        .headers
        .get(&name)
        .map(|values| values.last().as_str().to_string())
}

fn consent() -> CallConsent {
    CallConsent::new(CallConsentType::PriorExpress, "2026-11-02T15:04:05Z")
}

fn human_call_json(phone: bool) -> Value {
    let mut call = call_json("ringing");
    let obj = call.as_object_mut().unwrap();
    obj.insert("handledBy".into(), json!("dashboard"));
    obj.insert("agentId".into(), Value::Null);
    obj.insert("callerName".into(), json!("Dana"));
    if phone {
        obj.insert(
            "connect".into(),
            json!({ "type": "phone", "number": "+15555550142", "answeredAt": null }),
        );
        obj.insert("join".into(), Value::Null);
    } else {
        obj.insert(
            "connect".into(),
            json!({ "type": "browser", "number": null, "answeredAt": null }),
        );
        obj.insert(
            "join".into(),
            json!({
                "token": "join-token-placeholder",
                "url": "wss://voice.example.com",
                "expiresAt": "2026-09-12T14:13:11.000Z"
            }),
        );
    }
    call
}

// ==================== click_to_call() Tests ====================

#[tokio::test]
async fn test_click_to_call_browser_returns_join_token() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(json!({
            "to": "+15555550123",
            "connect": { "type": "browser", "name": "Dana" },
            "metadata": { "leadId": "lead_8812" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(human_call_json(false)))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .click_to_call(
            ClickToCallRequest::new("+15555550123", CallConnectTarget::browser().name("Dana"))
                .metadata_entry("leadId", "lead_8812"),
        )
        .await
        .expect("click_to_call should succeed");

    assert_eq!(call.id, CALL_ID);
    assert_eq!(call.handled_by, CallHandledBy::Dashboard);
    let join = call.join.as_ref().expect("join");
    assert_eq!(join.token, "join-token-placeholder");
    assert_eq!(join.url, "wss://voice.example.com");
    assert_eq!(join.expires_at, "2026-09-12T14:13:11.000Z");
    let connect = call.connect.as_ref().expect("connect");
    assert_eq!(connect.connect_type, CallConnectType::Browser);
    assert_eq!(connect.number, None);
}

#[tokio::test]
async fn test_click_to_call_phone_sends_every_option() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(header("Idempotency-Key", "ctc-1"))
        .and(body_json(json!({
            "to": "+15555550123",
            "connect": { "type": "phone", "number": "+15555550142" },
            "from": "+15555550188",
            "record": true,
            "maxDurationSecs": 900,
            "consent": { "type": "prior_express", "capturedAt": "2026-11-02T15:04:05Z" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(human_call_json(true)))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .click_to_call_with_options(
            ClickToCallRequest::new("+15555550123", CallConnectTarget::phone("+15555550142"))
                .from_number("+15555550188")
                .record(true)
                .max_duration_secs(900)
                .consent(consent()),
            IdempotentRequestOptions::new().idempotency_key("ctc-1"),
        )
        .await
        .expect("click_to_call should succeed");

    assert!(call.join.is_none());
    let connect = call.connect.as_ref().expect("connect");
    assert_eq!(connect.connect_type, CallConnectType::Phone);
    assert_eq!(connect.number.as_deref(), Some("+15555550142"));
}

#[tokio::test]
async fn test_click_to_call_validates_before_sending() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());

    let missing_to = client
        .calls()
        .click_to_call(ClickToCallRequest::new(" ", CallConnectTarget::browser()))
        .await;
    assert!(matches!(missing_to, Err(Error::Validation { .. })));

    let missing_number = client
        .calls()
        .click_to_call(ClickToCallRequest::new(
            "+15555550123",
            CallConnectTarget::phone(""),
        ))
        .await;
    assert!(matches!(missing_number, Err(Error::Validation { .. })));

    let missing_id = client.calls().join_token("").await;
    assert!(matches!(missing_id, Err(Error::Validation { .. })));

    let requests = mock_server.received_requests().await.unwrap();
    assert!(requests.is_empty(), "no request should reach the server");
}

#[tokio::test]
async fn test_click_to_call_not_enabled_maps_to_not_found() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "human_calls_not_enabled",
            "message": "Calls you take yourself over the API aren't enabled for this workspace yet."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .click_to_call(ClickToCallRequest::new(
            "+15555550123",
            CallConnectTarget::browser(),
        ))
        .await;

    match result.unwrap_err() {
        Error::NotFound { code, .. } => {
            assert_eq!(code.as_deref(), Some("human_calls_not_enabled"))
        }
        other => panic!("expected NotFound, got {:?}", other),
    }
}

#[tokio::test]
async fn test_join_token_posts_to_token_path() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/token", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(human_call_json(false)))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .join_token(CALL_ID)
        .await
        .expect("join_token");

    assert_eq!(
        call.join.as_ref().map(|j| j.token.as_str()),
        Some("join-token-placeholder")
    );
}

#[tokio::test]
async fn test_join_token_call_not_joinable_surfaces_code() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/token", CALL_ID)))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": "call_not_joinable",
            "message": "Only calls placed with connect type browser can be joined from a browser."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    match client.calls().join_token(CALL_ID).await.unwrap_err() {
        Error::Api {
            status_code, code, ..
        } => {
            assert_eq!(status_code, 409);
            assert_eq!(code.as_deref(), Some("call_not_joinable"));
        }
        other => panic!("expected Api, got {:?}", other),
    }
}

fn scheduled_call_json(status: &str, scheduled_at: &str) -> Value {
    let mut call = human_call_json(true);
    let obj = call.as_object_mut().unwrap();
    obj.insert("status".into(), json!(status));
    obj.insert("scheduledAt".into(), json!(scheduled_at));
    if status == "cancelled" {
        obj.insert("hangupClass".into(), json!("schedule_cancelled"));
    }
    call
}

// ==================== schedule() / cancel() / reschedule() Tests ====================

#[tokio::test]
async fn test_schedule_sends_the_time_and_returns_a_scheduled_call() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(header("Idempotency-Key", "sched-1"))
        .and(body_json(json!({
            "to": "+15555550123",
            "connect": { "type": "phone", "number": "+15555550142", "name": "Dana" },
            "scheduledAt": "2026-12-02T15:00:00Z",
            "remindBySms": true,
            "from": "+15555550188",
            "record": false,
            "maxDurationSecs": 900,
            "consent": { "type": "prior_express", "capturedAt": "2026-11-02T15:04:05Z" },
            "metadata": { "leadId": "lead_8812" }
        })))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(scheduled_call_json("scheduled", "2026-12-02T15:00:00.000Z")),
        )
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .schedule_with_options(
            ScheduleCallRequest::new(
                "+15555550123",
                CallConnectTarget::phone("+15555550142").name("Dana"),
                "2026-12-02T15:00:00Z",
            )
            .remind_by_sms(true)
            .from_number("+15555550188")
            .record(false)
            .max_duration_secs(900)
            .consent(consent())
            .metadata_entry("leadId", "lead_8812"),
            IdempotentRequestOptions::new().idempotency_key("sched-1"),
        )
        .await
        .expect("schedule should succeed");

    assert_eq!(call.status, CallStatus::Scheduled);
    assert_eq!(call.status.as_str(), "scheduled");
    assert!(!call.is_live());
    assert!(!call.is_ended());
    assert_eq!(
        call.scheduled_at.as_deref(),
        Some("2026-12-02T15:00:00.000Z")
    );
    assert!(call.join.is_none());
}

#[tokio::test]
async fn test_schedule_leaves_out_options_not_given_and_auto_keys() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(body_json(json!({
            "to": "+15555550123",
            "connect": { "type": "phone", "number": "+15555550142" },
            "scheduledAt": "2026-12-02T15:00:00Z"
        })))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(scheduled_call_json("scheduled", "2026-12-02T15:00:00.000Z")),
        )
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    client
        .calls()
        .schedule(ScheduleCallRequest::new(
            "+15555550123",
            CallConnectTarget::phone("+15555550142"),
            "2026-12-02T15:00:00Z",
        ))
        .await
        .expect("schedule should succeed");

    let key = idempotency_key_of_request(&mock_server, 0)
        .await
        .expect("an auto idempotency key");
    assert!(Regex::new(AUTO_KEY_PATTERN).unwrap().is_match(&key));
}

#[tokio::test]
async fn test_schedule_validates_before_sending() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());

    for request in [
        ScheduleCallRequest::new(
            " ",
            CallConnectTarget::phone("+15555550142"),
            "2026-12-02T15:00:00Z",
        ),
        ScheduleCallRequest::new(
            "+15555550123",
            CallConnectTarget::browser(),
            "2026-12-02T15:00:00Z",
        ),
        ScheduleCallRequest::new(
            "+15555550123",
            CallConnectTarget::phone(""),
            "2026-12-02T15:00:00Z",
        ),
        ScheduleCallRequest::new("+15555550123", CallConnectTarget::phone("+15555550142"), ""),
    ] {
        let result = client.calls().schedule(request).await;
        assert!(matches!(result, Err(Error::Validation { .. })));
    }

    assert!(matches!(
        client.calls().cancel("").await,
        Err(Error::Validation { .. })
    ));
    assert!(matches!(
        client.calls().reschedule("", "2026-12-03T16:30:00Z").await,
        Err(Error::Validation { .. })
    ));
    assert!(matches!(
        client.calls().reschedule(CALL_ID, " ").await,
        Err(Error::Validation { .. })
    ));

    let requests = mock_server.received_requests().await.unwrap();
    assert!(requests.is_empty(), "no request should reach the server");
}

#[tokio::test]
async fn test_schedule_outside_calling_hours_surfaces_code() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "error": "outside_calling_hours",
            "message": "Calls can only be placed between 8am and 9pm local time.",
            "retryAt": "2026-12-02T14:00:00.000Z"
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client
        .calls()
        .schedule(ScheduleCallRequest::new(
            "+15555550123",
            CallConnectTarget::phone("+15555550142"),
            "2026-12-02T05:00:00Z",
        ))
        .await
        .unwrap_err();

    assert_eq!(err.code(), Some("outside_calling_hours"));
}

#[tokio::test]
async fn test_cancel_posts_to_cancel_path() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/cancel", CALL_ID)))
        .and(header("Idempotency-Key", "cancel-1"))
        .and(body_json(json!({})))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(scheduled_call_json("cancelled", "2026-12-02T15:00:00.000Z")),
        )
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .cancel_with_options(
            CALL_ID,
            IdempotentRequestOptions::new().idempotency_key("cancel-1"),
        )
        .await
        .expect("cancel");

    assert_eq!(call.status, CallStatus::Cancelled);
    assert_eq!(call.hangup_class.as_deref(), Some("schedule_cancelled"));
    assert_eq!(
        call.scheduled_at.as_deref(),
        Some("2026-12-02T15:00:00.000Z")
    );
}

#[tokio::test]
async fn test_cancel_auto_keys_and_surfaces_call_not_scheduled() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/cancel", CALL_ID)))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": "call_not_scheduled",
            "message": "This call is not scheduled."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    match client.calls().cancel(CALL_ID).await.unwrap_err() {
        Error::Api {
            status_code, code, ..
        } => {
            assert_eq!(status_code, 409);
            assert_eq!(code.as_deref(), Some("call_not_scheduled"));
        }
        other => panic!("expected Api, got {:?}", other),
    }

    let key = idempotency_key_of_request(&mock_server, 0)
        .await
        .expect("an auto idempotency key");
    assert!(Regex::new(AUTO_KEY_PATTERN).unwrap().is_match(&key));
    assert_eq!(mock_server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn test_reschedule_patches_only_the_time() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("PATCH"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .and(body_json(json!({ "scheduledAt": "2026-12-03T16:30:00Z" })))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(scheduled_call_json("scheduled", "2026-12-03T16:30:00.000Z")),
        )
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .reschedule(CALL_ID, "2026-12-03T16:30:00Z")
        .await
        .expect("reschedule");

    assert_eq!(call.status, CallStatus::Scheduled);
    assert_eq!(
        call.scheduled_at.as_deref(),
        Some("2026-12-03T16:30:00.000Z")
    );
}

#[tokio::test]
async fn test_reschedule_with_options_sends_the_key_and_surfaces_call_not_scheduled() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("PATCH"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .and(header("Idempotency-Key", "resched-1"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": "call_not_scheduled",
            "message": "This call is not scheduled."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client
        .calls()
        .reschedule_with_options(
            CALL_ID,
            "2026-12-03T16:30:00Z",
            IdempotentRequestOptions::new().idempotency_key("resched-1"),
        )
        .await
        .unwrap_err();

    assert_eq!(err.code(), Some("call_not_scheduled"));
}

#[tokio::test]
async fn test_list_filters_scheduled_calls() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/calls"))
        .and(query_param("status", "scheduled"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [scheduled_call_json("scheduled", "2026-12-02T15:00:00.000Z")],
            "pagination": { "total": 1, "limit": 50, "offset": 0, "hasMore": false }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let page = client
        .calls()
        .list(Some(ListCallsOptions::new().status(CallStatus::Scheduled)))
        .await
        .expect("list");

    assert_eq!(page.data[0].status, CallStatus::Scheduled);
    assert_eq!(
        page.data[0].scheduled_at.as_deref(),
        Some("2026-12-02T15:00:00.000Z")
    );
}

#[tokio::test]
async fn test_get_reads_a_scheduled_call_cancelled_at_its_time() {
    for hangup_class in [
        "outside_calling_hours",
        "do_not_call",
        "insufficient_credits",
        "lines_busy",
        "daily_call_limit",
        "calls_not_enabled",
        "account_suspended",
        "key_revoked",
        "member_removed",
        "permission_removed",
    ] {
        let mock_server = setup_mock_server().await;
        let mut body = scheduled_call_json("cancelled", "2026-12-02T15:00:00.000Z");
        body.as_object_mut()
            .unwrap()
            .insert("hangupClass".into(), json!(hangup_class));
        Mock::given(method("GET"))
            .and(path(format!("/calls/{}", CALL_ID)))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&mock_server)
            .await;

        let client = create_test_client(&mock_server.uri());
        let call = client.calls().get(CALL_ID).await.expect("get");

        assert_eq!(call.status, CallStatus::Cancelled);
        assert!(call.is_ended());
        assert_eq!(call.hangup_class.as_deref(), Some(hangup_class));
        assert_eq!(
            call.scheduled_at.as_deref(),
            Some("2026-12-02T15:00:00.000Z")
        );
    }
}

// ==================== create() Tests ====================

#[tokio::test]
async fn test_create_sends_full_body_and_idempotency_key() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(header(
            "Authorization",
            format!("Bearer {}", TEST_API_KEY).as_str(),
        ))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(json!({
            "to": "+15555550123",
            "agentId": AGENT_ID,
            "consent": {
                "type": "prior_express_written",
                "capturedAt": "2026-11-02T15:04:05Z",
                "source": "Booking form"
            },
            "from": "+15555550188",
            "context": "You are calling Jordan to confirm the 3pm appointment on Tuesday.",
            "metadata": { "crmId": "lead_8812" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(call_json("ringing")))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .create(
            CreateCallRequest::new("+15555550123", AGENT_ID)
                .consent(
                    CallConsent::new(CallConsentType::PriorExpressWritten, "2026-11-02T15:04:05Z")
                        .source("Booking form"),
                )
                .from_number("+15555550188")
                .context("You are calling Jordan to confirm the 3pm appointment on Tuesday.")
                .metadata_entry("crmId", "lead_8812"),
        )
        .await
        .expect("create should succeed");

    assert_eq!(call.id, CALL_ID);
    assert_eq!(call.object, "call");
    assert_eq!(call.status, CallStatus::Ringing);
    assert!(call.is_live());
    assert!(!call.is_ended());
    assert_eq!(call.kind, CallKind::Pstn);
    assert_eq!(call.direction, CallDirection::Outbound);
    assert_eq!(call.handled_by, CallHandledBy::Agent);
    assert_eq!(call.agent_id.as_deref(), Some(AGENT_ID));
    assert_eq!(call.from_number.as_deref(), Some("+15555550188"));
    assert_eq!(call.to.as_deref(), Some("+15555550123"));
    assert_eq!(call.caller_name.as_deref(), Some("Front Desk"));
    assert_eq!(call.billing, CallBilling::Metered);
    assert_eq!(call.credits_charged, 0);
    assert_eq!(call.duration_secs, 0);
    assert_eq!(call.hangup_class, None);
    assert_eq!(call.recording_status, None);
    assert_eq!(
        call.metadata.get("crmId").map(String::as_str),
        Some("lead_8812")
    );
    assert!(call.transcript.is_none());

    let key = idempotency_key_of_request(&mock_server, 0)
        .await
        .expect("Idempotency-Key present");
    assert!(Regex::new(AUTO_KEY_PATTERN).unwrap().is_match(&key));
}

#[tokio::test]
async fn test_create_omits_unset_optional_fields() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(body_json(json!({
            "to": "+15555550123",
            "agentId": AGENT_ID,
            "consent": { "type": "prior_express", "capturedAt": "2026-11-02T15:04:05Z" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(call_json("ringing")))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    assert!(result.is_ok(), "{:?}", result.err());
}

#[tokio::test]
async fn test_create_with_options_sends_custom_idempotency_key() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .and(header("Idempotency-Key", "call-lead_8812-2026-09-12"))
        .respond_with(ResponseTemplate::new(201).set_body_json(call_json("ringing")))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create_with_options(
            CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()),
            IdempotentRequestOptions::new().idempotency_key("call-lead_8812-2026-09-12"),
        )
        .await;

    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(
        idempotency_key_of_request(&mock_server, 0).await.as_deref(),
        Some("call-lead_8812-2026-09-12")
    );
}

#[tokio::test]
async fn test_create_requires_to_and_agent_id_before_sending() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());

    let missing_to = client
        .calls()
        .create(CreateCallRequest::new("", AGENT_ID).consent(consent()))
        .await;
    match missing_to.unwrap_err() {
        Error::Validation { message, .. } => assert_eq!(message, "to is required"),
        other => panic!("expected Validation, got {:?}", other),
    }

    let missing_agent = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", "  ").consent(consent()))
        .await;
    match missing_agent.unwrap_err() {
        Error::Validation { message, .. } => assert_eq!(message, "agentId is required"),
        other => panic!("expected Validation, got {:?}", other),
    }

    let missing_consent = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID))
        .await;
    match missing_consent.unwrap_err() {
        Error::Validation { message, .. } => {
            assert_eq!(message, "consent with type and capturedAt is required")
        }
        other => panic!("expected Validation, got {:?}", other),
    }

    let requests = mock_server.received_requests().await.unwrap();
    assert!(requests.is_empty(), "no request should reach the server");
}

#[tokio::test]
async fn test_create_insufficient_credits_maps_to_credits_error() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(402).set_body_json(json!({
            "error": "insufficient_credits",
            "message": "Calls cost 10 credits a minute. Current balance: 4.",
            "creditsNeeded": 10,
            "currentBalance": 4
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    match result.unwrap_err() {
        Error::InsufficientCredits { message, .. } => {
            assert_eq!(
                message,
                "Calls cost 10 credits a minute. Current balance: 4."
            )
        }
        other => panic!("expected InsufficientCredits, got {:?}", other),
    }
}

#[tokio::test]
async fn test_create_e911_required_surfaces_code() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(428).set_body_json(json!({
            "error": "e911_required",
            "message": "Register an emergency address for this number before placing calls. It's required by US law."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    match result.unwrap_err() {
        Error::Api {
            status_code,
            code,
            message,
            ..
        } => {
            assert_eq!(status_code, 428);
            assert_eq!(code.as_deref(), Some("e911_required"));
            assert!(message.starts_with("Register an emergency address"));
        }
        other => panic!("expected Api, got {:?}", other),
    }
}

#[tokio::test]
async fn test_create_lines_busy_surfaces_code() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": "lines_busy",
            "message": "Your workspace's lines are all in use. Try again in a moment."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    match result.unwrap_err() {
        Error::Api {
            status_code, code, ..
        } => {
            assert_eq!(status_code, 409);
            assert_eq!(code.as_deref(), Some("lines_busy"));
        }
        other => panic!("expected Api, got {:?}", other),
    }
}

#[tokio::test]
async fn test_create_agent_required_maps_to_validation() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": "agent_required",
            "message": "Calls placed over the API are answered by an AI agent. Pass agentId."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    match result.unwrap_err() {
        Error::Validation { message, .. } => assert!(message.contains("Pass agentId")),
        other => panic!("expected Validation, got {:?}", other),
    }
}

#[tokio::test]
async fn test_create_voice_not_enabled_maps_to_not_found() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "voice_not_enabled",
            "message": "Voice is not enabled for your account."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .create(CreateCallRequest::new("+15555550123", AGENT_ID).consent(consent()))
        .await;

    match result.unwrap_err() {
        Error::NotFound { message, .. } => {
            assert_eq!(message, "Voice is not enabled for your account.")
        }
        other => panic!("expected NotFound, got {:?}", other),
    }
}

// ==================== list() Tests ====================

#[tokio::test]
async fn test_list_encodes_every_filter() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/calls"))
        .and(query_param("limit", "20"))
        .and(query_param("offset", "40"))
        .and(query_param("status", "completed"))
        .and(query_param("direction", "outbound"))
        .and(query_param("kind", "pstn"))
        .and(query_param("agentId", AGENT_ID))
        .and(query_param("agentKind", "custom_llm"))
        .and(query_param("to", "+15555550123"))
        .and(query_param("from", "+15555550188"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [call_json("completed"), call_json("no_answer")],
            "pagination": { "total": 132, "limit": 20, "offset": 40, "hasMore": true }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let page = client
        .calls()
        .list(Some(
            ListCallsOptions::new()
                .limit(20)
                .offset(40)
                .status(CallStatus::Completed)
                .direction(CallDirection::Outbound)
                .kind(CallKind::Pstn)
                .agent_id(AGENT_ID)
                .agent_kind(VoiceAgentKind::CustomLlm)
                .to("+15555550123")
                .from_number("+15555550188"),
        ))
        .await
        .expect("list should succeed");

    assert_eq!(page.data.len(), 2);
    assert_eq!(page.data[0].status, CallStatus::Completed);
    assert_eq!(page.data[1].status, CallStatus::NoAnswer);
    assert_eq!(page.pagination.total, 132);
    assert_eq!(page.pagination.limit, 20);
    assert_eq!(page.pagination.offset, 40);
    assert!(page.pagination.has_more);
}

#[tokio::test]
async fn test_list_clamps_limit_to_100() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/calls"))
        .and(query_param("limit", "100"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [],
            "pagination": { "total": 0, "limit": 100, "offset": 0, "hasMore": false }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let page = client
        .calls()
        .list(Some(ListCallsOptions::new().limit(500)))
        .await
        .expect("list should succeed");

    assert!(page.data.is_empty());
    assert!(!page.pagination.has_more);
}

#[tokio::test]
async fn test_list_without_options_sends_no_query() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/calls"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [],
            "pagination": { "total": 0, "limit": 50, "offset": 0, "hasMore": false }
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let page = client
        .calls()
        .list(None)
        .await
        .expect("list should succeed");
    assert!(page.data.is_empty());

    let requests = mock_server.received_requests().await.unwrap();
    assert_eq!(requests[0].url.query(), None);
}

// ==================== get() Tests ====================

#[tokio::test]
async fn test_get_agent_call_carries_transcript() {
    let mock_server = setup_mock_server().await;
    let mut body = call_json("completed");
    body["answeredAt"] = json!("2026-09-12T14:03:19.000Z");
    body["endedAt"] = json!("2026-09-12T14:05:02.000Z");
    body["durationSecs"] = json!(103);
    body["creditsCharged"] = json!(20);
    body["billing"] = json!("settled");
    body["hangupClass"] = json!("agent_agent_hangup");
    body["recordingStatus"] = json!("ready");
    body["transcript"] = json!([
        { "speaker": "agent", "text": "Hi Jordan, this is the front desk.", "atMs": 1200 },
        { "speaker": "caller", "text": "Yes, Tuesday at 3 works.", "atMs": 6400 }
    ]);
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .and(header(
            "Authorization",
            format!("Bearer {}", TEST_API_KEY).as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .get(CALL_ID)
        .await
        .expect("get should succeed");

    assert_eq!(call.status, CallStatus::Completed);
    assert!(call.is_ended());
    assert_eq!(call.billing, CallBilling::Settled);
    assert_eq!(call.duration_secs, 103);
    assert_eq!(call.credits_charged, 20);
    assert_eq!(call.hangup_class.as_deref(), Some("agent_agent_hangup"));
    assert_eq!(call.recording_status, Some(CallRecordingStatus::Ready));
    assert_eq!(
        call.answered_at.as_deref(),
        Some("2026-09-12T14:03:19.000Z")
    );

    let transcript = call.transcript.expect("agent calls carry a transcript");
    assert_eq!(transcript.len(), 2);
    assert_eq!(transcript[0].speaker, CallTranscriptSpeaker::Agent);
    assert_eq!(transcript[0].at_ms, 1200);
    assert_eq!(transcript[1].speaker, CallTranscriptSpeaker::Caller);
    assert_eq!(transcript[1].text, "Yes, Tuesday at 3 works.");
}

#[tokio::test]
async fn test_get_dashboard_call_has_no_transcript_and_empty_metadata() {
    let mock_server = setup_mock_server().await;
    let mut body = call_json("completed");
    body["handledBy"] = json!("dashboard");
    body["agentId"] = json!(null);
    body["direction"] = json!("inbound");
    body["metadata"] = json!({});
    body["billing"] = json!("settled");
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .get(CALL_ID)
        .await
        .expect("get should succeed");

    assert_eq!(call.handled_by, CallHandledBy::Dashboard);
    assert_eq!(call.direction, CallDirection::Inbound);
    assert_eq!(call.agent_id, None);
    assert!(call.metadata.is_empty());
    assert!(call.transcript.is_none());
}

#[tokio::test]
async fn test_get_internal_call_tolerates_null_numbers_and_unknown_values() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": CALL_ID,
            "object": "call",
            "kind": "internal",
            "direction": "inbound",
            "status": "something_new",
            "handledBy": "dashboard",
            "agentId": null,
            "from": null,
            "to": null,
            "callerName": "Sam",
            "calleeName": "Lee",
            "startedAt": "2026-09-12T14:03:11.000Z",
            "answeredAt": null,
            "endedAt": null,
            "durationSecs": 0,
            "creditsCharged": 0,
            "billing": "unbilled",
            "hangupClass": null,
            "recordingStatus": "later_state",
            "metadata": {}
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .get(CALL_ID)
        .await
        .expect("get should succeed");

    assert_eq!(call.kind, CallKind::Internal);
    assert_eq!(call.from_number, None);
    assert_eq!(call.to, None);
    assert_eq!(call.status, CallStatus::Unknown);
    assert!(!call.is_live());
    assert!(!call.is_ended());
    assert_eq!(call.billing, CallBilling::Unbilled);
    assert_eq!(call.recording_status, Some(CallRecordingStatus::Unknown));
}

#[tokio::test]
async fn test_is_ended_only_for_terminal_statuses() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());
    let cases = [
        ("ringing", false, true),
        ("active", false, true),
        ("completed", true, false),
        ("no_answer", true, false),
        ("busy", true, false),
        ("cancelled", true, false),
        ("declined", true, false),
        ("failed", true, false),
        ("suspended", false, false),
        ("something_new", false, false),
    ];
    for (status, ended, live) in cases {
        let scoped = Mock::given(method("GET"))
            .and(path(format!("/calls/{}", CALL_ID)))
            .respond_with(ResponseTemplate::new(200).set_body_json(call_json(status)))
            .mount_as_scoped(&mock_server)
            .await;
        let call = client
            .calls()
            .get(CALL_ID)
            .await
            .expect("get should succeed");
        assert_eq!(call.is_ended(), ended, "is_ended for {status}");
        assert_eq!(call.is_live(), live, "is_live for {status}");
        drop(scoped);
    }
}

#[tokio::test]
async fn test_get_percent_encodes_the_id() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path("/calls/call%2F..%2Faccount"))
        .respond_with(ResponseTemplate::new(200).set_body_json(call_json("completed")))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client.calls().get("call/../account").await;

    assert!(result.is_ok(), "{:?}", result.err());
}

#[tokio::test]
async fn test_get_not_found_maps_to_not_found() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}", CALL_ID)))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "call_not_found",
            "message": "No call with that id is in this workspace."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client.calls().get(CALL_ID).await;

    match result.unwrap_err() {
        Error::NotFound { message, .. } => {
            assert_eq!(message, "No call with that id is in this workspace.")
        }
        other => panic!("expected NotFound, got {:?}", other),
    }
}

#[tokio::test]
async fn test_id_methods_require_an_id() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());

    assert!(matches!(
        client.calls().get("").await.unwrap_err(),
        Error::Validation { .. }
    ));
    assert!(matches!(
        client.calls().hangup(" ").await.unwrap_err(),
        Error::Validation { .. }
    ));
    assert!(matches!(
        client.calls().recording("").await.unwrap_err(),
        Error::Validation { .. }
    ));
    assert!(matches!(
        client
            .calls()
            .transfer("", TransferCallRequest::new())
            .await
            .unwrap_err(),
        Error::Validation { .. }
    ));

    let requests = mock_server.received_requests().await.unwrap();
    assert!(requests.is_empty(), "no request should reach the server");
}

// ==================== hangup() Tests ====================

#[tokio::test]
async fn test_hangup_ringing_call_is_cancelled() {
    let mock_server = setup_mock_server().await;
    let mut body = call_json("cancelled");
    body["endedAt"] = json!("2026-09-12T14:03:20.000Z");
    body["billing"] = json!("settled");
    body["hangupClass"] = json!("caller_cancelled");
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/hangup", CALL_ID)))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .hangup(CALL_ID)
        .await
        .expect("hangup should succeed");

    assert_eq!(call.status, CallStatus::Cancelled);
    assert_eq!(call.hangup_class.as_deref(), Some("caller_cancelled"));
    assert_eq!(call.billing, CallBilling::Settled);
    assert_eq!(call.credits_charged, 0);

    let key = idempotency_key_of_request(&mock_server, 0)
        .await
        .expect("Idempotency-Key present");
    assert!(Regex::new(AUTO_KEY_PATTERN).unwrap().is_match(&key));
}

#[tokio::test]
async fn test_hangup_active_call_is_completed() {
    let mock_server = setup_mock_server().await;
    let mut body = call_json("completed");
    body["answeredAt"] = json!("2026-09-12T14:03:19.000Z");
    body["endedAt"] = json!("2026-09-12T14:04:40.000Z");
    body["durationSecs"] = json!(81);
    body["creditsCharged"] = json!(20);
    body["billing"] = json!("settled");
    body["hangupClass"] = json!("normal");
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/hangup", CALL_ID)))
        .and(header("Idempotency-Key", "hangup-once"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .hangup_with_options(
            CALL_ID,
            IdempotentRequestOptions::new().idempotency_key("hangup-once"),
        )
        .await
        .expect("hangup should succeed");

    assert_eq!(call.status, CallStatus::Completed);
    assert_eq!(call.hangup_class.as_deref(), Some("normal"));
    assert_eq!(call.duration_secs, 81);
    assert_eq!(call.credits_charged, 20);
}

#[tokio::test]
async fn test_hangup_ended_call_returns_it_unchanged() {
    let mock_server = setup_mock_server().await;
    let mut body = call_json("no_answer");
    body["endedAt"] = json!("2026-09-12T14:04:11.000Z");
    body["billing"] = json!("settled");
    body["hangupClass"] = json!("ring_timeout");
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/hangup", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .hangup(CALL_ID)
        .await
        .expect("hangup on an ended call is not an error");

    assert_eq!(call.status, CallStatus::NoAnswer);
    assert_eq!(call.hangup_class.as_deref(), Some("ring_timeout"));
}

// ==================== transfer() Tests ====================

fn transfer_pending_json() -> Value {
    let mut body = call_json("active");
    body["direction"] = json!("inbound");
    body["answeredAt"] = json!("2026-09-12T14:03:19.000Z");
    body["agentKind"] = json!("websocket");
    body["agentFallback"] = json!(false);
    body["transfer"] = json!({ "to": "+15555550102", "status": "pending", "failureReason": null });
    body
}

#[tokio::test]
async fn test_transfer_sends_to_and_decodes_pending_transfer() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/transfer", CALL_ID)))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(json!({ "to": "+15555550102" })))
        .respond_with(ResponseTemplate::new(202).set_body_json(transfer_pending_json()))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let call = client
        .calls()
        .transfer(CALL_ID, TransferCallRequest::new().to("+15555550102"))
        .await
        .expect("transfer should succeed");

    assert_eq!(call.status, CallStatus::Active);
    assert_eq!(call.agent_kind, Some(VoiceAgentKind::Websocket));
    assert!(!call.agent_fallback);
    let transfer = call.transfer.expect("transfer");
    assert_eq!(transfer.to, "+15555550102");
    assert_eq!(transfer.status, CallTransferStatus::Pending);
    assert_eq!(transfer.failure_reason, None);

    let key = idempotency_key_of_request(&mock_server, 0)
        .await
        .expect("Idempotency-Key present");
    assert!(Regex::new(AUTO_KEY_PATTERN).unwrap().is_match(&key));
}

#[tokio::test]
async fn test_transfer_without_to_sends_empty_object_and_custom_key() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/calls/call%2F1/transfer"))
        .and(header("Idempotency-Key", "transfer-once"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(202).set_body_json(transfer_pending_json()))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let result = client
        .calls()
        .transfer_with_options(
            "call/1",
            TransferCallRequest::new(),
            IdempotentRequestOptions::new().idempotency_key("transfer-once"),
        )
        .await;

    assert!(result.is_ok(), "{:?}", result.err());
}

#[tokio::test]
async fn test_transfer_refusals_surface_codes() {
    for (status, code) in [
        (400, "transfer_to_required"),
        (403, "outbound_not_enabled"),
        (409, "call_not_active"),
        (409, "call_not_transferable"),
        (409, "transfer_in_progress"),
    ] {
        let mock_server = setup_mock_server().await;
        Mock::given(method("POST"))
            .and(path(format!("/calls/{}/transfer", CALL_ID)))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({
                "error": code,
                "message": "Refused."
            })))
            .mount(&mock_server)
            .await;

        let client = create_test_client(&mock_server.uri());
        let err = client
            .calls()
            .transfer(CALL_ID, TransferCallRequest::new())
            .await
            .unwrap_err();
        match (status, err) {
            (400, Error::Validation { .. }) => {}
            (
                _,
                Error::Api {
                    status_code,
                    code: got,
                    ..
                },
            ) => {
                assert_eq!(status_code, status);
                assert_eq!(got.as_deref(), Some(code));
            }
            (_, other) => panic!("{}: unexpected error {:?}", code, other),
        }
    }
}

#[tokio::test]
async fn test_transfer_without_credits_maps_to_credits_error() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path(format!("/calls/{}/transfer", CALL_ID)))
        .respond_with(ResponseTemplate::new(402).set_body_json(json!({
            "error": "insufficient_credits",
            "message": "Transfers need credits on the workspace. Current balance: 0.",
            "creditsNeeded": 1,
            "currentBalance": 0
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client
        .calls()
        .transfer(CALL_ID, TransferCallRequest::new())
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::InsufficientCredits { .. }),
        "{:?}",
        err
    );
}

#[test]
fn test_call_decodes_failed_transfer_fallback_and_missing_fields() {
    let mut body = transfer_pending_json();
    body["agentFallback"] = json!(true);
    body["transfer"] =
        json!({ "to": "+15555550102", "status": "failed", "failureReason": "no_answer" });
    let call: sendly::Call = serde_json::from_value(body).expect("decodes");
    assert!(call.agent_fallback);
    let transfer = call.transfer.expect("transfer");
    assert_eq!(transfer.status, CallTransferStatus::Failed);
    assert_eq!(
        transfer.failure_reason,
        Some(CallTransferFailureReason::NoAnswer)
    );

    let call: sendly::Call = serde_json::from_value(call_json("ringing")).expect("decodes");
    assert_eq!(call.agent_kind, None);
    assert!(!call.agent_fallback);
    assert!(call.transfer.is_none());
}

// ==================== recording() Tests ====================

#[tokio::test]
async fn test_recording_ready_carries_signed_url() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}/recording", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "callId": CALL_ID,
            "status": "ready",
            "url": "https://media.example/recordings/call.ogg?sig=abc",
            "expiresAt": "2026-09-12T14:10:00.000Z",
            "contentType": "audio/ogg"
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let recording = client
        .calls()
        .recording(CALL_ID)
        .await
        .expect("recording should succeed");

    assert_eq!(recording.call_id, CALL_ID);
    assert_eq!(recording.status, CallRecordingStatus::Ready);
    assert_eq!(
        recording.url.as_deref(),
        Some("https://media.example/recordings/call.ogg?sig=abc")
    );
    assert_eq!(
        recording.expires_at.as_deref(),
        Some("2026-09-12T14:10:00.000Z")
    );
    assert_eq!(recording.content_type.as_deref(), Some("audio/ogg"));
}

#[tokio::test]
async fn test_recording_none_has_null_url() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}/recording", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "callId": CALL_ID,
            "status": "none",
            "url": null,
            "expiresAt": null,
            "contentType": null
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let recording = client
        .calls()
        .recording(CALL_ID)
        .await
        .expect("recording should succeed");

    assert_eq!(recording.status, CallRecordingStatus::None);
    assert_eq!(recording.url, None);
    assert_eq!(recording.expires_at, None);
    assert_eq!(recording.content_type, None);
}

#[tokio::test]
async fn test_recording_still_recording_has_null_url() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("GET"))
        .and(path(format!("/calls/{}/recording", CALL_ID)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "callId": CALL_ID,
            "status": "recording",
            "url": null,
            "expiresAt": null,
            "contentType": null
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let recording = client
        .calls()
        .recording(CALL_ID)
        .await
        .expect("recording should succeed");

    assert_eq!(recording.status, CallRecordingStatus::Recording);
    assert_eq!(recording.url, None);
}

// ==================== Webhook object Tests ====================

#[test]
fn test_call_completed_webhook_round_trips_billing_and_metadata() {
    let payload = json!({
        "id": "evt_call_1",
        "type": "call.completed",
        "api_version": "2024-01",
        "created": 1,
        "livemode": true,
        "data": {
            "object": {
                "id": CALL_ID,
                "object": "call",
                "kind": "pstn",
                "direction": "outbound",
                "status": "completed",
                "handled_by": "agent",
                "agent_id": AGENT_ID,
                "from": "+15555550188",
                "to": "+15555550123",
                "caller_name": "Front Desk",
                "callee_name": "+15555550123",
                "started_at": "2026-09-12T14:03:11.000Z",
                "answered_at": "2026-09-12T14:03:19.000Z",
                "ended_at": "2026-09-12T14:05:02.000Z",
                "duration_secs": 103,
                "credits_charged": 20,
                "billing": "settled",
                "hangup_class": "normal",
                "recording_status": "ready",
                "metadata": { "crmId": "lead_8812" },
                "organization_id": "org_1"
            }
        }
    })
    .to_string();
    let signature = Webhooks::generate_signature(&payload, "whsec_test", None);

    let event = Webhooks::parse_event(&payload, &signature, "whsec_test", None)
        .expect("call.completed should parse");

    assert_eq!(event.object["billing"], "settled");
    assert_eq!(event.object["metadata"]["crmId"], "lead_8812");
    assert_eq!(event.object["hangup_class"], "normal");
    assert_eq!(
        event.object.as_object().map(|o| o.len()),
        Some(21),
        "the call webhook object carries 21 keys including organization_id"
    );
}
