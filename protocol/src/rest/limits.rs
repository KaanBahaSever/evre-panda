//! Input limits enforced by the server. Clients check them before sending so
//! users see problems immediately. Lengths count Unicode scalar values
//! (`str::chars`), not bytes.

use std::ops::RangeInclusive;

/// Username length. Allowed characters: ASCII letters, digits, `_`, `.`, `-`.
pub const USERNAME_LEN: RangeInclusive<usize> = 2..=32;

/// Password length.
pub const PASSWORD_LEN: RangeInclusive<usize> = 8..=128;

/// Display name length.
pub const DISPLAY_NAME_LEN: RangeInclusive<usize> = 1..=32;

/// Guild nickname length (characters, after trimming; ADR-131).
pub const NICK_LEN: RangeInclusive<usize> = 1..=32;

/// Guild name length.
pub const GUILD_NAME_LEN: RangeInclusive<usize> = 2..=100;

/// Channel name length.
pub const CHANNEL_NAME_LEN: RangeInclusive<usize> = 1..=100;

/// Maximum channel topic length.
pub const MAX_TOPIC_LEN: usize = 1024;

/// Role name length.
pub const ROLE_NAME_LEN: RangeInclusive<usize> = 1..=100;

/// Message content length.
pub const MESSAGE_LEN: RangeInclusive<usize> = 1..=4000;

/// Characters of the original's text a reply carries at most
/// (`MessageReply::snippet`, the `…` not counted).
pub const REPLY_SNIPPET_LEN: usize = 100;

/// Maximum message nonce length (a ULID has 26 characters).
pub const MAX_NONCE_LEN: usize = 64;

/// Messages returned by a history request when `limit` is not given.
pub const DEFAULT_MESSAGE_PAGE: u32 = 50;

/// Highest accepted `limit` for a history request.
pub const MAX_MESSAGE_PAGE: u32 = 100;

/// Maximum profile bio length (newlines allowed).
pub const MAX_BIO_LEN: usize = 190;

/// Maximum ban reason length (one line, §10).
pub const MAX_BAN_REASON_LEN: usize = 512;

/// Largest avatar or guild icon upload in bytes (8 MiB).
pub const MAX_AVATAR_BYTES: u64 = 8 * 1024 * 1024;

/// Largest user or guild banner upload in bytes (10 MiB).
pub const MAX_BANNER_BYTES: u64 = 10 * 1024 * 1024;

/// Largest width and height of an uploaded profile or guild image, in
/// pixels.
pub const MAX_IMAGE_SIDE: u32 = 4096;

/// Participants of a DM at most, the creator included: a 1:1 DM has two, a
/// group DM up to this many.
pub const MAX_DM_RECIPIENTS: usize = 10;

/// Group DM name length.
pub const DM_NAME_LEN: RangeInclusive<usize> = 1..=100;

/// Unread and mention counts of a read state stop here (§8.1): the server
/// counts at most this many messages per channel, and clients show this
/// value as "99+".
pub const MAX_UNREAD_COUNT: u32 = 100;

/// Rows of components under a message at most (§8.1 components).
pub const MAX_COMPONENT_ROWS: usize = 5;

/// Components in one row at most.
pub const MAX_ROW_COMPONENTS: usize = 5;

/// Characters of a button's label at most.
pub const BUTTON_LABEL_LEN: usize = 80;

/// Characters of a button's emoji at most (one emoji, which can be a
/// sequence of several code points).
pub const BUTTON_EMOJI_LEN: usize = 16;

/// Length of a component's `customId`.
pub const CUSTOM_ID_LEN: RangeInclusive<usize> = 1..=100;

/// Length of a link button's URL at most.
pub const MAX_BUTTON_URL_LEN: usize = 512;

/// How long the server waits for a bot's answer to an interaction (its
/// callback) before the click fails with `50400`, in milliseconds.
pub const INTERACTION_DEADLINE_MS: u64 = 3000;

/// How long after an interaction its bot may still send followups, in
/// seconds.
pub const INTERACTION_FOLLOWUP_SECS: u64 = 900;

/// Different emoji under one message at most (§8.1 reactions): reacting
/// with a new one beyond it is a `400` on `reactions`; reacting with one
/// already there always works.
pub const MAX_REACTIONS_PER_MESSAGE: usize = 20;

/// Default page of `GET …/reactions/{emoji}`.
pub const DEFAULT_REACTION_USERS_PAGE: u32 = 25;

/// Largest page of `GET …/reactions/{emoji}`.
pub const MAX_REACTION_USERS_PAGE: u32 = 100;

/// Reactions added or removed per user and minute (`429` beyond).
pub const REACTIONS_PER_MINUTE: u32 = 120;

/// Length of a poll's question (contract `rich-messages.md` §1.2).
pub const POLL_QUESTION_LEN: RangeInclusive<usize> = 1..=300;

/// Answers of a poll.
pub const POLL_ANSWERS: RangeInclusive<usize> = 2..=10;

/// Length of a poll answer's text.
pub const POLL_ANSWER_LEN: RangeInclusive<usize> = 1..=55;

/// Characters of a poll answer's emoji at most (one Unicode emoji, like a
/// button's, [`BUTTON_EMOJI_LEN`]).
pub const POLL_EMOJI_LEN: usize = 16;

/// How long a poll may be open, in hours (default
/// [`DEFAULT_POLL_DURATION_HOURS`](crate::model::DEFAULT_POLL_DURATION_HOURS)).
pub const POLL_DURATION_HOURS: RangeInclusive<u32> = 1..=168;

/// Vote changes per user and minute (`429` beyond).
pub const POLL_VOTES_PER_MINUTE: u32 = 60;

/// Default page of `GET …/poll/votes/{answer}`.
pub const DEFAULT_POLL_VOTERS_PAGE: u32 = 25;

/// Largest page of `GET …/poll/votes/{answer}`.
pub const MAX_POLL_VOTERS_PAGE: u32 = 100;

/// The content types a voice message's recording may have (contract
/// `rich-messages.md` §1.3: AAC-LC in MP4).
pub const VOICE_CONTENT_TYPES: [&str; 3] = ["audio/mp4", "audio/aac", "audio/x-m4a"];

/// Largest voice recording in bytes (8 MiB).
pub const MAX_VOICE_BYTES: u64 = 8 * 1024 * 1024;

/// A voice recording's length in milliseconds as the server accepts it (up
/// to 10 minutes).
pub const VOICE_DURATION_MS: RangeInclusive<u32> = 1..=600_000;

/// How long clients record at most, in milliseconds (5 minutes).
pub const VOICE_RECORDING_MAX_MS: u32 = 300_000;

/// Bytes of a voice waveform at most (decoded).
pub const MAX_VOICE_WAVEFORM_BYTES: usize = 256;

/// Buckets of the waveform clients send.
pub const VOICE_WAVEFORM_BUCKETS: usize = 100;

/// Transcripts one person may request in an hour (ADR-136; `429` beyond).
/// A transcript that is already stored is free.
pub const TRANSCRIPTS_PER_HOUR: u32 = 30;

/// The part of a voice recording that is transcribed, in milliseconds (the
/// clients' recording limit, 5 minutes); the rest of a longer file is not.
pub const MAX_TRANSCRIBED_MS: u32 = VOICE_RECORDING_MAX_MS;

/// Characters of a stored transcript at most (5 minutes of fast speech is
/// about 6 000).
pub const MAX_TRANSCRIPT_LEN: usize = 20_000;

/// Bytes of an image's ThumbHash placeholder at most (decoded; contract
/// `image-compression.md` §2).
pub const MAX_PLACEHOLDER_BYTES: usize = 64;

/// The content types an HD original may have (§3; no GIF: animations are
/// never compressed, so they need no original).
pub const HD_CONTENT_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

/// The long side clients compress chat images to, in pixels (§1).
pub const COMPRESSED_IMAGE_SIDE: u32 = 2048;

/// Largest file in a DM, in bytes (8 MiB; ADR-130, contract
/// `image-compression.md` §6). Voice messages and HD originals included.
/// Guild channels follow the guild plan's `max_file_size_bytes`.
pub const MAX_DM_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Bytes one person may keep in all of their DM files, pending uploads
/// included (250 MiB; ADR-130).
pub const DM_STORAGE_BYTES: u64 = 250 * 1024 * 1024;

/// Uploads one person may stream at the same time (ADR-130): client-core
/// queues the rest, the server answers more with `UploadsBusy`.
pub const MAX_CONCURRENT_UPLOADS_PER_USER: usize = 3;

/// Images (guild or DM) the server compresses itself when a client did not
/// (ADR-130, §5): a long side over [`COMPRESSED_IMAGE_SIDE`] or more bytes
/// than this. Never GIFs, animations or HD originals.
pub const SERVER_COMPRESS_OVER_BYTES: u64 = 2 * 1024 * 1024;

/// Embeds per message at most (ADR-138).
pub const MAX_EMBEDS: usize = 10;

/// Characters of an embed's title at most.
pub const EMBED_TITLE_LEN: usize = 256;

/// Characters of an embed's description at most.
pub const EMBED_DESCRIPTION_LEN: usize = 4096;

/// Fields of one embed at most.
pub const MAX_EMBED_FIELDS: usize = 25;

/// Characters of a field's name (1 at least).
pub const EMBED_FIELD_NAME_LEN: usize = 256;

/// Characters of a field's value (1 at least).
pub const EMBED_FIELD_VALUE_LEN: usize = 1024;

/// Characters of an embed's footer text at most.
pub const EMBED_FOOTER_LEN: usize = 2048;

/// Characters of an embed author's name at most.
pub const EMBED_AUTHOR_NAME_LEN: usize = 256;

/// Characters of every embed text of one message together
/// ([`Embed::text_len`](crate::model::Embed::text_len) summed) at most.
pub const EMBED_TOTAL_LEN: usize = 6000;

/// Characters of an embed URL (links and images) and of a webhook
/// message's `avatarUrl` at most.
pub const MAX_EMBED_URL_LEN: usize = 2048;

/// The largest embed colour (`0xRRGGBB`).
pub const MAX_EMBED_COLOR: u32 = 0xFF_FFFF;

/// Webhook name length (characters, after trimming), like a display name.
pub const WEBHOOK_NAME_LEN: RangeInclusive<usize> = 1..=80;

/// A webhook message's `username` override length (characters, after
/// trimming).
pub const WEBHOOK_USERNAME_LEN: RangeInclusive<usize> = 1..=80;

/// Webhooks of one channel at most (Discord's number).
pub const MAX_WEBHOOKS_PER_CHANNEL: usize = 15;

/// Webhooks of one guild at most.
pub const MAX_WEBHOOKS_PER_GUILD: usize = 100;

/// Messages one webhook may post per minute (all in a burst), through its
/// URL and from the app together (`429` beyond).
pub const WEBHOOK_EXECUTES_PER_MINUTE: u32 = 30;

/// Webhook messages the whole server accepts per minute (every webhook
/// together, `429` beyond).
pub const WEBHOOK_EXECUTES_GLOBAL_PER_MINUTE: u32 = 1200;

/// Requests with a wrong webhook token one client address may make per
/// minute before every webhook request from it is refused for a while.
pub const WEBHOOK_TOKEN_FAILURES_PER_MINUTE: u32 = 30;

/// Users an [`AllowedMentions`](crate::model::AllowedMentions) may list.
pub const MAX_ALLOWED_MENTION_USERS: usize = 100;
