//! # Sendly Rust SDK
//!
//! Official Rust client for the Sendly SMS API.
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use sendly::{Sendly, SendMessageRequest};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), sendly::Error> {
//!     let client = Sendly::new("sk_live_v1_your_api_key");
//!
//!     let message = client.messages()
//!         .send(SendMessageRequest::new("+15551234567", "Hello from Sendly!"))
//!         .await?;
//!
//!     println!("Message sent: {}", message.id);
//!     Ok(())
//! }
//! ```
//!
//! ## Webhooks Management
//!
//! ```rust,no_run
//! use sendly::Sendly;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), sendly::Error> {
//!     let client = Sendly::new("sk_live_v1_your_api_key");
//!
//!     // Create a webhook
//!     let response = client.webhooks().create(
//!         "https://example.com/webhook",
//!         vec!["message.delivered", "message.failed"],
//!     ).await?;
//!
//!     println!("Webhook secret: {}", response.secret);
//!     Ok(())
//! }
//! ```
//!
//! ## Account & Credits
//!
//! ```rust,no_run
//! use sendly::Sendly;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), sendly::Error> {
//!     let client = Sendly::new("sk_live_v1_your_api_key");
//!
//!     let credits = client.account().credits().await?;
//!     println!("Available credits: {}", credits.available_balance);
//!     Ok(())
//! }
//! ```

mod account_resource;
pub mod business_upgrade;
mod calls;
mod campaigns;
mod client;
mod contacts;
mod conversations;
mod drafts;
mod embed;
mod enterprise;
mod enterprise_agents;
mod error;
mod labels;
mod links;
mod media;
mod messages;
mod models;
mod numbers;
mod rcs;
mod rules;
mod short_codes;
mod templates;
mod tendlc;
mod verify;
mod voice;
mod webhook_resource;
mod whatsapp;

pub mod webhooks;

pub use account_resource::{
    AccountResource, ApiKeyEndpointCount, ApiKeyRequestRecord, ApiKeyUsage,
};
pub use business_upgrade::BusinessUpgradeResource;
pub use calls::*;
pub use campaigns::*;
pub use client::{Sendly, SendlyConfig};
pub use contacts::*;
pub use conversations::ConversationsResource;
pub use drafts::DraftsResource;
pub use embed::*;
pub use enterprise::EnterpriseResource;
pub use enterprise_agents::*;
pub use error::{Error, Result};
pub use labels::LabelsResource;
pub use links::LinksResource;
pub use media::Media;
pub use messages::Messages;
pub use models::*;
pub use numbers::*;
pub use rcs::*;
pub use rules::RulesResource;
pub use short_codes::*;
pub use templates::*;
pub use tendlc::*;
pub use verify::*;
pub use voice::*;
pub use webhook_resource::{
    BackfillOptions, RecoveryPreviewOptions, RedeliverOptions, WebhookRecoveryAuditFailures,
    WebhookRecoveryHistogramBucket, WebhookRecoveryMissing, WebhookRecoveryPreview,
    WebhookRecoverySample, WebhookRecoveryWindow, WebhooksResource,
};
pub use whatsapp::*;
