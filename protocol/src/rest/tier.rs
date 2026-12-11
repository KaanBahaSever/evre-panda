//! The personal plans and the standard community on the wire (ADR-142,
//! ADR-146, architecture.md §12.2).
//!
//! Limits travel in the entitlements crate's JSON form ([`Overrides`]): an
//! object keyed by entitlement names (`max_file_size_bytes`, `hd_media`,
//! `max_stream`, …; `snake_case` like the `key` of `PlanLimitReached`),
//! counts and sizes as numbers or `"unlimited"`. A plan's limits carry the
//! personal keys, a community's the guild keys. A reader fills a key it
//! does not find from the code defaults ([`TierId::entitlements`],
//! [`Entitlements::standard_community`]) and ignores keys it does not know.

use entitlements::{Entitlements, Overrides, TierId};
use serde::{Deserialize, Serialize};

use crate::model::Guild;
use crate::timestamp::Timestamp;

/// `GET /v1/users/@me/entitlements`: what our plan allows, and what every
/// community allows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyEntitlements {
    /// Our plan now (an expired plan is already free).
    pub tier: TierId,
    /// When a plan above free runs out; `None` for no end (and on free).
    #[serde(default)]
    pub tier_until: Option<Timestamp>,
    /// Our effective limits: the plan's, with any exceptions the operator
    /// set for us (the personal keys, every one).
    pub limits: Overrides,
    /// Every plan with its limits, lowest first (free, Dolunay, Efsane),
    /// for the plan cards and "Dolunay ile".
    pub tiers: Vec<TierLimits>,
    /// The standard community's limits (the guild keys, every one): every
    /// guild's, unless its payload carries its own (`Guild.limits`, an
    /// operator's exception). Older servers do not send it.
    #[serde(default)]
    pub community: Overrides,
    /// Most people in a direct voice room on this server
    /// ([`DIRECT_VOICE_MAX_MEMBERS`](crate::rest::DIRECT_VOICE_MAX_MEMBERS),
    /// ADR-159), for the channel settings before anyone joins (a join's
    /// answer carries it too). Older servers do not send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_voice_max_members: Option<u32>,
}

impl MyEntitlements {
    /// Our limits resolved over the plan's code defaults (keys an older
    /// server does not send keep them).
    #[must_use]
    pub fn entitlements(&self) -> Entitlements {
        Entitlements::for_tier(self.tier, &self.limits, &Overrides::default())
    }

    /// The limits of `tier` as the server sent them, over its code
    /// defaults; the code defaults alone for a plan not in the list.
    #[must_use]
    pub fn tier_entitlements(&self, tier: TierId) -> Entitlements {
        self.tiers
            .iter()
            .find(|row| row.id == tier)
            .map_or_else(|| tier.entitlements(), TierLimits::entitlements)
    }

    /// The standard community's limits over its code defaults.
    #[must_use]
    pub fn community_entitlements(&self) -> Entitlements {
        Entitlements::for_guild(&self.community, &Overrides::default())
    }

    /// The limits of `guild`: its own ([`Guild::limits`]) when the
    /// operator set an exception, else the standard community's.
    #[must_use]
    pub fn guild_entitlements(&self, guild: &Guild) -> Entitlements {
        guild_entitlements(Some(self), guild)
    }
}

/// The limits of `guild` (ADR-146): its own when its payload carries them,
/// else the standard community's as `entitlements` says, else the code
/// defaults. Never anyone's plan.
#[must_use]
pub fn guild_entitlements(entitlements: Option<&MyEntitlements>, guild: &Guild) -> Entitlements {
    let none = Overrides::default();
    let standard = entitlements.map_or(&none, |me| &me.community);
    Entitlements::for_guild(standard, guild.limits.as_ref().unwrap_or(&none))
}

/// One plan and its limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TierLimits {
    /// The plan.
    pub id: TierId,
    /// Its limits (the personal keys, every one).
    pub limits: Overrides,
}

impl TierLimits {
    /// The limits over the plan's code defaults.
    #[must_use]
    pub fn entitlements(&self) -> Entitlements {
        Entitlements::for_tier(self.id, &self.limits, &Overrides::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use entitlements::Limit;

    #[test]
    fn decodes_partial_limits_over_the_code_defaults() {
        let json = r#"{
            "tier": "dolunay",
            "tierUntil": 1800000000000,
            "limits": {"max_file_size_bytes": 1048576, "a_future_key": true},
            "tiers": [{"id": "free", "limits": {"hd_media": true}}]
        }"#;
        let me: MyEntitlements = serde_json::from_str(json).unwrap();
        assert_eq!(me.tier, TierId::Dolunay);
        let mine = me.entitlements();
        assert_eq!(mine.max_file_size_bytes, Limit::Max(1_048_576));
        assert!(mine.translation, "Dolunay's default");
        assert!(me.tier_entitlements(TierId::Free).hd_media);
        assert!(me.tier_entitlements(TierId::Dolunay).hd_media);
        // No `community` from an older server: the code defaults.
        assert_eq!(
            me.community_entitlements(),
            Entitlements::standard_community()
        );
    }

    #[test]
    fn a_guild_reads_its_own_limits_or_the_standard_ones() {
        let me = MyEntitlements {
            tier: TierId::Free,
            tier_until: None,
            limits: TierId::Free.entitlements().personal_limits(),
            tiers: Vec::new(),
            community: Overrides {
                max_members: Some(Limit::Max(4_000)),
                ..Overrides::default()
            },
            direct_voice_max_members: None,
        };
        let mut guild: Guild = serde_json::from_value(serde_json::json!({
            "id": "1", "name": "g", "ownerId": "2", "plan": "free",
            "icon": null, "banner": null
        }))
        .unwrap();
        assert_eq!(me.guild_entitlements(&guild).max_members, Limit::Max(4_000));
        assert_eq!(
            guild_entitlements(None, &guild),
            Entitlements::standard_community()
        );
        guild.limits = Some(Overrides {
            max_members: Some(Limit::Unlimited),
            guild_banner: Some(true),
            ..Overrides::default()
        });
        let own = me.guild_entitlements(&guild);
        assert_eq!(own.max_members, Limit::Unlimited);
        assert!(own.guild_banner);
        let json = serde_json::to_value(&guild).unwrap();
        assert_eq!(json["limits"]["max_members"], "unlimited");
        assert!(json.get("tier").is_none());
    }

    #[test]
    fn round_trips() {
        let me = MyEntitlements {
            tier: TierId::Efsane,
            tier_until: None,
            limits: TierId::Efsane.entitlements().personal_limits(),
            tiers: TierId::ALL
                .into_iter()
                .map(|id| TierLimits {
                    id,
                    limits: id.entitlements().personal_limits(),
                })
                .collect(),
            community: Entitlements::standard_community().community_limits(),
            direct_voice_max_members: Some(16),
        };
        let json = serde_json::to_string(&me).unwrap();
        assert!(json.contains(r#""directVoiceMaxMembers":16"#));
        assert!(json.contains(r#""max_owned_guilds":"unlimited""#));
        assert!(
            json.contains(r#""community":{"max_members":5000"#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<MyEntitlements>(&json).unwrap(), me);
    }
}
