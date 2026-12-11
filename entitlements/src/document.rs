//! The JSON form of [`Overrides`] (ADR-142, ADR-146): the `tiers.limits`,
//! `standard_community.limits`, `user_entitlement_overrides.overrides` and
//! `guild_entitlement_overrides.overrides` columns, the panel's forms, the
//! limits clients get on `GET /v1/users/@me/entitlements` and `Guild.limits`.
//!
//! Each field has a [`Field`] with its name, [`FieldKind`] and scope;
//! [`Overrides::get`] and [`Overrides::set`] reach a field by name, and
//! [`FieldValue`] parses and prints the panel's text form.

use std::fmt;

use serde::de::{self, IgnoredAny, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::effective::Entitlements;
use crate::limit::Limit;
use crate::overrides::Overrides;
use crate::stream::{StreamLimit, StreamQuality, StreamResolution};

/// How a field's value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// A count or a number of days; a number or `"unlimited"`.
    Count,
    /// A size in bytes; a number or `"unlimited"`.
    Bytes,
    /// A bitrate in kbit/s; a number.
    Kbps,
    /// A switch; a boolean.
    Flag,
    /// One or more stream qualities, `["1440p60", "2160p30"]`.
    Stream,
    /// One quality, `"720p30"`.
    Quality,
}

/// One field of [`Overrides`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Field {
    /// The field's name (the JSON key).
    pub name: &'static str,
    /// How its value is written.
    pub kind: FieldKind,
    /// Whether it follows the acting person (their plan) rather than the
    /// guild (the standard community and the guild's exceptions).
    pub personal: bool,
}

const fn field(name: &'static str, kind: FieldKind, personal: bool) -> Field {
    Field {
        name,
        kind,
        personal,
    }
}

/// Every field, the person's first, in the order the panel and the apps
/// list them.
pub const FIELDS: [Field; 25] = [
    field("max_file_size_bytes", FieldKind::Bytes, true),
    field("storage_quota_bytes", FieldKind::Bytes, true),
    field("max_stream", FieldKind::Stream, true),
    field("max_stream_viewers", FieldKind::Count, true),
    field("max_camera", FieldKind::Quality, true),
    field("hd_media", FieldKind::Flag, true),
    field("translation", FieldKind::Flag, true),
    field("max_owned_guilds", FieldKind::Count, true),
    field("profile_banner", FieldKind::Flag, true),
    field("guild_profile", FieldKind::Flag, true),
    field("member_tag", FieldKind::Flag, true),
    field("external_emoji", FieldKind::Flag, true),
    field("server_stream", FieldKind::Flag, true),
    field("card_pattern", FieldKind::Flag, true),
    field("max_members", FieldKind::Count, false),
    field("max_concurrent_voice", FieldKind::Count, false),
    field("max_voice_bitrate_kbps", FieldKind::Kbps, false),
    field("max_concurrent_streams", FieldKind::Count, false),
    field("max_bots", FieldKind::Count, false),
    field("max_music_bitrate_kbps", FieldKind::Kbps, false),
    field("custom_emoji_slots", FieldKind::Count, false),
    field("audit_log_retention_days", FieldKind::Count, false),
    field("vanity_invite", FieldKind::Flag, false),
    field("guild_banner", FieldKind::Flag, false),
    field("tag_styling", FieldKind::Flag, false),
];

/// The fields of one scope: the person's (`personal`) or a guild's.
pub fn fields_of(personal: bool) -> impl Iterator<Item = Field> {
    FIELDS
        .into_iter()
        .filter(move |field| field.personal == personal)
}

/// The field named `name`.
#[must_use]
pub fn field_named(name: &str) -> Option<Field> {
    FIELDS.into_iter().find(|field| field.name == name)
}

/// A field's value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FieldValue {
    /// [`FieldKind::Count`] and [`FieldKind::Bytes`].
    Limit(Limit),
    /// [`FieldKind::Kbps`].
    Kbps(u32),
    /// [`FieldKind::Flag`].
    Flag(bool),
    /// [`FieldKind::Stream`].
    Stream(StreamLimit),
    /// [`FieldKind::Quality`].
    Quality(StreamQuality),
}

/// A field's value could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid value for `{field}`: {reason}")]
pub struct FieldError {
    /// The field.
    pub field: &'static str,
    /// What is wrong, in English.
    pub reason: String,
}

/// Parses a quality like `720p30`, `2160p60` or `source60`.
#[must_use]
pub fn parse_quality(text: &str) -> Option<StreamQuality> {
    let text = text.trim().to_ascii_lowercase();
    let (resolution, fps) = if let Some(fps) = text.strip_prefix("source") {
        (StreamResolution::Source, fps)
    } else if let Some(fps) = text.strip_prefix("4k") {
        (StreamResolution::P2160, fps)
    } else {
        let at = text.find('p')?;
        let resolution = match &text[..at] {
            "720" => StreamResolution::P720,
            "1080" => StreamResolution::P1080,
            "1440" => StreamResolution::P1440,
            "2160" => StreamResolution::P2160,
            _ => return None,
        };
        (resolution, &text[at + 1..])
    };
    let fps: u32 = fps.trim_start_matches('@').parse().ok()?;
    (1..=240)
        .contains(&fps)
        .then_some(StreamQuality::new(resolution, fps))
}

/// A quality as [`parse_quality`] reads it, e.g. `1440p60`.
#[must_use]
pub fn quality_text(quality: StreamQuality) -> String {
    format!("{}{}", quality.resolution, quality.fps)
}

impl FieldValue {
    /// Parses the panel's text form for `field`: a number (bytes in MiB
    /// when `bytes_in_mib`), `unlimited` or `sınırsız` for counts and sizes,
    /// `true`/`false` (or `açık`/`kapalı`) for switches, qualities joined by
    /// `/` or `,` for streams.
    pub fn parse(field: Field, text: &str, bytes_in_mib: bool) -> Result<Self, FieldError> {
        let text = text.trim();
        let error = |reason: &str| FieldError {
            field: field.name,
            reason: reason.to_owned(),
        };
        match field.kind {
            FieldKind::Count | FieldKind::Bytes => {
                let lowered = text.to_lowercase();
                if matches!(lowered.as_str(), "unlimited" | "sınırsız" | "∞") {
                    return Ok(Self::Limit(Limit::Unlimited));
                }
                let number: u64 = text
                    .parse()
                    .map_err(|_| error("expected a whole number or \"unlimited\""))?;
                let number = if field.kind == FieldKind::Bytes && bytes_in_mib {
                    number
                        .checked_mul(crate::MIB)
                        .ok_or_else(|| error("too large"))?
                } else {
                    number
                };
                Ok(Self::Limit(Limit::Max(number)))
            }
            FieldKind::Kbps => {
                let kbps: u32 = text
                    .parse()
                    .map_err(|_| error("expected kbit/s as a whole number"))?;
                if kbps > crate::OPUS_MAX_BITRATE_KBPS {
                    return Err(error("above what Opus can encode (510)"));
                }
                Ok(Self::Kbps(kbps))
            }
            FieldKind::Flag => match text.to_lowercase().as_str() {
                "true" | "on" | "1" | "açık" | "evet" => Ok(Self::Flag(true)),
                "false" | "off" | "0" | "kapalı" | "hayır" => Ok(Self::Flag(false)),
                _ => Err(error("expected true or false")),
            },
            FieldKind::Stream => {
                let mut qualities = text
                    .split(['/', ','])
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(|part| {
                        parse_quality(part).ok_or_else(|| error("expected e.g. 1440p60/2160p30"))
                    });
                let first = qualities
                    .next()
                    .ok_or_else(|| error("expected at least one quality"))??;
                let mut limit = StreamLimit::new(first);
                for quality in qualities {
                    limit = limit.or(quality?);
                }
                Ok(Self::Stream(limit))
            }
            FieldKind::Quality => parse_quality(text)
                .map(Self::Quality)
                .ok_or_else(|| error("expected e.g. 720p30")),
        }
    }

    /// The text form [`FieldValue::parse`] reads back (bytes as bytes).
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Limit(Limit::Max(n)) => n.to_string(),
            Self::Limit(Limit::Unlimited) => "unlimited".to_owned(),
            Self::Kbps(kbps) => kbps.to_string(),
            Self::Flag(on) => on.to_string(),
            Self::Stream(limit) => limit
                .tiers()
                .iter()
                .map(|quality| quality_text(*quality))
                .collect::<Vec<_>>()
                .join("/"),
            Self::Quality(quality) => quality_text(*quality),
        }
    }

    fn matches(&self, kind: FieldKind) -> bool {
        matches!(
            (self, kind),
            (Self::Limit(_), FieldKind::Count | FieldKind::Bytes)
                | (Self::Kbps(_), FieldKind::Kbps)
                | (Self::Flag(_), FieldKind::Flag)
                | (Self::Stream(_), FieldKind::Stream)
                | (Self::Quality(_), FieldKind::Quality)
        )
    }
}

impl fmt::Display for FieldValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

macro_rules! fields {
    ($m:ident) => {
        $m! {
            limit: max_members, max_concurrent_voice, max_bots, max_concurrent_streams,
                max_stream_viewers, max_file_size_bytes, storage_quota_bytes,
                custom_emoji_slots, audit_log_retention_days, max_owned_guilds;
            kbps: max_voice_bitrate_kbps, max_music_bitrate_kbps;
            flag: vanity_invite, guild_banner, translation, hd_media, profile_banner,
                guild_profile, member_tag, external_emoji, server_stream, tag_styling,
                card_pattern;
            stream: max_stream;
            quality: max_camera;
        }
    };
}

macro_rules! accessors {
    (limit: $($l:ident),*; kbps: $($k:ident),*; flag: $($f:ident),*; stream: $($s:ident),*; quality: $($q:ident),*;) => {
        impl Overrides {
            /// The value of the field named `name`, if set (and known).
            #[must_use]
            pub fn get(&self, name: &str) -> Option<FieldValue> {
                match name {
                    $(stringify!($l) => self.$l.map(FieldValue::Limit),)*
                    $(stringify!($k) => self.$k.map(FieldValue::Kbps),)*
                    $(stringify!($f) => self.$f.map(FieldValue::Flag),)*
                    $(stringify!($s) => self.$s.clone().map(FieldValue::Stream),)*
                    $(stringify!($q) => self.$q.map(FieldValue::Quality),)*
                    _ => None,
                }
            }

            /// Only the fields of one scope (the person's with `personal`,
            /// else a guild's); the others are cleared.
            #[must_use]
            pub fn only(&self, personal: bool) -> Self {
                let mut out = Self::default();
                for field in fields_of(personal) {
                    if let Some(value) = self.get(field.name) {
                        // Same field and kind: cannot fail.
                        let _ = out.set(field.name, Some(value));
                    }
                }
                out
            }

            /// Sets (or with `None` clears) the field named `name`. Fails
            /// for an unknown name or a value of the wrong kind.
            pub fn set(&mut self, name: &str, value: Option<FieldValue>) -> Result<(), FieldError> {
                let field = field_named(name).ok_or_else(|| FieldError {
                    field: "?",
                    reason: format!("unknown entitlement `{name}`"),
                })?;
                if let Some(value) = &value
                    && !value.matches(field.kind)
                {
                    return Err(FieldError {
                        field: field.name,
                        reason: "wrong kind of value".to_owned(),
                    });
                }
                match (name, value) {
                    $((stringify!($l), Some(FieldValue::Limit(v))) => self.$l = Some(v),
                      (stringify!($l), None) => self.$l = None,)*
                    $((stringify!($k), Some(FieldValue::Kbps(v))) => self.$k = Some(v),
                      (stringify!($k), None) => self.$k = None,)*
                    $((stringify!($f), Some(FieldValue::Flag(v))) => self.$f = Some(v),
                      (stringify!($f), None) => self.$f = None,)*
                    $((stringify!($s), Some(FieldValue::Stream(v))) => self.$s = Some(v),
                      (stringify!($s), None) => self.$s = None,)*
                    $((stringify!($q), Some(FieldValue::Quality(v))) => self.$q = Some(v),
                      (stringify!($q), None) => self.$q = None,)*
                    _ => unreachable!("checked above"),
                }
                Ok(())
            }
        }

        impl Entitlements {
            /// Every value as [`Overrides`] that set all fields: the JSON
            /// form of a full set of limits.
            #[must_use]
            pub fn to_overrides(&self) -> Overrides {
                Overrides {
                    $($l: Some(self.$l),)*
                    $($k: Some(self.$k),)*
                    $($f: Some(self.$f),)*
                    $($s: Some(self.$s.clone()),)*
                    $($q: Some(self.$q),)*
                }
            }

            /// The value of the field named `name`.
            #[must_use]
            pub fn get(&self, name: &str) -> Option<FieldValue> {
                match name {
                    $(stringify!($l) => Some(FieldValue::Limit(self.$l)),)*
                    $(stringify!($k) => Some(FieldValue::Kbps(self.$k)),)*
                    $(stringify!($f) => Some(FieldValue::Flag(self.$f)),)*
                    $(stringify!($s) => Some(FieldValue::Stream(self.$s.clone())),)*
                    $(stringify!($q) => Some(FieldValue::Quality(self.$q)),)*
                    _ => None,
                }
            }
        }
    };
}

fields!(accessors);

impl Serialize for Overrides {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let set: Vec<_> = FIELDS
            .iter()
            .filter_map(|field| self.get(field.name).map(|value| (field.name, value)))
            .collect();
        let mut map = serializer.serialize_map(Some(set.len()))?;
        for (name, value) in set {
            match value {
                FieldValue::Limit(Limit::Max(n)) => map.serialize_entry(name, &n)?,
                FieldValue::Limit(Limit::Unlimited) => map.serialize_entry(name, "unlimited")?,
                FieldValue::Kbps(kbps) => map.serialize_entry(name, &kbps)?,
                FieldValue::Flag(on) => map.serialize_entry(name, &on)?,
                FieldValue::Stream(limit) => {
                    let list: Vec<String> =
                        limit.tiers().iter().map(|q| quality_text(*q)).collect();
                    map.serialize_entry(name, &list)?;
                }
                FieldValue::Quality(quality) => {
                    map.serialize_entry(name, &quality_text(quality))?;
                }
            }
        }
        map.end()
    }
}

/// A JSON value of any field, before its kind is known.
#[derive(Deserialize)]
#[serde(untagged)]
enum Raw {
    Number(u64),
    Flag(bool),
    Text(String),
    List(Vec<String>),
}

fn from_raw(field: Field, raw: Raw) -> Result<FieldValue, FieldError> {
    let wrong = || FieldError {
        field: field.name,
        reason: "wrong kind of value".to_owned(),
    };
    match (field.kind, raw) {
        (FieldKind::Count | FieldKind::Bytes, Raw::Number(n)) => {
            Ok(FieldValue::Limit(Limit::Max(n)))
        }
        (FieldKind::Count | FieldKind::Bytes, Raw::Text(text)) if text == "unlimited" => {
            Ok(FieldValue::Limit(Limit::Unlimited))
        }
        (FieldKind::Kbps, Raw::Number(n)) => {
            u32::try_from(n).map(FieldValue::Kbps).map_err(|_| wrong())
        }
        (FieldKind::Flag, Raw::Flag(on)) => Ok(FieldValue::Flag(on)),
        (FieldKind::Stream, Raw::List(list)) => FieldValue::parse(field, &list.join("/"), false),
        (FieldKind::Stream | FieldKind::Quality, Raw::Text(text)) => {
            FieldValue::parse(field, &text, false)
        }
        _ => Err(wrong()),
    }
}

impl<'de> Deserialize<'de> for Overrides {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OverridesVisitor;

        impl<'de> Visitor<'de> for OverridesVisitor {
            type Value = Overrides;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of entitlement values")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Overrides, A::Error> {
                let mut overrides = Overrides::default();
                while let Some(name) = map.next_key::<String>()? {
                    let Some(field) = field_named(&name) else {
                        map.next_value::<IgnoredAny>()?;
                        continue;
                    };
                    let raw: Raw = map.next_value()?;
                    let value = from_raw(field, raw).map_err(de::Error::custom)?;
                    overrides
                        .set(field.name, Some(value))
                        .map_err(de::Error::custom)?;
                }
                Ok(overrides)
            }
        }

        deserializer.deserialize_map(OverridesVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tier::TierId;
    use crate::{GIB, MIB};

    #[test]
    fn every_field_is_reachable_by_name_once() {
        let full = TierId::Dolunay.entitlements().to_overrides();
        let mut names = std::collections::HashSet::new();
        for field in FIELDS {
            assert!(names.insert(field.name), "{} twice", field.name);
            let value = full
                .get(field.name)
                .unwrap_or_else(|| panic!("{}", field.name));
            assert!(value.matches(field.kind), "{}", field.name);
            let mut one = Overrides::default();
            one.set(field.name, Some(value.clone())).unwrap();
            assert_eq!(one.get(field.name), Some(value));
            one.set(field.name, None).unwrap();
            assert!(one.is_empty());
        }
        assert!(field_named("nope").is_none());
        assert!(Overrides::default().set("nope", None).is_err());
        assert!(
            Overrides::default()
                .set("hd_media", Some(FieldValue::Kbps(3)))
                .is_err()
        );
    }

    #[test]
    fn personal_fields_match_the_limit_keys() {
        for field in FIELDS {
            let key = match field.name {
                "max_stream" => crate::LimitKey::MaxStreamResolution,
                "max_camera" => crate::LimitKey::MaxCameraResolution,
                name => name.parse().unwrap(),
            };
            assert_eq!(key.is_personal(), field.personal, "{}", field.name);
        }
    }

    #[test]
    fn json_round_trips_every_tier() {
        for tier in TierId::ALL {
            let full = tier.entitlements().to_overrides();
            let json = serde_json::to_value(&full).unwrap();
            assert_eq!(json.as_object().unwrap().len(), FIELDS.len());
            let back: Overrides = serde_json::from_value(json).unwrap();
            assert_eq!(back, full, "{tier}");
            assert_eq!(
                TierId::Free.entitlements().with_overrides(&back),
                tier.entitlements()
            );
        }
    }

    #[test]
    fn scopes_split_the_fields() {
        let full = TierId::Efsane.entitlements().to_overrides();
        let personal = full.only(true);
        let guild = full.only(false);
        assert_eq!(fields_of(true).count(), 14);
        assert_eq!(fields_of(false).count(), 11);
        for field in FIELDS {
            assert_eq!(
                personal.get(field.name).is_some(),
                field.personal,
                "{}",
                field.name
            );
            assert_eq!(
                guild.get(field.name).is_some(),
                !field.personal,
                "{}",
                field.name
            );
        }
        let standard = Entitlements::standard_community();
        assert_eq!(
            Entitlements::for_guild(&full, &Overrides::default()),
            Entitlements::standard_community().with_overrides(&guild),
            "a plan row never reaches a guild"
        );
        assert_eq!(
            standard.community_limits(),
            standard.to_overrides().only(false)
        );
        // A guild exception never reaches a person.
        assert_eq!(
            Entitlements::for_tier(TierId::Free, &Overrides::default(), &guild),
            TierId::Free.entitlements()
        );
    }

    #[test]
    fn json_form_of_values() {
        let json = serde_json::to_value(TierId::Dolunay.entitlements().to_overrides()).unwrap();
        assert_eq!(json["max_stream"], serde_json::json!(["1440p60"]));
        let two = Overrides {
            max_stream: Some(
                StreamLimit::new(StreamQuality::new(StreamResolution::P1440, 60))
                    .or(StreamQuality::new(StreamResolution::P2160, 30)),
            ),
            ..Overrides::default()
        };
        assert_eq!(
            serde_json::to_value(&two).unwrap()["max_stream"],
            serde_json::json!(["1440p60", "2160p30"])
        );
        assert_eq!(json["max_camera"], "1080p30");
        assert_eq!(json["max_file_size_bytes"], 500 * MIB);
        assert_eq!(json["hd_media"], true);
        let efsane = serde_json::to_value(TierId::Efsane.entitlements().to_overrides()).unwrap();
        assert_eq!(efsane["max_owned_guilds"], "unlimited");
        assert_eq!(
            efsane["max_members"], 5_000,
            "a plan never sets a guild key"
        );
        assert_eq!(efsane["max_stream"], serde_json::json!(["source60"]));
    }

    #[test]
    fn partial_json_ignores_unknown_keys_and_refuses_bad_values() {
        let partial: Overrides = serde_json::from_str(
            r#"{"max_members": 42, "storage_quota_bytes": "unlimited", "from_the_future": [1]}"#,
        )
        .unwrap();
        assert_eq!(partial.max_members, Some(Limit::Max(42)));
        assert_eq!(partial.storage_quota_bytes, Some(Limit::Unlimited));
        assert_eq!(partial.max_bots, None);
        assert!(serde_json::from_str::<Overrides>(r#"{"hd_media": 1}"#).is_err());
        assert!(serde_json::from_str::<Overrides>(r#"{"max_stream": ["999p1"]}"#).is_err());
        assert!(serde_json::from_str::<Overrides>(r#"{"max_members": "lots"}"#).is_err());
        assert_eq!(serde_json::to_string(&Overrides::default()).unwrap(), "{}");
    }

    #[test]
    fn panel_text_form() {
        let field = |name| field_named(name).unwrap();
        assert_eq!(
            FieldValue::parse(field("storage_quota_bytes"), "2048", true),
            Ok(FieldValue::Limit(Limit::Max(2 * GIB)))
        );
        assert_eq!(
            FieldValue::parse(field("max_members"), "Sınırsız", true),
            Ok(FieldValue::Limit(Limit::Unlimited))
        );
        assert_eq!(
            FieldValue::parse(field("hd_media"), "açık", true),
            Ok(FieldValue::Flag(true))
        );
        assert_eq!(
            FieldValue::parse(field("max_stream"), "1440p60 / 4k30", true)
                .unwrap()
                .text(),
            "1440p60/2160p30"
        );
        assert!(FieldValue::parse(field("max_members"), "-3", true).is_err());
        assert!(FieldValue::parse(field("max_voice_bitrate_kbps"), "999", true).is_err());
        assert!(FieldValue::parse(field("max_camera"), "720p0", true).is_err());
        assert_eq!(
            parse_quality("source60").map(quality_text).as_deref(),
            Some("source60")
        );
    }
}
