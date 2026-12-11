//! The personal plans (architecture.md §12.2, ADR-142, ADR-146): free,
//! Dolunay (the one paid plan) and Efsane (ours).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::effective::Entitlements;
use crate::limit::Limit;
use crate::stream::{StreamLimit, StreamQuality, StreamResolution};
use crate::{GIB, MIB};

/// A person's plan. Serialized as `"free"`, `"dolunay"` and `"efsane"`; a
/// value introduced after this build decodes as [`TierId::Unknown`].
///
/// Since ADR-146 there is one paid plan, Dolunay (the full moon of the
/// logo). The other moon phases are kept for the community levels that
/// come later (Destek, `docs/backlog.md`). A plan sets only the person's
/// own limits; every community is standard
/// ([`Entitlements::standard_community`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TierId {
    /// Every account's free plan (no badge).
    #[default]
    Free,
    /// "Dolunay" (full moon): the paid plan.
    Dolunay,
    /// "Efsane" (full moon with a ring): ours, effectively unlimited, never
    /// sold.
    Efsane,
    /// A plan of a newer server. Decoded only: its limits are the free
    /// plan's and clients show no badge for it.
    #[serde(other)]
    Unknown,
}

impl TierId {
    /// Every known plan, lowest first.
    pub const ALL: [Self; 3] = [Self::Free, Self::Dolunay, Self::Efsane];

    /// The wire name (and the stored value), e.g. `"dolunay"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Dolunay => "dolunay",
            Self::Efsane => "efsane",
            Self::Unknown => "unknown",
        }
    }

    /// The known plan with this wire name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tier| tier.as_str() == name)
    }

    /// Whether this is the default plan (free); payloads leave it out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::Free
    }

    /// The plan's rank: 1 for free, 2 for Dolunay, 3 for Efsane, 0 for an
    /// unknown plan.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Free => 1,
            Self::Dolunay => 2,
            Self::Efsane => 3,
        }
    }

    /// Whether the plan is sold (Dolunay); free is free and Efsane is ours.
    #[must_use]
    pub const fn is_paid(self) -> bool {
        matches!(self, Self::Dolunay)
    }

    /// The plan's code defaults (§12.2). The `tiers` table holds the
    /// operator's values; a key missing there falls back to these. Only
    /// the personal keys ([`crate::LimitKey::is_personal`]) are the plan's;
    /// the guild keys of the result are the standard community's.
    #[must_use]
    pub fn entitlements(self) -> Entitlements {
        use StreamResolution::{P720, P1080, P1440, Source};
        // The camera (ADR-076): 720p30, and 1080p30 on the paid plans
        // (owner, 2026-11-20, ADR-168).
        const CAMERA: StreamQuality = StreamQuality::new(P720, 30);
        const CAMERA_HD: StreamQuality = StreamQuality::new(P1080, 30);

        let community = Entitlements::standard_community();
        match self {
            Self::Free | Self::Unknown => Entitlements {
                max_stream: StreamLimit::new(StreamQuality::new(P720, 30)),
                max_stream_viewers: Limit::Max(5),
                // Raised 2026-11-13 (owner: the free plan was too tight;
                // the 60 GB disk is why it is not more).
                max_file_size_bytes: Limit::Max(25 * MIB),
                storage_quota_bytes: Limit::Max(GIB),
                translation: false,
                max_camera: CAMERA,
                hd_media: false,
                profile_banner: false,
                guild_profile: false,
                member_tag: true,
                external_emoji: false,
                // P2P shares are free; through the server is Dolunay's
                // (ADR-150).
                server_stream: false,
                card_pattern: false,
                max_owned_guilds: Limit::Max(10),
                ..community
            },
            Self::Dolunay => Entitlements {
                // 4K comes later on a bigger server; viewers cap the
                // egress (about 430 Mbit/s out on the current host).
                max_stream: StreamLimit::new(StreamQuality::new(P1440, 60)),
                max_stream_viewers: Limit::Max(50),
                max_file_size_bytes: Limit::Max(500 * MIB),
                // Storage fits the host's disk (owner, 2026-11-11).
                storage_quota_bytes: Limit::Max(10 * GIB),
                translation: true,
                max_camera: CAMERA_HD,
                hd_media: true,
                profile_banner: true,
                guild_profile: true,
                member_tag: true,
                external_emoji: true,
                server_stream: true,
                card_pattern: true,
                max_owned_guilds: Limit::Unlimited,
                ..community
            },
            Self::Efsane => Entitlements {
                // Native resolution (4K included) up to 60 fps.
                max_stream: StreamLimit::new(StreamQuality::new(Source, 60)),
                max_stream_viewers: Limit::Unlimited,
                // Very large, disk-bound.
                max_file_size_bytes: Limit::Max(10 * GIB),
                // Disk-bound: no plan limit, only physical disk space.
                storage_quota_bytes: Limit::Unlimited,
                translation: true,
                max_camera: CAMERA_HD,
                hd_media: true,
                profile_banner: true,
                guild_profile: true,
                member_tag: true,
                external_emoji: true,
                server_stream: true,
                card_pattern: true,
                max_owned_guilds: Limit::Unlimited,
                ..community
            },
        }
    }
}

impl fmt::Display for TierId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LimitKey;

    #[test]
    fn tier_ids_serialize_and_unknown_decodes_leniently() {
        for tier in TierId::ALL {
            let json = format!("\"{}\"", tier.as_str());
            assert_eq!(serde_json::to_string(&tier).unwrap(), json);
            assert_eq!(serde_json::from_str::<TierId>(&json).unwrap(), tier);
            assert_eq!(TierId::from_name(tier.as_str()), Some(tier));
            assert_eq!(tier.to_string(), tier.as_str());
        }
        // The ids of before ADR-146 and anything newer read as unknown.
        for old in ["\"evre1\"", "\"evre4\"", "\"yeniay\""] {
            assert_eq!(
                serde_json::from_str::<TierId>(old).unwrap(),
                TierId::Unknown
            );
        }
        assert_eq!(TierId::from_name("unknown"), None);
        assert_eq!(TierId::from_name("evre2"), None);
        assert_eq!(TierId::default(), TierId::Free);
        assert!(TierId::Free.is_default());
        assert!(!TierId::Dolunay.is_default());
    }

    #[test]
    fn ranks_and_the_one_paid_plan() {
        let ranks: Vec<_> = TierId::ALL.iter().map(|tier| tier.rank()).collect();
        assert_eq!(ranks, [1, 2, 3]);
        assert_eq!(TierId::Unknown.rank(), 0);
        let paid: Vec<_> = TierId::ALL.iter().map(|tier| tier.is_paid()).collect();
        assert_eq!(paid, [false, true, false]);
    }

    #[test]
    fn personal_defaults_of_adr_146() {
        use Limit::{Max, Unlimited};
        let column = |get: fn(&Entitlements) -> Limit| -> Vec<Limit> {
            TierId::ALL
                .iter()
                .map(|tier| get(&tier.entitlements()))
                .collect()
        };
        assert_eq!(
            column(|e| e.max_file_size_bytes),
            [Max(25 * MIB), Max(500 * MIB), Max(10 * GIB)]
        );
        assert_eq!(
            column(|e| e.storage_quota_bytes),
            [Max(GIB), Max(10 * GIB), Unlimited]
        );
        assert_eq!(
            column(|e| e.max_stream_viewers),
            [Max(5), Max(50), Unlimited]
        );
        assert_eq!(
            column(|e| e.max_owned_guilds),
            [Max(10), Unlimited, Unlimited]
        );
        let p1440 = StreamLimit::new(StreamQuality::new(StreamResolution::P1440, 60));
        assert_eq!(TierId::Dolunay.entitlements().max_stream, p1440);
        assert!(
            !TierId::Dolunay
                .entitlements()
                .max_stream
                .allows(StreamResolution::P2160, 30)
        );
        assert_eq!(TierId::Free.entitlements().camera_resolution(), "720p30");
        for tier in [TierId::Dolunay, TierId::Efsane] {
            assert_eq!(tier.entitlements().camera_resolution(), "1080p30");
        }
        assert_eq!(TierId::Unknown.entitlements(), TierId::Free.entitlements());
    }

    #[test]
    fn personal_extras_need_dolunay() {
        let from = |key: LimitKey| -> Vec<bool> {
            TierId::ALL
                .iter()
                .map(|tier| tier.entitlements().flag(key).unwrap())
                .collect()
        };
        for key in [
            LimitKey::Translation,
            LimitKey::HdMedia,
            LimitKey::ProfileBanner,
            LimitKey::GuildProfile,
            LimitKey::CardPattern,
        ] {
            assert_eq!(from(key), [false, true, true], "{key}");
        }
    }

    #[test]
    fn external_emoji_come_with_dolunay() {
        assert_eq!(
            TierId::Free.entitlements().flag(LimitKey::ExternalEmoji),
            Some(false)
        );
        assert_eq!(
            TierId::Unknown.entitlements().flag(LimitKey::ExternalEmoji),
            Some(false)
        );
        assert!(TierId::Dolunay.entitlements().external_emoji);
        assert!(TierId::Efsane.entitlements().external_emoji);
        assert!(LimitKey::ExternalEmoji.is_personal());
        // The operator may open it to everyone from the panel (ADR-148).
        let row: crate::Overrides = serde_json::from_str(r#"{"external_emoji":true}"#).unwrap();
        let free = Entitlements::for_tier(TierId::Free, &row, &crate::Overrides::default());
        assert!(free.external_emoji);
    }

    #[test]
    fn server_streams_come_with_dolunay() {
        let from: Vec<bool> = TierId::ALL
            .iter()
            .map(|tier| tier.entitlements().flag(LimitKey::ServerStream).unwrap())
            .collect();
        assert_eq!(from, [false, true, true]);
        assert!(!TierId::Unknown.entitlements().server_stream);
        assert!(LimitKey::ServerStream.is_personal());
        // The operator opens it to everyone from the panel while old
        // clients are about (ADR-150).
        let row: crate::Overrides = serde_json::from_str(r#"{"server_stream":true}"#).unwrap();
        let free = Entitlements::for_tier(TierId::Free, &row, &crate::Overrides::default());
        assert!(free.server_stream);
    }

    #[test]
    fn member_tags_are_on_every_plan_and_an_override_locks_them() {
        for tier in TierId::ALL {
            assert_eq!(tier.entitlements().flag(LimitKey::MemberTag), Some(true));
        }
        assert!(LimitKey::MemberTag.is_personal());
        // The operator locks it to Dolunay from the panel (ADR-147).
        let row: crate::Overrides = serde_json::from_str(r#"{"member_tag":false}"#).unwrap();
        let free = Entitlements::for_tier(TierId::Free, &row, &crate::Overrides::default());
        assert!(!free.member_tag);
        assert!(
            Entitlements::for_tier(
                TierId::Dolunay,
                &crate::Overrides::default(),
                &crate::Overrides::default()
            )
            .member_tag
        );
    }

    #[test]
    fn a_plan_never_changes_the_guild_keys() {
        let standard = Entitlements::standard_community();
        for tier in TierId::ALL {
            let mine = tier.entitlements();
            assert_eq!(
                mine.community_limits(),
                standard.community_limits(),
                "{tier}"
            );
        }
    }
}
