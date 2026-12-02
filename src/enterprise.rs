use crate::client::{path_id, Sendly};
use crate::error::Result;
use crate::models::{
    AnalyticsOverview, AnalyticsPeriod, AutoTopUpSettings, BillingBreakdown,
    BillingBreakdownOptions, BulkProvisionRequest, BulkProvisionResult, BulkProvisionWorkspace,
    CancelInvitationResponse, CreateOptInPageRequest, CreateOptInPageResponse,
    CreateWorkspaceKeyRequest, CreateWorkspaceRequest, CreditsAnalytics, DeleteOptInPageResponse,
    DeleteWorkspaceResponse, DeliveryByWorkspace, DepositCreditsRequest, EnterpriseAccount,
    EnterpriseWebhook, EnterpriseWebhookTestResult, EnterpriseWorkspace, EnterpriseWorkspaceDetail,
    EnterpriseWorkspaceList, GenerateBusinessPageRequest, GenerateBusinessPageResponse,
    InheritVerificationOptions, InheritVerificationRequest, InheritVerificationResponse,
    Invitation, ListWorkspacesOptions, MessagesAnalytics, OptInPage, PoolCredits,
    ProvisionWorkspaceRequest, ProvisionWorkspaceResponse, QuotaSettings, ResumeWorkspaceResponse,
    RevokeKeyResponse, SendInvitationRequest, SetCustomDomainRequest, SetCustomDomainResponse,
    SetEnterpriseWebhookRequest, SetWorkspaceWebhookRequest, SetWorkspaceWebhookResponse,
    SubmitVerificationResponse, SuspendWorkspaceRequest, SuspendWorkspaceResponse,
    UpdateAutoTopUpRequest, UpdateOptInPageRequest, UpdateQuotaRequest,
    VerificationDocumentUploadResponse, VerificationSubmitInput, WorkspaceCredits, WorkspaceKey,
    WorkspaceKeyResponse, WorkspaceTransferCreditsRequest, WorkspaceTransferCreditsResponse,
    WorkspaceVerificationStatus, WorkspaceWebhookConfig, WorkspaceWebhookTestResult,
};
use reqwest::multipart;

pub struct WorkspacesResource<'a> {
    client: &'a Sendly,
}

impl<'a> WorkspacesResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn create(&self, request: CreateWorkspaceRequest) -> Result<EnterpriseWorkspace> {
        let response = self.client.post("/enterprise/workspaces", &request).await?;
        Ok(response.json().await?)
    }

    /// Lists the enterprise's workspaces: the first page of 50, newest
    /// first. Use [`list_with_options`](Self::list_with_options) to page,
    /// filter and sort.
    pub async fn list(&self) -> Result<EnterpriseWorkspaceList> {
        self.list_with_options(ListWorkspacesOptions::default())
            .await
    }

    /// Lists the enterprise's workspaces with paging, filters and sorting.
    pub async fn list_with_options(
        &self,
        options: ListWorkspacesOptions,
    ) -> Result<EnterpriseWorkspaceList> {
        let response = self
            .client
            .get("/enterprise/workspaces", &options.to_query_params())
            .await?;
        Ok(response.json().await?)
    }

    pub async fn get(&self, workspace_id: impl AsRef<str>) -> Result<EnterpriseWorkspaceDetail> {
        let path = format!("/enterprise/workspaces/{}", path_id(workspace_id.as_ref())?);
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn delete(&self, workspace_id: impl AsRef<str>) -> Result<DeleteWorkspaceResponse> {
        let path = format!("/enterprise/workspaces/{}", path_id(workspace_id.as_ref())?);
        let response = self.client.delete(&path).await?;
        Ok(response.json().await?)
    }

    /// Submit (or resubmit) a verification for an enterprise workspace.
    ///
    /// Partial-update friendly (May 2026): for resubmits on an existing
    /// workspace, you only need to send the fields you want to change —
    /// everything else is preserved from the existing record. Hosted page
    /// URLs (`/biz/`, `/opt-in/`, `/legal/`) generated during provision
    /// are auto-preserved.
    ///
    /// For sole proprietors, leave `brn`, `brn_type`, `brn_country` as
    /// `None` — the server strips them before forwarding to the carrier.
    pub async fn submit_verification(
        &self,
        workspace_id: impl AsRef<str>,
        data: VerificationSubmitInput,
    ) -> Result<SubmitVerificationResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/verification/submit",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post(&path, &data).await?;
        Ok(response.json().await?)
    }

    /// Convenience alias for resubmits. Reads more naturally when you only
    /// want to update a few fields after a rejection.
    pub async fn resubmit_verification(
        &self,
        workspace_id: impl AsRef<str>,
        partial: VerificationSubmitInput,
    ) -> Result<SubmitVerificationResponse> {
        self.submit_verification(workspace_id, partial).await
    }

    pub async fn inherit_verification(
        &self,
        workspace_id: impl AsRef<str>,
        source_workspace_id: impl Into<String>,
    ) -> Result<InheritVerificationResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/verification/inherit",
            path_id(workspace_id.as_ref())?
        );
        let request = InheritVerificationRequest {
            source_workspace_id: source_workspace_id.into(),
        };
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    /// Inherits another workspace's verification, optionally ordering this
    /// workspace its own toll-free number
    /// ([`InheritVerificationOptions::purchase_new_number`]) instead of
    /// sharing the source workspace's.
    pub async fn inherit_verification_with_options(
        &self,
        workspace_id: impl AsRef<str>,
        options: InheritVerificationOptions,
    ) -> Result<InheritVerificationResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/verification/inherit",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post(&path, &options).await?;
        Ok(response.json().await?)
    }

    pub async fn get_verification(
        &self,
        workspace_id: impl AsRef<str>,
    ) -> Result<WorkspaceVerificationStatus> {
        let path = format!(
            "/enterprise/workspaces/{}/verification",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn transfer_credits(
        &self,
        workspace_id: impl AsRef<str>,
        source_workspace_id: impl Into<String>,
        amount: i32,
    ) -> Result<WorkspaceTransferCreditsResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/transfer-credits",
            path_id(workspace_id.as_ref())?
        );
        let request = WorkspaceTransferCreditsRequest {
            source_workspace_id: source_workspace_id.into(),
            amount,
        };
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn get_credits(&self, workspace_id: impl AsRef<str>) -> Result<WorkspaceCredits> {
        let path = format!(
            "/enterprise/workspaces/{}/credits",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn create_key(
        &self,
        workspace_id: impl AsRef<str>,
        request: CreateWorkspaceKeyRequest,
    ) -> Result<WorkspaceKeyResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/keys",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn list_keys(&self, workspace_id: impl AsRef<str>) -> Result<Vec<WorkspaceKey>> {
        let path = format!(
            "/enterprise/workspaces/{}/keys",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn revoke_key(
        &self,
        workspace_id: impl AsRef<str>,
        key_id: impl AsRef<str>,
    ) -> Result<RevokeKeyResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/keys/{}",
            path_id(workspace_id.as_ref())?,
            path_id(key_id.as_ref())?
        );
        let response = self.client.delete(&path).await?;
        Ok(response.json().await?)
    }

    pub async fn list_opt_in_pages(&self, workspace_id: impl AsRef<str>) -> Result<Vec<OptInPage>> {
        let path = format!(
            "/enterprise/workspaces/{}/opt-in-pages",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn create_opt_in_page(
        &self,
        workspace_id: impl AsRef<str>,
        request: CreateOptInPageRequest,
    ) -> Result<CreateOptInPageResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/opt-in-pages",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn update_opt_in_page(
        &self,
        workspace_id: impl AsRef<str>,
        page_id: impl AsRef<str>,
        request: UpdateOptInPageRequest,
    ) -> Result<OptInPage> {
        let path = format!(
            "/enterprise/workspaces/{}/opt-in-pages/{}",
            path_id(workspace_id.as_ref())?,
            path_id(page_id.as_ref())?
        );
        let response = self.client.patch(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn delete_opt_in_page(
        &self,
        workspace_id: impl AsRef<str>,
        page_id: impl AsRef<str>,
    ) -> Result<DeleteOptInPageResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/opt-in-pages/{}",
            path_id(workspace_id.as_ref())?,
            path_id(page_id.as_ref())?
        );
        let response = self.client.delete(&path).await?;
        Ok(response.json().await?)
    }

    pub async fn set_webhook(
        &self,
        workspace_id: impl AsRef<str>,
        request: SetWorkspaceWebhookRequest,
    ) -> Result<SetWorkspaceWebhookResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/webhooks",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.put(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn list_webhooks(
        &self,
        workspace_id: impl AsRef<str>,
    ) -> Result<Vec<WorkspaceWebhookConfig>> {
        let path = format!(
            "/enterprise/workspaces/{}/webhooks",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn delete_webhooks(
        &self,
        workspace_id: impl AsRef<str>,
        webhook_id: Option<impl AsRef<str>>,
    ) -> Result<()> {
        let mut path = format!(
            "/enterprise/workspaces/{}/webhooks",
            path_id(workspace_id.as_ref())?
        );
        if let Some(id) = webhook_id {
            path.push_str(&format!("?webhookId={}", urlencoding::encode(id.as_ref())));
        }
        self.client.delete(&path).await?;
        Ok(())
    }

    pub async fn test_webhook(
        &self,
        workspace_id: impl AsRef<str>,
    ) -> Result<WorkspaceWebhookTestResult> {
        let path = format!(
            "/enterprise/workspaces/{}/webhooks/test",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post_empty(&path).await?;
        Ok(response.json().await?)
    }

    pub async fn suspend(
        &self,
        workspace_id: impl AsRef<str>,
        reason: Option<impl Into<String>>,
    ) -> Result<SuspendWorkspaceResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/suspend",
            path_id(workspace_id.as_ref())?
        );
        let request = SuspendWorkspaceRequest {
            reason: reason.map(|r| r.into()),
        };
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn resume(&self, workspace_id: impl AsRef<str>) -> Result<ResumeWorkspaceResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/resume",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post_empty(&path).await?;
        Ok(response.json().await?)
    }

    pub async fn provision_bulk(
        &self,
        workspaces: Vec<BulkProvisionWorkspace>,
    ) -> Result<BulkProvisionResult> {
        let request = BulkProvisionRequest { workspaces };
        let response = self
            .client
            .post("/enterprise/workspaces/provision/bulk", &request)
            .await?;
        Ok(response.json().await?)
    }

    pub async fn set_custom_domain(
        &self,
        workspace_id: impl AsRef<str>,
        page_id: impl AsRef<str>,
        domain: impl Into<String>,
    ) -> Result<SetCustomDomainResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/pages/{}/domain",
            path_id(workspace_id.as_ref())?,
            path_id(page_id.as_ref())?
        );
        let request = SetCustomDomainRequest {
            domain: domain.into(),
        };
        let response = self.client.put(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn send_invitation(
        &self,
        workspace_id: impl AsRef<str>,
        request: SendInvitationRequest,
    ) -> Result<Invitation> {
        let path = format!(
            "/enterprise/workspaces/{}/invitations",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.post(&path, &request).await?;
        Ok(response.json().await?)
    }

    pub async fn list_invitations(&self, workspace_id: impl AsRef<str>) -> Result<Vec<Invitation>> {
        let path = format!(
            "/enterprise/workspaces/{}/invitations",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn cancel_invitation(
        &self,
        workspace_id: impl AsRef<str>,
        invite_id: impl AsRef<str>,
    ) -> Result<CancelInvitationResponse> {
        let path = format!(
            "/enterprise/workspaces/{}/invitations/{}",
            path_id(workspace_id.as_ref())?,
            path_id(invite_id.as_ref())?
        );
        let response = self.client.delete(&path).await?;
        Ok(response.json().await?)
    }

    pub async fn get_quota(&self, workspace_id: impl AsRef<str>) -> Result<QuotaSettings> {
        let path = format!(
            "/enterprise/workspaces/{}/quota",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.get(&path, &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn set_quota(
        &self,
        workspace_id: impl AsRef<str>,
        request: UpdateQuotaRequest,
    ) -> Result<QuotaSettings> {
        let path = format!(
            "/enterprise/workspaces/{}/quota",
            path_id(workspace_id.as_ref())?
        );
        let response = self.client.put(&path, &request).await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseWebhooksResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseWebhooksResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn set(&self, url: impl Into<String>) -> Result<EnterpriseWebhook> {
        let request = SetEnterpriseWebhookRequest { url: url.into() };
        let response = self.client.post("/enterprise/webhooks", &request).await?;
        Ok(response.json().await?)
    }

    pub async fn get(&self) -> Result<EnterpriseWebhook> {
        let response = self.client.get("/enterprise/webhooks", &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn delete(&self) -> Result<()> {
        self.client.delete("/enterprise/webhooks").await?;
        Ok(())
    }

    pub async fn test(&self) -> Result<EnterpriseWebhookTestResult> {
        let response = self.client.post_empty("/enterprise/webhooks/test").await?;
        Ok(response.json().await?)
    }

    pub async fn rotate_secret(&self) -> Result<EnterpriseWebhook> {
        let response = self
            .client
            .post_empty("/enterprise/webhooks/rotate-secret")
            .await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseAnalyticsResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseAnalyticsResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn overview(&self) -> Result<AnalyticsOverview> {
        let response = self
            .client
            .get("/enterprise/analytics/overview", &[])
            .await?;
        Ok(response.json().await?)
    }

    pub async fn messages(&self, options: Option<AnalyticsPeriod>) -> Result<MessagesAnalytics> {
        let query = options.unwrap_or_default().to_query_params();
        let response = self
            .client
            .get("/enterprise/analytics/messages", &query)
            .await?;
        Ok(response.json().await?)
    }

    pub async fn delivery(&self) -> Result<Vec<DeliveryByWorkspace>> {
        let response = self
            .client
            .get("/enterprise/analytics/delivery", &[])
            .await?;
        Ok(response.json().await?)
    }

    pub async fn credits(&self, options: Option<AnalyticsPeriod>) -> Result<CreditsAnalytics> {
        let query = options.unwrap_or_default().to_query_params();
        let response = self
            .client
            .get("/enterprise/analytics/credits", &query)
            .await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseSettingsResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseSettingsResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn get_auto_top_up(&self) -> Result<AutoTopUpSettings> {
        let response = self
            .client
            .get("/enterprise/settings/auto-top-up", &[])
            .await?;
        Ok(response.json().await?)
    }

    pub async fn update_auto_top_up(
        &self,
        request: UpdateAutoTopUpRequest,
    ) -> Result<AutoTopUpSettings> {
        let response = self
            .client
            .put("/enterprise/settings/auto-top-up", &request)
            .await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseBillingResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseBillingResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn get_breakdown(
        &self,
        options: Option<BillingBreakdownOptions>,
    ) -> Result<BillingBreakdown> {
        let query = options.unwrap_or_default().to_query_params();
        let response = self
            .client
            .get("/enterprise/billing/workspace-breakdown", &query)
            .await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseCreditsResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseCreditsResource<'a> {
    pub fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub async fn get(&self) -> Result<PoolCredits> {
        let response = self.client.get("/enterprise/credits", &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn deposit(&self, amount: i64, description: Option<&str>) -> Result<PoolCredits> {
        let request = DepositCreditsRequest {
            amount,
            description: description.map(|s| s.to_string()),
        };
        let response = self
            .client
            .post("/enterprise/credits/deposit", &request)
            .await?;
        Ok(response.json().await?)
    }
}

pub struct EnterpriseResource<'a> {
    client: &'a Sendly,
}

impl<'a> EnterpriseResource<'a> {
    pub(crate) fn new(client: &'a Sendly) -> Self {
        Self { client }
    }

    pub fn workspaces(&self) -> WorkspacesResource<'a> {
        WorkspacesResource::new(self.client)
    }

    pub fn webhooks(&self) -> EnterpriseWebhooksResource<'a> {
        EnterpriseWebhooksResource::new(self.client)
    }

    pub fn analytics(&self) -> EnterpriseAnalyticsResource<'a> {
        EnterpriseAnalyticsResource::new(self.client)
    }

    pub fn settings(&self) -> EnterpriseSettingsResource<'a> {
        EnterpriseSettingsResource::new(self.client)
    }

    pub fn billing(&self) -> EnterpriseBillingResource<'a> {
        EnterpriseBillingResource::new(self.client)
    }

    pub fn credits(&self) -> EnterpriseCreditsResource<'a> {
        EnterpriseCreditsResource::new(self.client)
    }

    /// Add an agent in one request (preview).
    pub fn agents(&self) -> crate::enterprise_agents::EnterpriseAgentsResource<'a> {
        crate::enterprise_agents::EnterpriseAgentsResource::new(self.client)
    }

    pub async fn get_account(&self) -> Result<EnterpriseAccount> {
        let response = self.client.get("/enterprise/account", &[]).await?;
        Ok(response.json().await?)
    }

    pub async fn provision(
        &self,
        request: ProvisionWorkspaceRequest,
    ) -> Result<ProvisionWorkspaceResponse> {
        let response = self
            .client
            .post("/enterprise/workspaces/provision", &request)
            .await?;
        Ok(response.json().await?)
    }

    pub async fn generate_business_page(
        &self,
        request: GenerateBusinessPageRequest,
    ) -> Result<GenerateBusinessPageResponse> {
        let response = self
            .client
            .post("/enterprise/business-page/generate", &request)
            .await?;
        Ok(response.json().await?)
    }

    pub async fn upload_verification_document(
        &self,
        file_bytes: Vec<u8>,
        filename: impl Into<String>,
        workspace_id: Option<&str>,
        verification_id: Option<&str>,
    ) -> Result<VerificationDocumentUploadResponse> {
        let filename = filename.into();
        let mime = match filename
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_lowercase()
            .as_str()
        {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "pdf" => "application/pdf",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        };
        self.upload_verification_document_with_content_type(
            file_bytes,
            filename,
            mime,
            workspace_id,
            verification_id,
        )
        .await
    }

    /// [`upload_verification_document`](Self::upload_verification_document)
    /// with the file's content type given rather than read from the
    /// filename's extension, for a file whose name has no matching
    /// extension. The API accepts only `image/png`, `image/jpeg`,
    /// `image/gif`, `image/webp` and `application/pdf`, and refuses any
    /// other type.
    ///
    /// ```rust,no_run
    /// # use sendly::Sendly;
    /// # async fn run(client: Sendly, bytes: Vec<u8>) -> sendly::Result<()> {
    /// let upload = client
    ///     .enterprise()
    ///     .upload_verification_document_with_content_type(
    ///         bytes,
    ///         "registration",
    ///         "application/pdf",
    ///         None,
    ///         Some("ver_xxx"),
    ///     )
    ///     .await?;
    /// println!("{}", upload.url);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn upload_verification_document_with_content_type(
        &self,
        file_bytes: Vec<u8>,
        filename: impl Into<String>,
        content_type: &str,
        workspace_id: Option<&str>,
        verification_id: Option<&str>,
    ) -> Result<VerificationDocumentUploadResponse> {
        let filename = filename.into();
        let mime = content_type;

        let build_form = || {
            let file_part = multipart::Part::bytes(file_bytes.clone())
                .file_name(filename.clone())
                .mime_str(mime)
                .map_err(|e| crate::error::Error::Network {
                    message: format!("invalid mime type: {}", e),
                })?;

            let mut form = multipart::Form::new().part("file", file_part);

            if let Some(ws_id) = workspace_id {
                form = form.text("workspaceId", ws_id.to_string());
            }
            if let Some(v_id) = verification_id {
                form = form.text("verificationId", v_id.to_string());
            }
            Ok(form)
        };

        let response = self
            .client
            .post_multipart("/enterprise/verification-document/upload", build_form)
            .await?;
        Ok(response.json().await?)
    }
}
