//! Community activity statistics and XP / level leaderboard REST types (ADR-180).

use serde::{Deserialize, Serialize};

use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// Maximum rows returned by one leaderboard query.
pub const MAX_STATS_PAGE: u32 = 100;

/// Default rows returned by a leaderboard query.
pub const DEFAULT_STATS_PAGE: u32 = 50;

/// Sort column for `GET /v1/guilds/{guild}/stats`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatsSort {
    /// Highest XP and level first (the default).
    #[default]
    Xp,
    /// Most time spent in voice channels.
    Voice,
    /// Most verified active speaking time.
    Speaking,
    /// Most messages sent.
    Messages,
    /// Most time sharing screen / streaming.
    Stream,
    /// Most time listening in voice with a music bot.
    Music,
    /// A sort added by a newer build; falls back to [`Self::Xp`].
    #[serde(other)]
    Unknown,
}

impl StatsSort {
    /// Wire / query string name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Xp | Self::Unknown => "xp",
            Self::Voice => "voice",
            Self::Speaking => "speaking",
            Self::Messages => "messages",
            Self::Stream => "stream",
            Self::Music => "music",
        }
    }
}

/// Query parameters for `GET /v1/guilds/{guild}/stats`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildStatsQuery {
    /// Sort column (`xp`, `voice`, `speaking`, `messages`, `stream`, `music`).
    #[serde(default)]
    pub sort: StatsSort,
    /// Maximum leaderboard entries (1..=100, default 50).
    #[serde(default)]
    pub limit: Option<u32>,
    /// Row offset for pagination (default 0).
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Aggregate activity totals across all members of a community.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildActivityTotals {
    /// Number of members with recorded activity.
    pub active_members: u64,
    /// Sum of XP across all members.
    pub total_xp: u64,
    /// Sum of messages sent across the community.
    pub message_count: u64,
    /// Sum of reactions given across the community.
    pub reactions_given: u64,
    /// Sum of reactions received across the community.
    pub reactions_received: u64,
    /// Sum of active (non-deafened) voice seconds across the community.
    pub voice_seconds: u64,
    /// Sum of active speaking seconds across the community.
    pub speaking_seconds: u64,
    /// Sum of screen-sharing seconds across the community.
    pub stream_seconds: u64,
    /// Sum of music-bot listening seconds across the community.
    pub music_seconds: u64,
}

/// One member's activity counters, level, and rank within a community.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberActivityEntry {
    /// Member's user ID.
    pub user_id: Snowflake,
    /// 1-based rank under the active sort (or by XP for single-member lookups).
    pub rank: u32,
    /// Cumulative XP in this community.
    pub xp: u64,
    /// Current level derived from `xp`.
    pub level: u32,
    /// XP earned inside the current level.
    pub level_xp: u64,
    /// XP needed to advance from `level` to `level + 1`.
    pub next_level_xp: u64,
    /// Total messages sent by this member in this community.
    pub message_count: u64,
    /// Total reactions given by this member.
    pub reactions_given: u64,
    /// Total reactions received on this member's messages.
    pub reactions_received: u64,
    /// Total active (non-deafened) voice seconds in this community.
    pub voice_seconds: u64,
    /// Total verified speaking seconds in this community.
    pub speaking_seconds: u64,
    /// Total screen-sharing seconds in this community.
    pub stream_seconds: u64,
    /// Total voice seconds spent listening with an active music bot.
    pub music_seconds: u64,
    /// When this member last earned activity, if ever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active_at: Option<Timestamp>,
}

/// `GET /v1/guilds/{guild}/stats`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildStatsResponse {
    /// Whether leveling & XP tracking is enabled in this community.
    pub levels_enabled: bool,
    /// Sort column applied to [`Self::leaderboard`].
    pub sort: StatsSort,
    /// Community-wide totals across all active members.
    pub totals: GuildActivityTotals,
    /// The caller's own entry (zeroed if no activity yet).
    pub me: MemberActivityEntry,
    /// Ranked members of the community (bots excluded).
    pub leaderboard: Vec<MemberActivityEntry>,
}
