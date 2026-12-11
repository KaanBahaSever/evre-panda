//! A guild's custom emoji (ADR-148, architecture.md §8.2 "Custom emoji").
//!
//! A guild uploads its own emoji, each named `:name:` (2–32 of `a-z`,
//! `0-9`, `_`, unique among the guild's emoji). The server re-encodes every
//! upload (static: PNG, animated: GIF, at most [`EMOJI_SIDE`] pixels a
//! side) and serves it without auth at `{base}/v1/emojis/{id}`
//! ([`emoji_path`]): an emoji's image never changes, a deleted emoji's URL
//! answers `404`.
//!
//! Messages carry one as a token in `content`, like a mention: `<:name:id>`
//! for a static emoji, `<a:name:id>` for an animated one ([`CustomEmoji::token`],
//! contract `rich-messages.md` §2.2). A client draws the emoji it knows,
//! else the image of the token's ID, else (deleted, unreadable) `:name:` as
//! text. Reactions name it as [`ReactionEmoji::Custom`](crate::ReactionEmoji::Custom).
//!
//! **Where usable:** every member uses their guild's emoji inside that
//! guild; using one of them elsewhere (another guild, a DM) needs the
//! person's `external_emoji` entitlement (Dolunay) and membership of the
//! emoji's guild.

use serde::{Deserialize, Serialize};

use crate::snowflake::Snowflake;

/// Shortest name.
pub const MIN_EMOJI_NAME_LEN: usize = 2;

/// Longest name.
pub const MAX_EMOJI_NAME_LEN: usize = 32;

/// The longest side of a stored emoji, in pixels (uploads are scaled down
/// to fit, keeping their aspect ratio).
pub const EMOJI_SIDE: u32 = 128;

/// Largest accepted upload (before the server re-encodes it).
pub const MAX_EMOJI_UPLOAD_BYTES: u64 = 4 * 1024 * 1024;

/// Largest stored static emoji (a PNG).
pub const MAX_EMOJI_BYTES: u64 = 256 * 1024;

/// Largest stored animated emoji (a GIF; the server scales a larger result
/// down further before it gives up).
pub const MAX_ANIMATED_EMOJI_BYTES: u64 = 512 * 1024;

/// Most frames of an animated emoji.
pub const MAX_EMOJI_FRAMES: u32 = 250;

/// A guild's custom emoji.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomEmoji {
    /// The emoji's ID (its image is [`emoji_path`]).
    pub id: Snowflake,
    /// The guild it belongs to.
    pub guild_id: Snowflake,
    /// Its name without colons ([`is_emoji_name`]).
    pub name: String,
    /// An animation (a GIF); `<a:name:id>` in messages. Sent only when
    /// true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub animated: bool,
    /// Who uploaded it (`None` from servers that do not say).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator_id: Option<Snowflake>,
}

impl CustomEmoji {
    /// The token a message carries: `<:name:id>`, or `<a:name:id>` when
    /// animated.
    #[must_use]
    pub fn token(&self) -> String {
        token(&self.name, self.id, self.animated)
    }

    /// The image's path relative to the server's base URL.
    #[must_use]
    pub fn path(&self) -> String {
        emoji_path(self.id)
    }

    /// The text shown where the emoji cannot be drawn: `:name:`.
    #[must_use]
    pub fn text(&self) -> String {
        format!(":{}:", self.name)
    }
}

/// The token of an emoji in a message: `<:name:id>` / `<a:name:id>`.
#[must_use]
pub fn token(name: &str, id: Snowflake, animated: bool) -> String {
    if animated {
        format!("<a:{name}:{id}>")
    } else {
        format!("<:{name}:{id}>")
    }
}

/// The path of an emoji's image relative to the server's base URL, e.g.
/// `/v1/emojis/42` (no auth; cached by clients).
#[must_use]
pub fn emoji_path(id: Snowflake) -> String {
    format!("/v1/emojis/{id}")
}

/// Whether `name` is a valid emoji name as stored: 2–32 characters of
/// `a-z`, `0-9` and `_`.
#[must_use]
pub fn is_emoji_name(name: &str) -> bool {
    (MIN_EMOJI_NAME_LEN..=MAX_EMOJI_NAME_LEN).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A name as typed, in its stored form: trimmed, surrounding colons
/// dropped, ASCII letters lowercased, spaces and `-` as `_`; `None` unless
/// the result [`is_emoji_name`]. (`Parti Zamanı` stays invalid: no
/// letters beyond ASCII.)
#[must_use]
pub fn normalize_emoji_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(':').trim();
    let name: String = trimmed
        .chars()
        .map(|c| match c {
            ' ' | '-' => '_',
            c => c.to_ascii_lowercase(),
        })
        .collect();
    is_emoji_name(&name).then_some(name)
}

/// Whether someone may use an emoji of `emoji_guild` in a message or a
/// reaction ([`emoji_access`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmojiAccess {
    /// Yes.
    Usable,
    /// Only with the `external_emoji` entitlement (Dolunay): the emoji is
    /// of another guild than the place, or the place is a DM.
    NeedsExternal,
    /// No: the person is not a member of the emoji's guild.
    NotMember,
}

/// The rule of ADR-148: inside its own guild an emoji is every member's;
/// elsewhere (`here` another guild or `None` for a DM) only for members of
/// its guild with the `external_emoji` entitlement.
#[must_use]
pub fn emoji_access(
    emoji_guild: Snowflake,
    here: Option<Snowflake>,
    member_of_emoji_guild: bool,
    external_emoji: bool,
) -> EmojiAccess {
    if !member_of_emoji_guild {
        EmojiAccess::NotMember
    } else if here == Some(emoji_guild) || external_emoji {
        EmojiAccess::Usable
    } else {
        EmojiAccess::NeedsExternal
    }
}

/// Every custom emoji token in `text`, in order (a plain scan: callers
/// that must ignore code use the Markdown parser).
#[must_use]
pub fn tokens(text: &str) -> Vec<EmojiToken> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if let Some((token, len)) = parse_token(rest) {
            out.push(token);
            rest = &rest[len..];
        } else {
            rest = &rest[1..];
        }
    }
    out
}

/// One custom emoji token found in a text: `<:name:id>` or `<a:name:id>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmojiToken {
    /// The ID.
    pub id: Snowflake,
    /// The name the token carries (shown when the emoji is unknown).
    pub name: String,
    /// `<a:…>`.
    pub animated: bool,
}

/// Reads a token at the start of `text` (which begins with `<`): the token
/// and its length in bytes. The name is 1–32 of `A-Za-z0-9_` (tokens typed
/// by bots or older clients may carry capitals); the ID 1–20 digits that
/// fit `u64`.
#[must_use]
pub fn parse_token(text: &str) -> Option<(EmojiToken, usize)> {
    let rest = text.strip_prefix('<')?;
    let (animated, rest) = match rest.strip_prefix("a:") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix(':')?),
    };
    let name_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    if name_len == 0 || name_len > MAX_EMOJI_NAME_LEN {
        return None;
    }
    let (name, rest) = rest.split_at(name_len);
    let rest = rest.strip_prefix(':')?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 20 || rest.as_bytes().get(digits) != Some(&b'>') {
        return None;
    }
    let id: u64 = rest[..digits].parse().ok()?;
    let len = text.len() - rest.len() + digits + 1;
    Some((
        EmojiToken {
            id: Snowflake::new(id),
            name: name.to_owned(),
            animated,
        },
        len,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_and_normalized() {
        assert!(is_emoji_name("parti"));
        assert!(is_emoji_name("a1_b2"));
        assert!(!is_emoji_name("a"));
        assert!(!is_emoji_name(&"a".repeat(33)));
        assert!(is_emoji_name(&"a".repeat(32)));
        assert!(!is_emoji_name("Parti"));
        assert!(!is_emoji_name("par-ti"));
        assert!(!is_emoji_name("gül"));
        assert_eq!(normalize_emoji_name(" :Parti: ").as_deref(), Some("parti"));
        assert_eq!(
            normalize_emoji_name("kedi dans").as_deref(),
            Some("kedi_dans")
        );
        assert_eq!(
            normalize_emoji_name("kedi-dans").as_deref(),
            Some("kedi_dans")
        );
        assert_eq!(normalize_emoji_name("gül"), None);
        assert_eq!(normalize_emoji_name("::"), None);
    }

    #[test]
    fn tokens_round_trip() {
        let emoji = CustomEmoji {
            id: Snowflake::new(42),
            guild_id: Snowflake::new(7),
            name: "parti".into(),
            animated: false,
            creator_id: None,
        };
        assert_eq!(emoji.token(), "<:parti:42>");
        assert_eq!(emoji.path(), "/v1/emojis/42");
        assert_eq!(emoji.text(), ":parti:");
        let animated = CustomEmoji {
            animated: true,
            ..emoji.clone()
        };
        assert_eq!(animated.token(), "<a:parti:42>");
        let (found, len) = parse_token("<a:parti:42> sonra").unwrap();
        assert_eq!(len, "<a:parti:42>".len());
        assert_eq!(
            found,
            EmojiToken {
                id: Snowflake::new(42),
                name: "parti".into(),
                animated: true
            }
        );
        assert_eq!(parse_token("<:Kedi_2:7>").unwrap().0.name, "Kedi_2");
        for bad in [
            "<:parti:>",
            "<::42>",
            "<:par ti:42>",
            "<:parti:42",
            "<b:parti:42>",
            "<:parti:99999999999999999999>",
            "<@42>",
            "<:gül:42>",
        ] {
            assert_eq!(parse_token(bad), None, "{bad}");
        }
    }

    #[test]
    fn access_follows_the_place_and_the_plan() {
        let (g, other) = (Snowflake::new(1), Snowflake::new(2));
        assert_eq!(emoji_access(g, Some(g), true, false), EmojiAccess::Usable);
        assert_eq!(
            emoji_access(g, Some(other), true, false),
            EmojiAccess::NeedsExternal
        );
        assert_eq!(
            emoji_access(g, None, true, false),
            EmojiAccess::NeedsExternal
        );
        assert_eq!(emoji_access(g, None, true, true), EmojiAccess::Usable);
        assert_eq!(
            emoji_access(g, Some(g), false, true),
            EmojiAccess::NotMember
        );
        let found = tokens("a <:x1:5> <@3> <a:yy:6><:zz:7");
        assert_eq!(
            found.iter().map(|t| t.id.get()).collect::<Vec<_>>(),
            vec![5, 6]
        );
    }

    #[test]
    fn the_wire_form_is_compact() {
        let emoji = CustomEmoji {
            id: Snowflake::new(42),
            guild_id: Snowflake::new(7),
            name: "parti".into(),
            animated: false,
            creator_id: Some(Snowflake::new(3)),
        };
        let json = serde_json::to_value(&emoji).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"id": "42", "guildId": "7", "name": "parti", "creatorId": "3"})
        );
        let back: CustomEmoji = serde_json::from_value(
            serde_json::json!({"id": "42", "guildId": "7", "name": "x1", "animated": true}),
        )
        .unwrap();
        assert!(back.animated && back.creator_id.is_none());
    }
}
