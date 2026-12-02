mod common;

use common::{create_test_client, setup_mock_server};
use sendly::{CreateEmbedSessionRequest, EmbedComponent, EmbedThemeInput, Error};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, ResponseTemplate};

fn session_json() -> Value {
    json!({
        "object": "embed_session",
        "id": "embs_0123456789abcdef0123456789abcdef",
        "token": "emb_payload.signature",
        "workspaceId": "ws_1",
        "components": ["conversation"],
        "allowedOrigins": ["https://crm.example.com"],
        "contactPhone": "+15555550123",
        "readOnly": false,
        "theme": { "accentColor": "#2563eb", "appearance": "system", "radius": "md" },
        "urls": { "conversation": "https://sendly.live/embed/conversation?token=emb_payload.signature" },
        "testMode": false,
        "expiresAt": "2026-12-01T18:15:00.000Z",
        "createdAt": "2026-12-01T18:00:00.000Z"
    })
}

#[tokio::test]
async fn test_create_session_posts_camel_case_body_and_maps_session() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/embed/sessions"))
        .and(body_json(json!({
            "components": ["conversation"],
            "allowedOrigins": ["https://crm.example.com"],
            "contactPhone": "+15555550123",
            "expiresInMinutes": 30,
            "theme": { "accentColor": "#2563eb" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(session_json()))
        .expect(1)
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let session = client
        .embed()
        .create_session(
            CreateEmbedSessionRequest::new(
                vec![EmbedComponent::Conversation],
                ["https://crm.example.com"],
            )
            .contact_phone("+15555550123")
            .expires_in_minutes(30)
            .theme(EmbedThemeInput::new().accent_color("#2563eb")),
        )
        .await
        .unwrap();

    assert_eq!(session.id, "embs_0123456789abcdef0123456789abcdef");
    assert_eq!(session.token, "emb_payload.signature");
    assert_eq!(session.workspace_id, "ws_1");
    assert_eq!(session.theme.accent_color.as_deref(), Some("#2563eb"));
    assert!(session.urls["conversation"].ends_with("token=emb_payload.signature"));
    assert!(!session.read_only);
    assert!(!session.test_mode);
}

#[tokio::test]
async fn test_create_session_sends_only_fields_given() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/embed/sessions"))
        .and(body_json(json!({
            "components": ["inbox", "verification-status"],
            "allowedOrigins": ["https://crm.example.com"],
            "workspaceId": "ws_child",
            "readOnly": true
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(session_json()))
        .expect(1)
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    client
        .embed()
        .create_session(
            CreateEmbedSessionRequest::new(
                vec![EmbedComponent::Inbox, EmbedComponent::VerificationStatus],
                ["https://crm.example.com"],
            )
            .workspace_id("ws_child")
            .read_only(true)
            .theme(EmbedThemeInput::new()),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn test_create_session_validates_before_calling_the_api() {
    let mock_server = setup_mock_server().await;
    let client = create_test_client(&mock_server.uri());
    let origins = ["https://crm.example.com"];
    let none: [&str; 0] = [];

    let cases = vec![
        CreateEmbedSessionRequest::new(vec![], origins),
        CreateEmbedSessionRequest::new(vec![EmbedComponent::Inbox], none),
        CreateEmbedSessionRequest::new(vec![EmbedComponent::Conversation], origins),
        CreateEmbedSessionRequest::new(vec![EmbedComponent::Conversation], origins)
            .contact_phone(" "),
    ];
    for request in cases {
        match client.embed().create_session(request).await.unwrap_err() {
            Error::Validation { .. } => {}
            other => panic!("expected Validation, got {:?}", other),
        }
    }
    assert!(mock_server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn test_create_session_not_enabled_maps_to_not_found() {
    let mock_server = setup_mock_server().await;
    Mock::given(method("POST"))
        .and(path("/embed/sessions"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": "embed_not_enabled",
            "message": "Embedded components are not enabled for your account."
        })))
        .mount(&mock_server)
        .await;

    let client = create_test_client(&mock_server.uri());
    let err = client
        .embed()
        .create_session(CreateEmbedSessionRequest::new(
            vec![EmbedComponent::Inbox],
            ["https://crm.example.com"],
        ))
        .await
        .unwrap_err();

    assert!(matches!(err, Error::NotFound { .. }));
    assert_eq!(err.code(), Some("embed_not_enabled"));
}

#[test]
fn test_component_wire_names() {
    assert_eq!(EmbedComponent::Conversation.as_str(), "conversation");
    assert_eq!(EmbedComponent::Inbox.as_str(), "inbox");
    assert_eq!(
        EmbedComponent::VerificationStatus.as_str(),
        "verification-status"
    );
    assert_eq!(EmbedComponent::CallButton.as_str(), "call-button");
}
