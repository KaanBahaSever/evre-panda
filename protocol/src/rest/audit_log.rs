//! Denetim kaydı: a community's own audit log (ADR-172,
//! `docs/contracts/community-audit-log.md`).
//!
//! `GET /v1/guilds/{guild}/audit-log` is a cleaned reading of the server's
//! audit log (architecture.md §11.1) for people with `VIEW_AUDIT_LOG`:
//! management and moderation in the community and its members' joining and
//! leaving, with the names of the people, channels and roles each row is
//! about, for [`AUDIT_LOG_DAYS`] days. It never carries an IP address, a
//! port, a device, a session or a request ID, a message's text or a file's
//! name.
//!
//! A client that does not know an [`AuditLogEntry::action`] shows it
//! generically (actor, the action's text, targets), so the server may add
//! actions.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::User;
use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// Days a community's audit log reaches back at most (the operator's own
/// log keeps its two years). A community whose plan has a smaller
/// `audit_log_retention_days` sees that many ([`AuditLogPage::days`]).
pub const AUDIT_LOG_DAYS: u32 = 90;

const fn audit_log_days() -> u32 {
    AUDIT_LOG_DAYS
}

/// Rows of one page at most.
pub const MAX_AUDIT_LOG_PAGE: u32 = 100;

/// Rows of one page when the query names no `limit`.
pub const DEFAULT_AUDIT_LOG_PAGE: u32 = 50;

/// Pages one person may read per minute (`429` beyond).
pub const AUDIT_LOG_READS_PER_MINUTE: u32 = 30;

/// Rows of one page that follow each other with the same actor, action,
/// options, changes and reason, each at most this many seconds after the
/// one before, become one entry with all their targets.
pub const AUDIT_LOG_MERGE_SECS: u64 = 10;

/// The group of an action, for the page's filter chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditGroup {
    /// Joining and leaving, kicks, bans, roles given and taken, join
    /// requests, a moderator's clearing of someone's profile, linked IDs.
    Members,
    /// Moving, disconnecting, server mute and deafen, a room's path.
    Voice,
    /// Channels created, changed, deleted and reordered.
    Channels,
    /// Roles created, changed, deleted and reordered.
    Roles,
    /// A moderator's deleting of messages and reactions, ending of polls.
    Messages,
    /// The community's settings, ownership, invites, webhooks, emoji and
    /// bots.
    Community,
    /// A group introduced after this build. Decoded only.
    #[serde(other)]
    Unknown,
}

impl AuditGroup {
    /// Every group, in the order of the page's chips.
    pub const ALL: [Self; 6] = [
        Self::Members,
        Self::Voice,
        Self::Channels,
        Self::Roles,
        Self::Messages,
        Self::Community,
    ];

    /// The name on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Members => "members",
            Self::Voice => "voice",
            Self::Channels => "channels",
            Self::Roles => "roles",
            Self::Messages => "messages",
            Self::Community => "community",
            Self::Unknown => "unknown",
        }
    }

    /// The group with this name; `None` for anything this build does not
    /// know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|group| group.as_str() == name)
    }
}

/// `GET /v1/guilds/{guild}/audit-log` query: newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogQuery {
    /// Rows of the page, 1 to [`MAX_AUDIT_LOG_PAGE`]
    /// ([`DEFAULT_AUDIT_LOG_PAGE`] when absent). A page has at most this
    /// many entries, fewer where rows were merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Only entries older than this one (the [`AuditLogEntry::id`] of the
    /// previous page's last entry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Only what this person did or what is about them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<Snowflake>,
    /// Only this group's actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<AuditGroup>,
}

/// One page of a community's audit log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogPage {
    /// The entries, newest first.
    pub entries: Vec<AuditLogEntry>,
    /// Every person the entries name (an actor, a `user` or `bot` target,
    /// an ID in `options` or `changes`), also those who left; a deleted
    /// account is the usual deleted user.
    #[serde(default)]
    pub users: Vec<User>,
    /// Older entries exist: ask again with `before` set to the last
    /// entry's `id`.
    #[serde(default)]
    pub has_more: bool,
    /// How many days back this community's log reaches: its plan's
    /// `audit_log_retention_days`, at most [`AUDIT_LOG_DAYS`] (for the
    /// page's "son 90 gün" line).
    #[serde(default = "audit_log_days")]
    pub days: u32,
}

/// One line of the audit log: who did what to whom or what.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    /// The entry's ID and the cursor for `before`: the position of its
    /// oldest row in the server's log, as text.
    pub id: String,
    /// When (the newest row's time).
    pub at: Timestamp,
    /// The dotted action, e.g. `voice.move`.
    pub action: String,
    /// The action's group.
    pub group: AuditGroup,
    /// Who did it; absent for the system (a deleted account's leaving).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<Snowflake>,
    /// The actor is a bot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub actor_bot: bool,
    /// Whom or what it was done to: usually one, several after merging,
    /// none for some actions.
    #[serde(default)]
    pub targets: Vec<AuditTarget>,
    /// What changed, in the action's own keys.
    #[serde(default)]
    pub changes: Vec<AuditChange>,
    /// The action's context: a flat map of JSON scalars and lists of IDs.
    #[serde(default)]
    pub options: Map<String, Value>,
    /// The reason the actor gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What kind of thing an [`AuditTarget`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditTargetKind {
    /// A person (in [`AuditLogPage::users`]).
    User,
    /// A channel or category.
    Channel,
    /// A role.
    Role,
    /// A webhook.
    Webhook,
    /// An invite: no `id`, its code is the `name`.
    Invite,
    /// A message: only its `id`.
    Message,
    /// A custom emoji.
    Emoji,
    /// The community itself.
    Guild,
    /// A bot (in [`AuditLogPage::users`]).
    Bot,
    /// A kind introduced after this build. Decoded only.
    #[serde(other)]
    Unknown,
}

/// Whom or what an entry is about. The name is the one it has now, or for
/// something that no longer exists the one the row kept; a row older than
/// that keeping has only the ID (show it with "silinmiş").
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditTarget {
    /// What it is.
    pub kind: AuditTargetKind,
    /// Its ID (absent for an invite).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// Its name; for people the client takes it from
    /// [`AuditLogPage::users`] instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One changed value. `old` and `new` are JSON scalars (text, a number, a
/// boolean; permission bits as decimal text) or lists of names; either is
/// absent when there was or is none, both when only the fact is shown (an
/// image).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditChange {
    /// The action's own key, e.g. `name`, `permissions`, `serverMute`.
    pub key: String,
    /// For a channel's permission overwrite (`allow`, `deny`): the role or
    /// member it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<AuditTarget>,
    /// The value before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<Value>,
    /// The value after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<Value>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn groups_have_their_wire_names() {
        for group in AuditGroup::ALL {
            assert_eq!(serde_json::to_value(group).unwrap(), group.as_str());
            assert_eq!(AuditGroup::from_name(group.as_str()), Some(group));
        }
        let later: AuditGroup = serde_json::from_value(json!("stickers")).unwrap();
        assert_eq!(later, AuditGroup::Unknown);
        assert_eq!(AuditGroup::from_name("unknown"), None);
    }

    #[test]
    fn a_page_round_trips_and_leaves_out_what_is_absent() {
        let mut options = Map::new();
        options.insert("fromChannelId".into(), json!("10"));
        options.insert("fromChannelName".into(), json!("Lobi"));
        options.insert("toChannelId".into(), json!("11"));
        options.insert("toChannelName".into(), json!("CS2"));
        let page = AuditLogPage {
            entries: vec![AuditLogEntry {
                id: "41".into(),
                at: Timestamp::from_unix_millis(1_795_000_000_000),
                action: "voice.move".into(),
                group: AuditGroup::Voice,
                actor_id: Some(Snowflake::new(1)),
                actor_bot: false,
                targets: vec![
                    AuditTarget {
                        kind: AuditTargetKind::User,
                        id: Some(Snowflake::new(2)),
                        name: None,
                    },
                    AuditTarget {
                        kind: AuditTargetKind::User,
                        id: Some(Snowflake::new(3)),
                        name: None,
                    },
                ],
                changes: Vec::new(),
                options,
                reason: None,
            }],
            users: Vec::new(),
            has_more: true,
            days: 90,
        };
        let json = serde_json::to_value(&page).unwrap();
        assert_eq!(
            json,
            json!({
                "entries": [{
                    "id": "41",
                    "at": 1_795_000_000_000_u64,
                    "action": "voice.move",
                    "group": "voice",
                    "actorId": "1",
                    "targets": [{"kind": "user", "id": "2"}, {"kind": "user", "id": "3"}],
                    "changes": [],
                    "options": {
                        "fromChannelId": "10",
                        "fromChannelName": "Lobi",
                        "toChannelId": "11",
                        "toChannelName": "CS2",
                    },
                }],
                "users": [],
                "hasMore": true,
                "days": 90,
            })
        );
        assert_eq!(serde_json::from_value::<AuditLogPage>(json).unwrap(), page);
        // An answer without `days` (or anything but the entries) reads as
        // the full window.
        let bare: AuditLogPage = serde_json::from_value(json!({"entries": []})).unwrap();
        assert_eq!((bare.days, bare.has_more), (AUDIT_LOG_DAYS, false));
    }

    #[test]
    fn a_later_server_s_entry_still_decodes() {
        let entry: AuditLogEntry = serde_json::from_value(json!({
            "id": "7",
            "at": 5,
            "action": "sticker.create",
            "group": "stickers",
            "targets": [{"kind": "sticker", "id": "9", "name": "kedi"}],
            "changes": [{"key": "name", "new": "kedi"}],
        }))
        .unwrap();
        assert_eq!(entry.group, AuditGroup::Unknown);
        assert_eq!(entry.targets[0].kind, AuditTargetKind::Unknown);
        assert_eq!(entry.changes[0].new, Some(json!("kedi")));
        assert_eq!(entry.changes[0].old, None);
        assert!(entry.options.is_empty());
        assert_eq!(entry.actor_id, None);
    }

    #[test]
    fn the_query_is_plain_text() {
        let query = AuditLogQuery {
            limit: Some(20),
            before: Some("41".into()),
            user: Some(Snowflake::new(2)),
            group: Some(AuditGroup::Voice),
        };
        assert_eq!(
            serde_json::to_value(&query).unwrap(),
            json!({"limit": 20, "before": "41", "user": "2", "group": "voice"})
        );
        assert_eq!(
            serde_json::to_value(AuditLogQuery::default()).unwrap(),
            json!({})
        );
    }
}
