use serde::{Deserialize, Serialize};

use crate::model::{ActionRow, CreatePoll, Embed};
use crate::snowflake::Snowflake;

/// `POST /v1/channels/{channel}/messages` (needs `SEND_MESSAGES`).
///
/// The message is persisted before it is acknowledged or dispatched (§8.1).
/// Sends are idempotent per `(author, nonce)`: retrying with the same nonce
/// returns the already stored message instead of creating a second one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMessageRequest {
    /// Markdown text.
    pub content: String,
    /// Client-generated ULID from the outbox.
    #[serde(default)]
    pub nonce: Option<String>,
    /// Uploads to attach (`POST /v1/channels/{channel}/attachments`, at most
    /// [`MAX_MESSAGE_ATTACHMENTS`]); with attachments the text may be empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachment_ids: Vec<crate::Snowflake>,
    /// The message this one answers (§8.1 replies): a message of the same
    /// channel (`400` on `replyTo` otherwise), which needs
    /// `READ_MESSAGE_HISTORY`. Older servers ignore it and store a plain
    /// message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Snowflake>,
    /// With `reply_to`: ping the original's author (the composer's "@"
    /// toggle). They are added to the reply's mentions, so it counts as a
    /// mention for them, unless it is the sender or they are no longer in
    /// the channel. Ignored without `reply_to`; default `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mention_replied: bool,
    /// Rows of buttons under the message (§8.1 components): bots only (a
    /// person sending any is a `403`), at most
    /// [`MAX_COMPONENT_ROWS`](super::limits::MAX_COMPONENT_ROWS) rows; with
    /// components the text may be empty. Older servers ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ActionRow>,
    /// Send as *Düz metin* (contract `rich-messages.md` §1.1): shown exactly
    /// as typed. Default `false` (Markdown); older servers ignore it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// A poll with the message (§1.2): then the text may be empty, and no
    /// attachments may be linked (`400`). Guild text and announcement
    /// channels (`SEND_MESSAGES`) and DMs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<CreatePoll>,
    /// Embed cards (ADR-138): bots only (a person sending any is a `403`),
    /// at most [`MAX_EMBEDS`](super::limits::MAX_EMBEDS); with embeds the
    /// text may be empty. Older servers ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// A GIF from `GET /v1/gifs/*` (ADR-144): people only (`403` for
    /// bots), no attachments or poll with it (`400`); `503`
    /// `GifsUnavailable` when the server has no GIF provider, `400` on
    /// `gif` when the provider does not know it. `content` should be the
    /// GIF's [`Gif::url`](crate::model::Gif::url): the server stores that
    /// link as the text whatever was sent (other text is refused), and an
    /// older server, which ignores `gif`, stores it as a plain link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif: Option<super::SendGif>,
}

impl CreateMessageRequest {
    /// A Markdown text message.
    #[must_use]
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            ..Self::default()
        }
    }

    /// Sends it as *Düz metin* (`true`) or Markdown (`false`): the text
    /// shows exactly as typed.
    #[must_use]
    pub const fn plain(mut self, plain: bool) -> Self {
        self.plain = plain;
        self
    }

    /// Adds a poll (the text may then be empty; no attachments).
    #[must_use]
    pub fn with_poll(mut self, poll: CreatePoll) -> Self {
        self.poll = Some(poll);
        self
    }

    /// Makes it a reply to `message_id`, pinging its author with `mention`.
    #[must_use]
    pub const fn reply_to(mut self, message_id: Snowflake, mention: bool) -> Self {
        self.reply_to = Some(message_id);
        self.mention_replied = mention;
        self
    }
}

/// Attachments per message at most.
pub const MAX_MESSAGE_ATTACHMENTS: usize = 10;

/// `PATCH /v1/channels/{channel}/messages/{message}` (author only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMessageRequest {
    /// New Markdown text.
    pub content: String,
    /// New components (bots only): absent keeps them, `[]` removes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<ActionRow>>,
    /// The new mode (contract `rich-messages.md` §1.1): absent keeps it,
    /// `true` makes it *Düz metin*, `false` Markdown. (The contract calls
    /// this body `EditMessageRequest`.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain: Option<bool>,
    /// New embeds (bots only): absent keeps them, `[]` removes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embeds: Option<Vec<Embed>>,
}

impl UpdateMessageRequest {
    /// New text, components unchanged.
    #[must_use]
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            components: None,
            plain: None,
            embeds: None,
        }
    }
}

/// Query of `GET /v1/channels/{channel}/messages` (needs `VIEW_CHANNEL` and
/// `READ_MESSAGE_HISTORY`).
///
/// The response is always sorted by ID ascending (oldest first):
///
/// - `after` only: the first `limit` messages after `after` (catch-up sync
///   after a long disconnect, §8.1; page on with the last ID);
/// - `before` only: the `limit` messages right before `before` (scrolling up;
///   page on with the first ID);
/// - both: messages strictly between them, oldest first, up to `limit`;
/// - neither: the newest `limit` messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageQuery {
    /// Only messages with a smaller ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Snowflake>,
    /// Only messages with a larger ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Snowflake>,
    /// Page size, 1 to [`MAX_MESSAGE_PAGE`](super::limits::MAX_MESSAGE_PAGE);
    /// default [`DEFAULT_MESSAGE_PAGE`](super::limits::DEFAULT_MESSAGE_PAGE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// `PUT /v1/channels/{channel}/messages/{message}/poll/votes` (contract
/// `rich-messages.md` §1.2): the caller's whole vote set, replacing the
/// earlier one atomically; `[]` withdraws it. More than one ID without
/// multiselect, an unknown ID, or a closed or expired poll is a `400`.
/// Answers `204`; everyone who sees the channel gets `messagePollVote`
/// with the new totals.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VotePollRequest {
    /// The answers voted for (duplicates count once).
    #[serde(default)]
    pub answer_ids: Vec<u8>,
}

/// Query of `GET /v1/channels/{channel}/messages/{message}/poll/votes/{answer}`
/// (needs `VIEW_CHANNEL` and `READ_MESSAGE_HISTORY`): who voted for the
/// answer, in the order they did. Page on with the last user's ID as
/// `after`, like [`ReactionUsersQuery`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollVotersQuery {
    /// Only the users who voted for it after this user did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Snowflake>,
    /// Page size, 1 to
    /// [`MAX_POLL_VOTERS_PAGE`](super::limits::MAX_POLL_VOTERS_PAGE); default
    /// [`DEFAULT_POLL_VOTERS_PAGE`](super::limits::DEFAULT_POLL_VOTERS_PAGE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Query of `POST /v1/channels/{channel}/attachments`, all optional; at
/// most one of the three kinds per upload (`400` otherwise).
///
/// - **Voice** (contract `rich-messages.md` §1.3, ADR-126):
///   `voiceDurationMs` and `voiceWaveform` together make it a voice
///   message's recording: `audio/mp4` (or `audio/aac`, `audio/x-m4a`) of at
///   most [`MAX_VOICE_BYTES`](super::limits::MAX_VOICE_BYTES).
/// - **Placeholder** (`image-compression.md` §2, ADR-127): a ThumbHash for
///   an image (PNG, JPEG, GIF or WebP).
/// - **HD original** (§3): `hdOf` names the caller's pending image upload
///   in this channel that this PNG, JPEG or WebP is the original of; `403`
///   `HdNotAllowed` for people who may not share HD. Answers the cover
///   with its [`hd`](crate::Attachment::hd).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadQuery {
    /// The recording's length,
    /// [`VOICE_DURATION_MS`](super::limits::VOICE_DURATION_MS).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_duration_ms: Option<u32>,
    /// The waveform, base64url (padding optional; stored and returned
    /// without), 1 to
    /// [`MAX_VOICE_WAVEFORM_BYTES`](super::limits::MAX_VOICE_WAVEFORM_BYTES)
    /// bytes decoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_waveform: Option<String>,
    /// The image's ThumbHash, base64url (padding optional; stored and
    /// returned without), 1 to
    /// [`MAX_PLACEHOLDER_BYTES`](super::limits::MAX_PLACEHOLDER_BYTES)
    /// bytes decoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The pending (compressed) image this upload is the HD original of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_of: Option<Snowflake>,
}

/// Query of `GET /v1/channels/{channel}/messages/{message}/reactions/{emoji}`
/// (needs `VIEW_CHANNEL` and `READ_MESSAGE_HISTORY`): who reacted with
/// `emoji`, in the order they reacted. Page on with the last user's ID as
/// `after`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionUsersQuery {
    /// Only the users who reacted after this user did (a user who is not
    /// among them answers an empty page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Snowflake>,
    /// Page size, 1 to
    /// [`MAX_REACTION_USERS_PAGE`](super::limits::MAX_REACTION_USERS_PAGE);
    /// default
    /// [`DEFAULT_REACTION_USERS_PAGE`](super::limits::DEFAULT_REACTION_USERS_PAGE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// `POST /v1/channels/{channel}/messages/{message}/attachments/{attachment}/transcript`
/// (ADR-136, "Metne çevir"): the transcript of a voice message's recording,
/// for anyone who may read the channel (`VIEW_CHANNEL` and
/// `READ_MESSAGE_HISTORY`; in a DM its participants). `200` with this when
/// it is stored (one per recording, the same for everyone); `202` with
/// [`TranscriptPending`] while it is queued or running, and the caller's
/// sessions get `attachmentTranscript` when it is done (or failed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    /// What was said, as recognised (may be empty: no speech).
    pub text: String,
    /// The language detected, an ISO 639-1 code (`tr`, `en`, …).
    pub language: String,
    /// The length of the audio transcribed (at most
    /// [`MAX_TRANSCRIBED_MS`](super::limits::MAX_TRANSCRIBED_MS)).
    pub duration_ms: u32,
    /// The model that made it (e.g. `whisper-small-q5_1`).
    pub model: String,
}

/// The `202` answer of the transcript request: the transcript is not ready
/// yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptPending {
    /// Waiting in the queue or being transcribed.
    pub state: TranscriptState,
}

/// Where a pending transcript is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscriptState {
    /// Waiting for the worker (one recording at a time).
    Queued,
    /// The worker is on it.
    Running,
}
