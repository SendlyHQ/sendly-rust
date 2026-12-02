use reqwest::{multipart, Client, Method, Response, StatusCode};
use std::time::Duration;

use crate::account_resource::AccountResource;
use crate::business_upgrade::BusinessUpgradeResource;
use crate::calls::CallsResource;
use crate::campaigns::CampaignsResource;
use crate::contacts::ContactsResource;
use crate::conversations::ConversationsResource;
use crate::drafts::DraftsResource;
use crate::embed::EmbedResource;
use crate::enterprise::EnterpriseResource;
use crate::error::{ApiErrorResponse, Error, Result};
use crate::labels::LabelsResource;
use crate::links::LinksResource;
use crate::media::Media;
use crate::messages::Messages;
use crate::numbers::NumbersResource;
use crate::rcs::RcsResource;
use crate::rules::RulesResource;
use crate::short_codes::ShortCodesResource;
use crate::templates::TemplatesResource;
use crate::tendlc::TenDlcResource;
use crate::verify::VerifyResource;
use crate::voice::VoiceResource;
use crate::webhook_resource::WebhooksResource;
use crate::whatsapp::WhatsAppResource;

/// Default API base URL.
pub const DEFAULT_BASE_URL: &str = "https://sendly.live/api/v1";

/// SDK version.
pub const VERSION: &str = "10.0.0";

/// Configuration for the Sendly client.
#[derive(Debug, Clone)]
pub struct SendlyConfig {
    /// API base URL.
    pub base_url: String,
    /// Request timeout.
    pub timeout: Duration,
    /// Maximum retry attempts.
    pub max_retries: u32,
    pub organization_id: Option<String>,
}

impl Default for SendlyConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(30),
            max_retries: 3,
            organization_id: None,
        }
    }
}

impl SendlyConfig {
    /// Creates a new configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the base URL.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Sets the timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the max retries.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = retries;
        self
    }

    pub fn organization_id(mut self, id: impl Into<String>) -> Self {
        self.organization_id = Some(id.into());
        self
    }
}

/// Sendly API client.
#[derive(Debug, Clone)]
pub struct Sendly {
    api_key: String,
    config: SendlyConfig,
    client: Client,
    organization_id: Option<String>,
}

impl Sendly {
    /// Creates a new Sendly client with default configuration.
    ///
    /// # Arguments
    ///
    /// * `api_key` - Your Sendly API key
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::Sendly;
    ///
    /// let client = Sendly::new("sk_live_v1_your_api_key");
    /// ```
    pub fn new(api_key: impl Into<String>) -> Self {
        Self::with_config(api_key, SendlyConfig::default())
    }

    /// Creates a new Sendly client with custom configuration.
    ///
    /// # Arguments
    ///
    /// * `api_key` - Your Sendly API key
    /// * `config` - Client configuration
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use sendly::{Sendly, SendlyConfig};
    /// use std::time::Duration;
    ///
    /// let config = SendlyConfig::new()
    ///     .timeout(Duration::from_secs(60))
    ///     .max_retries(5);
    ///
    /// let client = Sendly::with_config("sk_live_v1_xxx", config);
    /// ```
    pub fn with_config(api_key: impl Into<String>, config: SendlyConfig) -> Self {
        let client = Client::builder()
            .timeout(config.timeout)
            .build()
            .expect("Failed to build HTTP client");

        let organization_id = config
            .organization_id
            .clone()
            .or_else(|| std::env::var("SENDLY_ORG_ID").ok());

        Self {
            api_key: api_key.into(),
            config,
            client,
            organization_id,
        }
    }

    /// Returns the Messages resource.
    pub fn messages(&self) -> Messages {
        Messages::new(self)
    }

    /// Returns the Webhooks resource.
    pub fn webhooks(&self) -> WebhooksResource {
        WebhooksResource::new(self)
    }

    /// Returns the Account resource.
    pub fn account(&self) -> AccountResource {
        AccountResource::new(self)
    }

    /// Returns the Verify resource.
    pub fn verify(&self) -> VerifyResource {
        VerifyResource::new(self)
    }

    /// Returns the Templates resource.
    pub fn templates(&self) -> TemplatesResource {
        TemplatesResource::new(self)
    }

    /// Returns the Campaigns resource.
    pub fn campaigns(&self) -> CampaignsResource {
        CampaignsResource::new(self)
    }

    /// Returns the Contacts resource.
    pub fn contacts(&self) -> ContactsResource {
        ContactsResource::new(self)
    }

    /// Returns the Conversations resource.
    pub fn conversations(&self) -> ConversationsResource {
        ConversationsResource::new(self)
    }

    /// Returns the Labels resource.
    pub fn labels(&self) -> LabelsResource {
        LabelsResource::new(self)
    }

    /// Returns the Rules resource.
    pub fn rules(&self) -> RulesResource {
        RulesResource::new(self)
    }

    /// Returns the Links resource (branded URL shortening).
    pub fn links(&self) -> LinksResource {
        LinksResource::new(self)
    }

    /// Returns the Drafts resource.
    pub fn drafts(&self) -> DraftsResource {
        DraftsResource::new(self)
    }

    /// Returns the Media resource.
    pub fn media(&self) -> Media {
        Media::new(self)
    }

    /// Returns the Numbers resource.
    pub fn numbers(&self) -> NumbersResource {
        NumbersResource::new(self)
    }

    /// Returns the 10DLC resource.
    pub fn ten_dlc(&self) -> TenDlcResource {
        TenDlcResource::new(self)
    }

    /// Returns the Enterprise resource.
    pub fn enterprise(&self) -> EnterpriseResource {
        EnterpriseResource::new(self)
    }

    /// Returns the BusinessUpgrade resource.
    pub fn business_upgrade(&self) -> BusinessUpgradeResource {
        BusinessUpgradeResource::new(self)
    }

    /// Returns the WhatsApp resource.
    pub fn whatsapp(&self) -> WhatsAppResource {
        WhatsAppResource::new(self)
    }

    /// Returns the Short Codes resource (US short code applications).
    pub fn short_codes(&self) -> ShortCodesResource<'_> {
        ShortCodesResource::new(self)
    }

    /// Returns the RCS resource.
    pub fn rcs(&self) -> RcsResource {
        RcsResource::new(self)
    }

    /// Returns the Calls resource (phone calls handled by your AI agents).
    pub fn calls(&self) -> CallsResource {
        CallsResource::new(self)
    }

    /// Returns the Voice resource (voice settings for numbers, AI agents and
    /// voices).
    pub fn voice(&self) -> VoiceResource {
        VoiceResource::new(self)
    }

    /// Returns the Embed resource (Sendly components inside your own app).
    pub fn embed(&self) -> EmbedResource<'_> {
        EmbedResource::new(self)
    }

    /// Makes a GET request.
    pub fn set_organization_id(&mut self, id: impl Into<String>) {
        self.organization_id = Some(id.into());
    }

    pub(crate) async fn get(&self, path: &str, query: &[(String, String)]) -> Result<Response> {
        self.request_with_retry(|| async {
            let url = format!("{}{}", self.config.base_url, path);

            let req = self
                .client
                .get(&url)
                .query(query)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION));
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            req.send().await
        })
        .await
    }

    /// Makes a POST request.
    pub(crate) async fn post<T: serde::Serialize>(&self, path: &str, body: &T) -> Result<Response> {
        self.post_with_idempotency(path, body, None, true).await
    }

    pub(crate) async fn post_empty(&self, path: &str) -> Result<Response> {
        self.post(path, &serde_json::json!({})).await
    }

    /// Makes a POST request with idempotency-key handling.
    ///
    /// A caller-supplied key is validated and sent verbatim. Without one,
    /// an auto-generated key is attached (unless `auto_key` is false) —
    /// created once per logical request and reused across retry attempts,
    /// so the server can recognize a retry of a timed-out POST that
    /// actually reached it.
    pub(crate) async fn post_with_idempotency<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
        idempotency_key: Option<&str>,
        auto_key: bool,
    ) -> Result<Response> {
        self.write_with_idempotency(Method::POST, path, Some(body), idempotency_key, auto_key)
            .await
    }

    /// Makes a PATCH request with idempotency-key handling (see
    /// [`post_with_idempotency`](Self::post_with_idempotency)).
    pub(crate) async fn patch_with_idempotency<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
        idempotency_key: Option<&str>,
        auto_key: bool,
    ) -> Result<Response> {
        self.write_with_idempotency(Method::PATCH, path, Some(body), idempotency_key, auto_key)
            .await
    }

    /// Makes a PUT request with idempotency-key handling (see
    /// [`post_with_idempotency`](Self::post_with_idempotency)).
    pub(crate) async fn put_with_idempotency<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
        idempotency_key: Option<&str>,
        auto_key: bool,
    ) -> Result<Response> {
        self.write_with_idempotency(Method::PUT, path, Some(body), idempotency_key, auto_key)
            .await
    }

    /// Makes a DELETE request (no body) with idempotency-key handling (see
    /// [`post_with_idempotency`](Self::post_with_idempotency)).
    pub(crate) async fn delete_with_idempotency(
        &self,
        path: &str,
        idempotency_key: Option<&str>,
        auto_key: bool,
    ) -> Result<Response> {
        self.write_with_idempotency::<()>(Method::DELETE, path, None, idempotency_key, auto_key)
            .await
    }

    async fn write_with_idempotency<T: serde::Serialize>(
        &self,
        method: Method,
        path: &str,
        body: Option<&T>,
        idempotency_key: Option<&str>,
        auto_key: bool,
    ) -> Result<Response> {
        let idempotency_key = match normalize_idempotency_key(idempotency_key)? {
            Some(key) => Some(key),
            None if auto_key => Some(generate_idempotency_key()),
            None => None,
        };

        self.request_with_retry(|| async {
            let url = format!("{}{}", self.config.base_url, path);

            let req = self.client.request(method.clone(), &url);
            let req = match body {
                Some(body) => req.json(body),
                None => req,
            };
            let req = req
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION));
            let req = if let Some(ref key) = idempotency_key {
                req.header("Idempotency-Key", key)
            } else {
                req
            };
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            req.send().await
        })
        .await
    }

    /// Makes a PUT request.
    pub(crate) async fn put<T: serde::Serialize>(&self, path: &str, body: &T) -> Result<Response> {
        self.request_with_retry(|| async {
            let url = format!("{}{}", self.config.base_url, path);

            let req = self
                .client
                .put(&url)
                .json(body)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION));
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            req.send().await
        })
        .await
    }

    /// Makes a PATCH request.
    pub(crate) async fn patch<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<Response> {
        self.request_with_retry(|| async {
            let url = format!("{}{}", self.config.base_url, path);

            let req = self
                .client
                .patch(&url)
                .json(body)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION));
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            req.send().await
        })
        .await
    }

    /// Makes a POST request that is sent once and never retried, not even
    /// after a timeout or a network error.
    pub(crate) async fn post_once<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<Response> {
        self.post_once_with_idempotency(path, body, None).await
    }

    /// [`post_once`](Self::post_once) that also sends a caller-supplied
    /// idempotency key. Without one, no key is sent.
    pub(crate) async fn post_once_with_idempotency<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
        idempotency_key: Option<&str>,
    ) -> Result<Response> {
        let idempotency_key = normalize_idempotency_key(idempotency_key)?;
        let url = format!("{}{}", self.config.base_url, path);
        let req = self
            .client
            .post(&url)
            .json(body)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Accept", "application/json")
            .header("User-Agent", format!("sendly-rs/{VERSION}"));
        let req = if let Some(ref key) = idempotency_key {
            req.header("Idempotency-Key", key)
        } else {
            req
        };
        let req = if let Some(ref org_id) = self.organization_id {
            req.header("X-Organization-Id", org_id)
        } else {
            req
        };
        let response = req.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else if e.is_connect() {
                Error::Network {
                    message: e.to_string(),
                }
            } else {
                Error::Http(e)
            }
        })?;
        self.handle_response(response).await
    }

    /// Makes a multipart POST request.
    pub(crate) async fn post_multipart<F>(&self, path: &str, build_form: F) -> Result<Response>
    where
        F: Fn() -> Result<multipart::Form>,
    {
        let url = format!("{}{}", self.config.base_url, path);
        let idempotency_key = generate_idempotency_key();
        let mut attempt = 0;

        loop {
            let req = self
                .client
                .post(&url)
                .multipart(build_form()?)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION))
                .header("Idempotency-Key", &idempotency_key);
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            let response = req.send().await.map_err(|e| {
                if e.is_timeout() {
                    Error::Timeout
                } else if e.is_connect() {
                    Error::Network {
                        message: e.to_string(),
                    }
                } else {
                    Error::Http(e)
                }
            })?;

            match self.handle_response(response).await {
                Err(error) if attempt < self.config.max_retries => {
                    match transient_refusal_delay(&error) {
                        Some(delay) => tokio::time::sleep(delay).await,
                        None => return Err(error),
                    }
                }
                result => return result,
            }
            attempt += 1;
        }
    }

    /// Makes a DELETE request.
    pub(crate) async fn delete(&self, path: &str) -> Result<Response> {
        self.request_with_retry(|| async {
            let url = format!("{}{}", self.config.base_url, path);

            let req = self
                .client
                .delete(&url)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Accept", "application/json")
                .header("User-Agent", format!("sendly-rs/{}", VERSION));
            let req = if let Some(ref org_id) = self.organization_id {
                req.header("X-Organization-Id", org_id)
            } else {
                req
            };
            req.send().await
        })
        .await
    }

    /// Executes a request with retries.
    async fn request_with_retry<F, Fut>(&self, request_fn: F) -> Result<Response>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = std::result::Result<Response, reqwest::Error>>,
    {
        let mut last_error: Option<Error> = None;
        let mut wait: Option<Duration> = None;

        for attempt in 0..=self.config.max_retries {
            if let Some(delay) = wait.take() {
                tokio::time::sleep(delay).await;
            } else if attempt > 0 {
                let delay = Duration::from_secs(2u64.pow(attempt - 1));
                tokio::time::sleep(delay).await;
            }

            match request_fn().await {
                Ok(response) => match self.handle_response(response).await {
                    Err(error) if attempt < self.config.max_retries => {
                        match transient_refusal_delay(&error) {
                            Some(delay) => wait = Some(delay),
                            None => return Err(error),
                        }
                    }
                    result => return result,
                },
                Err(e) => {
                    if e.is_timeout() {
                        last_error = Some(Error::Timeout);
                    } else if e.is_connect() {
                        last_error = Some(Error::Network {
                            message: e.to_string(),
                        });
                    } else {
                        return Err(Error::Http(e));
                    }
                }
            }
        }

        Err(last_error.unwrap_or(Error::Network {
            message: "Request failed after retries".to_string(),
        }))
    }

    /// Handles the response and converts errors.
    async fn handle_response(&self, response: Response) -> Result<Response> {
        let status = response.status();

        if status.is_success() {
            return Ok(response);
        }

        let header_retry_after = response
            .headers()
            .get("Retry-After")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok());

        let body: Option<serde_json::Value> = response.json().await.ok();
        let error_body: ApiErrorResponse = body
            .as_ref()
            .and_then(|b| serde_json::from_value(b.clone()).ok())
            .unwrap_or_default();

        let message = error_body.message();
        let code = error_body.code();

        Err(match status {
            StatusCode::UNAUTHORIZED => Error::Authentication {
                message,
                code,
                body,
            },
            StatusCode::PAYMENT_REQUIRED => Error::InsufficientCredits {
                message,
                code,
                body,
            },
            StatusCode::NOT_FOUND => Error::NotFound {
                message,
                code,
                body,
            },
            StatusCode::TOO_MANY_REQUESTS => Error::RateLimit {
                message,
                retry_after: header_retry_after.or_else(|| body_retry_after(body.as_ref())),
                code,
                body,
            },
            StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => Error::Validation {
                message,
                code,
                body,
            },
            _ => Error::Api {
                message,
                status_code: status.as_u16(),
                code,
                body,
            },
        })
    }
}

const MAX_RATE_LIMIT_WAIT_SECS: u64 = 60;

fn transient_refusal_delay(error: &Error) -> Option<Duration> {
    match error {
        Error::RateLimit {
            code: Some(code),
            retry_after,
            ..
        } if code == "too_many_concurrent_verifications" => {
            let secs = retry_after.unwrap_or(1);
            (secs <= MAX_RATE_LIMIT_WAIT_SECS).then(|| Duration::from_secs(secs))
        }
        _ => None,
    }
}

fn body_retry_after(body: Option<&serde_json::Value>) -> Option<u64> {
    let body = body?;
    body.get("retryAfter")
        .or_else(|| body.get("retry_after"))?
        .as_u64()
}

pub(crate) fn path_id(id: &str) -> Result<String> {
    if matches!(id, "" | "." | "..") {
        return Err(Error::validation(format!(
            "Invalid id {id:?}: an id in a path cannot be empty, \".\" or \"..\""
        )));
    }
    Ok(urlencoding::encode(id).into_owned())
}

fn generate_idempotency_key() -> String {
    format!("sendly-rust-retry-{}", uuid::Uuid::new_v4())
}

fn normalize_idempotency_key(key: Option<&str>) -> Result<Option<String>> {
    let Some(key) = key else {
        return Ok(None);
    };
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 255 || !trimmed.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err(Error::validation(
            "Idempotency key must be 1-255 printable ASCII characters",
        ));
    }
    Ok(Some(trimmed.to_string()))
}
