use serde::{Deserialize, Serialize};

use crate::rest::{MediaKind, member_media_path};
use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// A user's membership in a guild.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// The member's user ID.
    pub user_id: Snowflake,
    /// The guild.
    pub guild_id: Snowflake,
    /// Guild-specific nickname.
    pub nick: Option<String>,
    /// Assigned roles. Never contains `@everyone`, which every member has
    /// implicitly.
    #[serde(default)]
    pub role_ids: Vec<Snowflake>,
    /// When the user joined the guild.
    pub joined_at: Timestamp,
    /// Content hash of the member's avatar in this guild (the per-server
    /// profile, ADR-131; [`Self::avatar_path`]). `None`: the account's
    /// avatar is shown. Older servers never send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Content hash of the member's banner in this guild
    /// ([`Self::banner_path`]); `None`: the account's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    /// The member's own tag in this guild (ADR-147): the same text rules
    /// and look as a guild's tag. Inside this guild it is shown instead of
    /// the guild tag they wear (`User.tag`); elsewhere it never shows. Set
    /// with `PUT /v1/guilds/{guild}/members/@me/tag`. Bots never have one.
    /// Older servers never send it; one that does not decode is dropped.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::model::tag::lenient"
    )]
    pub tag: Option<crate::GuildTag>,
}

impl Member {
    /// Path of the guild avatar relative to the server's base URL.
    #[must_use]
    pub fn avatar_path(&self) -> Option<String> {
        let hash = self.avatar.as_deref()?;
        Some(member_media_path(
            MediaKind::MemberAvatar,
            self.guild_id,
            self.user_id,
            hash,
        ))
    }

    /// Path of the guild banner relative to the server's base URL.
    #[must_use]
    pub fn banner_path(&self) -> Option<String> {
        let hash = self.banner.as_deref()?;
        Some(member_media_path(
            MediaKind::MemberBanner,
            self.guild_id,
            self.user_id,
            hash,
        ))
    }

    /// Whether the member has any part of a per-server profile (their own
    /// tag included, ADR-147).
    #[must_use]
    pub fn has_guild_profile(&self) -> bool {
        self.nick.is_some() || self.avatar.is_some() || self.banner.is_some() || self.tag.is_some()
    }
}
