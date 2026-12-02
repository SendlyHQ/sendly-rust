use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::client::Sendly;
use crate::error::{Error, Result};

/// A component an embed session may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum EmbedComponent {
    /// One contact's thread with a composer. Needs a contact phone.
    #[serde(rename = "conversation")]
    Conversation,
    /// The workspace's SMS conversations.
    #[serde(rename = "inbox")]
    Inbox,
    /// Where the workspace's number verification stands.
    #[serde(rename = "verification-status")]
    VerificationStatus,
    /// Shown disabled until calling from an embed is available.
    #[serde(rename = "call-button")]
    CallButton,
}

impl EmbedComponent {
    /// The wire name, such as `"verification-status"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            EmbedComponent::Conversation => "conversation",
            EmbedComponent::Inbox => "inbox",
            EmbedComponent::VerificationStatus => "verification-status",
            EmbedComponent::CallButton => "call-button",
        }
    }
}

/// How embedded components look. Unset fields keep their defaults: Sendly's
/// accent, `"system"` appearance and `"md"` radius.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EmbedThemeInput {
    /// Accent color as a hex code, such as `#2563eb`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    /// `light`, `dark` or `system`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<String>,
    /// `none`, `sm`, `md`, `lg` or `full`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<String>,
}

impl EmbedThemeInput {
    /// Creates an empty theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the accent color.
    pub fn accent_color(mut self, accent_color: impl Into<String>) -> Self {
        self.accent_color = Some(accent_color.into());
        self
    }

    /// Sets the appearance.
    pub fn appearance(mut self, appearance: impl Into<String>) -> Self {
        self.appearance = Some(appearance.into());
        self
    }

    /// Sets the corner radius.
    pub fn radius(mut self, radius: impl Into<String>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    fn is_empty(&self) -> bool {
        self.accent_color.is_none() && self.appearance.is_none() && self.radius.is_none()
    }
}

/// Request to create an embed session.
///
/// Construct with [`CreateEmbedSessionRequest::new`] and the builder methods.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CreateEmbedSessionRequest {
    /// Components the session may show.
    pub components: Vec<EmbedComponent>,
    /// 1 to 5 https origins (scheme and host only) allowed to frame the
    /// components.
    pub allowed_origins: Vec<String>,
    /// The contact to show, E.164. Required for the conversation component.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_phone: Option<String>,
    /// With an enterprise master key, a workspace the enterprise owns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    /// Minutes until the session expires. 15 by default, 60 at most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_minutes: Option<u32>,
    /// Hide the composer so the components only show messages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// How the components look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<EmbedThemeInput>,
}

impl CreateEmbedSessionRequest {
    /// Creates a request for `components`, framed only by `allowed_origins`.
    pub fn new<I, S>(components: Vec<EmbedComponent>, allowed_origins: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            components,
            allowed_origins: allowed_origins.into_iter().map(Into::into).collect(),
            contact_phone: None,
            workspace_id: None,
            expires_in_minutes: None,
            read_only: None,
            theme: None,
        }
    }

    /// Sets the contact to show.
    pub fn contact_phone(mut self, contact_phone: impl Into<String>) -> Self {
        self.contact_phone = Some(contact_phone.into());
        self
    }

    /// Targets a workspace the enterprise owns (enterprise master keys only).
    pub fn workspace_id(mut self, workspace_id: impl Into<String>) -> Self {
        self.workspace_id = Some(workspace_id.into());
        self
    }

    /// Sets the minutes until the session expires.
    pub fn expires_in_minutes(mut self, minutes: u32) -> Self {
        self.expires_in_minutes = Some(minutes);
        self
    }

    /// Hides the composer.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = Some(read_only);
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: EmbedThemeInput) -> Self {
        self.theme = if theme.is_empty() { None } else { Some(theme) };
        self
    }
}

/// The theme a session resolved.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EmbedTheme {
    /// `None` for the default accent.
    pub accent_color: Option<String>,
    /// `light`, `dark` or `system`.
    pub appearance: String,
    /// `none`, `sm`, `md`, `lg` or `full`.
    pub radius: String,
}

/// A short-lived session for showing Sendly components inside your own app.
/// Hand `token` or a URL from `urls` to the browser, never your API key.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EmbedSession {
    /// Always `"embed_session"`.
    pub object: String,
    /// Session id, prefixed `embs_`.
    pub id: String,
    /// The token the embedded pages use.
    pub token: String,
    /// The workspace the session works in.
    pub workspace_id: String,
    /// Components the session may show.
    pub components: Vec<String>,
    /// Origins allowed to frame the components.
    pub allowed_origins: Vec<String>,
    /// The contact the conversation component shows.
    pub contact_phone: Option<String>,
    /// Whether the composer is hidden.
    pub read_only: bool,
    /// How the components look.
    pub theme: EmbedTheme,
    /// Each component mapped to a ready-to-frame page.
    pub urls: HashMap<String, String>,
    /// Whether the session was created with a test key.
    pub test_mode: bool,
    /// When the session expires (ISO 8601).
    pub expires_at: String,
    /// When the session was created (ISO 8601).
    pub created_at: String,
}

/// Embed resource: short-lived sessions that show Sendly components inside
/// your own app. Needs the `sms:read` and `sms:send` scopes. While embedded
/// components are off for your account, calls fail with
/// [`Error::NotFound`] and the code `embed_not_enabled`.
#[derive(Debug, Clone)]
pub struct EmbedResource<'a> {
    client: &'a Sendly,
}

impl<'a> EmbedResource<'a> {
    pub(crate) fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    /// Creates an embed session.
    pub async fn create_session(&self, request: CreateEmbedSessionRequest) -> Result<EmbedSession> {
        if request.components.is_empty() {
            return Err(Error::validation("At least one component is required"));
        }
        if request.allowed_origins.is_empty() {
            return Err(Error::validation("At least one allowed origin is required"));
        }
        let needs_contact = request.components.contains(&EmbedComponent::Conversation);
        let has_contact = request
            .contact_phone
            .as_deref()
            .map(|p| !p.trim().is_empty())
            .unwrap_or(false);
        if needs_contact && !has_contact {
            return Err(Error::validation(
                "contact_phone is required for the conversation component",
            ));
        }

        let response = self.client.post("/embed/sessions", &request).await?;
        let session: EmbedSession = response.json().await?;
        Ok(session)
    }
}
