//! A guild's custom emoji (ADR-148; the model in
//! [`crate::model::emoji`]).
//!
//! - `GET /v1/guilds/{guild}/emojis` → `[CustomEmoji]` (members; oldest
//!   first).
//! - `POST /v1/guilds/{guild}/emojis?name=…` with the raw image as the body
//!   (`Content-Length` required, at most
//!   [`MAX_EMOJI_UPLOAD_BYTES`](crate::model::emoji::MAX_EMOJI_UPLOAD_BYTES);
//!   a PNG, JPEG, GIF or WebP told from its first bytes, never from
//!   `Content-Type`) → `201` [`CustomEmoji`](crate::CustomEmoji). Needs
//!   `MANAGE_EXPRESSIONS`; the guild's `custom_emoji_slots` (`403`
//!   `PlanLimitReached`); `400` on `name` when it is invalid or taken, on
//!   `body` when the image is unreadable or too large even scaled down;
//!   `503` while images cannot be processed.
//! - `PATCH /v1/guilds/{guild}/emojis/{emoji}` [`UpdateEmojiRequest`] →
//!   [`CustomEmoji`](crate::CustomEmoji) (`MANAGE_EXPRESSIONS`).
//! - `DELETE /v1/guilds/{guild}/emojis/{emoji}` → `204`
//!   (`MANAGE_EXPRESSIONS`). Messages keep their tokens (drawn as `:name:`);
//!   reactions with it stay.
//! - `GET /v1/emojis/{emoji}` → the image (no auth).
//!
//! Every change sends `guildEmojisUpdate` to the guild and is audited
//! (`emoji.create`, `emoji.update`, `emoji.delete`).

use serde::{Deserialize, Serialize};

/// Query of `POST /v1/guilds/{guild}/emojis`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEmojiQuery {
    /// The name as typed; stored normalized
    /// ([`normalize_emoji_name`](crate::model::emoji::normalize_emoji_name)).
    pub name: String,
}

/// `PATCH /v1/guilds/{guild}/emojis/{emoji}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEmojiRequest {
    /// The new name as typed (normalized like a new emoji's).
    pub name: String,
}
