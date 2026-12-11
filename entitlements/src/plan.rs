//! The per-guild plan catalog (architecture.md §12.1), superseded by the
//! personal plans and the standard community (§12.2, ADR-142, ADR-146).
//! `PlanId` stays on the wire (`Guild.plan`) for the released clients that
//! read it: `internal` for a guild with the operator's unlimited exception,
//! `free` for every other. Its numbers below are a fixed historical table
//! (the per-guild rows as revised on 2026-11-11), read by tests only.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::effective::Entitlements;
use crate::limit::Limit;
use crate::stream::{StreamLimit, StreamQuality, StreamResolution};
use crate::{GIB, MIB, OPUS_MAX_BITRATE_KBPS};

/// Identifies a guild plan. Serialized as `"free"`, `"standard"`, `"pro"`,
/// `"community"` or `"internal"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanId {
    /// Free tier (tentative, §19 open question 2).
    Free,
    /// Standard paid plan.
    Standard,
    /// Pro paid plan.
    Pro,
    /// Community paid plan (largest public tier).
    Community,
    /// Our own guilds: effectively unlimited, never sold.
    Internal,
}

impl PlanId {
    /// Every plan, cheapest first.
    pub const ALL: [Self; 5] = [
        Self::Free,
        Self::Standard,
        Self::Pro,
        Self::Community,
        Self::Internal,
    ];

    /// The wire name of the plan.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Standard => "standard",
            Self::Pro => "pro",
            Self::Community => "community",
            Self::Internal => "internal",
        }
    }

    /// The full plan definition.
    #[must_use]
    pub fn plan(self) -> Plan {
        Plan {
            id: self,
            tentative: matches!(self, Self::Free),
            reference_price_usd_cents: match self {
                Self::Free => Some(0),
                Self::Standard => Some(400),
                Self::Pro => Some(1_000),
                Self::Community => Some(2_500),
                Self::Internal => None,
            },
            entitlements: self.entitlements(),
        }
    }

    /// The plan's base entitlements, before overrides and add-ons: the
    /// historical per-guild table (§12.1 as revised on 2026-11-11). Nothing
    /// enforces these any more (ADR-146).
    #[must_use]
    pub fn entitlements(self) -> Entitlements {
        use Limit::{Max, Unlimited};
        use StreamResolution::{P720, P1080, P1440, Source};
        let q = StreamQuality::new;
        let (members, voice, voice_kbps, music_kbps, bots, stream, streams) = match self {
            Self::Free => (Max(25), Max(10), 64, 0, Max(0), q(P720, 30), Max(1)),
            Self::Standard => (Max(150), Max(25), 96, 192, Max(3), q(P1080, 60), Max(2)),
            Self::Pro => (Max(500), Max(75), 128, 256, Max(10), q(P1440, 60), Max(5)),
            Self::Community => (
                Max(2_000),
                Max(200),
                256,
                256,
                Max(25),
                q(P1440, 60),
                Max(10),
            ),
            Self::Internal => (
                Unlimited,
                Unlimited,
                OPUS_MAX_BITRATE_KBPS,
                OPUS_MAX_BITRATE_KBPS,
                Unlimited,
                q(Source, 60),
                Unlimited,
            ),
        };
        let (viewers, file, storage, emoji, audit, owned) = match self {
            Self::Free => (
                Max(5),
                Max(8 * MIB),
                Max(250 * MIB),
                Max(10),
                Max(7),
                Max(3),
            ),
            Self::Standard => (Max(15), Max(25 * MIB), Max(GIB), Max(50), Max(30), Max(5)),
            Self::Pro => (
                Max(40),
                Max(50 * MIB),
                Max(3 * GIB),
                Max(150),
                Max(90),
                Max(10),
            ),
            Self::Community => (
                Max(50),
                Max(100 * MIB),
                Max(10 * GIB),
                Max(300),
                Max(365),
                Max(25),
            ),
            Self::Internal => (
                Unlimited,
                Max(10 * GIB),
                Unlimited,
                Unlimited,
                Unlimited,
                Unlimited,
            ),
        };
        let from_pro = matches!(self, Self::Pro | Self::Community | Self::Internal);
        let paid = !matches!(self, Self::Free);
        Entitlements {
            max_members: members,
            max_concurrent_voice: voice,
            max_voice_bitrate_kbps: voice_kbps,
            max_music_bitrate_kbps: music_kbps,
            max_bots: bots,
            max_stream: StreamLimit::new(stream),
            max_concurrent_streams: streams,
            max_stream_viewers: viewers,
            max_file_size_bytes: file,
            storage_quota_bytes: storage,
            custom_emoji_slots: emoji,
            audit_log_retention_days: audit,
            vanity_invite: from_pro,
            guild_banner: from_pro,
            translation: paid,
            max_camera: q(P720, 30),
            hd_media: from_pro,
            profile_banner: paid,
            guild_profile: paid,
            member_tag: true,
            external_emoji: paid,
            server_stream: paid,
            max_owned_guilds: owned,
            tag_styling: paid,
            card_pattern: paid,
        }
    }
}

impl fmt::Display for PlanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A plan from the catalog with its metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Which plan this is.
    pub id: PlanId,
    /// Whether the plan's limits are still a draft (the Free tier).
    pub tentative: bool,
    /// Monthly reference price in US cents (sold in TRY, repriced
    /// periodically); `None` for plans that are not sold.
    pub reference_price_usd_cents: Option<u32>,
    /// Base entitlements.
    pub entitlements: Entitlements,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_ids_serialize_lowercase() {
        for plan in PlanId::ALL {
            let json = format!("\"{}\"", plan.as_str());
            assert_eq!(serde_json::to_string(&plan).unwrap(), json);
            assert_eq!(serde_json::from_str::<PlanId>(&json).unwrap(), plan);
            assert_eq!(plan.to_string(), plan.as_str());
        }
        assert_eq!(PlanId::Community.as_str(), "community");
    }

    #[test]
    fn plan_metadata() {
        assert!(PlanId::Free.plan().tentative);
        assert!(!PlanId::Pro.plan().tentative);
        let prices: Vec<_> = PlanId::ALL
            .iter()
            .map(|p| p.plan().reference_price_usd_cents)
            .collect();
        assert_eq!(prices, [Some(0), Some(400), Some(1_000), Some(2_500), None]);
        assert_eq!(PlanId::Pro.plan().entitlements, PlanId::Pro.entitlements());
        assert_eq!(PlanId::Pro.plan().id, PlanId::Pro);
    }

    #[test]
    fn guild_banners_from_pro_up() {
        let allowed: Vec<_> = PlanId::ALL
            .iter()
            .map(|p| p.entitlements().guild_banner)
            .collect();
        assert_eq!(allowed, [false, false, true, true, true]);
    }

    #[test]
    fn translation_from_the_second_tier_up() {
        let allowed: Vec<_> = PlanId::ALL
            .iter()
            .map(|p| p.entitlements().translation)
            .collect();
        assert_eq!(allowed, [false, true, true, true, true]);
        assert!(PlanId::Internal.entitlements().check_translation().is_ok());
        assert!(PlanId::Free.entitlements().check_translation().is_err());
    }

    #[test]
    fn every_plan_allows_a_720p30_camera() {
        for plan in PlanId::ALL {
            assert_eq!(plan.entitlements().camera_resolution(), "720p30");
        }
    }
}
