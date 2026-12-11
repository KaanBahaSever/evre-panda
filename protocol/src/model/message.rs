use serde::{Deserialize, Serialize};

use crate::model::{ActionRow, Embed, Gif, Poll, Reaction, User};
use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// System-generated message kinds (ADR-179, ADR-180). Older clients ignore
/// [`Message::system_kind`] and render [`Message::content`] as a readable
/// fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageSystemKind {
    /// A new member joined the community (posted in `system_channel_id`).
    MemberJoin,
    /// A member advanced to a new community level (ADR-180).
    LevelUp,
    /// A system kind introduced after this build; rendered via `content`.
    #[serde(other)]
    Unknown,
}

impl MessageSystemKind {
    /// Wire / database name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MemberJoin => "memberJoin",
            Self::LevelUp => "levelUp",
            Self::Unknown => "unknown",
        }
    }

    /// Parses a stored database name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "memberJoin" | "member_join" => Some(Self::MemberJoin),
            "levelUp" | "level_up" => Some(Self::LevelUp),
            _ => None,
        }
    }
}

/// A chat message. Its creation time is encoded in its ID
/// ([`Message::created_at`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Message ID.
    pub id: Snowflake,
    /// Channel the message was sent in.
    pub channel_id: Snowflake,
    /// Author's user ID.
    pub author_id: Snowflake,
    /// Markdown text.
    pub content: String,
    /// Client-generated ULID from the outbox (§8.1). The server dedupes sends
    /// on `(author_id, nonce)` and echoes the nonce back so the client can
    /// match the acknowledgement to its pending send.
    pub nonce: Option<String>,
    /// When the message was last edited; `None` if never.
    pub edited_at: Option<Timestamp>,
    /// Uploaded files.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// IDs of mentioned users: the `<@id>` mentions of the text, plus the
    /// replied message's author when the reply pings them
    /// ([`MessageReply::mention`]). People who blocked the author are left
    /// out (as of the send or the last edit): for them it is no mention.
    #[serde(default)]
    pub mentions: Vec<Snowflake>,
    /// The message this one answers (§8.1 replies). Left out for plain
    /// messages and by older servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<MessageReply>,
    /// Rows of buttons under the message (§8.1 components). Only bots send
    /// them; a click is an interaction for the bot. Left out when empty;
    /// older clients ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ActionRow>,
    /// A bot's answer to an interaction that only the person who clicked
    /// sees: never stored, delivered as `ephemeralMessage` (not
    /// `messageCreate`) to that person's sessions only, gone after a
    /// reload. Its `reply` names the message whose button was clicked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ephemeral: bool,
    /// The author, sent only when they are no longer in the place the
    /// message is in (they left the guild, were kicked or banned, left the
    /// group DM, or the account was purged: then `deleted`), so clients that
    /// look authors up among the members can still render them (ADR-090).
    /// Left out for current members and participants, and by older
    /// servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Box<User>>,
    /// Reactions under the message, one entry per emoji in the order of
    /// their first reaction (§8.1 reactions, ADR-108), with `me` for the
    /// caller. Filled by REST answers (history pages, an edit's or retry's
    /// answer); `messageCreate` and `messageUpdate` never carry them,
    /// because `me` differs per viewer: clients keep the reactions they
    /// have on `messageUpdate` and follow the `messageReaction*` events.
    /// Left out when empty; older clients ignore it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
    /// *Düz metin* (contract `rich-messages.md` §1.1): `content` shows
    /// exactly as typed, only mentions and bare links active; no Markdown.
    /// Left out when false; older clients ignore it and render Markdown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// The message's poll (§1.2, ADR-125). `results[].me` follows the rule
    /// of reactions: REST answers carry the caller's, `messageCreate` and
    /// `messageUpdate` never (clients keep theirs and follow
    /// `messagePollVote`). Editing the message never changes it. Left out
    /// without a poll; older clients ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Poll>,
    /// The language the text is written in, an ISO 639-1 code (`tr`, `en`,
    /// `fr`, …), detected by the server on send and edit (ADR-140; code,
    /// math, mentions and links are left out first). Left out when the text
    /// is too short or mixed to tell, and by older servers. Clients use it
    /// to offer "Çevir" (or translate automatically) when it is not one of
    /// the reader's languages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Embed cards under the text (ADR-138), at most
    /// [`MAX_EMBEDS`](crate::rest::limits::MAX_EMBEDS). Sent by webhooks
    /// and bots only. Left out when empty; older clients ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// The webhook that sent the message (ADR-138): then `authorId` is the
    /// webhook's ID, [`Self::author`] is always set and carries the name
    /// (and avatar) shown for this message, and clients mark it with a
    /// "WEBHOOK" tag. Members cannot edit it; whoever has
    /// `MANAGE_WEBHOOKS` changes it through the webhook. Left out for
    /// every other message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook_id: Option<Snowflake>,
    /// An avatar image the webhook named for this message only
    /// (`avatarUrl` of the execute body, `http(s)`), shown instead of the
    /// webhook's own avatar. It is an external image: clients load it only
    /// from `https`, only when the viewer allows external images, and fall
    /// back to [`Self::author`]'s avatar otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook_avatar_url: Option<String>,
    /// A GIF message (ADR-144): the GIF as the provider described it when
    /// it was sent (the server resolved
    /// [`CreateMessageRequest::gif`](crate::rest::CreateMessageRequest::gif)).
    /// `content` holds the GIF's page link ([`Gif::url`]), so clients and
    /// servers that do not know `gif` show a plain link; clients that do
    /// show the clip (muted, looping, size-capped like an image) with the
    /// provider's attribution and hide `content` while it is that link.
    /// Its media are external: loaded only under the external-media rule.
    /// Left out for every other message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif: Option<Gif>,
    /// System-generated event kind (e.g. `memberJoin` welcome message,
    /// `levelUp` celebration; ADR-179, ADR-180). `None` for normal user/bot
    /// messages. Older clients ignore this field and render `content`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_kind: Option<MessageSystemKind>,
}

impl Message {
    /// When the message was created (derived from its ID).
    #[must_use]
    pub const fn created_at(&self) -> Timestamp {
        self.id.timestamp()
    }
}

/// What a reply shows of the message it answers: enough for the quote line
/// above the reply without loading the original (§8.1 replies). The server
/// fills it from the original's current state whenever it returns the
/// reply; clients update it when the original changes
/// (`messageUpdate` / `messageDelete` of `message_id`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReply {
    /// The message answered, always in the same channel.
    pub message_id: Snowflake,
    /// Its author; `None` once it was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Snowflake>,
    /// The start of its text on one line: whitespace runs collapsed to one
    /// space, at most [`REPLY_SNIPPET_LEN`](crate::rest::limits::REPLY_SNIPPET_LEN)
    /// characters, ending in `…` when cut, never inside a `<@id>`. Empty
    /// when it has only attachments or was deleted.
    #[serde(default)]
    pub snippet: String,
    /// How many files it has (clients show "attachment" for an empty
    /// snippet).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attachment_count: u32,
    /// The original was deleted; only `message_id` is left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// The reply pings the original's author: they are in
    /// [`Message::mentions`] and it counts as a mention for them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mention: bool,
    /// The original's author, under the same rule as [`Message::author`]:
    /// only when they are no longer in the place the message is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Box<User>>,
    /// The original is a *Düz metin* message: clients show its snippet with
    /// the markers as typed (a Markdown original's snippet drops them).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// The original is a voice message of this length (its one
    /// attachment's [`VoiceInfo::duration_ms`]): clients show
    /// "🎤 Sesli mesaj (0:42)" instead of the attachment line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_duration_ms: Option<u32>,
}

impl MessageReply {
    /// A reply to a message that no longer exists.
    #[must_use]
    pub const fn deleted(message_id: Snowflake, mention: bool) -> Self {
        Self {
            message_id,
            author_id: None,
            snippet: String::new(),
            attachment_count: 0,
            deleted: true,
            mention,
            author: None,
            plain: false,
            voice_duration_ms: None,
        }
    }
}

// serde's `skip_serializing_if` passes a reference.
const fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Metadata of an uploaded file (§8.3). The download URL is signed by the
/// server whenever it returns the attachment and is not stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    /// Attachment ID.
    pub id: Snowflake,
    /// Original file name.
    pub filename: String,
    /// MIME type, if known.
    pub content_type: Option<String>,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Pixel width for images and videos.
    pub width: Option<u32>,
    /// Pixel height for images and videos.
    pub height: Option<u32>,
    /// Signed download URL (absolute, expires after a few days; the server
    /// signs a fresh one each time it returns the message).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Set for a voice message's recording (contract `rich-messages.md`
    /// §1.3, ADR-126): an AAC `.m4a` uploaded with its duration and
    /// waveform. Left out for every other file; older clients show it as a
    /// file card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceInfo>,
    /// A ThumbHash of the image, base64url without padding (contract
    /// `image-compression.md` §2, ADR-127): clients paint it blurred in
    /// the `width` × `height` box until the image loaded. Stored as the
    /// uploader sent it (at most
    /// [`MAX_PLACEHOLDER_BYTES`](crate::rest::limits::MAX_PLACEHOLDER_BYTES));
    /// left out without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The high-quality original of this (compressed) image, when its
    /// uploader shared one (§3): the lightbox loads it. The original is
    /// never listed in `Message.attachments` itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd: Option<HdImage>,
    /// The server is compressing this image (an upload the client did not
    /// compress; contract `image-compression.md` §5, ADR-130). A
    /// `messageUpdate` with the result follows: the compressed image, or
    /// the original as a download (`application/octet-stream`) when it
    /// could not be processed. Left out when `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub processing: bool,
}

// serde's `skip_serializing_if` passes a reference.
const fn is_false(value: &bool) -> bool {
    !*value
}

/// The HD original of an image attachment ([`Attachment::hd`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdImage {
    /// The original's own attachment ID (its downloads go by it).
    pub id: Snowflake,
    /// Its file name.
    #[serde(default)]
    pub filename: String,
    /// Signed download URL, like [`Attachment::url`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Size in bytes.
    pub size: u64,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// `image/png`, `image/jpeg` or `image/webp`.
    pub content_type: String,
}

/// What a voice message's attachment carries besides the file
/// ([`Attachment::voice`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    /// The recording's length in milliseconds,
    /// [`VOICE_DURATION_MS`](crate::rest::limits::VOICE_DURATION_MS).
    pub duration_ms: u32,
    /// Its amplitude (0..=255 per byte) in equal time buckets, base64url
    /// without padding: 1 to
    /// [`MAX_VOICE_WAVEFORM_BYTES`](crate::rest::limits::MAX_VOICE_WAVEFORM_BYTES)
    /// bytes (clients send
    /// [`VOICE_WAVEFORM_BUCKETS`](crate::rest::limits::VOICE_WAVEFORM_BUCKETS)).
    pub waveform: String,
}

impl Message {
    /// The message's voice recording, when it is a voice message (one
    /// attachment with [`Attachment::voice`]).
    #[must_use]
    pub fn voice(&self) -> Option<&Attachment> {
        self.attachments
            .iter()
            .find(|attachment| attachment.voice.is_some())
    }
}
