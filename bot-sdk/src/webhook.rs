//! Incoming webhooks (ADR-138): post to a channel through a webhook's URL,
//! with no bot account at all (CI jobs, monitoring, scripts).
//!
//! ```no_run
//! # async fn demo() -> era_bot_sdk::Result<()> {
//! use era_bot_sdk::protocol::Embed;
//! use era_bot_sdk::protocol::rest::ExecuteWebhookRequest;
//! use era_bot_sdk::webhook::WebhookClient;
//!
//! let hook = WebhookClient::new("https://evre.chat/v1/webhooks/123/erawh_…")?;
//! let message = hook
//!     .execute_wait(&ExecuteWebhookRequest {
//!         content: "Derleme bitti".into(),
//!         embeds: vec![Embed { title: Some("✅ main".into()), color: Some(0x2ba44e), ..Embed::default() }],
//!         ..ExecuteWebhookRequest::default()
//!     })
//!     .await?;
//! hook.delete_message(message.id).await?;
//! # Ok(())
//! # }
//! ```
//!
//! The URL is a secret (whoever has it can post): keep it out of logs. The
//! server allows 30 messages, edits and deletes per webhook and minute;
//! `429`s are retried after `retryAfterMs` like [`Rest`](crate::Rest)'s.

use std::time::Duration;

use protocol::rest::{EditWebhookMessageRequest, ExecuteWebhookRequest};
use protocol::{ApiError, Message, Snowflake};
use reqwest::Method;
use reqwest::header::CONTENT_TYPE;

use crate::error::{Error, Result};
use crate::rest::{error_from_response, install_crypto_provider, network_error};

/// Retries of a rate-limited request, and the longest wait honoured.
const RATE_LIMIT_RETRIES: u32 = 3;
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(10);

/// A client for one webhook URL (`…/v1/webhooks/{id}/{token}`).
#[derive(Clone)]
pub struct WebhookClient {
    http: reqwest::Client,
    url: String,
}

impl std::fmt::Debug for WebhookClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookClient").finish_non_exhaustive()
    }
}

impl WebhookClient {
    /// A client for a webhook URL as Entegrasyonlar shows it: `http(s)`, a
    /// path `/v1/webhooks/{id}/erawh_…`, no query.
    pub fn new(url: &str) -> Result<Self> {
        let url = url.trim().trim_end_matches('/');
        let parsed = url::Url::parse(url).map_err(|error| Error::InvalidUrl(error.to_string()))?;
        let segments: Vec<&str> = parsed
            .path_segments()
            .map(Iterator::collect)
            .unwrap_or_default();
        let shaped = matches!(parsed.scheme(), "http" | "https")
            && parsed.query().is_none()
            && matches!(segments.as_slice(), ["v1", "webhooks", id, token]
                if id.parse::<u64>().is_ok() && token.starts_with(protocol::rest::WEBHOOK_TOKEN_PREFIX));
        if !shaped {
            return Err(Error::InvalidUrl("not a webhook URL".into()));
        }
        install_crypto_provider();
        let http = reqwest::Client::builder()
            .user_agent(concat!("era-bot-sdk/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|error| Error::Network(error.to_string()))?;
        Ok(Self {
            http,
            url: url.to_owned(),
        })
    }

    async fn send(&self, method: Method, suffix: &str, body: Option<Vec<u8>>) -> Result<Vec<u8>> {
        let mut attempt = 0;
        loop {
            let mut request = self
                .http
                .request(method.clone(), format!("{}{suffix}", self.url));
            if let Some(body) = &body {
                request = request
                    .header(CONTENT_TYPE, "application/json")
                    .body(body.clone());
            }
            // Never echo the URL (it holds the token) in an error.
            let response = request
                .send()
                .await
                .map_err(|error| network_error(&error.without_url()))?;
            let status = response.status();
            let bytes = response
                .bytes()
                .await
                .map_err(|error| network_error(&error.without_url()))?;
            if status.is_success() {
                return Ok(bytes.to_vec());
            }
            match error_from_response(status, &bytes) {
                Error::Api(ApiError::RateLimited { retry_after_ms })
                    if attempt < RATE_LIMIT_RETRIES
                        && Duration::from_millis(retry_after_ms) <= MAX_RATE_LIMIT_WAIT =>
                {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_millis(retry_after_ms.max(50))).await;
                }
                other => return Err(other),
            }
        }
    }

    fn json(body: &impl serde::Serialize) -> Result<Vec<u8>> {
        serde_json::to_vec(body).map_err(|error| Error::Decode(error.to_string()))
    }

    /// Posts a message (`204`, nothing back).
    pub async fn execute(&self, request: &ExecuteWebhookRequest) -> Result<()> {
        self.send(Method::POST, "", Some(Self::json(request)?))
            .await
            .map(drop)
    }

    /// Posts a message and returns it (`?wait=true`), for editing it later.
    pub async fn execute_wait(&self, request: &ExecuteWebhookRequest) -> Result<Message> {
        let bytes = self
            .send(Method::POST, "?wait=true", Some(Self::json(request)?))
            .await?;
        serde_json::from_slice(&bytes).map_err(|error| Error::Decode(error.to_string()))
    }

    /// Changes a message this webhook sent.
    pub async fn edit_message(
        &self,
        message_id: Snowflake,
        request: &EditWebhookMessageRequest,
    ) -> Result<Message> {
        let bytes = self
            .send(
                Method::PATCH,
                &format!("/messages/{message_id}"),
                Some(Self::json(request)?),
            )
            .await?;
        serde_json::from_slice(&bytes).map_err(|error| Error::Decode(error.to_string()))
    }

    /// Deletes a message this webhook sent.
    pub async fn delete_message(&self, message_id: Snowflake) -> Result<()> {
        self.send(Method::DELETE, &format!("/messages/{message_id}"), None)
            .await
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_webhook_urls_are_taken() {
        let token = format!("erawh_{}", "a".repeat(43));
        assert!(WebhookClient::new(&format!("https://evre.chat/v1/webhooks/12/{token}")).is_ok());
        assert!(
            WebhookClient::new(&format!("http://127.0.0.1:8080/v1/webhooks/12/{token}/")).is_ok()
        );
        for bad in [
            "https://evre.chat/v1/webhooks/12".to_owned(),
            format!("https://evre.chat/v1/webhooks/x/{token}"),
            format!("https://evre.chat/v1/webhooks/12/erabot_{}", "a".repeat(43)),
            format!("https://evre.chat/v1/webhooks/12/{token}?wait=true"),
            format!("ftp://evre.chat/v1/webhooks/12/{token}"),
            "kaan".to_owned(),
        ] {
            assert!(WebhookClient::new(&bad).is_err(), "{bad}");
        }
        // The URL never shows in debug output.
        let hook =
            WebhookClient::new(&format!("https://evre.chat/v1/webhooks/12/{token}")).unwrap();
        assert!(!format!("{hook:?}").contains("erawh_"));
    }
}
