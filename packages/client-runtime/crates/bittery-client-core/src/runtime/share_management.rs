//! The share links of an Item: who opened them, and taking them back.
//!
//! These are online requests and no accepted work. A link counts as revoked only when the Server says
//! so, and nothing here repeats a request whose answer is unclear.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::*;
use crate::{
    protocol::{ShareAccessLog, ShareAllowedEmail, ShareLinkStatus, ShareLinkSummary},
    server_contract,
};
use std::collections::HashSet;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

impl Runtime {
    pub(super) async fn manage_share(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request.account_id().expect("it is about an Item").clone();
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::ListItemShareLinks { item_id, .. } => {
                let answer = flow.share_links(&item_id).await?;
                let links = answer.links.into_iter().map(ShareLinkSummary::from);
                Ok(RuntimeResponse::ItemShareLinks {
                    account_id,
                    item_id,
                    links: links.collect(),
                    base_share_url: answer.base_share_url,
                })
            }
            RuntimeRequest::ListShareAccessLogs {
                item_id, link_id, ..
            } => {
                flow.require_link(&item_id, &link_id).await?;
                Ok(RuntimeResponse::ShareAccessLogs {
                    logs: flow.share_access_logs(&link_id).await?,
                    account_id,
                    link_id,
                })
            }
            RuntimeRequest::RevokeShareLink {
                item_id, link_id, ..
            } => {
                flow.require_link(&item_id, &link_id).await?;
                let revoked = flow.answered(|token| {
                    let (http, id, cancelled) = (&flow.http, &link_id, cancellation.clone());
                    async move { http.revoke_share_link(&token, id, cancelled).await }
                });
                if !revoked.await?.ok_or_else(unconfirmed)?.success {
                    return Err(invalid_page("Share revoke did not confirm success"));
                }
                Ok(RuntimeResponse::ShareLinkRevoked {
                    account_id,
                    link_id,
                })
            }
            _ => unreachable!("only share link requests enter this module"),
        }
    }
}

impl ForegroundServerFlow<'_> {
    async fn share_links(
        &self,
        item_id: &str,
    ) -> Result<server_contract::ShareLinkListResponse, RuntimeError> {
        let (_, vault) = super::attachment::item_and_vault(&self.expected, item_id)?;
        self.expected.require_vault_accepting_work(&vault.id)?;
        let links = self.answered(|token| {
            let (http, cancelled) = (&self.http, self.cancellation.clone());
            async move { http.list_item_share_links(&token, item_id, cancelled).await }
        });
        links.await?.ok_or_else(unconfirmed)
    }

    async fn require_link(&self, item_id: &str, link_id: &str) -> Result<(), RuntimeError> {
        let links = self.share_links(item_id).await?.links;
        if links.iter().any(|link| link.id == link_id) {
            return Ok(());
        }
        Err(RuntimeError::new(
            RuntimeErrorCode::AccessDenied,
            "Share link does not belong to the verified Item",
        ))
    }

    async fn share_access_logs(&self, link_id: &str) -> Result<Vec<ShareAccessLog>, RuntimeError> {
        let mut logs = Vec::new();
        let mut cursor: Option<String> = None;
        let mut seen = HashSet::new();
        loop {
            let page = self.answered(|token| {
                let (http, cursor) = (&self.http, cursor.as_deref());
                let cancelled = self.cancellation.clone();
                async move {
                    http.share_access_log_page(&token, link_id, cursor, cancelled)
                        .await
                }
            });
            let page = page.await?.ok_or_else(unconfirmed)?;
            logs.extend(page.items.into_iter().map(ShareAccessLog::from));
            let next = page.next_cursor.filter(|cursor| !cursor.is_empty());
            if next.as_ref().is_some_and(|next| !seen.insert(next.clone())) {
                return Err(invalid_page(
                    "Share access logs returned a repeated nextCursor",
                ));
            }
            if !page.has_more {
                return Ok(logs);
            }
            cursor = Some(next.ok_or_else(|| {
                invalid_page("Share access logs returned hasMore without a nextCursor")
            })?);
        }
    }
}

fn unconfirmed() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::RetryableTransport,
        "Share management could not be confirmed",
    )
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Share management requires an unlocked Account and Session",
    )
}

fn invalid_page(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

impl From<server_contract::ShareAccessLogResponse> for ShareAccessLog {
    fn from(value: server_contract::ShareAccessLogResponse) -> Self {
        Self {
            id: value.id,
            accessed_by_email: value.accessed_by_email,
            ip_address: value.ip_address,
            user_agent: value.user_agent,
            success: value.success,
            failure_reason: value.failure_reason,
            accessed_at: value.accessed_at,
        }
    }
}
impl From<server_contract::ShareLinkListEntryResponse> for ShareLinkSummary {
    fn from(value: server_contract::ShareLinkListEntryResponse) -> Self {
        Self {
            id: value.id,
            status: match value.status {
                server_contract::ShareLinkStatus::Active => ShareLinkStatus::Active,
                server_contract::ShareLinkStatus::Expired => ShareLinkStatus::Expired,
                server_contract::ShareLinkStatus::Exhausted => ShareLinkStatus::Exhausted,
                server_contract::ShareLinkStatus::Revoked => ShareLinkStatus::Revoked,
            },
            access_mode: match value.access_mode {
                server_contract::ShareLinkAccessMode::Anyone => crate::ShareAccessMode::Anyone,
                server_contract::ShareLinkAccessMode::EmailRestricted => {
                    crate::ShareAccessMode::EmailRestricted
                }
            },
            is_one_time_use: value.is_one_time_use,
            access_count: value.access_count,
            max_access_count: value.max_access_count,
            allowed_emails: value
                .allowed_emails
                .into_iter()
                .map(|email| ShareAllowedEmail {
                    email: email.email,
                    verified: email.verified,
                })
                .collect(),
            expires_at: value.expires_at,
            created_at: value.created_at,
            last_accessed_at: value.last_accessed_at,
        }
    }
}
