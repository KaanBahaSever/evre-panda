//! Message reactions (§8.1 reactions, ADR-108).
//!
//! A reaction is one person's emoji under a message. Messages carry them
//! aggregated per emoji ([`Reaction`]: the emoji, how many reacted and
//! whether the caller did); the gateway sends each change
//! (`messageReactionAdd`, `messageReactionRemove`,
//! `messageReactionRemoveAll`, `messageReactionRemoveEmoji`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::snowflake::Snowflake;

/// Which emoji a reaction is: a Unicode emoji, or (later) a guild's custom
/// emoji.
///
/// On the wire an object: `{"name": "👍"}` for a Unicode emoji (the fully
/// qualified sequence: `❤` is stored and sent as `❤️`), `{"id": "123",
/// "name": "parti"}` for a custom one. In a URL path it is the emoji itself
/// (percent-encoded) or `name:id` ([`Self::path_segment`],
/// [`Self::from_path`]). Custom emoji are reserved for the next step: the
/// server refuses them for now.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ReactionEmoji {
    /// A Unicode emoji: exactly one emoji (with its skin tone, a ZWJ
    /// sequence, a flag or a keycap), fully qualified.
    Unicode(String),
    /// A custom emoji of a guild (not accepted yet).
    Custom {
        /// The emoji's ID.
        id: Snowflake,
        /// Its name (`[A-Za-z0-9_]`, 2–32), shown when it cannot be drawn.
        name: String,
    },
}

impl ReactionEmoji {
    /// A Unicode emoji (not validated here; the server checks it).
    #[must_use]
    pub fn unicode(emoji: impl Into<String>) -> Self {
        Self::Unicode(emoji.into())
    }

    /// The emoji as text: the Unicode emoji, or `:name:` for a custom one.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Unicode(emoji) => emoji.clone(),
            Self::Custom { name, .. } => format!(":{name}:"),
        }
    }

    /// The form a URL path names it by, before percent-encoding: the emoji
    /// itself, or `name:id`.
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Self::Unicode(emoji) => emoji.clone(),
            Self::Custom { id, name } => format!("{name}:{id}"),
        }
    }

    /// [`Self::path`] percent-encoded for a URL path segment.
    #[must_use]
    pub fn path_segment(&self) -> String {
        percent_encode(&self.path())
    }

    /// Reads a (percent-decoded) path segment: `name:id` is a custom emoji,
    /// anything else a Unicode one. Only the shape is checked, `None` for
    /// an empty or overlong segment; the server validates the emoji.
    #[must_use]
    pub fn from_path(segment: &str) -> Option<Self> {
        if segment.is_empty() || segment.len() > MAX_EMOJI_PATH_BYTES {
            return None;
        }
        if let Some((name, id)) = segment.rsplit_once(':') {
            let id = id.parse::<u64>().ok()?;
            return Some(Self::Custom {
                id: Snowflake::new(id),
                name: name.to_owned(),
            });
        }
        Some(Self::Unicode(segment.to_owned()))
    }

    /// The key a reaction is stored and compared by: the Unicode emoji, or
    /// `c:<id>` for a custom one (its name may change).
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Unicode(emoji) => emoji.clone(),
            Self::Custom { id, .. } => format!("c:{id}"),
        }
    }

    /// Whether `other` names the same emoji (custom emoji by ID only).
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unicode(a), Self::Unicode(b)) => a == b,
            (Self::Custom { id: a, .. }, Self::Custom { id: b, .. }) => a == b,
            _ => false,
        }
    }
}

/// The longest path segment [`ReactionEmoji::from_path`] reads, in bytes
/// (the longest Unicode emoji is about 35).
pub const MAX_EMOJI_PATH_BYTES: usize = 128;

/// Percent-encodes everything but RFC 3986's unreserved characters.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEmoji {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<Snowflake>,
    #[serde(default)]
    name: String,
}

impl Serialize for ReactionEmoji {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let raw = match self {
            Self::Unicode(emoji) => RawEmoji {
                id: None,
                name: emoji.clone(),
            },
            Self::Custom { id, name } => RawEmoji {
                id: Some(*id),
                name: name.clone(),
            },
        };
        raw.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ReactionEmoji {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawEmoji::deserialize(deserializer)?;
        Ok(match raw.id {
            Some(id) => Self::Custom { id, name: raw.name },
            None => Self::Unicode(raw.name),
        })
    }
}

/// One emoji's reactions under a message, as the caller sees them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    /// The emoji.
    pub emoji: ReactionEmoji,
    /// How many people reacted with it (at least 1).
    pub count: u32,
    /// The caller is one of them. Per caller: REST answers set it, gateway
    /// events never carry aggregated reactions (see `Message::reactions`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub me: bool,
}

/// Applies one person's reaction change to aggregated `reactions` (the
/// gateway's `messageReactionAdd` / `messageReactionRemove`): `mine` when
/// the person is the caller. Adding what `mine` already has, or removing
/// what it has not, changes nothing, so an echo of the caller's own
/// optimistic change counts once. A new emoji goes last (the server orders
/// them by their first reaction).
pub fn apply_reaction(reactions: &mut Vec<Reaction>, emoji: &ReactionEmoji, add: bool, mine: bool) {
    let position = reactions
        .iter()
        .position(|reaction| reaction.emoji.same(emoji));
    match (add, position) {
        (true, Some(index)) => {
            let reaction = &mut reactions[index];
            if mine {
                if reaction.me {
                    return;
                }
                reaction.me = true;
            }
            reaction.count = reaction.count.saturating_add(1);
        }
        (true, None) => reactions.push(Reaction {
            emoji: emoji.clone(),
            count: 1,
            me: mine,
        }),
        (false, Some(index)) => {
            let reaction = &mut reactions[index];
            if mine {
                if !reaction.me {
                    return;
                }
                reaction.me = false;
            }
            reaction.count = reaction.count.saturating_sub(1);
            if reaction.count == 0 {
                reactions.remove(index);
            }
        }
        (false, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_forms() {
        let thumbs = ReactionEmoji::unicode("👍");
        assert_eq!(thumbs.path_segment(), "%F0%9F%91%8D");
        assert_eq!(ReactionEmoji::from_path("👍"), Some(thumbs));
        let custom = ReactionEmoji::from_path("parti:42").unwrap();
        assert_eq!(
            custom,
            ReactionEmoji::Custom {
                id: Snowflake::new(42),
                name: "parti".into()
            }
        );
        assert_eq!(custom.path(), "parti:42");
        assert_eq!(custom.key(), "c:42");
        assert_eq!(ReactionEmoji::from_path(""), None);
        assert_eq!(ReactionEmoji::from_path("a:b"), None);
        assert_eq!(ReactionEmoji::from_path(&"x".repeat(200)), None);
    }

    #[test]
    fn apply_counts_own_echoes_once() {
        let heart = ReactionEmoji::unicode("❤️");
        let mut list = Vec::new();
        apply_reaction(&mut list, &heart, true, true);
        apply_reaction(&mut list, &heart, true, true);
        apply_reaction(&mut list, &heart, true, false);
        assert_eq!(
            list,
            vec![Reaction {
                emoji: heart.clone(),
                count: 2,
                me: true
            }]
        );
        apply_reaction(&mut list, &heart, false, true);
        apply_reaction(&mut list, &heart, false, true);
        assert_eq!(list[0].count, 1);
        assert!(!list[0].me);
        apply_reaction(&mut list, &heart, false, false);
        assert!(list.is_empty());
        apply_reaction(&mut list, &heart, false, false);
        assert!(list.is_empty());
    }
}
