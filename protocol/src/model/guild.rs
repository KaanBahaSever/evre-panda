use entitlements::{Overrides, PlanId};
use serde::{Deserialize, Serialize};

use crate::locale::Locale;
use crate::rest::{MediaKind, media_path};
use crate::snowflake::Snowflake;

/// Who may join a guild (ADR-095,
/// `docs/contracts/guild-access-and-discovery.md` §1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuildAccess {
    /// "Davetle katılım": only with an invite (the default, and every
    /// guild from before ADR-095).
    #[default]
    InviteOnly,
    /// "Katılıma kapalı": nobody new joins, invites stop working
    /// ([`ApiError::GuildClosed`](crate::ApiError::GuildClosed)); members
    /// stay.
    Closed,
    /// "Herkese açık": listed in Keşfet, anyone signed in joins; invites
    /// work too.
    Public,
    /// "Herkese açık, istekle": listed in Keşfet, joined by a request a
    /// moderator (`KICK_MEMBERS`) approves; invites still join directly.
    Request,
    /// A mode introduced after this build. Decoded only; the server
    /// refuses it.
    #[serde(other)]
    Unknown,
}

impl GuildAccess {
    /// Every mode, in the order the settings list them.
    pub const ALL: [Self; 4] = [Self::InviteOnly, Self::Closed, Self::Public, Self::Request];

    /// The wire name (and the stored value), e.g. `inviteOnly`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InviteOnly => "inviteOnly",
            Self::Closed => "closed",
            Self::Public => "public",
            Self::Request => "request",
            Self::Unknown => "unknown",
        }
    }

    /// The mode with this wire name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|access| access.as_str() == name)
    }

    /// Listed in Keşfet (`public` and `request`); such a guild needs a
    /// description and a category.
    #[must_use]
    pub const fn is_listed(self) -> bool {
        matches!(self, Self::Public | Self::Request)
    }
}

/// What a listed guild is about (Keşfet's category chips).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuildCategory {
    /// Oyun.
    Gaming,
    /// Müzik.
    Music,
    /// Sohbet.
    Chat,
    /// Eğitim.
    Education,
    /// Teknoloji.
    Tech,
    /// Sanat.
    Art,
    /// Spor.
    Sports,
    /// Diğer.
    Other,
    /// A category introduced after this build. Decoded only; the server
    /// refuses it.
    #[serde(other)]
    Unknown,
}

impl GuildCategory {
    /// Every category, in the order clients list them.
    pub const ALL: [Self; 8] = [
        Self::Gaming,
        Self::Music,
        Self::Chat,
        Self::Education,
        Self::Tech,
        Self::Art,
        Self::Sports,
        Self::Other,
    ];

    /// The wire name (and the stored value), e.g. `gaming`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gaming => "gaming",
            Self::Music => "music",
            Self::Chat => "chat",
            Self::Education => "education",
            Self::Tech => "tech",
            Self::Art => "art",
            Self::Sports => "sports",
            Self::Other => "other",
            Self::Unknown => "unknown",
        }
    }

    /// The category with this wire name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.as_str() == name)
    }
}

/// A guild ("server"): the tenant that owns channels, roles and a plan.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guild {
    /// Guild ID. Also the ID of its `@everyone` role.
    pub id: Snowflake,
    /// Display name.
    pub name: String,
    /// The owner, who bypasses every permission check.
    pub owner_id: Snowflake,
    /// The per-guild plan of before ADR-142, only for the released clients
    /// that read it (ADR-146): `internal` for a guild with the operator's
    /// unlimited exception (our own), `free` for every other, so those
    /// clients never offer more than a free person may do. New clients
    /// read [`Self::limits`] and the standard community
    /// (`MyEntitlements.community`) instead.
    pub plan: PlanId,
    /// Content hash of the guild icon ([`Self::icon_path`]); `None` shows
    /// the name's initials.
    pub icon: Option<String>,
    /// Content hash of the guild banner ([`Self::banner_path`]).
    pub banner: Option<String>,
    /// Who may join (ADR-095). Older servers never send it: their guilds
    /// are [`GuildAccess::InviteOnly`].
    #[serde(default)]
    pub access: GuildAccess,
    /// The Keşfet description (at most
    /// [`MAX_GUILD_DESCRIPTION_LEN`](crate::rest::MAX_GUILD_DESCRIPTION_LEN)
    /// characters, trimmed); required while the guild is listed
    /// ([`GuildAccess::is_listed`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The Keşfet category; required with the description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<GuildCategory>,
    /// The guild's language in Keşfet; set to the owner's UI language
    /// when the guild is first listed without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<Locale>,
    /// The guild's effective limits (ADR-146; the guild keys, every one)
    /// when the operator set an exception for it. Left out for a standard
    /// community, whose limits are `MyEntitlements.community`. No person's
    /// plan is involved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Overrides>,
    /// The guild's tag that members may wear (ADR-143); set with `PUT
    /// /v1/guilds/{guild}/tag`. Older servers never send it; one that does
    /// not decode is dropped.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::model::tag::lenient"
    )]
    pub tag: Option<super::GuildTag>,
    /// "Üyeler kendi etiketini koyabilir" (ADR-147): members with
    /// `CHANGE_TAG` may set their own tag here ([`Member::tag`](crate::Member::tag)).
    /// On by default; sent only when off (older servers never send it, and
    /// have no member tags). Turning it off removes every member's tag;
    /// clients drop the guild's member tags when they see it off.
    #[serde(
        default = "crate::serde_util::yes",
        skip_serializing_if = "crate::serde_util::is_true"
    )]
    pub member_tags: bool,
    /// System / welcome messages channel (ADR-179): receives automatic join
    /// welcome messages (when [`Self::welcome_messages`] is on) and optional
    /// level-up announcements (when [`Self::level_up_messages`] is on). `None`
    /// disables system channel posts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_channel_id: Option<Snowflake>,
    /// Whether new member joins post a welcome message in
    /// [`Self::system_channel_id`] (ADR-179). On by default.
    #[serde(
        default = "crate::serde_util::yes",
        skip_serializing_if = "crate::serde_util::is_true"
    )]
    pub welcome_messages: bool,
    /// Whether community XP, levels and activity leaderboards are enabled
    /// (ADR-180). On by default.
    #[serde(
        default = "crate::serde_util::yes",
        skip_serializing_if = "crate::serde_util::is_true"
    )]
    pub levels_enabled: bool,
    /// Whether level-up announcements are posted in
    /// [`Self::system_channel_id`] (ADR-180). Off by default to avoid noise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub level_up_messages: bool,
}

impl Guild {
    /// The ID of the guild's `@everyone` role, which equals the guild ID.
    #[must_use]
    pub const fn everyone_role_id(&self) -> Snowflake {
        self.id
    }

    /// Path of the icon image relative to the server's base URL.
    #[must_use]
    pub fn icon_path(&self) -> Option<String> {
        let hash = self.icon.as_deref()?;
        Some(media_path(MediaKind::GuildIcon, self.id, hash))
    }

    /// Path of the banner image relative to the server's base URL.
    #[must_use]
    pub fn banner_path(&self) -> Option<String> {
        let hash = self.banner.as_deref()?;
        Some(media_path(MediaKind::GuildBanner, self.id, hash))
    }
}
