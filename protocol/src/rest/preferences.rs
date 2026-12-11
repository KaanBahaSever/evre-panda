//! Personal settings that follow the account to every device (ADR-165):
//! what one hears and sees, never what others see. `GET` and `PATCH
//! /v1/users/@me/preferences`; a change reaches every session of the user
//! as `preferencesUpdate`.
//!
//! - **Sounds** (ADR-163): the sound set and the events turned off.
//! - **Status colours** (ADR-164): the colours this person sees for online,
//!   idle, do not disturb and offline; `None` is the theme's own.
//!
//! Everything is additive: a field this build does not know is ignored, an
//! unknown set or event decodes as `unknown` (play the default, ignore the
//! event), and a PATCH changes only what it names.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// A sound set's stored name (`era_sfx::SoundSet`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum SoundSet {
    /// Today's sounds (ADR-151), the default.
    #[default]
    Klasik,
    /// Every sound on the marimba.
    Ahsap,
    /// Glass and bells.
    Kristal,
    /// Soft sine tones.
    Sade,
    /// A set of a newer app: play the default.
    #[serde(other)]
    Unknown,
}

/// An event that plays a sound, each with its own switch (ADR-163). The
/// nudge ("Uyandır") is not one: it ignores the switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundEvent {
    /// We joined a voice room.
    Join,
    /// We left it.
    Leave,
    /// Someone joined our room.
    UserJoin,
    /// Someone left our room.
    UserLeave,
    /// We muted the microphone.
    Mute,
    /// We unmuted it.
    Unmute,
    /// We deafened (the mute's sound).
    Deafen,
    /// We undeafened (the unmute's sound).
    Undeafen,
    /// A screen share started in our room (ours or someone's).
    ShareStart,
    /// A screen share in our room stopped.
    ShareStop,
    /// Someone started watching our share.
    ShareViewerJoin,
    /// A channel message that notifies.
    Message,
    /// A DM, a friend request, a reaction and the like.
    Notification,
    /// A mention or a reply that pings us.
    Mention,
    /// An event of a newer app: ignore it (a PATCH naming it is refused).
    #[serde(other)]
    Unknown,
}

impl SoundEvent {
    /// Every event this build knows, in the settings' order.
    pub const ALL: [Self; 14] = [
        Self::Join,
        Self::Leave,
        Self::UserJoin,
        Self::UserLeave,
        Self::Mute,
        Self::Unmute,
        Self::Deafen,
        Self::Undeafen,
        Self::ShareStart,
        Self::ShareStop,
        Self::ShareViewerJoin,
        Self::Message,
        Self::Notification,
        Self::Mention,
    ];
}

/// The person's sounds (ADR-163).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPreferences {
    /// The set every sound plays in.
    #[serde(default)]
    pub set: SoundSet,
    /// The events that play no sound (absent: every event plays).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<SoundEvent>,
}

impl SoundPreferences {
    /// Whether `event` plays a sound.
    #[must_use]
    pub fn is_on(&self, event: SoundEvent) -> bool {
        !self.off.contains(&event)
    }
}

/// The colours this person sees for the statuses (ADR-164), each a
/// `#rrggbb` colour or `None` for the theme's own. Only for this person's
/// screens: nobody else is affected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusColors {
    /// Çevrimiçi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<String>,
    /// Boşta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<String>,
    /// Rahatsız etmeyin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub do_not_disturb: Option<String>,
    /// Çevrimdışı (and invisible, as others see it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline: Option<String>,
}

impl StatusColors {
    /// Every colour is the theme's.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The four colours in the order online, idle, do not disturb, offline.
    #[must_use]
    pub fn all(&self) -> [Option<&str>; 4] {
        [
            self.online.as_deref(),
            self.idle.as_deref(),
            self.do_not_disturb.as_deref(),
            self.offline.as_deref(),
        ]
    }

    /// The same colours written `#rrggbb` in lower case; `Err` names the
    /// first field that is not such a colour.
    pub fn normalized(&self) -> Result<Self, &'static str> {
        let one = |value: &Option<String>, field: &'static str| match value {
            None => Ok(None),
            Some(value) => parse_hex_color(value)
                .map(|rgb| Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])))
                .ok_or(field),
        };
        Ok(Self {
            online: one(&self.online, "statusColors.online")?,
            idle: one(&self.idle, "statusColors.idle")?,
            do_not_disturb: one(&self.do_not_disturb, "statusColors.doNotDisturb")?,
            offline: one(&self.offline, "statusColors.offline")?,
        })
    }
}

/// `#rrggbb` (either case) as its three bytes.
#[must_use]
pub fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// `GET /v1/users/@me/preferences` (the defaults until changed).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    /// ADR-163.
    #[serde(default)]
    pub sounds: SoundPreferences,
    /// ADR-164.
    #[serde(default, skip_serializing_if = "StatusColors::is_default")]
    pub status_colors: StatusColors,
}

/// `PATCH /v1/users/@me/preferences`: only what it names changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesPatch {
    /// Sound changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sounds: Option<SoundPreferencesPatch>,
    /// The four status colours, all at once (`{}` back to the theme's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_colors: Option<StatusColors>,
}

/// The sound part of a [`PreferencesPatch`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPreferencesPatch {
    /// The new set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<SoundSet>,
    /// Events to switch on (`true`) or off (`false`); the others stay.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub events: BTreeMap<SoundEvent, bool>,
}

impl Preferences {
    /// Applies `patch` (validated by the server first).
    pub fn apply(&mut self, patch: PreferencesPatch) {
        if let Some(sounds) = patch.sounds {
            if let Some(set) = sounds.set {
                self.sounds.set = set;
            }
            for (event, on) in sounds.events {
                if on {
                    self.sounds.off.remove(&event);
                } else {
                    self.sounds.off.insert(event);
                }
            }
        }
        if let Some(colors) = patch.status_colors {
            self.status_colors = colors;
        }
    }
}

impl PreferencesPatch {
    /// What the server refuses (`400` on the field): an unknown set or
    /// event, a colour that is not `#rrggbb`.
    pub fn problem(&self) -> Option<&'static str> {
        if let Some(sounds) = &self.sounds {
            if sounds.set == Some(SoundSet::Unknown) {
                return Some("sounds.set");
            }
            if sounds.events.contains_key(&SoundEvent::Unknown) {
                return Some("sounds.events");
            }
        }
        self.status_colors
            .as_ref()
            .and_then(|colors| colors.normalized().err())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_small_on_the_wire() {
        let json = serde_json::to_value(Preferences::default()).unwrap();
        assert_eq!(json, serde_json::json!({"sounds": {"set": "klasik"}}));
        let back: Preferences = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(back, Preferences::default());
    }

    #[test]
    fn a_patch_changes_only_what_it_names() {
        let mut prefs = Preferences::default();
        let patch: PreferencesPatch = serde_json::from_value(serde_json::json!({
            "sounds": {"set": "kristal", "events": {"userJoin": false, "mute": false}},
        }))
        .unwrap();
        assert_eq!(patch.problem(), None);
        prefs.apply(patch);
        assert_eq!(prefs.sounds.set, SoundSet::Kristal);
        assert!(!prefs.sounds.is_on(SoundEvent::UserJoin));
        assert!(prefs.sounds.is_on(SoundEvent::Join));
        prefs.apply(
            serde_json::from_value(serde_json::json!({"sounds": {"events": {"mute": true}}}))
                .unwrap(),
        );
        assert_eq!(prefs.sounds.set, SoundSet::Kristal, "the set stays");
        assert_eq!(
            prefs.sounds.off.iter().copied().collect::<Vec<_>>(),
            [SoundEvent::UserJoin]
        );
        prefs.apply(
            serde_json::from_value(serde_json::json!({"statusColors": {"online": "#00FF00"}}))
                .unwrap(),
        );
        assert_eq!(prefs.status_colors.online.as_deref(), Some("#00FF00"));
        prefs.apply(serde_json::from_value(serde_json::json!({"statusColors": {}})).unwrap());
        assert!(prefs.status_colors.is_default());
    }

    #[test]
    fn newer_values_decode_and_are_refused_in_a_patch() {
        let prefs: Preferences = serde_json::from_value(serde_json::json!({
            "sounds": {"set": "disko", "off": ["join", "laser"]},
            "themes": {"x": 1},
        }))
        .unwrap();
        assert_eq!(prefs.sounds.set, SoundSet::Unknown);
        assert!(prefs.sounds.off.contains(&SoundEvent::Unknown));
        let patch: PreferencesPatch = serde_json::from_value(serde_json::json!({
            "sounds": {"events": {"laser": false}}
        }))
        .unwrap();
        assert_eq!(patch.problem(), Some("sounds.events"));
        let patch: PreferencesPatch =
            serde_json::from_value(serde_json::json!({"sounds": {"set": "disko"}})).unwrap();
        assert_eq!(patch.problem(), Some("sounds.set"));
    }

    #[test]
    fn colours_are_hex_and_normalized() {
        assert_eq!(parse_hex_color("#23A55a"), Some([0x23, 0xa5, 0x5a]));
        for bad in ["23a55a", "#23a55", "#23a55aa", "#gggggg", "red", "#ğğğğğğ"] {
            assert_eq!(parse_hex_color(bad), None, "{bad}");
        }
        let colors = StatusColors {
            idle: Some("#F0B232".into()),
            ..StatusColors::default()
        };
        assert_eq!(
            colors.normalized().unwrap().idle.as_deref(),
            Some("#f0b232")
        );
        let bad = StatusColors {
            offline: Some("grey".into()),
            ..StatusColors::default()
        };
        assert_eq!(bad.normalized(), Err("statusColors.offline"));
    }
}
