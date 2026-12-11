//! Core data models shared by REST and the gateway (architecture.md §9.1).

mod channel;
mod component;
mod dm;
mod embed;
pub mod emoji;
mod gif;
mod guild;
mod interaction;
mod invite;
mod member;
mod message;
mod overwrite;
mod poll;
mod presence;
mod reaction;
mod relationship;
mod role;
mod tag;
mod user;
mod voice;

pub use channel::{AudioProfile, Channel, ChannelKind, ChannelNameAlign, VoicePath, VoiceSettings};
pub use component::{ActionRow, Button, ButtonStyle, Component};
pub use dm::DmChannel;
pub use embed::{
    AllowedMentions, Embed, EmbedAuthor, EmbedField, EmbedFooter, EmbedMedia, MentionParse,
    parse_rfc3339,
};
pub use emoji::{CustomEmoji, EmojiToken};
pub use gif::{Gif, GifMedia, MAX_GIF_BLUR_BYTES, PROVIDER_KLIPY};
pub use guild::{Guild, GuildAccess, GuildCategory};
pub use interaction::{Interaction, InteractionKind};
pub use invite::Invite;
pub use member::Member;
pub use message::{Attachment, HdImage, Message, MessageReply, MessageSystemKind, VoiceInfo};
pub use overwrite::{OverwriteTarget, PermissionOverwrite};
pub use poll::{
    CreatePoll, CreatePollAnswer, DEFAULT_POLL_DURATION_HOURS, Poll, PollAnswer, PollResult,
};
pub use presence::{Device, DeviceForm, Platform, PresenceStatus, StatusSetting};
pub use reaction::{MAX_EMOJI_PATH_BYTES, Reaction, ReactionEmoji, apply_reaction};
pub use relationship::{Relationship, RelationshipKind};
pub use role::Role;
pub use tag::{
    DEFAULT_TAG_BACKGROUND, GuildTag, MAX_TAG_GRAPHEMES, MIN_TAG_CONTRAST, TAG_DARK_TEXT,
    TAG_LIGHT_TEXT, TagFont, TagGradient, TagShape, TagStyle, WornTag, auto_text_color,
    contrast_ratio, relative_luminance,
};
pub use user::{BadgeId, CARD_PATTERNS, User, is_valid_card_pattern};

/// [`tag::lenient`] for a [`WornTag`] outside this module.
pub(crate) fn lenient_tag<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<WornTag>, D::Error> {
    tag::lenient(deserializer)
}

/// [`tag::lenient`] for any value outside this module: `None` when it does
/// not decode (a newer server's value).
pub(crate) fn lenient_value<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    tag::lenient(deserializer)
}
pub use voice::{
    CAMERA_IDENTITY_SUFFIX, CameraSource, StreamInfo, StreamMode, VoiceDevice, VoiceState,
};
