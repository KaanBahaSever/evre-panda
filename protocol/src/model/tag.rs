//! Guild tags worn next to the name (ADR-143, architecture.md §21.2
//! "Guild tags").
//!
//! A guild designs one short tag ([`GuildTag`]: 1–8 letters or digits and a
//! [`TagStyle`]); a member may wear it ([`WornTag`] on their [`User`](crate::User)).
//! The style is a closed set every client draws the same way: unknown
//! shapes and fonts decode as [`TagShape::Pill`] and [`TagFont::Sans`], and
//! a part that does not decode at all (a newer emoji form, a broken
//! gradient) is dropped instead of failing the whole payload.

use serde::{Deserialize, Deserializer, Serialize};

use crate::model::ReactionEmoji;
use crate::rest::{MediaKind, media_path};
use crate::snowflake::Snowflake;

/// Most graphemes (user-perceived characters) of a tag's text: 8 since
/// 2026-11-13 (a tester asked for more than 4; the owner agreed). Clients
/// of 0.9.8 and older check 4 when *setting* a tag; they draw longer ones
/// they receive.
pub const MAX_TAG_GRAPHEMES: usize = 8;

/// The lowest WCAG contrast ratio between a tag's text colour and each
/// background stop. 3:1 is WCAG's level for large or bold text; tags are
/// short, bold and never body text.
pub const MIN_TAG_CONTRAST: f64 = 3.0;

/// The text colour on dark backgrounds when the tag does not choose one
/// ([`auto_text_color`]).
pub const TAG_LIGHT_TEXT: u32 = 0x00FF_FFFF;

/// The text colour on light backgrounds when the tag does not choose one.
pub const TAG_DARK_TEXT: u32 = 0x0016_1720;

/// The background of a new tag: Evre's night blue (§20).
pub const DEFAULT_TAG_BACKGROUND: u32 = 0x004F_46E5;

/// The outline of a tag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TagShape {
    /// Fully rounded ends (the default, and the only free shape).
    #[default]
    Pill,
    /// A rectangle with 4 px corners (at 16 px height).
    Rounded,
    /// A rectangle with 1.5 px corners and an inner hairline, like an
    /// engraved plate.
    Plaque,
    /// A heraldic shield: flat top, sides that curve into a point below.
    Shield,
    /// A long hexagon: pointed left and right ends.
    Hexagon,
}

impl TagShape {
    /// Every shape, in the order the editor lists them.
    pub const ALL: [Self; 5] = [
        Self::Pill,
        Self::Rounded,
        Self::Plaque,
        Self::Shield,
        Self::Hexagon,
    ];

    /// The wire name, e.g. `pill`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pill => "pill",
            Self::Rounded => "rounded",
            Self::Plaque => "plaque",
            Self::Shield => "shield",
            Self::Hexagon => "hexagon",
        }
    }

    /// The shape with this wire name; an unknown name is a pill.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|shape| shape.as_str() == name)
            .unwrap_or_default()
    }
}

impl<'de> Deserialize<'de> for TagShape {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = lenient_name(deserializer)?;
        Ok(Self::from_name(&name))
    }
}

/// The typeface of a tag's text, one of the bundled OFL fonts
/// (architecture.md §21.2 "Guild tags").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TagFont {
    /// Manrope, the app's own UI font (the default, and the only free one).
    #[default]
    Sans,
    /// Lora.
    Serif,
    /// JetBrains Mono.
    Mono,
    /// Nunito.
    Rounded,
    /// Pixelify Sans.
    Pixel,
}

impl TagFont {
    /// Every font, in the order the editor lists them.
    pub const ALL: [Self; 5] = [
        Self::Sans,
        Self::Serif,
        Self::Mono,
        Self::Rounded,
        Self::Pixel,
    ];

    /// The wire name, e.g. `sans`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sans => "sans",
            Self::Serif => "serif",
            Self::Mono => "mono",
            Self::Rounded => "rounded",
            Self::Pixel => "pixel",
        }
    }

    /// The font with this wire name; an unknown name is sans.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|font| font.as_str() == name)
            .unwrap_or_default()
    }
}

impl<'de> Deserialize<'de> for TagFont {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = lenient_name(deserializer)?;
        Ok(Self::from_name(&name))
    }
}

/// A string, or an empty one for anything else (a newer server's object).
fn lenient_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::String(name) => name,
        _ => String::new(),
    })
}

/// The second stop of a two-colour background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagGradient {
    /// The colour the gradient ends in, `0xRRGGBB`.
    pub to: u32,
    /// The direction in degrees, CSS's convention: 0 runs bottom to top,
    /// 90 left to right, 180 top to bottom. 0–359.
    pub angle: u16,
}

/// How a tag looks. Every client draws it the same way (architecture.md
/// §21.2 "Guild tags" has the measurements).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagStyle {
    /// The outline.
    #[serde(default)]
    pub shape: TagShape,
    /// The typeface.
    #[serde(default)]
    pub font: TagFont,
    /// The background colour (`0xRRGGBB`), or the gradient's first stop.
    pub background: u32,
    /// A second stop: the background runs from `background` to it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient"
    )]
    pub gradient: Option<TagGradient>,
    /// The text colour (`0xRRGGBB`). Emoji keep their own colours.
    pub text_color: u32,
    /// Optional outline / border colour (`0xRRGGBB`, ADR-183). Absent when no
    /// separate outline is set (and on older servers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<u32>,
    /// An emoji drawn before the text: a Unicode emoji, or one of the
    /// guild's custom emoji (refused until guilds have custom emoji).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_emoji"
    )]
    pub emoji: Option<ReactionEmoji>,
}

impl TagStyle {
    /// The free look on `background`: a pill in sans with the automatic
    /// text colour, no gradient and no emoji.
    #[must_use]
    pub fn basic(background: u32) -> Self {
        Self {
            shape: TagShape::Pill,
            font: TagFont::Sans,
            background,
            gradient: None,
            text_color: auto_text_color(background),
            border_color: None,
            emoji: None,
        }
    }

    /// Whether this is [`Self::basic`] for its background: the look every
    /// guild may use. Anything more needs `billing::can_style_tag` on the
    /// server (the guild's `tag_styling`, on in the standard community,
    /// ADR-146).
    #[must_use]
    pub fn is_basic(&self) -> bool {
        *self == Self::basic(self.background)
    }

    /// The background's colour stops: one, or two with a gradient.
    #[must_use]
    pub fn stops(&self) -> Vec<u32> {
        let mut stops = vec![self.background];
        if let Some(gradient) = self.gradient {
            stops.push(gradient.to);
        }
        stops
    }

    /// The lowest contrast ratio between the text colour and a background
    /// stop.
    #[must_use]
    pub fn min_contrast(&self) -> f64 {
        self.stops()
            .into_iter()
            .map(|stop| contrast_ratio(self.text_color, stop))
            .fold(f64::INFINITY, f64::min)
    }
}

impl Default for TagStyle {
    fn default() -> Self {
        Self::basic(DEFAULT_TAG_BACKGROUND)
    }
}

/// A guild's tag (`Guild.tag`, `PUT /v1/guilds/{guild}/tag`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildTag {
    /// 1–8 letters or digits, NFC ([`MAX_TAG_GRAPHEMES`]).
    pub text: String,
    /// The look.
    #[serde(default)]
    pub style: TagStyle,
}

/// The tag a user wears, resolved by the server (`User.tag`): the guild's
/// current tag with what a client needs to draw it and open its card,
/// without looking the guild up.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WornTag {
    /// The guild whose tag it is (the wearer is its member).
    pub guild_id: Snowflake,
    /// The guild's name, for the card and the tooltip.
    #[serde(default)]
    pub guild_name: String,
    /// Content hash of the guild's icon ([`Self::guild_icon_path`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_icon: Option<String>,
    /// The tag's text.
    pub text: String,
    /// The tag's look.
    #[serde(default)]
    pub style: TagStyle,
}

impl WornTag {
    /// The worn form of `tag`, the tag of `guild_id`.
    #[must_use]
    pub fn new(
        guild_id: Snowflake,
        guild_name: impl Into<String>,
        guild_icon: Option<String>,
        tag: GuildTag,
    ) -> Self {
        Self {
            guild_id,
            guild_name: guild_name.into(),
            guild_icon,
            text: tag.text,
            style: tag.style,
        }
    }

    /// The worn form of `guild`'s tag, if it has one.
    #[must_use]
    pub fn of(guild: &crate::Guild) -> Option<Self> {
        let tag = guild.tag.clone()?;
        Some(Self::new(
            guild.id,
            guild.name.clone(),
            guild.icon.clone(),
            tag,
        ))
    }

    /// The tag itself, without the guild.
    #[must_use]
    pub fn guild_tag(&self) -> GuildTag {
        GuildTag {
            text: self.text.clone(),
            style: self.style.clone(),
        }
    }

    /// Path of the guild's icon relative to the server's base URL.
    #[must_use]
    pub fn guild_icon_path(&self) -> Option<String> {
        let hash = self.guild_icon.as_deref()?;
        Some(media_path(MediaKind::GuildIcon, self.guild_id, hash))
    }
}

/// WCAG 2 relative luminance of `0xRRGGBB`.
#[must_use]
pub fn relative_luminance(color: u32) -> f64 {
    let channel = |shift: u32| {
        let value = f64::from((color >> shift) & 0xFF) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.0722_f64.mul_add(
        channel(0),
        0.2126_f64.mul_add(channel(16), 0.7152 * channel(8)),
    )
}

/// WCAG 2 contrast ratio of two colours, 1 to 21.
#[must_use]
pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    let (a, b) = (relative_luminance(a), relative_luminance(b));
    let (light, dark) = if a > b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

/// The text colour a basic tag uses on `background`: [`TAG_LIGHT_TEXT`] or
/// [`TAG_DARK_TEXT`], whichever contrasts more (light wins a tie).
#[must_use]
pub fn auto_text_color(background: u32) -> u32 {
    if contrast_ratio(TAG_LIGHT_TEXT, background) >= contrast_ratio(TAG_DARK_TEXT, background) {
        TAG_LIGHT_TEXT
    } else {
        TAG_DARK_TEXT
    }
}

/// [`lenient`] for an emoji, which also drops one without a name.
fn lenient_emoji<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ReactionEmoji>, D::Error> {
    Ok(
        lenient::<D, ReactionEmoji>(deserializer)?.filter(|emoji| match emoji {
            ReactionEmoji::Unicode(text) => !text.is_empty(),
            ReactionEmoji::Custom { name, .. } => !name.is_empty(),
        }),
    )
}

/// Decodes a value, or `None` when it does not decode (instead of failing
/// the payload around it).
pub(crate) fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_shapes_and_fonts_fall_back() {
        let style: TagStyle = serde_json::from_value(serde_json::json!({
            "shape": "star",
            "font": {"family": "Comic"},
            "background": 0x11_2233,
            "textColor": 0xFF_FFFF,
            "gradient": {"to": "pink"},
            "emoji": {"what": 1},
            "sparkle": true,
        }))
        .unwrap();
        assert_eq!(style.shape, TagShape::Pill);
        assert_eq!(style.font, TagFont::Sans);
        assert_eq!(style.gradient, None);
        assert_eq!(style.emoji, None);
        // A tag without a style is the default look.
        let tag: GuildTag = serde_json::from_value(serde_json::json!({"text": "ÇKÇ"})).unwrap();
        assert_eq!(tag.style, TagStyle::default());
    }

    #[test]
    fn styles_round_trip_and_leave_out_what_is_unset() {
        let style = TagStyle {
            shape: TagShape::Shield,
            font: TagFont::Pixel,
            background: 0x00_1122,
            gradient: Some(TagGradient {
                to: 0x33_4455,
                angle: 135,
            }),
            text_color: 0xFF_FFFF,
            border_color: Some(0xF5_9E0B),
            emoji: Some(ReactionEmoji::unicode("🔥")),
        };
        let json = serde_json::to_value(&style).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "shape": "shield",
                "font": "pixel",
                "background": 0x00_1122,
                "gradient": {"to": 0x33_4455, "angle": 135},
                "textColor": 0xFF_FFFF,
                "borderColor": 0xF5_9E0B,
                "emoji": {"name": "🔥"},
            })
        );
        assert_eq!(serde_json::from_value::<TagStyle>(json).unwrap(), style);
        let basic = serde_json::to_value(TagStyle::basic(0)).unwrap();
        assert!(
            basic.get("gradient").is_none()
                && basic.get("borderColor").is_none()
                && basic.get("emoji").is_none()
        );
    }

    #[test]
    fn contrast_follows_wcag() {
        assert!((contrast_ratio(0xFF_FFFF, 0) - 21.0).abs() < 1e-9);
        assert!((contrast_ratio(0x12_3456, 0x12_3456) - 1.0).abs() < 1e-9);
        // White on Discord blurple is about 4.4:1.
        let blurple = contrast_ratio(0xFF_FFFF, 0x58_65F2);
        assert!((4.0..4.8).contains(&blurple), "{blurple}");
        let style = TagStyle {
            gradient: Some(TagGradient {
                to: 0xFF_FFFF,
                angle: 90,
            }),
            ..TagStyle::basic(0)
        };
        // White text on a black-to-white gradient fails on the white stop.
        assert!(style.min_contrast() < 1.01);
    }

    #[test]
    fn auto_text_color_always_passes_and_picks_the_better_one() {
        // Every 4-bit-per-channel colour: the automatic text colour passes
        // the minimum and is the better of the two.
        for r in 0..16_u32 {
            for g in 0..16_u32 {
                for b in 0..16_u32 {
                    let background = (r * 17) << 16 | (g * 17) << 8 | (b * 17);
                    let auto = auto_text_color(background);
                    let other = if auto == TAG_LIGHT_TEXT {
                        TAG_DARK_TEXT
                    } else {
                        TAG_LIGHT_TEXT
                    };
                    let (mine, theirs) = (
                        contrast_ratio(auto, background),
                        contrast_ratio(other, background),
                    );
                    assert!(mine >= MIN_TAG_CONTRAST, "{background:06x}: {mine}");
                    assert!(mine >= theirs, "{background:06x}: {mine} < {theirs}");
                }
            }
        }
    }

    #[test]
    fn users_carry_the_worn_tag_leniently() {
        let user = serde_json::json!({
            "id": "5", "username": "kaan", "displayName": null, "avatar": null,
            "banner": null, "bio": null,
        });
        let mut with_tag = user.clone();
        with_tag["tag"] = serde_json::json!({
            "guildId": "9", "guildName": "Çaka Çuka", "guildIcon": "00ff",
            "text": "ÇKÇ", "style": {"shape": "hexagon", "font": "serif",
            "background": 0x11_2233, "textColor": 0xFF_FFFF},
        });
        let decoded: crate::User = serde_json::from_value(with_tag).unwrap();
        let tag = decoded.tag.clone().unwrap();
        assert_eq!(tag.text, "ÇKÇ");
        assert_eq!(tag.style.shape, TagShape::Hexagon);
        assert!(tag.guild_icon_path().unwrap().ends_with("/9/00ff"));
        // Without a tag nothing is sent; a broken one is dropped.
        let plain: crate::User = serde_json::from_value(user.clone()).unwrap();
        assert!(serde_json::to_value(&plain).unwrap().get("tag").is_none());
        let mut broken = user;
        broken["tag"] = serde_json::json!({"guildId": 9});
        let decoded: crate::User = serde_json::from_value(broken).unwrap();
        assert_eq!(decoded.tag, None);
        // The event.
        let event: crate::Event = serde_json::from_value(serde_json::json!({
            "t": "guildTagUpdate", "d": {"guildId": "9", "tag": null},
        }))
        .unwrap();
        assert_eq!(
            event,
            crate::Event::GuildTagUpdate(crate::GuildTagUpdate {
                guild_id: crate::Snowflake::new(9),
                tag: None,
            })
        );
    }

    #[test]
    fn members_carry_their_own_tag_and_guilds_the_switch() {
        // ADR-147: `Member.tag` only when set, a broken one dropped.
        let member = serde_json::json!({
            "userId": "5", "guildId": "9", "nick": null, "roleIds": [],
            "joinedAt": 1_770_000_000_000_u64,
        });
        let plain: crate::Member = serde_json::from_value(member.clone()).unwrap();
        assert_eq!(plain.tag, None);
        assert!(!plain.has_guild_profile());
        assert!(serde_json::to_value(&plain).unwrap().get("tag").is_none());
        let mut tagged = member.clone();
        tagged["tag"] = serde_json::json!({"text": "KB", "style": {"shape": "shield",
            "background": 0x11_2233, "textColor": 0xFF_FFFF}});
        let decoded: crate::Member = serde_json::from_value(tagged).unwrap();
        assert_eq!(decoded.tag.as_ref().unwrap().style.shape, TagShape::Shield);
        assert!(decoded.has_guild_profile());
        let mut broken = member;
        broken["tag"] = serde_json::json!({"style": 1});
        let decoded: crate::Member = serde_json::from_value(broken).unwrap();
        assert_eq!(decoded.tag, None);
        // `Guild.memberTags`: on unless sent as false, and sent only when off.
        let guild = serde_json::json!({
            "id": "9", "name": "Çaka Çuka", "ownerId": "5", "plan": "free",
            "icon": null, "banner": null,
        });
        let on: crate::Guild = serde_json::from_value(guild.clone()).unwrap();
        assert!(on.member_tags);
        assert!(
            serde_json::to_value(&on)
                .unwrap()
                .get("memberTags")
                .is_none()
        );
        let off = crate::Guild {
            member_tags: false,
            ..on
        };
        let json = serde_json::to_value(&off).unwrap();
        assert_eq!(json["memberTags"], serde_json::json!(false));
        assert!(
            !serde_json::from_value::<crate::Guild>(json)
                .unwrap()
                .member_tags
        );
    }

    #[test]
    fn only_the_plain_look_is_basic() {
        assert!(TagStyle::basic(0x12_3456).is_basic());
        assert!(TagStyle::default().is_basic());
        let mut style = TagStyle::basic(0x12_3456);
        style.text_color = 0xFF_FF00;
        assert!(!style.is_basic());
        for change in [
            |s: &mut TagStyle| s.shape = TagShape::Hexagon,
            |s: &mut TagStyle| s.font = TagFont::Serif,
            |s: &mut TagStyle| {
                s.gradient = Some(TagGradient {
                    to: 0x45_6789,
                    angle: 0,
                });
            },
            |s: &mut TagStyle| s.emoji = Some(ReactionEmoji::unicode("⭐")),
        ] {
            let mut style = TagStyle::basic(0x12_3456);
            change(&mut style);
            assert!(!style.is_basic(), "{style:?}");
        }
    }
}
