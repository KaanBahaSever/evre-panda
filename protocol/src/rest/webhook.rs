//! Incoming webhooks (ADR-138, architecture.md §4.4 and §8.1 "Webhooks and
//! embeds"): a channel's secret URL that posts messages with embeds, for
//! tools such as CI, monitoring or feeds.
//!
//! A webhook is an account like a bot's (a [`User`](crate::User) with
//! `bot = true` whose ID is the webhook's), never a member, with no login:
//! its only credential is the token in its URL, of which the server keeps
//! only the SHA-256. Managing needs `MANAGE_WEBHOOKS` (guild-wide) and the
//! channel in view; posting from the app also `SEND_MESSAGES` there.

use serde::{Deserialize, Serialize};

use crate::gateway::Token;
use crate::lenient;
use crate::model::{AllowedMentions, Embed};
use crate::rest::media::{MediaKind, media_path};
use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// Prefix of webhook tokens (they are URL-safe: `erawh_` + 43 base64url
/// characters).
pub const WEBHOOK_TOKEN_PREFIX: &str = "erawh_";

/// A channel's webhook.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Webhook {
    /// The webhook's ID, also the `authorId` of its messages.
    pub id: Snowflake,
    /// The guild of its channel.
    pub guild_id: Snowflake,
    /// The text or announcement channel it posts to.
    pub channel_id: Snowflake,
    /// Its name, shown on its messages unless one names another.
    pub name: String,
    /// Content hash of its avatar ([`Self::avatar_path`], served like a
    /// user's); `None` is the default avatar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Who created it; `None` once that account is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator_id: Option<Snowflake>,
    /// When it was created.
    pub created_at: Timestamp,
}

impl Webhook {
    /// Path of the avatar image relative to the server's base URL.
    #[must_use]
    pub fn avatar_path(&self) -> Option<String> {
        let hash = self.avatar.as_deref()?;
        Some(media_path(MediaKind::Avatar, self.id, hash))
    }
}

/// A webhook with its token: the answer of creation and rotation, the
/// only time the token is ever shown. Its URL is
/// [`webhook_execute_path`] on the server's base URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookToken {
    /// The webhook.
    pub webhook: Webhook,
    /// Its new token.
    pub token: Token,
}

/// The path that executes a webhook, relative to the server's base URL
/// (`/v1/webhooks/{id}/{token}`). The token is a secret: never log it.
#[must_use]
pub fn webhook_execute_path(webhook_id: Snowflake, token: &str) -> String {
    format!("/v1/webhooks/{webhook_id}/{token}")
}

/// `POST /v1/channels/{channel}/webhooks` (needs `MANAGE_WEBHOOKS`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWebhookRequest {
    /// Its name ([`WEBHOOK_NAME_LEN`](super::limits::WEBHOOK_NAME_LEN)).
    pub name: String,
}

/// `PATCH /v1/webhooks/{webhook}` (needs `MANAGE_WEBHOOKS`); absent fields
/// stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWebhookRequest {
    /// A new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Another text or announcement channel of the guild to post to (the
    /// caller must see it and may send there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Snowflake>,
}

/// The body of `POST /v1/webhooks/{webhook}/{token}` (no `Authorization`)
/// and of the app's `POST /v1/webhooks/{webhook}/messages`. The text may
/// be empty with embeds; there are no files.
///
/// A body written for Discord is read as it is (ADR-169): its snake_case
/// names (`avatar_url`, `allowed_mentions`, an embed's `icon_url`), `null`
/// and blank strings for "nothing", numbers for text; what Evre does not
/// have (`tts`, `flags`, `components`, `thread_name`) is ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteWebhookRequest {
    /// Evre Markdown text (or plain with [`Self::plain`]), at most 4000
    /// characters.
    #[serde(default, deserialize_with = "lenient::text")]
    pub content: String,
    /// The name to show on this message instead of the webhook's
    /// ([`WEBHOOK_USERNAME_LEN`](super::limits::WEBHOOK_USERNAME_LEN)).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub username: Option<String>,
    /// An avatar to show on this message instead of the webhook's
    /// (`http(s)`, an external image: see [`Message::webhook_avatar_url`](crate::Message::webhook_avatar_url)).
    #[serde(
        default,
        alias = "avatar_url",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub avatar_url: Option<String>,
    /// Up to [`MAX_EMBEDS`](super::limits::MAX_EMBEDS) embeds.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lenient::null_default"
    )]
    pub embeds: Vec<Embed>,
    /// *Düz metin*: the text shows exactly as typed.
    #[serde(
        default,
        skip_serializing_if = "std::ops::Not::not",
        deserialize_with = "lenient::null_default"
    )]
    pub plain: bool,
    /// Which mentions ping; absent: user mentions do, nothing pings
    /// everyone.
    #[serde(
        default,
        alias = "allowed_mentions",
        skip_serializing_if = "Option::is_none"
    )]
    pub allowed_mentions: Option<AllowedMentions>,
}

/// Query of `POST /v1/webhooks/{webhook}/{token}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteWebhookQuery {
    /// Answer the stored [`Message`](crate::Message) (`200`) instead of
    /// `204`.
    #[serde(default)]
    pub wait: bool,
}

/// `PATCH /v1/webhooks/{webhook}/{token}/messages/{message}` and the app's
/// `PATCH /v1/webhooks/{webhook}/messages/{message}`: changes a message the
/// webhook sent; absent fields stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditWebhookMessageRequest {
    /// New text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// New embeds; `[]` removes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embeds: Option<Vec<Embed>>,
    /// The new mode: `true` *Düz metin*, `false` Markdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain: Option<bool>,
    /// Which mentions of the new text ping (as when executing).
    #[serde(
        default,
        alias = "allowed_mentions",
        skip_serializing_if = "Option::is_none"
    )]
    pub allowed_mentions: Option<AllowedMentions>,
}
