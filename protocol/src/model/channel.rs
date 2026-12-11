use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::model::PermissionOverwrite;
use crate::snowflake::Snowflake;

/// What kind of channel this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelKind {
    /// Groups other channels; has no content of its own.
    Category,
    /// Text chat.
    Text,
    /// Voice room (one LiveKit room per channel).
    Voice,
    /// Text channel for announcements.
    Announcement,
    /// A kind introduced after this build. Decoded only, never sent; clients
    /// should hide such channels.
    #[serde(other)]
    Unknown,
}

/// Default codec profile for voice tracks in a channel (architecture.md §6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioProfile {
    /// Mono speech, Opus `voip`, 64 kbit/s by default.
    Voice,
    /// Mono speech at higher bitrate.
    HdVoice,
    /// Stereo, Opus `audio`, no DTX.
    Studio,
}

impl AudioProfile {
    /// The bitrate range (kbit/s) this profile is designed for (§6.3). The
    /// effective maximum is further capped by the guild's plan.
    #[must_use]
    pub const fn bitrate_range_kbps(self) -> RangeInclusive<u32> {
        match self {
            Self::Voice => 32..=128,
            Self::HdVoice => 96..=128,
            Self::Studio => 128..=256,
        }
    }
}

/// TeamSpeak-style voice channel options (§10).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSettings {
    /// Maximum users in the room; `None` means no per-channel cap (the plan's
    /// concurrent voice limit still applies).
    pub max_users: Option<u32>,
    /// Default codec profile for voice tracks.
    pub audio_profile: AudioProfile,
    /// Maximum voice bitrate in kbit/s, capped by the guild's plan.
    pub max_bitrate_kbps: u32,
    /// Everyone must use push-to-talk. Voice activation is allowed only when
    /// this is `false` and the member has `USE_VOICE_ACTIVITY`.
    #[serde(default)]
    pub force_push_to_talk: bool,
    /// How the room's voice travels ("Bağlantı yolu", ADR-159, contract
    /// `docs/contracts/direct-voice.md`). On reads a direct channel says
    /// `direct` and a server channel leaves it out, as before ADR-159. On
    /// writes an absent value keeps the stored one, so an older app that
    /// edits the bitrate does not switch a direct channel back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<VoicePath>,
}

impl VoiceSettings {
    /// The effective path: [`VoicePath::Server`] unless the channel says
    /// otherwise.
    #[must_use]
    pub fn path(&self) -> VoicePath {
        self.path.unwrap_or(VoicePath::Server)
    }

    /// Whether the room's voice goes directly between devices.
    #[must_use]
    pub fn is_direct(&self) -> bool {
        self.path() == VoicePath::Direct
    }
}

/// How a voice room's voice travels (ADR-159).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoicePath {
    /// Through the server's SFU (LiveKit), the default.
    Server,
    /// Directly between the devices in the room: one peer connection per
    /// pair, STUN only, at most
    /// [`DIRECT_VOICE_MAX_MEMBERS`](crate::rest::DIRECT_VOICE_MAX_MEMBERS)
    /// people. The server relays the signalling only.
    Direct,
    /// A path introduced after this build: list the channel, do not join
    /// it ("Güncelle"). Never sent.
    #[serde(other)]
    Unknown,
}

impl VoicePath {
    /// The stored and wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Direct => "direct",
            Self::Unknown => "unknown",
        }
    }
}

/// How a channel's name sits in the channel list (ADR-139, TeamSpeak's
/// `[cspacer]`): a centred name has no icon and can serve as a divider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelNameAlign {
    /// Centred, without an icon.
    Center,
    /// Right-aligned.
    Right,
    /// The usual place, after the channel's icon. Also what a value
    /// introduced after this build decodes to (serde wants it last).
    #[default]
    #[serde(other)]
    Left,
}

impl ChannelNameAlign {
    /// `left`, the default: left out of a [`Channel`] on the wire.
    #[must_use]
    pub const fn is_left(&self) -> bool {
        matches!(self, Self::Left)
    }
}

/// A channel in a guild.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    /// Channel ID.
    pub id: Snowflake,
    /// Owning guild.
    pub guild_id: Snowflake,
    /// Channel kind.
    pub kind: ChannelKind,
    /// Display name.
    pub name: String,
    /// The category this channel sits in; `None` for top-level channels and
    /// categories.
    pub parent_id: Option<Snowflake>,
    /// Sort order among siblings, ascending.
    pub position: i32,
    /// Channel topic shown in the header.
    pub topic: Option<String>,
    /// Voice options; set for voice channels only.
    pub voice: Option<VoiceSettings>,
    /// The channel's effective permission overwrites. Keeping them in sync
    /// with the parent category is a server concern.
    #[serde(default)]
    pub permission_overwrites: Vec<PermissionOverwrite>,
    /// Where the name sits in the channel list (ADR-139); left out when
    /// `left`, so older clients see nothing new.
    #[serde(default, skip_serializing_if = "ChannelNameAlign::is_left")]
    pub name_align: ChannelNameAlign,
}
