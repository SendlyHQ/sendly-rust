//! Sendly Webhook Helpers
//!
//! Utilities for verifying and parsing webhook events from Sendly.
//!
//! # Example
//!
//! ```rust
//! use sendly::webhooks::{Webhooks, WebhookEvent};
//!
//! // In your webhook handler (e.g., Actix-web)
//! async fn handle_webhook(
//!     body: String,
//!     signature: &str,
//!     timestamp: &str,
//! ) -> Result<WebhookEvent, &'static str> {
//!     let secret = std::env::var("WEBHOOK_SECRET").unwrap();
//!
//!     match Webhooks::parse_event(&body, signature, &secret, Some(timestamp)) {
//!         Ok(event) => {
//!             println!("Received event: {:?}", event.event_type);
//!             Ok(event)
//!         }
//!         Err(_) => Err("Invalid signature"),
//!     }
//! }
//! ```

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

const SIGNATURE_TOLERANCE_SECONDS: u64 = 300;

/// Webhook event types.
///
/// Generated from `shared/webhook-types.ts`; `scripts/check-webhook-event-parity.mjs`
/// fails CI if the two drift. Marked `#[non_exhaustive]` so later releases can add
/// events without a breaking change, and any type this build does not know
/// deserialises into [`WebhookEventType::Unknown`] rather than failing the parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum WebhookEventType {
    #[serde(rename = "message.sent")]
    MessageSent,
    #[serde(rename = "message.delivered")]
    MessageDelivered,
    #[serde(rename = "message.read")]
    MessageRead,
    #[serde(rename = "message.failed")]
    MessageFailed,
    #[serde(rename = "message.bounced")]
    MessageBounced,
    #[serde(rename = "message.retrying")]
    MessageRetrying,
    #[serde(rename = "message.received")]
    MessageReceived,
    #[serde(rename = "message.opt_out")]
    MessageOptOut,
    #[serde(rename = "message.opt_in")]
    MessageOptIn,
    #[serde(rename = "verification.created")]
    VerificationCreated,
    #[serde(rename = "verification.delivered")]
    VerificationDelivered,
    #[serde(rename = "verification.verified")]
    VerificationVerified,
    #[serde(rename = "verification.expired")]
    VerificationExpired,
    #[serde(rename = "verification.failed")]
    VerificationFailed,
    #[serde(rename = "verification.resent")]
    VerificationResent,
    #[serde(rename = "verification.delivery_failed")]
    VerificationDeliveryFailed,
    #[serde(rename = "conversation.created")]
    ConversationCreated,
    #[serde(rename = "conversation.updated")]
    ConversationUpdated,
    #[serde(rename = "draft.created")]
    DraftCreated,
    #[serde(rename = "draft.approved")]
    DraftApproved,
    #[serde(rename = "draft.rejected")]
    DraftRejected,
    #[serde(rename = "contact.auto_flagged")]
    ContactAutoFlagged,
    #[serde(rename = "contact.marked_valid")]
    ContactMarkedValid,
    #[serde(rename = "contacts.lookup_completed")]
    ContactsLookupCompleted,
    #[serde(rename = "contacts.bulk_marked_valid")]
    ContactsBulkMarkedValid,
    #[serde(rename = "brand.verified")]
    BrandVerified,
    #[serde(rename = "brand.failed")]
    BrandFailed,
    #[serde(rename = "campaign.approved")]
    CampaignApproved,
    #[serde(rename = "campaign.rejected")]
    CampaignRejected,
    #[serde(rename = "campaign.suspended")]
    CampaignSuspended,
    #[serde(rename = "assignment.confirmed")]
    AssignmentConfirmed,
    #[serde(rename = "assignment.failed")]
    AssignmentFailed,
    #[serde(rename = "rcs_brand.verified")]
    RcsBrandVerified,
    #[serde(rename = "rcs_brand.failed")]
    RcsBrandFailed,
    #[serde(rename = "rcs_agent.testing")]
    RcsAgentTesting,
    #[serde(rename = "rcs_agent.live")]
    RcsAgentLive,
    #[serde(rename = "rcs_agent.rejected")]
    RcsAgentRejected,
    #[serde(rename = "rcs_agent.action_required")]
    RcsAgentActionRequired,
    #[serde(rename = "port.completed")]
    PortCompleted,
    #[serde(rename = "port_out.requested")]
    PortOutRequested,
    #[serde(rename = "port_out.completed")]
    PortOutCompleted,
    #[serde(rename = "port_out.rejected")]
    PortOutRejected,
    #[serde(rename = "port_out.cancelled")]
    PortOutCancelled,
    #[serde(rename = "number.activated")]
    NumberActivated,
    #[serde(rename = "number.failed")]
    NumberFailed,
    #[serde(rename = "number.requirements_required")]
    NumberRequirementsRequired,
    #[serde(rename = "number.released")]
    NumberReleased,
    #[serde(rename = "number.health_changed")]
    NumberHealthChanged,
    #[serde(rename = "whatsapp_account.connected")]
    WhatsappAccountConnected,
    #[serde(rename = "whatsapp_account.failed")]
    WhatsappAccountFailed,
    #[serde(rename = "whatsapp_template.approved")]
    WhatsappTemplateApproved,
    #[serde(rename = "whatsapp_template.rejected")]
    WhatsappTemplateRejected,
    #[serde(rename = "whatsapp_template.paused")]
    WhatsappTemplatePaused,
    #[serde(rename = "call.started")]
    CallStarted,
    #[serde(rename = "call.completed")]
    CallCompleted,
    #[serde(rename = "call.recording.ready")]
    CallRecordingReady,
    #[serde(rename = "call.scheduled")]
    CallScheduled,
    #[serde(rename = "call.schedule_cancelled")]
    CallScheduleCancelled,
    #[serde(rename = "call.forwarded")]
    CallForwarded,
    #[serde(rename = "call.missed")]
    CallMissed,
    #[serde(rename = "call.voicemail")]
    CallVoicemail,
    #[serde(rename = "call.summarized")]
    CallSummarized,
    #[serde(rename = "call.transferred")]
    CallTransferred,
    #[serde(rename = "call.initiated")]
    CallInitiated,
    #[serde(rename = "call.ringing")]
    CallRinging,
    #[serde(rename = "call.no_answer")]
    CallNoAnswer,
    #[serde(rename = "call.machine_detected")]
    CallMachineDetected,
    #[serde(rename = "call.transcribed")]
    CallTranscribed,
    #[serde(rename = "short_code.action_required")]
    ShortCodeActionRequired,
    #[serde(rename = "short_code.rejected")]
    ShortCodeRejected,
    #[serde(rename = "short_code.filed")]
    ShortCodeFiled,
    #[serde(rename = "short_code.live")]
    ShortCodeLive,
    #[serde(rename = "short_code.suspended")]
    ShortCodeSuspended,
    #[serde(rename = "short_code.reactivated")]
    ShortCodeReactivated,
    #[serde(rename = "short_code.cancelled")]
    ShortCodeCancelled,
    #[serde(rename = "short_code.payment_succeeded")]
    ShortCodePaymentSucceeded,
    #[serde(rename = "short_code.payment_failed")]
    ShortCodePaymentFailed,
    /// An event type this SDK version does not know about.
    #[serde(untagged)]
    Unknown(String),
}

/// Source of a list-health event. Frozen enum — new values will be
/// added in minor SDK versions, never removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListHealthEventSource {
    #[serde(rename = "send_failure")]
    SendFailure,
    #[serde(rename = "carrier_lookup")]
    CarrierLookup,
    #[serde(rename = "user_action")]
    UserAction,
    #[serde(rename = "bulk_mark_valid")]
    BulkMarkValid,
}

/// Message status in webhook events
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum WebhookMessageStatus {
    Queued,
    Sent,
    Delivered,
    Read,
    Failed,
    Bounced,
    Retrying,
    Received,
    Undelivered,
    /// A status this build does not know; the typed message view survives.
    #[serde(untagged)]
    Unknown(String),
}

/// Data payload for message webhook events
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookMessageData {
    /// The message ID
    pub id: String,
    /// Current message status
    pub status: WebhookMessageStatus,
    /// Recipient phone number
    pub to: String,
    /// Sender ID or phone number
    pub from: String,
    /// Message direction
    #[serde(default = "default_direction")]
    pub direction: String,
    /// Organization ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
    /// Message text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Error message if status is 'failed' or 'undelivered'
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Error code if available
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// When the message was delivered
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<Value>,
    /// When the message failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<Value>,
    /// When the message was created
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Value>,
    /// Number of SMS segments
    #[serde(default = "default_segments")]
    pub segments: i32,
    /// Credits charged
    #[serde(default)]
    pub credits_used: i32,
    /// Message format (sms or mms)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_format: Option<String>,
    /// Media URLs for MMS
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_urls: Option<Vec<String>>,
    #[serde(default)]
    pub retry_count: Option<i32>,
    #[serde(default)]
    pub metadata: Option<serde_json::Map<String, serde_json::Value>>,
    /// Batch ID if message was sent as part of a batch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
}

impl WebhookMessageData {
    /// Backwards-compatible alias for id
    pub fn message_id(&self) -> &str {
        &self.id
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookVerificationData {
    pub id: String,
    #[serde(default)]
    pub organization_id: Option<String>,
    pub phone: String,
    pub status: String,
    #[serde(default = "default_delivery_status")]
    pub delivery_status: String,
    #[serde(default)]
    pub attempts: i32,
    #[serde(default = "default_max_attempts")]
    pub max_attempts: i32,
    #[serde(default)]
    pub expires_at: Option<serde_json::Value>,
    #[serde(default)]
    pub verified_at: Option<serde_json::Value>,
    #[serde(default)]
    pub created_at: Option<serde_json::Value>,
    #[serde(default)]
    pub app_name: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Map<String, serde_json::Value>>,
}

fn default_delivery_status() -> String {
    "queued".to_string()
}

fn default_max_attempts() -> i32 {
    3
}

fn default_direction() -> String {
    "outbound".to_string()
}

fn default_segments() -> i32 {
    1
}

/// Webhook event from Sendly.
///
/// `#[non_exhaustive]`, so later releases can add fields without a breaking
/// change. Construct one only by parsing a payload.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct WebhookEvent {
    /// Unique event ID
    pub id: String,
    /// Event type
    #[serde(rename = "type")]
    pub event_type: WebhookEventType,
    /// The message view of `data.object`.
    ///
    /// `None` for lifecycle events — `rcs_*`, `whatsapp_*`, `call.*`,
    /// `brand.*`, `campaign.*`, `assignment.*`, `number.*` and `port*` — whose
    /// payload is not message-shaped. Use [`WebhookEvent::object`] or
    /// [`WebhookEvent::object_as`] for those.
    #[serde(skip_serializing)]
    pub data: Option<WebhookMessageData>,
    /// `data.object` exactly as it arrived, for every event type.
    #[serde(skip_serializing)]
    pub object: Value,
    /// When the event was created (unix timestamp)
    #[serde(default)]
    pub created: Value,
    /// API version
    #[serde(default = "default_api_version")]
    pub api_version: String,
    /// Whether this is a live (production) event
    #[serde(default)]
    pub livemode: bool,
}

impl WebhookEvent {
    /// Deserialize `data.object` into a type of your choosing.
    ///
    /// Use it for lifecycle events, whose payload is not message-shaped:
    ///
    /// ```ignore
    /// #[derive(serde::Deserialize)]
    /// struct AgentLive { agent_id: String, name: String, stage: String }
    ///
    /// let agent: AgentLive = event.object_as()?;
    /// ```
    pub fn object_as<T: serde::de::DeserializeOwned>(&self) -> Result<T, WebhookError> {
        serde_json::from_value(self.object.clone())
            .map_err(|e| WebhookError::ParseError(e.to_string()))
    }
}

fn default_api_version() -> String {
    "2024-01".to_string()
}

/// Error type for webhook signature verification failures
#[derive(Error, Debug)]
pub enum WebhookError {
    #[error("Invalid webhook signature")]
    InvalidSignature,
    #[error("Failed to parse webhook payload: {0}")]
    ParseError(String),
    #[error("Invalid event structure")]
    InvalidStructure,
}

/// Webhook utilities for verifying and parsing Sendly webhook events
pub struct Webhooks;

impl Webhooks {
    /// Verify webhook signature from Sendly.
    /// Pass `None` for timestamp to skip timestamp verification (backwards compat).
    pub fn verify_signature(
        payload: &str,
        signature: &str,
        secret: &str,
        timestamp: Option<&str>,
    ) -> bool {
        if payload.is_empty() || signature.is_empty() || secret.is_empty() {
            return false;
        }

        let signed_payload = match timestamp {
            Some(ts) if !ts.is_empty() => {
                if let Ok(ts_val) = ts.parse::<u64>() {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    if now.abs_diff(ts_val) > SIGNATURE_TOLERANCE_SECONDS {
                        return false;
                    }
                }
                format!("{}.{}", ts, payload)
            }
            _ => payload.to_string(),
        };

        let mut mac = match HmacSha256::new_from_slice(secret.as_bytes()) {
            Ok(mac) => mac,
            Err(_) => return false,
        };

        mac.update(signed_payload.as_bytes());
        let result = mac.finalize();
        let expected = format!("sha256={}", hex::encode(result.into_bytes()));

        constant_time_compare(signature, &expected)
    }

    /// Parse and validate a webhook event.
    /// Pass `None` for timestamp to skip timestamp verification.
    pub fn parse_event(
        payload: &str,
        signature: &str,
        secret: &str,
        timestamp: Option<&str>,
    ) -> Result<WebhookEvent, WebhookError> {
        if !Self::verify_signature(payload, signature, secret, timestamp) {
            return Err(WebhookError::InvalidSignature);
        }

        let raw: Value =
            serde_json::from_str(payload).map_err(|e| WebhookError::ParseError(e.to_string()))?;

        let id = raw["id"]
            .as_str()
            .ok_or(WebhookError::InvalidStructure)?
            .to_string();
        let event_type: WebhookEventType = serde_json::from_value(raw["type"].clone())
            .map_err(|e| WebhookError::ParseError(e.to_string()))?;

        let data_val = &raw["data"];
        let obj_val = if data_val["object"].is_object() {
            &data_val["object"]
        } else {
            data_val
        };

        // A lifecycle payload is not message-shaped, so this decode is expected
        // to fail for those. Failing the whole parse there — which is what this
        // used to do, with "missing field `id`" — made every RCS, WhatsApp,
        // voice, 10DLC, number and porting webhook unreadable.
        let is_message_event = raw["type"]
            .as_str()
            .map_or(false, |t| t.starts_with("message."));
        let msg_data: Option<WebhookMessageData> = if !is_message_event {
            None
        } else {
            match serde_json::from_value::<WebhookMessageData>(obj_val.clone()) {
                Ok(mut d) => {
                    if d.id.is_empty() {
                        if let Some(mid) = obj_val["message_id"].as_str() {
                            d.id = mid.to_string();
                        }
                    }
                    Some(d)
                }
                Err(_) => None,
            }
        };

        let created = if !raw["created"].is_null() {
            raw["created"].clone()
        } else {
            raw["created_at"].clone()
        };

        Ok(WebhookEvent {
            id,
            event_type,
            data: msg_data,
            object: obj_val.clone(),
            created,
            api_version: raw["api_version"].as_str().unwrap_or("2024-01").to_string(),
            livemode: raw["livemode"].as_bool().unwrap_or(false),
        })
    }

    /// Generate a webhook signature for testing purposes.
    /// Pass `None` for timestamp to skip timestamp in signature.
    pub fn generate_signature(payload: &str, secret: &str, timestamp: Option<&str>) -> String {
        let signed_payload = match timestamp {
            Some(ts) if !ts.is_empty() => format!("{}.{}", ts, payload),
            _ => payload.to_string(),
        };

        let mut mac =
            HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
        mac.update(signed_payload.as_bytes());
        let result = mac.finalize();
        format!("sha256={}", hex::encode(result.into_bytes()))
    }
}

/// Constant-time string comparison to prevent timing attacks
fn constant_time_compare(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }

    let mut result = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        result |= x ^ y;
    }
    result == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verify_signature_with_timestamp() {
        let payload = r#"{"id":"evt_123","type":"message.delivered"}"#;
        let secret = "test_secret";
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();
        let signature = Webhooks::generate_signature(payload, secret, Some(&ts));

        assert!(Webhooks::verify_signature(
            payload,
            &signature,
            secret,
            Some(&ts)
        ));
        assert!(!Webhooks::verify_signature(
            payload,
            "invalid",
            secret,
            Some(&ts)
        ));
    }

    #[test]
    fn test_verify_signature_without_timestamp() {
        let payload = r#"{"id":"evt_123","type":"message.delivered"}"#;
        let secret = "test_secret";
        let signature = Webhooks::generate_signature(payload, secret, None);

        assert!(Webhooks::verify_signature(
            payload, &signature, secret, None
        ));
    }

    #[test]
    fn test_generate_signature() {
        let payload = "test";
        let secret = "secret";
        let signature = Webhooks::generate_signature(payload, secret, None);

        assert!(signature.starts_with("sha256="));
        assert_eq!(signature.len(), 71); // "sha256=" + 64 hex chars
    }

    #[test]
    fn deserialises_rcs_and_lifecycle_event_types() {
        let rcs: WebhookEventType = serde_json::from_str("\"rcs_agent.live\"").unwrap();
        assert_eq!(rcs, WebhookEventType::RcsAgentLive);
        let wa: WebhookEventType = serde_json::from_str("\"whatsapp_template.paused\"").unwrap();
        assert_eq!(wa, WebhookEventType::WhatsappTemplatePaused);
        let call: WebhookEventType = serde_json::from_str("\"call.recording.ready\"").unwrap();
        assert_eq!(call, WebhookEventType::CallRecordingReady);
        let scheduled: WebhookEventType = serde_json::from_str("\"call.scheduled\"").unwrap();
        assert_eq!(scheduled, WebhookEventType::CallScheduled);
        let cancelled: WebhookEventType =
            serde_json::from_str("\"call.schedule_cancelled\"").unwrap();
        assert_eq!(cancelled, WebhookEventType::CallScheduleCancelled);
    }

    #[test]
    fn unknown_event_type_falls_back_instead_of_failing() {
        let ev: WebhookEventType = serde_json::from_str("\"something.invented_later\"").unwrap();
        assert_eq!(
            ev,
            WebhookEventType::Unknown("something.invented_later".to_string())
        );
    }

    #[test]
    fn known_event_type_round_trips() {
        let ev = WebhookEventType::MessageDelivered;
        assert_eq!(serde_json::to_string(&ev).unwrap(), "\"message.delivered\"");
    }

    #[derive(serde::Deserialize)]
    struct AgentLive {
        agent_id: String,
        name: String,
        stage: String,
    }

    #[test]
    fn a_read_receipt_keeps_its_typed_status() {
        let payload = r#"{"id":"evt_r","type":"message.read","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"msg_1","to":"+15555550100","from":"+15555550199","status":"read","segments":1,"credits_used":2}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");

        let data = event.data.expect("a read receipt is a message event");
        assert_eq!(data.status, WebhookMessageStatus::Read);
    }

    #[test]
    fn an_unknown_message_status_does_not_drop_the_message_view() {
        let payload = r#"{"id":"evt_s","type":"message.delivered","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"msg_1","to":"+15555550100","from":"+15555550199","status":"scheduled","segments":1,"credits_used":2}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");

        let data = event.data.expect("a real message must keep its typed view");
        assert_eq!(data.id, "msg_1");
        assert_eq!(
            data.status,
            WebhookMessageStatus::Unknown("scheduled".to_string())
        );
    }

    // Regression: this used to return ParseError("missing field `id`"), so every
    // RCS, WhatsApp, voice, 10DLC, number and porting webhook was unreadable.
    #[test]
    fn parses_a_lifecycle_event_and_exposes_its_object() {
        let payload = r#"{"id":"evt_1","type":"rcs_agent.live","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"agent_id":"agt_1","name":"Acme Support","stage":"live","organization_id":"org_1"}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");

        assert_eq!(event.event_type, WebhookEventType::RcsAgentLive);
        assert!(
            event.data.is_none(),
            "a lifecycle event has no message view"
        );

        let agent: AgentLive = event.object_as().expect("object_as");
        assert_eq!(agent.agent_id, "agt_1");
        assert_eq!(agent.name, "Acme Support");
        assert_eq!(agent.stage, "live");
    }

    #[test]
    fn still_parses_a_message_event() {
        let payload = r#"{"id":"evt_2","type":"message.delivered","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"msg_1","to":"+15551234567","from":"+15559876543","status":"delivered","segments":1,"credits_used":2}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");

        let data = event.data.expect("message events keep the message view");
        assert_eq!(data.id, "msg_1");
        assert_eq!(data.to, "+15551234567");
        // The raw object is populated for message events too.
        assert_eq!(event.object["id"], "msg_1");
    }

    #[test]
    fn an_unknown_event_type_still_parses() {
        let payload = r#"{"id":"evt_3","type":"something.invented_later","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"foo":"bar"}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");
        assert_eq!(
            event.event_type,
            WebhookEventType::Unknown("something.invented_later".to_string())
        );
        assert_eq!(event.object["foo"], "bar");
    }

    // Call events are the only ones with a legitimately null `from`/`to` — a
    // browser-to-browser call has no PSTN numbers at either end. A required
    // String message view rejects that, so it is the shape most likely to
    // regress if `data` is ever made non-optional again.
    #[test]
    fn parses_call_events_including_null_numbers() {
        let cases = [
            r#"{"id":"evt_c1","type":"call.completed","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"call_1","object":"call","kind":"pstn","direction":"outbound","status":"completed","from":"+15551234567","to":"+15559876543","duration_secs":42,"credits_charged":8,"hangup_class":"normal","recording_status":"ready"}}}"#,
            r#"{"id":"evt_c2","type":"call.started","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"call_2","object":"call","kind":"browser","direction":"inbound","status":"in_progress","from":null,"to":null,"handled_by":"agent"}}}"#,
            r#"{"id":"evt_c3","type":"call.recording.ready","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"call_3","object":"call","status":"completed","recording_status":"ready","hangup_class":"normal"}}}"#,
        ];
        for payload in cases {
            let sig = Webhooks::generate_signature(payload, "s", None);
            let event = Webhooks::parse_event(payload, &sig, "s", None)
                .unwrap_or_else(|e| panic!("call event should parse: {e:?}"));
            let obj: Value = event.object_as().expect("object_as");
            assert_eq!(obj["object"], "call");
            assert!(event.data.is_none(), "a call event has no message view");
        }
    }

    #[test]
    fn a_call_recording_event_keeps_its_fields() {
        let payload = r#"{"id":"evt_c4","type":"call.recording.ready","api_version":"2024-01","created":1,"livemode":true,"data":{"object":{"id":"call_4","recording_status":"ready","hangup_class":"normal"}}}"#;
        let sig = Webhooks::generate_signature(payload, "s", None);
        let event = Webhooks::parse_event(payload, &sig, "s", None).expect("should parse");
        assert_eq!(event.object["recording_status"], "ready");
        assert_eq!(event.object["hangup_class"], "normal");
    }
}
