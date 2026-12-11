//! Rich embeds (ADR-138, architecture.md §8.1 "Webhooks and embeds"): cards
//! under a message with a coloured bar, an author, a linked title, a
//! Markdown description, fields, an image or thumbnail, a footer and a
//! timestamp. Webhooks send them (and bots); people never do.
//!
//! The limits follow Discord's (`protocol::rest::limits::EMBED_*`) and are
//! checked by `server_core::embeds::validate`. Every URL must be `http(s)`.
//! Images are not proxied by the server: clients load them only from
//! `https` and only after the viewer allowed external images (a click, or
//! the "Dış görselleri göster" setting), with no referrer.
//!
//! Reading is lenient (`crate::lenient`, ADR-169): embeds come from tools
//! written for Discord, so its snake_case names (`icon_url`), `null`, blank
//! strings for "nothing", numbers for text and colours written as text are
//! taken as what the tool meant. Writing has one form (camelCase).

use serde::{Deserialize, Deserializer, Serialize};

use crate::lenient;
use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// One embed card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Embed {
    /// The title, at most [`EMBED_TITLE_LEN`](crate::rest::limits::EMBED_TITLE_LEN)
    /// characters, linked to [`Self::url`] when that is set.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub title: Option<String>,
    /// Evre Markdown (contract `rich-messages.md` §2), at most
    /// [`EMBED_DESCRIPTION_LEN`](crate::rest::limits::EMBED_DESCRIPTION_LEN)
    /// characters.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub description: Option<String>,
    /// Where the title links to (`http(s)`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub url: Option<String>,
    /// The left bar's colour, `0xRRGGBB` (at most `0xFFFFFF`); clients use
    /// a neutral one without it. Read from a number or from text
    /// (`"16711680"`, `"#ff0000"`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::color"
    )]
    pub color: Option<u32>,
    /// A line above the title (none when its name is blank).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "named_author"
    )]
    pub author: Option<EmbedAuthor>,
    /// Name/value pairs, at most
    /// [`MAX_EMBED_FIELDS`](crate::rest::limits::MAX_EMBED_FIELDS); inline
    /// ones sit up to three in a row.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lenient::null_default"
    )]
    pub fields: Vec<EmbedField>,
    /// A large image under the fields (none when its URL is blank).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "media_with_url"
    )]
    pub image: Option<EmbedMedia>,
    /// A small image at the top right (none when its URL is blank).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "media_with_url"
    )]
    pub thumbnail: Option<EmbedMedia>,
    /// A small line at the bottom (none when its text is blank).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "footer_with_text"
    )]
    pub footer: Option<EmbedFooter>,
    /// A time shown in the footer line (Unix milliseconds on the wire; an
    /// RFC 3339 string such as `2026-11-08T12:00:00Z` is accepted too, as
    /// tools written for Discord send it).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "timestamp_or_rfc3339"
    )]
    pub timestamp: Option<Timestamp>,
}

impl Embed {
    /// Characters of every text in the embed together (title, description,
    /// author name, field names and values, footer text): the number the
    /// total limit [`EMBED_TOTAL_LEN`](crate::rest::limits::EMBED_TOTAL_LEN)
    /// counts across a message's embeds.
    #[must_use]
    pub fn text_len(&self) -> usize {
        let len = |text: &Option<String>| text.as_deref().map_or(0, |text| text.chars().count());
        len(&self.title)
            + len(&self.description)
            + self
                .author
                .as_ref()
                .map_or(0, |author| author.name.chars().count())
            + self
                .fields
                .iter()
                .map(|field| field.name.chars().count() + field.value.chars().count())
                .sum::<usize>()
            + self
                .footer
                .as_ref()
                .map_or(0, |footer| footer.text.chars().count())
    }

    /// Every URL of the embed that points at an image clients would load
    /// (author and footer icons, the image and the thumbnail).
    pub fn image_urls(&self) -> impl Iterator<Item = &str> {
        [
            self.author
                .as_ref()
                .and_then(|author| author.icon_url.as_deref()),
            self.image.as_ref().map(|image| image.url.as_str()),
            self.thumbnail.as_ref().map(|image| image.url.as_str()),
            self.footer
                .as_ref()
                .and_then(|footer| footer.icon_url.as_deref()),
        ]
        .into_iter()
        .flatten()
    }

    /// Whether the embed shows nothing at all (no text, no image).
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.text_len() == 0 && self.image.is_none() && self.thumbnail.is_none()
    }
}

/// The author line of an [`Embed`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedAuthor {
    /// The name, at most
    /// [`EMBED_AUTHOR_NAME_LEN`](crate::rest::limits::EMBED_AUTHOR_NAME_LEN).
    #[serde(default, deserialize_with = "lenient::text")]
    pub name: String,
    /// Where the name links to (`http(s)`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub url: Option<String>,
    /// A small round image before the name (`http(s)`; Discord's
    /// `icon_url` is read too).
    #[serde(
        default,
        alias = "icon_url",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub icon_url: Option<String>,
}

/// A field of an [`Embed`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedField {
    /// The field's name, 1 to
    /// [`EMBED_FIELD_NAME_LEN`](crate::rest::limits::EMBED_FIELD_NAME_LEN).
    #[serde(default, deserialize_with = "lenient::text")]
    pub name: String,
    /// Its value, Evre Markdown, 1 to
    /// [`EMBED_FIELD_VALUE_LEN`](crate::rest::limits::EMBED_FIELD_VALUE_LEN)
    /// (a number is read as its text: `"value": 21`).
    #[serde(default, deserialize_with = "lenient::text")]
    pub value: String,
    /// Sits next to other inline fields (up to three in a row).
    #[serde(
        default,
        skip_serializing_if = "std::ops::Not::not",
        deserialize_with = "lenient::null_default"
    )]
    pub inline: bool,
}

/// An image of an [`Embed`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedMedia {
    /// The image's address (`http(s)`; clients load only `https`).
    #[serde(default, deserialize_with = "lenient::text")]
    pub url: String,
}

/// The footer line of an [`Embed`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedFooter {
    /// The text, at most
    /// [`EMBED_FOOTER_LEN`](crate::rest::limits::EMBED_FOOTER_LEN).
    #[serde(default, deserialize_with = "lenient::text")]
    pub text: String,
    /// A small round image before the text (`http(s)`; Discord's
    /// `icon_url` is read too).
    #[serde(
        default,
        alias = "icon_url",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient::opt_text"
    )]
    pub icon_url: Option<String>,
}

/// Which mentions in a webhook's (or bot's) text may ping (ADR-138),
/// Discord's `allowed_mentions`. Without it the text's user mentions ping
/// as in any message and nothing pings everyone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowedMentions {
    /// Kinds parsed from the text: [`MentionParse::Users`] pings every
    /// `<@id>`; [`MentionParse::Everyone`] lets `@herkes` / `@everyone`
    /// ping the channel (reserved: Evre has no mass mentions yet, so it
    /// changes nothing today, and without it they never will). `[]` with no
    /// [`Self::users`] pings nobody.
    #[serde(default, deserialize_with = "lenient::null_default")]
    pub parse: Vec<MentionParse>,
    /// Users who may be pinged even when `users` is not parsed (their
    /// `<@id>` must still be in the text), at most 100.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lenient::null_default"
    )]
    pub users: Vec<Snowflake>,
}

impl AllowedMentions {
    /// Nothing pings.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            parse: Vec::new(),
            users: Vec::new(),
        }
    }

    /// Whether `user_id`'s mention in the text may ping.
    #[must_use]
    pub fn allows_user(&self, user_id: Snowflake) -> bool {
        self.parse.contains(&MentionParse::Users) || self.users.contains(&user_id)
    }
}

/// A kind of [`AllowedMentions::parse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MentionParse {
    /// `<@id>` mentions of users.
    Users,
    /// `@herkes` / `@everyone` (reserved, see [`AllowedMentions::parse`]).
    Everyone,
    /// A kind this build does not know (`roles` from Discord tools): ignored.
    #[serde(other)]
    Unknown,
}

/// An author line, or none when there is no name (`"author": {"name": ""}`
/// from a tool that always sends the object).
fn named_author<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<EmbedAuthor>, D::Error> {
    Ok(Option::<EmbedAuthor>::deserialize(deserializer)?
        .filter(|author| !author.name.trim().is_empty()))
}

/// An image, or none when there is no URL (`"image": {"url": ""}`).
fn media_with_url<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<EmbedMedia>, D::Error> {
    Ok(Option::<EmbedMedia>::deserialize(deserializer)?
        .filter(|media| !media.url.trim().is_empty()))
}

/// A footer, or none when there is no text.
fn footer_with_text<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<EmbedFooter>, D::Error> {
    Ok(Option::<EmbedFooter>::deserialize(deserializer)?
        .filter(|footer| !footer.text.trim().is_empty()))
}

/// Unix milliseconds, or an RFC 3339 date-time (`2026-11-08T12:00:00Z`,
/// `…T12:00:00.123+03:00`), as [`Embed::timestamp`].
fn timestamp_or_rfc3339<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Timestamp>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Millis(u64),
        Text(String),
    }
    match Option::<Raw>::deserialize(deserializer)? {
        None => Ok(None),
        // Tools send "" for "no time".
        Some(Raw::Text(text)) if text.trim().is_empty() => Ok(None),
        Some(Raw::Millis(millis)) => Ok(Some(Timestamp::from_unix_millis(millis))),
        Some(Raw::Text(text)) => parse_rfc3339(&text)
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("timestamp: Unix milliseconds or RFC 3339")),
    }
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fraction](Z|±HH:MM)` (a space or `t` for
/// the `T`, `z` for `Z`). Times before 1970 are refused.
#[must_use]
pub fn parse_rfc3339(text: &str) -> Option<Timestamp> {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = bytes.get(range)?;
        if part.is_empty() || !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let (year, month, day) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
    let (hour, minute, second) = (digits(11..13)?, digits(14..16)?, digits(17..19)?);
    if !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis = 0_i64;
    if let Some(fraction) = rest.strip_prefix('.') {
        let count = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if count == 0 {
            return None;
        }
        let padded: String = fraction[..count]
            .chars()
            .chain("000".chars())
            .take(3)
            .collect();
        millis = padded.parse().ok()?;
        rest = &fraction[count..];
    }
    let offset_minutes = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let zone = rest.as_bytes();
            if zone.len() != 6 || zone[3] != b':' {
                return None;
            }
            let hours: i64 = rest[1..3].parse().ok()?;
            let minutes: i64 = rest[4..6].parse().ok()?;
            if hours > 23 || minutes > 59 {
                return None;
            }
            sign * (hours * 60 + minutes)
        }
    };
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second.min(59) - offset_minutes * 60;
    let total = seconds.checked_mul(1000)?.checked_add(millis)?;
    u64::try_from(total).ok().map(Timestamp::from_unix_millis)
}

const fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_dates_parse() {
        let at = |text| parse_rfc3339(text).map(Timestamp::unix_millis);
        assert_eq!(at("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(at("2026-11-08T12:00:00Z"), Some(1_794_139_200_000));
        assert_eq!(at("2026-11-08T15:00:00+03:00"), Some(1_794_139_200_000));
        assert_eq!(at("2026-11-08T12:00:00.5Z"), Some(1_794_139_200_500));
        assert_eq!(at("2026-11-08T12:00:00.123456z"), Some(1_794_139_200_123));
        assert_eq!(at("2024-02-29 00:00:00Z"), Some(1_709_164_800_000));
        for bad in [
            "",
            "2026-11-08",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-11-08T24:00:00Z",
            "2026-11-08T12:00:00",
            "2026-11-08T12:00:00+0300",
            "1969-12-31T23:59:59Z",
            "2026-11-08T12:00:00.Z",
            "２０２６-11-08T12:00:00Z",
        ] {
            assert_eq!(at(bad), None, "{bad}");
        }
    }

    #[test]
    fn text_len_counts_every_text() {
        let embed = Embed {
            title: Some("ab".into()),
            description: Some("çğü".into()),
            author: Some(EmbedAuthor {
                name: "x".into(),
                ..EmbedAuthor::default()
            }),
            fields: vec![EmbedField {
                name: "n".into(),
                value: "vv".into(),
                inline: false,
            }],
            footer: Some(EmbedFooter {
                text: "f".into(),
                icon_url: None,
            }),
            ..Embed::default()
        };
        assert_eq!(embed.text_len(), 2 + 3 + 1 + 3 + 1);
        assert!(!embed.is_blank());
        assert!(Embed::default().is_blank());
    }
}
