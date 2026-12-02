//! Voice Calls Resource: place phone calls handled by your AI agents, list
//! and inspect calls, end one early, and fetch recordings.
//!
//! A workspace phone number can take and place phone calls. Over the API a
//! call is placed to a US or Canadian number and answered by one of the
//! workspace's AI agents (created with
//! [`VoiceResource::agents`](crate::VoiceResource::agents) or in the
//! dashboard under Calls → Agents).
//! Reads need the `calls:read` scope and writes `calls:write`; placing,
//! ending or transferring a call also needs a live API key (a test key
//! answers 403 `live_key_required`).
//!
//! Calls are billed per started minute in credits (1 credit = $0.01),
//! prepaid from the workspace balance: an outbound call costs 2 credits/min,
//! plus 8 credits/min while an AI agent is on the line, so an agent-handled
//! outbound call is 10 credits/min. Unanswered calls cost nothing. The
//! `from` number must be voice-enabled and have an emergency address
//! registered before it can place calls; set both up with
//! [`VoiceNumbersResource`](crate::VoiceNumbersResource) or in the dashboard
//! (Calls → Settings).
//!
//! Voice is being enabled workspace by workspace; until it is on for yours,
//! every call route answers 404 `voice_not_enabled`
//! ([`Error::NotFound`](crate::Error::NotFound)). Every `POST` carries an
//! `Idempotency-Key`, generated per call or your own through the
//! `*_with_options` variants.
//!
//! See <https://sendly.live/docs/voice> for the full guide.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::client::{path_id, Sendly};
use crate::error::{Error, Result};
use crate::models::IdempotentRequestOptions;
use crate::voice::VoiceAgentKind;

/// Where a call is in its lifecycle.
///
/// `Scheduled` is waiting for its `scheduled_at`; `Ringing` and `Active` are
/// live; every other known variant is terminal. `Suspended` can appear on an
/// internal (browser-to-browser) call whose media dropped and may recover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallStatus {
    /// Placed with [`CallsResource::schedule`] and waiting for its
    /// `scheduled_at`; nothing has been dialled yet.
    Scheduled,
    /// The far end is being rung; nothing has been charged yet.
    Ringing,
    /// Answered and in progress.
    Active,
    /// Ended after being answered.
    Completed,
    /// Nobody answered before the ring deadline.
    NoAnswer,
    /// The far end was busy.
    Busy,
    /// Cancelled before it was answered (see `hangup_class`).
    Cancelled,
    /// The far end declined the call.
    Declined,
    /// The call could not be set up or was cut short by a failure.
    Failed,
    /// An internal call whose media dropped and may recover.
    Suspended,
    /// A status this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallStatus {
    /// The status as the API spells it (e.g. `"no_answer"`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Ringing => "ringing",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::NoAnswer => "no_answer",
            Self::Busy => "busy",
            Self::Cancelled => "cancelled",
            Self::Declined => "declined",
            Self::Failed => "failed",
            Self::Suspended => "suspended",
            Self::Unknown => "unknown",
        }
    }

    /// `true` while the call is ringing or active.
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Ringing | Self::Active)
    }
}

impl std::fmt::Display for CallStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which way the call went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallDirection {
    /// Someone called one of your numbers.
    Inbound,
    /// Your workspace placed the call.
    Outbound,
    /// A direction this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallDirection {
    /// The direction as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Inbound => "inbound",
            Self::Outbound => "outbound",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What kind of call this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    /// A phone call to or from a phone number.
    Pstn,
    /// A browser-to-browser call between teammates (free, no numbers).
    Internal,
    /// A kind this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallKind {
    /// The kind as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pstn => "pstn",
            Self::Internal => "internal",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which network a call travelled over.
///
/// Also on the `call.started`, `call.completed` and `call.recording.ready`
/// webhook payloads, as the `channel` field of `data.object`: read
/// `event.object["channel"]`, or decode `data.object` with
/// [`WebhookEvent::object_as`](crate::webhooks::WebhookEvent::object_as)
/// into a struct with a `channel: CallChannel` field. An inbound WhatsApp
/// call reads `Phone` until WhatsApp calls are told apart on the inbound
/// line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallChannel {
    /// The phone network.
    Phone,
    /// A WhatsApp call to or from a WhatsApp-connected number.
    #[serde(rename = "whatsapp")]
    WhatsApp,
    /// A browser-to-browser call between teammates.
    Browser,
    /// A channel this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallChannel {
    /// The channel as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::WhatsApp => "whatsapp",
            Self::Browser => "browser",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Who answered (or placed) the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallHandledBy {
    /// One of the workspace's AI agents.
    Agent,
    /// A teammate in the dashboard.
    Dashboard,
    /// A handler this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallHandledBy {
    /// The handler as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Dashboard => "dashboard",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallHandledBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How the call is billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallBilling {
    /// A phone call in progress, charged per started minute.
    Metered,
    /// Ended; `credits_charged` is final.
    Settled,
    /// Never charged (internal calls, or rows from before metering).
    Unbilled,
    /// A billing state this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallBilling {
    /// The billing state as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Metered => "metered",
            Self::Settled => "settled",
            Self::Unbilled => "unbilled",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallBilling {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// State of a call's recording.
///
/// On [`Call::recording_status`] the API sends `null` when there is no
/// recording, so that field is an `Option` and `None` (the variant) never
/// appears there. [`CallRecording::status`] uses the full set, including
/// `None` for a call that has no recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallRecordingStatus {
    /// No recording for this call (recording off, or never answered).
    None,
    /// The call is being recorded.
    Recording,
    /// The recording can be fetched.
    Ready,
    /// Recording failed.
    Failed,
    /// A state this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallRecordingStatus {
    /// The state as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Recording => "recording",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallRecordingStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Who said a transcript line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallTranscriptSpeaker {
    /// The person on the phone.
    Caller,
    /// The AI agent.
    Agent,
    /// A speaker this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallTranscriptSpeaker {
    /// The speaker as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Caller => "caller",
            Self::Agent => "agent",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallTranscriptSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a call's latest transfer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallTransferStatus {
    /// The number is ringing.
    Pending,
    /// The caller was handed over.
    Completed,
    /// The transfer did not go through; the caller is still on the call.
    Failed,
    /// A status this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallTransferStatus {
    /// The status as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallTransferStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a transfer failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallTransferFailureReason {
    /// The number was busy.
    Busy,
    /// Nobody answered.
    NoAnswer,
    /// The call was declined.
    Declined,
    /// The number couldn't be reached.
    Unavailable,
    /// No definite answer came back. Also any reason this SDK version
    /// doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallTransferFailureReason {
    /// The reason as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Busy => "busy",
            Self::NoAnswer => "no_answer",
            Self::Declined => "declined",
            Self::Unavailable => "unavailable",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallTransferFailureReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What happened to a call the number forwarded, from [`Call::forwarding`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallForwarding {
    /// The phone it rang (E.164).
    pub to: String,
    /// `ringing`, `answered`, `no_answer`, `busy`, `failed`,
    /// `caller_hung_up` or `skipped`.
    pub outcome: String,
    /// True when the caller left a voicemail.
    #[serde(default)]
    pub voicemail_taken: bool,
    /// The text sent to the missed caller, `None` when none was tried.
    #[serde(default)]
    pub missed_call_text: Option<CallForwardingMissedCallText>,
    /// The forwarded phone's final SIP code when it did not answer.
    #[serde(default)]
    pub sip_code: Option<i32>,
}

/// What happened to a missed-call text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallForwardingMissedCallText {
    /// `sent`, `skipped` or `failed`.
    pub status: String,
    /// Why it was skipped or failed, such as `opted_out`.
    #[serde(default)]
    pub reason: Option<String>,
    /// The text's message id, `None` when none was created.
    #[serde(default)]
    pub message_id: Option<String>,
}

/// A call's AI notes (preview), from [`CallsResource::summary`] and
/// [`Call::summary`].
///
/// `status` is `"none"`, `"pending"`, `"ready"`, `"failed"` or `"skipped"`;
/// the text fields are set only when it is `"ready"`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallSummary {
    /// Always `"call_summary"`.
    #[serde(default)]
    pub object: String,
    /// The call the notes belong to.
    pub call_id: String,
    /// Where the notes are: `"none"`, `"pending"`, `"ready"`, `"failed"`
    /// or `"skipped"`.
    pub status: String,
    /// A few sentences on what happened.
    #[serde(default)]
    pub summary: Option<String>,
    /// What the caller wanted.
    #[serde(default)]
    pub caller_intent: Option<String>,
    /// How the call ended up.
    #[serde(default)]
    pub outcome: Option<String>,
    /// What should happen next; empty when nothing.
    #[serde(default)]
    pub next_steps: Vec<String>,
    /// `"positive"`, `"neutral"`, `"negative"` or `"mixed"`.
    #[serde(default)]
    pub sentiment: Option<String>,
    /// When someone should follow up (ISO 8601), if the caller asked.
    #[serde(default)]
    pub follow_up_at: Option<String>,
    /// Why notes could not be written, when `status` is `"failed"` or
    /// `"skipped"`.
    #[serde(default)]
    pub failure_reason: Option<String>,
    /// When the notes were written (ISO 8601).
    #[serde(default)]
    pub completed_at: Option<String>,
}

/// The latest handover to a person on a call (preview), from
/// [`Call::handover`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallHandover {
    /// The person's number (E.164).
    pub to: String,
    /// `"dialing"`, `"connected"` or `"failed"`.
    pub status: String,
    /// Why the agent handed over.
    #[serde(default)]
    pub reason: String,
    /// What the agent told the person before connecting.
    #[serde(default)]
    pub briefing: String,
    /// Why the handover failed, such as `"no_answer"` or `"declined"`.
    #[serde(default)]
    pub failure_reason: Option<String>,
    /// How the person accepted: `"keypad"` or `"speech"`.
    #[serde(default)]
    pub accepted_by: Option<String>,
    /// When the handover started (ISO 8601).
    pub started_at: String,
    /// When the caller was connected (ISO 8601).
    #[serde(default)]
    pub connected_at: Option<String>,
}

/// The latest transfer on a call, from [`Call::transfer`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallTransfer {
    /// The number the caller is transferred to (E.164).
    pub to: String,
    /// Where the transfer stands.
    pub status: CallTransferStatus,
    /// Why it failed; `None` unless `status` is
    /// [`CallTransferStatus::Failed`].
    #[serde(default)]
    pub failure_reason: Option<CallTransferFailureReason>,
}

/// One line of an agent-handled call's transcript.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallTranscriptLine {
    /// Who spoke.
    pub speaker: CallTranscriptSpeaker,
    /// What was said.
    pub text: String,
    /// Milliseconds from the start of the call.
    #[serde(default)]
    pub at_ms: i64,
}

fn default_call_object() -> String {
    "call".to_string()
}

/// A phone call (or a browser-to-browser call between teammates).
///
/// Returned by every method on [`CallsResource`]. `transcript` is only
/// present on [`CallsResource::get`] for agent-handled calls; it is `None`
/// everywhere else.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Call {
    /// Unique call identifier (a UUID).
    pub id: String,
    /// Always `"call"`.
    #[serde(default = "default_call_object")]
    pub object: String,
    /// A phone call or an internal call.
    pub kind: CallKind,
    /// The phone network, WhatsApp or the browser. `None` from an API
    /// version that does not report it.
    #[serde(default)]
    pub channel: Option<CallChannel>,
    /// Inbound or outbound.
    pub direction: CallDirection,
    /// Where the call is in its lifecycle.
    pub status: CallStatus,
    /// Who answered (or placed) it: an AI agent or the team in the dashboard.
    pub handled_by: CallHandledBy,
    /// The AI agent on the call, when `handled_by` is `Agent`.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// The number the call was placed from (E.164). `None` on internal calls.
    #[serde(default, rename = "from")]
    pub from_number: Option<String>,
    /// The number that was called (E.164). `None` on internal calls.
    #[serde(default)]
    pub to: Option<String>,
    /// Display name of the calling side, when known.
    #[serde(default)]
    pub caller_name: Option<String>,
    /// Display name of the called side, when known.
    #[serde(default)]
    pub callee_name: Option<String>,
    /// When the call started ringing (ISO 8601).
    pub started_at: String,
    /// When the call was answered (ISO 8601), or `None` if it never was.
    #[serde(default)]
    pub answered_at: Option<String>,
    /// When the call ended (ISO 8601), or `None` while it is live.
    #[serde(default)]
    pub ended_at: Option<String>,
    /// Answered seconds; `0` until the call has ended.
    #[serde(default)]
    pub duration_secs: i64,
    /// Credits charged so far (final once `billing` is `Settled`).
    #[serde(default)]
    pub credits_charged: i64,
    /// Whether the call is being metered, is settled, or was never charged.
    pub billing: CallBilling,
    /// Why the call ended (e.g. `"normal"`, `"ring_timeout"`,
    /// `"credits_exhausted"`, `"transferred"`), or `None` while it is live.
    /// With your own agent, `"agent_remote_hangup"` means it ended the call
    /// and `"agent_byo_failed"` that it couldn't be reached. A scheduled call
    /// cancelled with [`CallsResource::cancel`] reads
    /// `"schedule_cancelled"`; one that failed a check at its time reads
    /// `"outside_calling_hours"`, `"do_not_call"`, `"insufficient_credits"`,
    /// `"lines_busy"`, `"daily_call_limit"` or `"calls_not_enabled"`, and one
    /// cancelled because the account was suspended, the key that scheduled it
    /// was revoked, its creator left the workspace, or that creator's role or
    /// key no longer allows `calls:write` reads `"account_suspended"`,
    /// `"key_revoked"`, `"member_removed"` or `"permission_removed"`. See the
    /// API reference for the full vocabulary; anything unrecognised is
    /// reported as `"ended"`.
    #[serde(default)]
    pub hangup_class: Option<String>,
    /// How the call ended on the phone network, `None` while live:
    /// `"completed"`, `"busy"`, `"declined"`, `"no_answer"`, `"unavailable"`,
    /// `"invalid_number"`, `"blocked"` (refused by the called party's phone
    /// company, usually as suspected spam), `"rejected"`, `"network_error"`,
    /// `"cancelled"`, `"not_placed"` or `"ended"`. A value added later comes
    /// through as sent.
    #[serde(default)]
    pub end_reason: Option<String>,
    /// The phone network's final response code when an outgoing call was not
    /// answered, such as 486, 480 or 608. `None` while live, once answered, or
    /// when none was received.
    #[serde(default)]
    pub sip_code: Option<i32>,
    /// The kind of agent that answered, `None` when no agent handled the
    /// call. Calls from before agent kinds existed read
    /// [`VoiceAgentKind::Sendly`].
    #[serde(default)]
    pub agent_kind: Option<VoiceAgentKind>,
    /// `true` when your own agent couldn't be reached or dropped, so Sendly
    /// said a short line and transferred the caller or took a message.
    #[serde(default)]
    pub agent_fallback: bool,
    /// The latest transfer, `None` when the call was never transferred.
    #[serde(default)]
    pub transfer: Option<CallTransfer>,
    /// Set only on a call the number forwarded to another phone.
    #[serde(default)]
    pub forwarding: Option<CallForwarding>,
    /// Recording state, or `None` when there is no recording.
    #[serde(default)]
    pub recording_status: Option<CallRecordingStatus>,
    /// The key/value pairs attached on create; empty when none.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// What was said, for agent-handled calls fetched with
    /// [`CallsResource::get`]. `None` on every other read.
    #[serde(default)]
    pub transcript: Option<Vec<CallTranscriptLine>>,
    /// The call's AI notes (preview), on [`CallsResource::get`] once call
    /// summaries are on for the workspace. Calls a person answered have no
    /// transcript, so they get no notes.
    #[serde(default)]
    pub summary: Option<CallSummary>,
    /// The latest handover to a person (preview), on [`CallsResource::get`].
    #[serde(default)]
    pub handover: Option<CallHandover>,
    /// How the person joins a call placed with
    /// [`CallsResource::click_to_call`]; `None` on every other call.
    #[serde(default)]
    pub connect: Option<CallConnect>,
    /// When Sendly rings your phone for a call placed with
    /// [`CallsResource::schedule`] (ISO 8601); present before and after it
    /// rings, `None` on every other call.
    #[serde(default)]
    pub scheduled_at: Option<String>,
}

/// How the person on a click-to-call call joins it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallConnectType {
    /// Join from a browser with the call's join token.
    Browser,
    /// Sendly rings a phone first, then dials the call's number once it
    /// picks up.
    Phone,
    /// A connect type this SDK version doesn't know yet.
    #[serde(other)]
    Unknown,
}

impl CallConnectType {
    /// The connect type as the API spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Phone => "phone",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for CallConnectType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How the person on a click-to-call call joins it, from [`Call::connect`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallConnect {
    /// Browser or phone.
    #[serde(rename = "type")]
    pub connect_type: CallConnectType,
    /// The phone Sendly rang first (E.164); `None` for a browser call.
    #[serde(default)]
    pub number: Option<String>,
    /// When that phone picked up (ISO 8601); `None` until then, and always
    /// for a browser call.
    #[serde(default)]
    pub answered_at: Option<String>,
}

/// What a browser needs to join a call placed with
/// [`CallConnectTarget::browser`], from [`HumanCall::join`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallJoin {
    /// A signed token that lets one browser join this call only.
    pub token: String,
    /// Where the Sendly calling client connects.
    pub url: String,
    /// When the token stops working (ISO 8601), ten minutes after it was
    /// issued.
    pub expires_at: String,
}

/// A call placed with [`CallsResource::click_to_call`], as that method and
/// [`CallsResource::join_token`] return it. Derefs to [`Call`].
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct HumanCall {
    /// The call.
    #[serde(flatten)]
    pub call: Call,
    /// What a browser needs to join the call; `None` when the connect type
    /// is phone.
    #[serde(default)]
    pub join: Option<CallJoin>,
}

impl std::ops::Deref for HumanCall {
    type Target = Call;

    fn deref(&self) -> &Call {
        &self.call
    }
}

impl Call {
    /// `true` while the call is ringing or active.
    pub fn is_live(&self) -> bool {
        self.status.is_live()
    }

    /// `true` once the call has reached a terminal status. `false` for
    /// `suspended` (media may recover) and for `Unknown` (a status this
    /// version doesn't recognise is not known to be terminal).
    pub fn is_ended(&self) -> bool {
        matches!(
            self.status,
            CallStatus::Completed
                | CallStatus::NoAnswer
                | CallStatus::Busy
                | CallStatus::Cancelled
                | CallStatus::Declined
                | CallStatus::Failed
        )
    }
}

/// Page metadata returned by [`CallsResource::list`].
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallPagination {
    /// Calls matching the filters, across all pages.
    #[serde(default)]
    pub total: i64,
    /// Page size that was applied.
    #[serde(default)]
    pub limit: i64,
    /// Offset that was applied.
    #[serde(default)]
    pub offset: i64,
    /// Whether another page follows.
    #[serde(default)]
    pub has_more: bool,
}

/// One page of calls, newest first.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct CallListResponse {
    /// The calls on this page.
    #[serde(default)]
    pub data: Vec<Call>,
    /// Page metadata.
    #[serde(default)]
    pub pagination: CallPagination,
}

/// A call's recording, from [`CallsResource::recording`].
///
/// `url`, `expires_at` and `content_type` are `Some` only when `status` is
/// [`CallRecordingStatus::Ready`]. The URL is signed and valid for five
/// minutes from the moment of the request. Recordings are Ogg/Opus; agent
/// calls are recorded dual-channel, with the agent on the left channel and
/// the other party on the right.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallRecording {
    /// The call this recording belongs to.
    pub call_id: String,
    /// Whether there is a recording and whether it can be fetched yet.
    pub status: CallRecordingStatus,
    /// Signed download URL, valid until `expires_at`.
    #[serde(default)]
    pub url: Option<String>,
    /// When `url` stops working (ISO 8601).
    #[serde(default)]
    pub expires_at: Option<String>,
    /// `"audio/ogg"` when ready.
    #[serde(default)]
    pub content_type: Option<String>,
}

/// The kind of consent the person being called gave, for [`CallConsent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CallConsentType {
    /// Written consent, which telemarketing calls with an artificial voice need.
    PriorExpressWritten,
    /// Consent that was not written, enough for calls that are not telemarketing.
    PriorExpress,
}

/// Your attestation that the person agreed to be called by an AI agent.
/// Stored with the call; the API cannot check it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CallConsent {
    /// The kind of consent.
    #[serde(rename = "type")]
    pub consent_type: CallConsentType,
    /// When the consent was given, as an ISO 8601 timestamp. Not in the future.
    pub captured_at: String,
    /// Where or how the consent was captured, such as a form URL or a CRM
    /// record id (up to 500 characters).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl CallConsent {
    /// Creates a consent attestation of `consent_type`, captured at `captured_at`.
    pub fn new(consent_type: CallConsentType, captured_at: impl Into<String>) -> Self {
        Self {
            consent_type,
            captured_at: captured_at.into(),
            source: None,
        }
    }

    /// Sets where or how the consent was captured.
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

/// How you join a call placed with [`CallsResource::click_to_call`].
///
/// Construct with [`CallConnectTarget::browser`] or
/// [`CallConnectTarget::phone`].
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct CallConnectTarget {
    /// Browser or phone.
    #[serde(rename = "type")]
    pub connect_type: CallConnectType,
    /// The phone to ring first (E.164), for a phone connect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Shown as the caller (1-100 characters).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl CallConnectTarget {
    /// Join from a browser; the call comes back with a join token.
    pub fn browser() -> Self {
        Self {
            connect_type: CallConnectType::Browser,
            number: None,
            name: None,
        }
    }

    /// Have Sendly ring `number` first and dial the call's number once it
    /// picks up: a US or Canadian number (E.164) that isn't the number
    /// being called, the `from` number or another Sendly number, and isn't
    /// on the do-not-call list.
    pub fn phone(number: impl Into<String>) -> Self {
        Self {
            connect_type: CallConnectType::Phone,
            number: Some(number.into()),
            name: None,
        }
    }

    /// Sets the name shown as the caller.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Request to place a call that a person takes instead of an AI agent.
///
/// Construct with [`ClickToCallRequest::new`] and the builder methods.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ClickToCallRequest {
    /// Number to call, E.164 (US or Canada).
    pub to: String,
    /// How you join the call.
    pub connect: CallConnectTarget,
    /// A local voice-enabled number in your workspace to call from.
    #[serde(rename = "from", skip_serializing_if = "Option::is_none")]
    pub from_number: Option<String>,
    /// Record the call, or not; `None` uses the workspace setting. Nothing
    /// announces the recording, so tell the other person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<bool>,
    /// Longest the call may run once answered, 60-3600 seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_duration_secs: Option<u32>,
    /// Optional consent attestation, stored with the call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consent: Option<CallConsent>,
    /// Up to 20 string pairs stored on the call, as on [`CreateCallRequest`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

impl ClickToCallRequest {
    /// Creates a request to call `to`, joined as `connect` says.
    pub fn new(to: impl Into<String>, connect: CallConnectTarget) -> Self {
        Self {
            to: to.into(),
            connect,
            from_number: None,
            record: None,
            max_duration_secs: None,
            consent: None,
            metadata: None,
        }
    }

    /// Sets the number to call from.
    pub fn from_number(mut self, from_number: impl Into<String>) -> Self {
        self.from_number = Some(from_number.into());
        self
    }

    /// Records the call, or not.
    pub fn record(mut self, record: bool) -> Self {
        self.record = Some(record);
        self
    }

    /// Sets the longest the call may run once answered (60-3600 seconds).
    pub fn max_duration_secs(mut self, secs: u32) -> Self {
        self.max_duration_secs = Some(secs);
        self
    }

    /// Attaches a consent attestation.
    pub fn consent(mut self, consent: CallConsent) -> Self {
        self.consent = Some(consent);
        self
    }

    /// Replaces the metadata.
    pub fn metadata(mut self, metadata: HashMap<String, String>) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Adds one metadata pair.
    pub fn metadata_entry(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata
            .get_or_insert_with(HashMap::new)
            .insert(key.into(), value.into());
        self
    }
}

/// Request to schedule a call that rings your phone first, at a time you
/// choose.
///
/// Construct with [`ScheduleCallRequest::new`] and the builder methods.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ScheduleCallRequest {
    /// Number to call, E.164 (US or Canada).
    pub to: String,
    /// Your own phone, rung first at `scheduled_at`; must be
    /// [`CallConnectTarget::phone`].
    pub connect: CallConnectTarget,
    /// When to ring your phone (ISO 8601 with a time zone), 2 minutes to 30
    /// days ahead. Both numbers must be inside calling hours then.
    pub scheduled_at: String,
    /// Text your phone a reminder from the `from` number when it doesn't
    /// pick up at the scheduled time; `None` leaves it off. Sent only when
    /// that number can text yours, and charged like any SMS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind_by_sms: Option<bool>,
    /// A local voice-enabled number in your workspace to call from.
    #[serde(rename = "from", skip_serializing_if = "Option::is_none")]
    pub from_number: Option<String>,
    /// Record the call, or not; `None` uses the workspace setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<bool>,
    /// Longest the call may run once answered, 60-3600 seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_duration_secs: Option<u32>,
    /// Optional consent attestation, stored with the call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consent: Option<CallConsent>,
    /// Up to 20 string pairs stored on the call, as on [`CreateCallRequest`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

impl ScheduleCallRequest {
    /// Creates a request to call `to` at `scheduled_at`, ringing `connect`
    /// (a [`CallConnectTarget::phone`]) first.
    pub fn new(
        to: impl Into<String>,
        connect: CallConnectTarget,
        scheduled_at: impl Into<String>,
    ) -> Self {
        Self {
            to: to.into(),
            connect,
            scheduled_at: scheduled_at.into(),
            remind_by_sms: None,
            from_number: None,
            record: None,
            max_duration_secs: None,
            consent: None,
            metadata: None,
        }
    }

    /// Texts your phone a reminder when it doesn't pick up, or not.
    pub fn remind_by_sms(mut self, remind: bool) -> Self {
        self.remind_by_sms = Some(remind);
        self
    }

    /// Sets the number to call from.
    pub fn from_number(mut self, from_number: impl Into<String>) -> Self {
        self.from_number = Some(from_number.into());
        self
    }

    /// Records the call, or not.
    pub fn record(mut self, record: bool) -> Self {
        self.record = Some(record);
        self
    }

    /// Sets the longest the call may run once answered (60-3600 seconds).
    pub fn max_duration_secs(mut self, secs: u32) -> Self {
        self.max_duration_secs = Some(secs);
        self
    }

    /// Attaches a consent attestation.
    pub fn consent(mut self, consent: CallConsent) -> Self {
        self.consent = Some(consent);
        self
    }

    /// Replaces the metadata.
    pub fn metadata(mut self, metadata: HashMap<String, String>) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Adds one metadata pair.
    pub fn metadata_entry(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata
            .get_or_insert_with(HashMap::new)
            .insert(key.into(), value.into());
        self
    }
}

/// Request to place a call handled by an AI agent.
///
/// Construct with [`CreateCallRequest::new`] and the builder methods. This
/// type is `#[non_exhaustive]`, so external crates must use the constructor
/// rather than a struct literal.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CreateCallRequest {
    /// Number to call, E.164 (US or Canada).
    pub to: String,
    /// The AI agent that talks on the call.
    pub agent_id: String,
    /// Your attestation that the person agreed to be called. Required,
    /// because an AI agent (Sendly's or your own) handles every call placed
    /// over the API; set it with [`CreateCallRequest::consent`]. A call
    /// without it is refused with `consent_required` (400).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consent: Option<CallConsent>,
    /// A voice-enabled number in your workspace to call from. Required when
    /// the workspace has more than one voice-enabled number.
    #[serde(rename = "from", skip_serializing_if = "Option::is_none")]
    pub from_number: Option<String>,
    /// Extra instructions for this call only (up to 2000 characters).
    /// Appended to the agent's instructions; not echoed back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Up to 20 string pairs stored on the call and echoed on every read
    /// and `call.*` webhook. Keys are 1-40 characters matching
    /// `[A-Za-z0-9_.:-]`; values up to 500 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

impl CreateCallRequest {
    /// Creates a request to call `to` with the agent `agent_id`.
    pub fn new(to: impl Into<String>, agent_id: impl Into<String>) -> Self {
        Self {
            to: to.into(),
            agent_id: agent_id.into(),
            consent: None,
            from_number: None,
            context: None,
            metadata: None,
        }
    }

    /// Sets the consent attestation. Required.
    pub fn consent(mut self, consent: CallConsent) -> Self {
        self.consent = Some(consent);
        self
    }

    /// Sets the number to call from.
    pub fn from_number(mut self, from_number: impl Into<String>) -> Self {
        self.from_number = Some(from_number.into());
        self
    }

    /// Sets extra instructions for this call only.
    pub fn context(mut self, context: impl Into<String>) -> Self {
        self.context = Some(context.into());
        self
    }

    /// Replaces the metadata map.
    pub fn metadata(mut self, metadata: HashMap<String, String>) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Adds one metadata pair.
    pub fn metadata_entry(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata
            .get_or_insert_with(HashMap::new)
            .insert(key.into(), value.into());
        self
    }
}

/// Request to transfer a call, for [`CallsResource::transfer`].
///
/// [`TransferCallRequest::new`] sends an empty body, which transfers the
/// caller to the agent's transfer number
/// ([`VoiceAgentTools::transfer_to`](crate::VoiceAgentTools::transfer_to)).
/// This type is `#[non_exhaustive]`, so external crates must use the
/// constructor rather than a struct literal.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TransferCallRequest {
    /// The number to hand the caller to (E.164): a US or Canadian number
    /// that is not premium-rate, not the number the caller dialled and not
    /// a number the agent answers. Any number other than the agent's
    /// transfer number needs calling out switched on for the workspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl TransferCallRequest {
    /// Creates a request that transfers to the agent's transfer number.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the number to transfer the caller to.
    pub fn to(mut self, to: impl Into<String>) -> Self {
        self.to = Some(to.into());
        self
    }
}

/// Filters and paging for [`CallsResource::list`].
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ListCallsOptions {
    /// Page size (default 50, max 100).
    pub limit: Option<u32>,
    /// Calls to skip.
    pub offset: Option<u32>,
    /// Only calls in this status.
    pub status: Option<CallStatus>,
    /// Only inbound or only outbound calls.
    pub direction: Option<CallDirection>,
    /// Only phone calls or only internal calls.
    pub kind: Option<CallKind>,
    /// Only calls handled by this agent.
    pub agent_id: Option<String>,
    /// Only calls answered by this kind of agent. Calls from before agent
    /// kinds existed count as [`VoiceAgentKind::Sendly`].
    pub agent_kind: Option<VoiceAgentKind>,
    /// Only calls to this number (E.164, exact match).
    pub to: Option<String>,
    /// Only calls from this number (E.164, exact match).
    pub from_number: Option<String>,
}

impl ListCallsOptions {
    /// Creates new default options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the page size (clamped to 100).
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit.min(100));
        self
    }

    /// Sets the offset.
    pub fn offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Filters by status.
    pub fn status(mut self, status: CallStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Filters by direction.
    pub fn direction(mut self, direction: CallDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Filters by kind.
    pub fn kind(mut self, kind: CallKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Filters by the agent that handled the call.
    pub fn agent_id(mut self, agent_id: impl Into<String>) -> Self {
        self.agent_id = Some(agent_id.into());
        self
    }

    /// Filters by the kind of agent that answered.
    pub fn agent_kind(mut self, agent_kind: VoiceAgentKind) -> Self {
        self.agent_kind = Some(agent_kind);
        self
    }

    /// Filters by the called number.
    pub fn to(mut self, to: impl Into<String>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// Filters by the calling number.
    pub fn from_number(mut self, from_number: impl Into<String>) -> Self {
        self.from_number = Some(from_number.into());
        self
    }

    pub(crate) fn to_query_params(&self) -> Vec<(String, String)> {
        let mut params = Vec::new();

        if let Some(limit) = self.limit {
            params.push(("limit".to_string(), limit.to_string()));
        }
        if let Some(offset) = self.offset {
            params.push(("offset".to_string(), offset.to_string()));
        }
        if let Some(status) = self.status {
            params.push(("status".to_string(), status.as_str().to_string()));
        }
        if let Some(direction) = self.direction {
            params.push(("direction".to_string(), direction.as_str().to_string()));
        }
        if let Some(kind) = self.kind {
            params.push(("kind".to_string(), kind.as_str().to_string()));
        }
        if let Some(ref agent_id) = self.agent_id {
            params.push(("agentId".to_string(), agent_id.clone()));
        }
        if let Some(agent_kind) = self.agent_kind {
            params.push(("agentKind".to_string(), agent_kind.as_str().to_string()));
        }
        if let Some(ref to) = self.to {
            params.push(("to".to_string(), to.clone()));
        }
        if let Some(ref from_number) = self.from_number {
            params.push(("from".to_string(), from_number.clone()));
        }

        params
    }
}

/// Calls resource: phone calls handled by your AI agents.
///
/// Place a call ([`create`](Self::create)), follow it
/// ([`list`](Self::list), [`get`](Self::get)), end it early
/// ([`hangup`](Self::hangup)), hand the caller to a person
/// ([`transfer`](Self::transfer)) and fetch the recording
/// ([`recording`](Self::recording)). Configuration (switching voice on for
/// a number, choosing how it answers, registering an emergency address,
/// creating agents) lives on [`VoiceResource`](crate::VoiceResource); use
/// [`VoiceNumbersResource::list`](crate::VoiceNumbersResource::list) and
/// read `voice_enabled` / `voice_mode` to find a number to call from.
///
/// Refusals arrive as [`Error`] variants: 402 `insufficient_credits` is
/// [`Error::InsufficientCredits`], 404s (`voice_not_enabled`,
/// `call_not_found`, `agent_not_found`, `number_not_found`) are
/// [`Error::NotFound`], 400s (`agent_required`, `invalid_number`,
/// `invalid_metadata`, `from_number_required`, `from_number_not_supported`,
/// `destination_not_supported`, `transfer_to_required`) are
/// [`Error::Validation`], 429s are [`Error::RateLimit`], and everything
/// else (403 `live_key_required` / `outbound_not_enabled`, 409
/// `agent_disabled` / `agent_kind_unsupported` / `no_voice_number` /
/// `lines_busy` / `call_not_active` / `call_not_transferable` /
/// `transfer_in_progress`, 428 `e911_required`, 503 `voice_unavailable`) is
/// [`Error::Api`] with `code` set.
#[derive(Debug, Clone)]
pub struct CallsResource<'a> {
    client: &'a Sendly,
}

impl<'a> CallsResource<'a> {
    pub(crate) fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    /// Places a call that one of your AI agents handles. Requires the
    /// `calls:write` scope and a live API key.
    ///
    /// Returns the call while it is still `Ringing`; poll
    /// [`get`](Self::get) or subscribe to the `call.started` /
    /// `call.completed` webhooks to follow it. Needs at least one minute of
    /// credit at the agent-outbound rate (10 credits) up front
    /// ([`Error::InsufficientCredits`] otherwise) and a `from` number with
    /// an emergency address registered (428 `e911_required` otherwise). A
    /// `sip` or `websocket` agent answers incoming calls only (409
    /// `agent_kind_unsupported`); a `custom_llm` agent can place calls.
    ///
    /// # Arguments
    ///
    /// * `request` - Who to call and which agent talks (see [`CreateCallRequest`])
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallConsent, CallConsentType, CreateCallRequest, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client
    ///     .calls()
    ///     .create(
    ///         CreateCallRequest::new("+15555550123", "3c4d5e6f-7081-4293-a4b5-c6d7e8f90a1b")
    ///             .consent(
    ///                 CallConsent::new(CallConsentType::PriorExpressWritten, "2026-11-02T15:04:05Z")
    ///                     .source("Booking form"),
    ///             )
    ///             .from_number("+15555550188")
    ///             .context("You are calling Jordan to confirm the 3pm appointment on Tuesday.")
    ///             .metadata_entry("crmId", "lead_8812"),
    ///     )
    ///     .await?;
    /// println!("{} {}", call.id, call.status); // ... ringing
    /// # Ok(())
    /// # }
    /// ```
    pub async fn create(&self, request: CreateCallRequest) -> Result<Call> {
        self.create_with_options(request, IdempotentRequestOptions::new())
            .await
    }

    /// [`create`](Self::create) with per-call options (e.g. your own
    /// idempotency key, so a retried request never places a second call).
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallConsent, CallConsentType, CreateCallRequest, IdempotentRequestOptions, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client
    ///     .calls()
    ///     .create_with_options(
    ///         CreateCallRequest::new("+15555550123", "3c4d5e6f-7081-4293-a4b5-c6d7e8f90a1b")
    ///             .consent(CallConsent::new(CallConsentType::PriorExpress, "2026-11-02T15:04:05Z")),
    ///         IdempotentRequestOptions::new().idempotency_key("call-lead_8812-2026-09-12"),
    ///     )
    ///     .await?;
    /// println!("{}", call.id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn create_with_options(
        &self,
        request: CreateCallRequest,
        options: IdempotentRequestOptions,
    ) -> Result<Call> {
        if request.to.trim().is_empty() {
            return Err(Error::validation("to is required"));
        }
        if request.agent_id.trim().is_empty() {
            return Err(Error::validation("agentId is required"));
        }
        match &request.consent {
            Some(consent) if !consent.captured_at.trim().is_empty() => {}
            _ => {
                return Err(Error::validation(
                    "consent with type and capturedAt is required",
                ))
            }
        }

        let response = self
            .client
            .post_with_idempotency("/calls", &request, options.idempotency_key.as_deref(), true)
            .await?;
        Ok(response.json().await?)
    }

    /// Places a call that a person takes instead of an AI agent. Requires
    /// the `calls:write` scope, a live API key and click-to-call switched
    /// on for the workspace (404 `human_calls_not_enabled`,
    /// [`Error::NotFound`], until it is).
    ///
    /// With [`CallConnectTarget::browser`] the call comes back with
    /// [`HumanCall::join`], a ten-minute token for the Sendly calling client
    /// in your own web app. With [`CallConnectTarget::phone`] Sendly rings
    /// that phone first and dials `to` once it picks up. The same calling
    /// hours (8am to 9pm in the recipient's local time, 422
    /// `outside_calling_hours`), do-not-call list (409 `do_not_call`),
    /// lines and daily minutes apply as for any call, and it is charged at
    /// the phone call rate.
    /// Ringing your phone first uses two lines, so that call costs twice
    /// the rate from the moment the lead answers, and counts as two lines
    /// and twice its minutes toward the daily limit.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallConnectTarget, ClickToCallRequest, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client
    ///     .calls()
    ///     .click_to_call(
    ///         ClickToCallRequest::new("+15555550123", CallConnectTarget::browser().name("Dana"))
    ///             .metadata_entry("leadId", "lead_8812"),
    ///     )
    ///     .await?;
    /// if let Some(join) = &call.join {
    ///     println!("{} until {}", join.url, join.expires_at);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn click_to_call(&self, request: ClickToCallRequest) -> Result<HumanCall> {
        self.click_to_call_with_options(request, IdempotentRequestOptions::new())
            .await
    }

    /// [`click_to_call`](Self::click_to_call) with per-call options (e.g.
    /// your own idempotency key).
    pub async fn click_to_call_with_options(
        &self,
        request: ClickToCallRequest,
        options: IdempotentRequestOptions,
    ) -> Result<HumanCall> {
        if request.to.trim().is_empty() {
            return Err(Error::validation("to is required"));
        }
        match request.connect.connect_type {
            CallConnectType::Browser => {}
            CallConnectType::Phone => {
                if !matches!(request.connect.number.as_deref(), Some(n) if !n.trim().is_empty()) {
                    return Err(Error::validation(
                        "connect number is required for a phone connect",
                    ));
                }
            }
            CallConnectType::Unknown => {
                return Err(Error::validation("connect type must be browser or phone"));
            }
        }

        let response = self
            .client
            .post_with_idempotency("/calls", &request, options.idempotency_key.as_deref(), true)
            .await?;
        Ok(response.json().await?)
    }

    /// Schedules a call that rings your phone first, then dials `to` once
    /// you pick up, at `scheduled_at`. Requires the `calls:write` scope, a
    /// live API key and click-to-call switched on for the workspace (404
    /// `human_calls_not_enabled`, [`Error::NotFound`], until it is).
    ///
    /// `scheduled_at` is 2 minutes to 30 days ahead (400 `invalid_request`
    /// otherwise), and both numbers must be inside calling hours (8am to
    /// 9pm local) then (422 `outside_calling_hours`). The call comes back
    /// with [`CallStatus::Scheduled`], `scheduled_at` set and no `join`;
    /// nothing is dialled until then. At that time every check runs again
    /// (calling hours, do-not-call list, credits, lines and daily minutes);
    /// one that fails ends the call `Failed` or `Cancelled` with a
    /// `hangup_class` naming it, and it is not retried. It is also cancelled
    /// if by then the account is suspended, the key that scheduled it was
    /// revoked, its creator left the workspace, or that creator or key lost
    /// permission to place calls. Like any call that rings
    /// your phone first, it uses two lines and costs twice the phone call
    /// rate from the moment `to` answers.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallConnectTarget, ScheduleCallRequest, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client
    ///     .calls()
    ///     .schedule(
    ///         ScheduleCallRequest::new(
    ///             "+15555550123",
    ///             CallConnectTarget::phone("+15555550142"),
    ///             "2026-12-02T15:00:00Z",
    ///         )
    ///         .remind_by_sms(true),
    ///     )
    ///     .await?;
    /// println!("{} {:?}", call.status, call.scheduled_at); // scheduled
    /// # Ok(())
    /// # }
    /// ```
    pub async fn schedule(&self, request: ScheduleCallRequest) -> Result<HumanCall> {
        self.schedule_with_options(request, IdempotentRequestOptions::new())
            .await
    }

    /// [`schedule`](Self::schedule) with per-call options (e.g. your own
    /// idempotency key).
    pub async fn schedule_with_options(
        &self,
        request: ScheduleCallRequest,
        options: IdempotentRequestOptions,
    ) -> Result<HumanCall> {
        if request.to.trim().is_empty() {
            return Err(Error::validation("to is required"));
        }
        if request.connect.connect_type != CallConnectType::Phone
            || !matches!(request.connect.number.as_deref(), Some(n) if !n.trim().is_empty())
        {
            return Err(Error::validation(
                "connect must be a phone connect with a number for a scheduled call",
            ));
        }
        if request.scheduled_at.trim().is_empty() {
            return Err(Error::validation("scheduled_at is required"));
        }

        let response = self
            .client
            .post_with_idempotency("/calls", &request, options.idempotency_key.as_deref(), true)
            .await?;
        Ok(response.json().await?)
    }

    /// Cancels a scheduled call before it rings. It becomes `Cancelled`
    /// with `hangup_class` `"schedule_cancelled"`; cancelling it again
    /// returns it as it is. Answers 404 `call_not_found`
    /// ([`Error::NotFound`]) or 409 `call_not_scheduled` ([`Error::Api`])
    /// once the call has rung or ended. Requires the `calls:write` scope
    /// and a live API key.
    pub async fn cancel(&self, id: &str) -> Result<Call> {
        self.cancel_with_options(id, IdempotentRequestOptions::new())
            .await
    }

    /// [`cancel`](Self::cancel) with per-call options (e.g. your own
    /// idempotency key).
    pub async fn cancel_with_options(
        &self,
        id: &str,
        options: IdempotentRequestOptions,
    ) -> Result<Call> {
        let path = format!("/calls/{}/cancel", encode_call_id(id)?);
        let response = self
            .client
            .post_with_idempotency(
                &path,
                &serde_json::json!({}),
                options.idempotency_key.as_deref(),
                true,
            )
            .await?;
        Ok(response.json().await?)
    }

    /// Moves a scheduled call to `scheduled_at` (ISO 8601 with a time zone,
    /// 2 minutes to 30 days ahead) while it is still `Scheduled`. Answers
    /// 409 `call_not_scheduled` once the call has rung or ended and 422
    /// `outside_calling_hours` when either number is outside calling hours
    /// at the new time. Requires the `calls:write` scope and a live API key.
    pub async fn reschedule(&self, id: &str, scheduled_at: &str) -> Result<Call> {
        self.reschedule_with_options(id, scheduled_at, IdempotentRequestOptions::new())
            .await
    }

    /// [`reschedule`](Self::reschedule) with per-call options (e.g. your
    /// own idempotency key).
    pub async fn reschedule_with_options(
        &self,
        id: &str,
        scheduled_at: &str,
        options: IdempotentRequestOptions,
    ) -> Result<Call> {
        let path = format!("/calls/{}", encode_call_id(id)?);
        if scheduled_at.trim().is_empty() {
            return Err(Error::validation("scheduled_at is required"));
        }
        let response = self
            .client
            .patch_with_idempotency(
                &path,
                &serde_json::json!({ "scheduledAt": scheduled_at }),
                options.idempotency_key.as_deref(),
                true,
            )
            .await?;
        Ok(response.json().await?)
    }

    /// Gets a new join token for a call placed with
    /// [`CallConnectTarget::browser`], for a browser that didn't join before
    /// its token expired. Once a browser has joined, leaving ends the call. Each token lets one browser join this call only
    /// and stops working after ten minutes. Answers 409
    /// `call_not_joinable` or `call_ended` ([`Error::Api`]) otherwise.
    /// Requires the `calls:write` scope and a live API key.
    pub async fn join_token(&self, id: &str) -> Result<HumanCall> {
        let path = format!("/calls/{}/token", encode_call_id(id)?);
        let response = self
            .client
            .post_with_idempotency(&path, &serde_json::json!({}), None, false)
            .await?;
        Ok(response.json().await?)
    }

    /// Lists calls, newest first. Requires the `calls:read` scope.
    ///
    /// Live calls are reconciled before they are returned, so a ring past
    /// its deadline shows as `NoAnswer`.
    ///
    /// # Arguments
    ///
    /// * `options` - Optional filters and paging (see [`ListCallsOptions`])
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallStatus, ListCallsOptions, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let page = client
    ///     .calls()
    ///     .list(Some(ListCallsOptions::new().status(CallStatus::Completed).limit(20)))
    ///     .await?;
    /// for call in &page.data {
    ///     println!("{} {}s {} credits", call.id, call.duration_secs, call.credits_charged);
    /// }
    /// if page.pagination.has_more {
    ///     println!("{} more", page.pagination.total - page.data.len() as i64);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn list(&self, options: Option<ListCallsOptions>) -> Result<CallListResponse> {
        let query = options.map(|o| o.to_query_params()).unwrap_or_default();

        let response = self.client.get("/calls", &query).await?;
        Ok(response.json().await?)
    }

    /// Fetches one call. Requires the `calls:read` scope.
    ///
    /// For agent-handled calls the response carries the `transcript`.
    /// Answers 404 `call_not_found` ([`Error::NotFound`]) when the call is
    /// not in this workspace.
    ///
    /// # Arguments
    ///
    /// * `id` - The call id
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::Sendly;
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client.calls().get("6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f").await?;
    /// println!("{} {:?}", call.status, call.hangup_class);
    /// for line in call.transcript.unwrap_or_default() {
    ///     println!("[{}] {}: {}", line.at_ms, line.speaker, line.text);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get(&self, id: &str) -> Result<Call> {
        let path = format!("/calls/{}", encode_call_id(id)?);
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    /// Ends a call. Requires the `calls:write` scope and a live API key.
    ///
    /// A `Ringing` call becomes `Cancelled` (`hangup_class`
    /// `"caller_cancelled"`); an `Active` call becomes `Completed`
    /// (`"normal"`). A call that has already ended is returned unchanged.
    ///
    /// # Arguments
    ///
    /// * `id` - The call id
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::Sendly;
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client.calls().hangup("6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f").await?;
    /// println!("{}", call.status); // cancelled or completed
    /// # Ok(())
    /// # }
    /// ```
    pub async fn hangup(&self, id: &str) -> Result<Call> {
        self.hangup_with_options(id, IdempotentRequestOptions::new())
            .await
    }

    /// [`hangup`](Self::hangup) with per-call options (e.g. your own
    /// idempotency key).
    pub async fn hangup_with_options(
        &self,
        id: &str,
        options: IdempotentRequestOptions,
    ) -> Result<Call> {
        let path = format!("/calls/{}/hangup", encode_call_id(id)?);
        let response = self
            .client
            .post_with_idempotency(
                &path,
                &serde_json::json!({}),
                options.idempotency_key.as_deref(),
                true,
            )
            .await?;
        Ok(response.json().await?)
    }

    /// Transfers the caller on an incoming phone call to another number,
    /// whatever kind of agent is on the call. Requires the `calls:write`
    /// scope and a live API key.
    ///
    /// Answers at once with the call, its `transfer.status`
    /// [`CallTransferStatus::Pending`]. Follow the outcome with
    /// [`get`](Self::get); once the caller is handed over the call ends
    /// `Completed` with `hangup_class` `"transferred"`. A failed transfer
    /// leaves the caller on the call. Without a `to`, the agent's transfer
    /// number is used (400 `transfer_to_required` when it has none); any
    /// other number needs calling out switched on (403
    /// `outbound_not_enabled`). Also 400 `invalid_request` for a `to` that
    /// isn't allowed, [`Error::InsufficientCredits`] when the workspace has
    /// no credits left, 404 `call_not_found`, 409 `call_not_active`,
    /// `call_not_transferable` (not an incoming phone call) or
    /// `transfer_in_progress`.
    ///
    /// # Arguments
    ///
    /// * `id` - The call id
    /// * `request` - Where to transfer the caller (see [`TransferCallRequest`])
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{Sendly, TransferCallRequest};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let call = client
    ///     .calls()
    ///     .transfer(
    ///         "6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f",
    ///         TransferCallRequest::new().to("+15555550102"),
    ///     )
    ///     .await?;
    /// if let Some(transfer) = &call.transfer {
    ///     println!("{} {}", transfer.to, transfer.status); // ... pending
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn transfer(&self, id: &str, request: TransferCallRequest) -> Result<Call> {
        self.transfer_with_options(id, request, IdempotentRequestOptions::new())
            .await
    }

    /// [`transfer`](Self::transfer) with per-call options (e.g. your own
    /// idempotency key).
    pub async fn transfer_with_options(
        &self,
        id: &str,
        request: TransferCallRequest,
        options: IdempotentRequestOptions,
    ) -> Result<Call> {
        let path = format!("/calls/{}/transfer", encode_call_id(id)?);
        let response = self
            .client
            .post_with_idempotency(&path, &request, options.idempotency_key.as_deref(), true)
            .await?;
        Ok(response.json().await?)
    }

    /// Fetches a call's recording. Requires the `calls:read` scope.
    ///
    /// `url` is `Some` only when `status` is
    /// [`CallRecordingStatus::Ready`]; it is signed and valid for five
    /// minutes (`expires_at`). Download it straight away rather than storing
    /// the URL.
    ///
    /// # Arguments
    ///
    /// * `id` - The call id
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{CallRecordingStatus, Sendly};
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let recording = client.calls().recording("6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f").await?;
    /// if recording.status == CallRecordingStatus::Ready {
    ///     println!("{} until {}", recording.url.unwrap(), recording.expires_at.unwrap());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn recording(&self, id: &str) -> Result<CallRecording> {
        let path = format!("/calls/{}/recording", encode_call_id(id)?);
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    /// Fetches a call's AI notes (preview).
    ///
    /// Notes are written shortly after an answered agent call ends, once
    /// call summaries are on (see [`crate::VoiceCallSummariesResource`]).
    /// Until the preview is on, this returns [`Error::NotFound`] with code
    /// `call_summaries_not_enabled`. Needs the `calls:read` scope.
    ///
    /// ```rust,no_run
    /// use sendly::Sendly;
    ///
    /// # async fn example() -> sendly::Result<()> {
    /// let client = Sendly::new("sk_live_v1_xxx");
    ///
    /// let notes = client.calls().summary("6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f").await?;
    /// if notes.status == "ready" {
    ///     println!("{}", notes.summary.unwrap_or_default());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn summary(&self, id: &str) -> Result<CallSummary> {
        let path = format!("/calls/{}/summary", encode_call_id(id)?);
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }
}

fn encode_call_id(id: &str) -> Result<String> {
    if id.trim().is_empty() {
        return Err(Error::validation("Call id is required"));
    }
    path_id(id)
}
