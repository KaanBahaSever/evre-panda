//! Linked Discord IDs (ADR-171, `docs/contracts/linked-ids.md`): a
//! community's own table saying "the Discord account `D` is our member
//! `U`", so a webhook's `<@D>` (a tool written for Discord) becomes the
//! member's Evre mention when it is executed or edited.
//!
//! People with `MANAGE_WEBHOOKS` set the links; the linked person sees and
//! may remove their own. Nobody else sees one: not other members, not
//! profiles, not bots, not other communities.

use serde::{Deserialize, Serialize};

use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// Links one community keeps at most (`400` beyond).
pub const MAX_LINKED_IDS_PER_GUILD: usize = 1000;

/// Links one person may set or remove per minute (`429` beyond).
pub const LINKED_ID_WRITES_PER_MINUTE: u32 = 30;

/// Digits of an external ID: Discord's snowflakes have 17 to 20 today and
/// had fewer in its first years.
pub const LINKED_ID_DIGITS: std::ops::RangeInclusive<usize> = 15..=20;

/// Whether `id` can be a linked external ID: 15 to 20 ASCII digits.
#[must_use]
pub fn linked_external_id_ok(id: &str) -> bool {
    LINKED_ID_DIGITS.contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// Whose IDs a link names. Only Discord today; another provider is a
/// migration and a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkedIdProvider {
    /// A Discord account's ID.
    Discord,
    /// A provider introduced after this build. Decoded only.
    #[serde(other)]
    Unknown,
}

impl LinkedIdProvider {
    /// The name on the wire, in paths and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Unknown => "unknown",
        }
    }

    /// The provider with this name; `None` for anything this build does
    /// not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        (name == Self::Discord.as_str()).then_some(Self::Discord)
    }
}

/// One link: in this community the external account `external_id` is the
/// member `user_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedId {
    /// Whose ID it is.
    pub provider: LinkedIdProvider,
    /// The external account's ID ([`linked_external_id_ok`]).
    pub external_id: String,
    /// The member it names.
    pub user_id: Snowflake,
    /// Who set it; `None` once that account is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<Snowflake>,
    /// When it was set.
    pub created_at: Timestamp,
}

/// `GET /v1/guilds/{guild}/linked-ids` (the community's, newest first) and
/// `GET /v1/guilds/{guild}/linked-ids/@me` (the caller's own: none or one).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedIds {
    /// The links.
    pub links: Vec<LinkedId>,
}

/// `PUT /v1/guilds/{guild}/linked-ids/{provider}/{externalId}` (needs
/// `MANAGE_WEBHOOKS`): names the member the ID belongs to. An earlier link
/// of that ID or of that member is replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetLinkedIdRequest {
    /// The member (a person, never a bot).
    pub user_id: Snowflake,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn external_ids_are_15_to_20_digits() {
        for good in [
            "123456789012345",
            "305432198765432109",
            "18446744073709551615",
            "99999999999999999999",
        ] {
            assert!(linked_external_id_ok(good), "{good}");
        }
        for bad in [
            "",
            "12345678901234",
            "123456789012345678901",
            "30543219876543210a",
            " 305432198765432109",
            "３０５４３２１９８７６５４３２１０９",
            "-05432198765432109",
        ] {
            assert!(!linked_external_id_ok(bad), "{bad}");
        }
    }

    #[test]
    fn a_link_has_its_wire_shape() {
        let link = LinkedId {
            provider: LinkedIdProvider::Discord,
            external_id: "305432198765432109".into(),
            user_id: Snowflake::new(7),
            set_by: Some(Snowflake::new(1)),
            created_at: Timestamp::from_unix_millis(1_795_000_000_000),
        };
        let json = serde_json::to_value(&link).unwrap();
        assert_eq!(
            json,
            json!({
                "provider": "discord",
                "externalId": "305432198765432109",
                "userId": "7",
                "setBy": "1",
                "createdAt": 1_795_000_000_000_u64,
            })
        );
        assert_eq!(serde_json::from_value::<LinkedId>(json).unwrap(), link);
        // The setter's account is gone; a later provider decodes.
        let later: LinkedId = serde_json::from_value(json!({
            "provider": "steam",
            "externalId": "76561198000000000",
            "userId": "7",
            "createdAt": 1,
        }))
        .unwrap();
        assert_eq!(later.provider, LinkedIdProvider::Unknown);
        assert_eq!(later.set_by, None);
        assert_eq!(
            LinkedIdProvider::from_name("discord"),
            Some(LinkedIdProvider::Discord)
        );
        assert_eq!(LinkedIdProvider::from_name("unknown"), None);
    }
}
