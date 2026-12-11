use std::fmt;

use entitlements::TierId;
use serde::{Deserialize, Serialize};

use crate::rest::{MediaKind, media_path};
use crate::snowflake::Snowflake;

/// An operator-assigned profile badge shown next to a person's name (ADR-176).
///
/// Permanent recognitions independent of the subscription tier (`TierId`).
/// Unknown values from a newer server decode as [`BadgeId::Unknown`] and are
/// ignored by clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BadgeId {
    /// "Kurucu" (Founder): early builders and founding members.
    Founder,
    /// "Erken destekçi" (Early Supporter): early testers and supporters.
    EarlySupporter,
    /// A badge introduced by a newer server; clients ignore it.
    #[serde(other)]
    Unknown,
}

impl BadgeId {
    /// Every known badge, in display order.
    pub const ALL: [Self; 2] = [Self::Founder, Self::EarlySupporter];

    /// The wire and storage name (e.g. `"founder"`, `"earlySupporter"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Founder => "founder",
            Self::EarlySupporter => "earlySupporter",
            Self::Unknown => "unknown",
        }
    }

    /// Parses a wire/storage badge name; returns `None` for unknown values.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|badge| badge.as_str() == name)
    }

    /// Whether this badge is known to this build.
    #[must_use]
    pub const fn is_known(self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

impl fmt::Display for BadgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Decorative member-list row background pattern identifiers (ADR-182).
///
/// Closed allow-list shared between the server validator and all clients so
/// older clients gracefully ignore any future IDs.
pub const CARD_PATTERNS: &[&str] = &[
    "aurora",
    "stars",
    "moonlight",
    "waves",
    "grid",
    "diamonds",
    "stripes",
    "sakura",
];

/// Whether `value` is a known [`CARD_PATTERNS`] identifier.
#[must_use]
pub fn is_valid_card_pattern(value: &str) -> bool {
    CARD_PATTERNS.contains(&value)
}

/// A global user account (people and bots alike).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    /// User ID.
    pub id: Snowflake,
    /// Unique handle, used for login and mentions.
    pub username: String,
    /// Name shown in the UI; `None` falls back to `username`.
    pub display_name: Option<String>,
    /// Content hash of the current avatar ([`Self::avatar_path`]); `None`
    /// means the default avatar.
    pub avatar: Option<String>,
    /// Content hash of the profile banner ([`Self::banner_path`]).
    pub banner: Option<String>,
    /// Short "about me" text, at most
    /// [`MAX_BIO_LEN`](crate::rest::limits::MAX_BIO_LEN) characters.
    pub bio: Option<String>,
    /// Whether this is a customer-run bot account (§4.4).
    #[serde(default)]
    pub bot: bool,
    /// The account was deleted and purged (ADR-090): the username is a
    /// reserved placeholder and the profile is empty. Clients show the
    /// localized "Silinmiş kullanıcı" ("Deleted user") and the default
    /// avatar, and offer no DM, friend request or mention for it. Older
    /// servers never send it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// The user may share HD image originals (contract
    /// `image-compression.md` §3, ADR-127; set by an operator for now).
    /// Only ever sent to the user themselves (`ready`, `GET`/`PATCH
    /// /v1/users/@me`); left out for everyone else and when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hd_media: bool,
    /// The person's plan (ADR-142, ADR-146, architecture.md §12.2), for the
    /// moon badge next to the name (Dolunay and Efsane); an expired plan is
    /// already free. Left out for free (and by older servers), so absent
    /// means [`TierId::Free`].
    #[serde(default, skip_serializing_if = "TierId::is_default")]
    pub tier: TierId,
    /// Operator-assigned profile badges (ADR-176): `founder`,
    /// `earlySupporter`. Left out when empty (and by older servers).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<BadgeId>,
    /// Decorative background pattern on member-list rows (ADR-182; Dolunay).
    /// Absent when none is chosen (or on older servers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_pattern: Option<String>,
    /// The guild tag they wear next to their name (ADR-143), resolved by
    /// the server: the guild's current text and look, its name and icon.
    /// Absent when they wear none; older servers never send it, older
    /// clients ignore it, and one that does not decode is dropped.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::model::tag::lenient"
    )]
    pub tag: Option<Box<super::WornTag>>,
}

impl User {
    /// The name to show: the display name if set, else the username.
    #[must_use]
    pub fn shown_name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }

    /// Path of the avatar image relative to the server's base URL.
    #[must_use]
    pub fn avatar_path(&self) -> Option<String> {
        let hash = self.avatar.as_deref()?;
        Some(media_path(MediaKind::Avatar, self.id, hash))
    }

    /// Path of the banner image relative to the server's base URL.
    #[must_use]
    pub fn banner_path(&self) -> Option<String> {
        let hash = self.banner.as_deref()?;
        Some(media_path(MediaKind::Banner, self.id, hash))
    }
}
