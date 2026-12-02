//! Enterprise agent onboarding: add an agent in one request.
//!
//! [`EnterpriseAgentsResource::onboard`] creates the agent's workspace, a
//! hosted opt-in page, a toll-free number (bought, which costs money, unless
//! the workspace already has one), the toll-free verification, and optionally
//! an invitation and an API key. It runs in the background; read progress with
//! [`EnterpriseAgentsResource::get`].
//!
//! Preview: the account needs the feature turned on, or the API answers 403
//! `feature_disabled`.

use serde::{Deserialize, Serialize};

use crate::client::{path_id, Sendly};
use crate::error::{Error, Result};
use crate::models::IdempotentRequestOptions;

/// The business's street address.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentBusinessAddress {
    pub street: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address2: Option<String>,
    pub city: String,
    /// A US state name or its two-letter code.
    pub state: String,
    pub zip: String,
    /// An ISO country code. Defaults to `US`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

impl AgentBusinessAddress {
    pub fn new(
        street: impl Into<String>,
        city: impl Into<String>,
        state: impl Into<String>,
        zip: impl Into<String>,
    ) -> Self {
        Self {
            street: street.into(),
            address2: None,
            city: city.into(),
            state: state.into(),
            zip: zip.into(),
            country: None,
        }
    }

    pub fn address2(mut self, address2: impl Into<String>) -> Self {
        self.address2 = Some(address2.into());
        self
    }

    pub fn country(mut self, country: impl Into<String>) -> Self {
        self.country = Some(country.into());
        self
    }
}

/// Who the carrier network can contact about the verification.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentBusinessContact {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    /// In E.164 format.
    pub phone: String,
}

impl AgentBusinessContact {
    pub fn new(
        first_name: impl Into<String>,
        last_name: impl Into<String>,
        email: impl Into<String>,
        phone: impl Into<String>,
    ) -> Self {
        Self {
            first_name: first_name.into(),
            last_name: last_name.into(),
            email: email.into(),
            phone: phone.into(),
        }
    }
}

/// The agent's business details. They fill the hosted opt-in page and the
/// toll-free verification.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentBusinessDetails {
    pub business_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing_business_as: Option<String>,
    pub website: String,
    pub address: AgentBusinessAddress,
    pub contact: AgentBusinessContact,
    /// For a US business, an EIN as `12-3456789`.
    pub brn: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brn_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brn_country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// Such as `Insurance Services`.
    pub use_case: String,
    pub use_case_summary: String,
    pub sample_messages: String,
    /// Left out, it describes the hosted opt-in page the onboarding creates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opt_in_workflow: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monthly_volume: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_information: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_gated_content: Option<bool>,
}

impl AgentBusinessDetails {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        business_name: impl Into<String>,
        website: impl Into<String>,
        address: AgentBusinessAddress,
        contact: AgentBusinessContact,
        brn: impl Into<String>,
        use_case: impl Into<String>,
        use_case_summary: impl Into<String>,
        sample_messages: impl Into<String>,
    ) -> Self {
        Self {
            business_name: business_name.into(),
            doing_business_as: None,
            website: website.into(),
            address,
            contact,
            brn: brn.into(),
            brn_type: None,
            brn_country: None,
            entity_type: None,
            use_case: use_case.into(),
            use_case_summary: use_case_summary.into(),
            sample_messages: sample_messages.into(),
            opt_in_workflow: None,
            monthly_volume: None,
            additional_information: None,
            age_gated_content: None,
        }
    }

    pub fn doing_business_as(mut self, value: impl Into<String>) -> Self {
        self.doing_business_as = Some(value.into());
        self
    }

    pub fn brn_type(mut self, value: impl Into<String>) -> Self {
        self.brn_type = Some(value.into());
        self
    }

    pub fn brn_country(mut self, value: impl Into<String>) -> Self {
        self.brn_country = Some(value.into());
        self
    }

    pub fn entity_type(mut self, value: impl Into<String>) -> Self {
        self.entity_type = Some(value.into());
        self
    }

    pub fn opt_in_workflow(mut self, value: impl Into<String>) -> Self {
        self.opt_in_workflow = Some(value.into());
        self
    }

    pub fn monthly_volume(mut self, value: impl Into<String>) -> Self {
        self.monthly_volume = Some(value.into());
        self
    }

    pub fn additional_information(mut self, value: impl Into<String>) -> Self {
        self.additional_information = Some(value.into());
        self
    }

    pub fn age_gated_content(mut self, value: bool) -> Self {
        self.age_gated_content = Some(value);
        self
    }
}

/// Invites the agent to their workspace.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentInvite {
    pub email: String,
    /// `admin`, `member` or `viewer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send_email: Option<bool>,
}

impl AgentInvite {
    pub fn new(email: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            role: None,
            send_email: None,
        }
    }

    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = Some(role.into());
        self
    }

    pub fn send_email(mut self, send_email: bool) -> Self {
        self.send_email = Some(send_email);
        self
    }
}

/// Creates an API key for the agent's workspace.
#[derive(Debug, Clone, Default, Serialize)]
#[non_exhaustive]
pub struct AgentApiKeyOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `test` or `live`.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub key_type: Option<String>,
}

impl AgentApiKeyOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn key_type(mut self, key_type: impl Into<String>) -> Self {
        self.key_type = Some(key_type.into());
        self
    }
}

/// The body for [`EnterpriseAgentsResource::onboard`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OnboardAgentRequest {
    /// Your id for the agent. The same id always returns the same onboarding.
    pub external_id: String,
    pub name: String,
    pub business: AgentBusinessDetails,
    /// A number already on the workspace's verification. Left out, a
    /// toll-free number is bought, which costs money.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toll_free_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite: Option<AgentInvite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<AgentApiKeyOptions>,
}

impl OnboardAgentRequest {
    pub fn new(
        external_id: impl Into<String>,
        name: impl Into<String>,
        business: AgentBusinessDetails,
    ) -> Self {
        Self {
            external_id: external_id.into(),
            name: name.into(),
            business,
            toll_free_number: None,
            invite: None,
            api_key: None,
        }
    }

    pub fn toll_free_number(mut self, number: impl Into<String>) -> Self {
        self.toll_free_number = Some(number.into());
        self
    }

    pub fn invite(mut self, invite: AgentInvite) -> Self {
        self.invite = Some(invite);
        self
    }

    pub fn api_key(mut self, api_key: AgentApiKeyOptions) -> Self {
        self.api_key = Some(api_key);
        self
    }
}

/// Why a step failed.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct AgentOnboardingStepError {
    pub code: String,
    pub message: String,
}

/// One step: `workspace`, `opt_in_page`, `phone_number`, `verification`,
/// `invitation` or `api_key`. `status` is `pending`, `running`, `completed`,
/// `skipped` or `failed`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentOnboardingStep {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub error: Option<AgentOnboardingStepError>,
}

/// The API key an onboarding created.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentOnboardingApiKey {
    pub key_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub key_prefix: Option<String>,
    #[serde(default, rename = "type")]
    pub key_type: Option<String>,
    /// The secret. Only on the first read after the `api_key` step completes.
    #[serde(default)]
    pub key: Option<String>,
}

/// The step that stopped a failed onboarding, and why.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct AgentOnboardingError {
    pub step: String,
    pub code: String,
    pub message: String,
}

/// An onboarding's progress. `status` is `queued`, `running`, `completed` or
/// `failed`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AgentOnboarding {
    pub id: String,
    pub external_id: String,
    pub status: String,
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default)]
    pub opt_in_page_url: Option<String>,
    #[serde(default)]
    pub toll_free_number: Option<String>,
    #[serde(default)]
    pub verification_id: Option<String>,
    #[serde(default)]
    pub verification_status: Option<String>,
    #[serde(default)]
    pub invitation_id: Option<String>,
    #[serde(default)]
    pub invite_accept_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<AgentOnboardingApiKey>,
    #[serde(default)]
    pub steps: Vec<AgentOnboardingStep>,
    #[serde(default)]
    pub error: Option<AgentOnboardingError>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub completed_at: Option<String>,
}

/// Adds agents in one request. Reach it through
/// [`EnterpriseResource::agents`](crate::EnterpriseResource::agents).
pub struct EnterpriseAgentsResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseAgentsResource<'a> {
    pub(crate) fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    /// Adds an agent. Sent again with the same `external_id`, it returns the
    /// same onboarding, and restarts it from the failed step when it failed.
    pub async fn onboard(&self, request: OnboardAgentRequest) -> Result<AgentOnboarding> {
        self.onboard_with_options(request, IdempotentRequestOptions::default())
            .await
    }

    /// Same as [`onboard`](Self::onboard), sending your own
    /// `Idempotency-Key`.
    pub async fn onboard_with_options(
        &self,
        request: OnboardAgentRequest,
        options: IdempotentRequestOptions,
    ) -> Result<AgentOnboarding> {
        if request.external_id.trim().is_empty() {
            return Err(Error::validation("externalId is required"));
        }
        if request.name.trim().is_empty() {
            return Err(Error::validation("name is required"));
        }
        let response = self
            .client
            .post_with_idempotency(
                "/enterprise/agents",
                &request,
                options.idempotency_key.as_deref(),
                true,
            )
            .await?;
        Ok(response.json().await?)
    }

    /// Reads an onboarding: each step's status and, for a failed step, the
    /// exact error. The first read after the `api_key` step completes carries
    /// the key's secret in `api_key.key`.
    pub async fn get(&self, onboarding_id: impl AsRef<str>) -> Result<AgentOnboarding> {
        let path = format!("/enterprise/agents/{}", path_id(onboarding_id.as_ref())?);
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }
}
