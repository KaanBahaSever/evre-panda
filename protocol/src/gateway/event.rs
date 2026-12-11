//! Dispatch events.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::model::{
    Channel, CustomEmoji, Device, DmChannel, Guild, Interaction, Member, Message, Platform,
    PollResult, PresenceStatus, ReactionEmoji, Relationship, Role, StatusSetting, User, VoiceState,
    WornTag,
};
use crate::rest::{GuildSnapshot, JoinRequestStatus, NotificationSettings, ReadState};
use crate::snowflake::Snowflake;

/// An event delivered in [`GatewayMessage::Dispatch`](super::GatewayMessage::Dispatch),
/// encoded as `{"t": "<type>", "d": {..}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "camelCase")]
pub enum Event {
    /// A message was sent. Carries the author's `nonce` so the outbox can
    /// match its pending send (§8.1).
    MessageCreate(Message),
    /// A message was edited.
    MessageUpdate(Message),
    /// A message was deleted.
    MessageDelete(MessageDelete),
    /// A channel was created.
    ChannelCreate(Channel),
    /// A channel changed (name, position, overwrites, voice settings, ...).
    ChannelUpdate(Channel),
    /// A channel was deleted.
    ChannelDelete(ChannelDelete),
    /// A user joined a guild.
    GuildMemberAdd(GuildMemberAdd),
    /// A member left, was kicked or was banned.
    GuildMemberRemove(GuildMemberRemove),
    /// A member's nickname or roles changed.
    GuildMemberUpdate(Member),
    /// A user joined, left or moved between voice channels, or changed mute,
    /// deafen or streaming state. Joining is always an explicit client action
    /// (§6.6); see [`VoiceState`].
    VoiceStateUpdate(VoiceState),
    /// A user's online status changed. Sent to every session that shares a
    /// guild with the user, and to the user's own sessions.
    PresenceUpdate(PresenceUpdate),
    /// The user changed their chosen status on one of their devices. Sent
    /// only to that user's sessions.
    StatusSettingUpdate(StatusSetting),
    /// A user's public profile changed (display name, avatar, banner, bio).
    /// Sent to every session that shares a guild with the user, and to the
    /// user's own sessions. Replaces the cached [`User`] everywhere.
    UserUpdate(User),
    /// A user started typing.
    TypingStart(TypingStart),
    /// The full state of one guild as seen by this session: sent after
    /// `ready` for every guild, after joining a guild, and when role or
    /// overwrite changes altered what the user can see. Replaces all cached
    /// state of that guild.
    GuildCreate(GuildSnapshot),
    /// Guild settings (name, plan, owner, icon, banner) changed.
    GuildUpdate(Guild),
    /// A role was created.
    GuildRoleCreate(Role),
    /// A role changed.
    GuildRoleUpdate(Role),
    /// A role was deleted.
    GuildRoleDelete(GuildRoleDelete),
    /// A DM appeared for this user: they opened it, were added to a group
    /// DM, or the first message of a 1:1 DM someone else opened arrived
    /// (sent just before that `messageCreate`). Sent only to the
    /// participants it appeared for.
    DmCreate(DmChannel),
    /// A DM's participants, owner or name changed (someone left a group).
    /// Sent to its participants.
    DmUpdate(DmChannel),
    /// This user left a group DM. Sent only to the leaver's sessions.
    DmDelete(DmDelete),
    /// A friend request was sent or received, or became a friendship
    /// (§8.5), or this user blocked `user`. Sent to the user it concerns
    /// (a block only to the blocker); replaces any earlier entry for the
    /// same `user`.
    RelationshipAdd(Relationship),
    /// A friend was removed, a request was cancelled or declined, or this
    /// user unblocked someone. Sent to both users, except for an unblock
    /// (only the blocker). Blocking a friend or someone with a pending
    /// request sends this to both first, exactly like unfriending.
    RelationshipRemove(RelationshipRemove),
    /// The guild owner wants to wake this user up ("Uyandır"): play a loud
    /// alarm. Sent only to the target user's sessions.
    Nudge(Nudge),
    /// The user marked a channel read on another device (§8.1): replace the
    /// channel's read state. Sent to the user's sessions of other login
    /// sessions (devices), not to the one that marked it.
    ReadStateUpdate(ReadState),
    /// Someone clicked a button under one of this bot's messages (§8.1
    /// interactions). Sent only to the sessions of the bot that owns the
    /// message; answer with `POST /v1/interactions/{id}/callback` in time.
    InteractionCreate(Interaction),
    /// A bot answered this user's interaction with a message only they see
    /// ([`Message::ephemeral`]). Sent only to that user's sessions; never
    /// stored, so it is not in history and counts as nothing unread.
    EphemeralMessage(Message),
    /// The user's notification settings changed on one of their devices
    /// (`docs/contracts/notifications.md` §2, there called
    /// `NOTIFICATION_SETTINGS_UPDATE`): the full new settings. Sent to every
    /// session of the user, the changing one included.
    NotificationSettingsUpdate(NotificationSettings),
    /// The user's personal settings changed (ADR-165: sounds, status
    /// colours): the full new settings. Sent to every session of the user,
    /// the changing one included. Older apps decode it as `Unknown`.
    PreferencesUpdate(crate::rest::Preferences),
    /// The guild is gone for this session: its owner deleted it (ADR-090).
    /// Drop everything cached of it. Sent to every session in the guild;
    /// each member also gets a `guildMemberRemove` naming themselves, which
    /// clients older than this event already handle as leaving.
    GuildDelete(GuildDelete),
    /// The guild's number of pending join requests changed (ADR-095): a
    /// request came, was withdrawn or decided. Sent to the sessions of the
    /// guild's members with `KICK_MEMBERS` (people only); replaces
    /// [`GuildSnapshot::pending_join_requests`].
    JoinRequestCreate(JoinRequestCount),
    /// Our join request was decided or withdrawn (ADR-095). Sent to the
    /// requester's sessions; `approved` also brings the guild's
    /// `guildCreate` (sent before this event).
    JoinRequestUpdate(JoinRequestUpdate),
    /// Someone reacted to a message (§8.1 reactions, ADR-108). To the
    /// channel's viewers (`VIEW_CHANNEL`) or the DM's open participants,
    /// the reacting user's own sessions included. Older clients decode it
    /// as `Unknown`.
    MessageReactionAdd(MessageReaction),
    /// Someone took their reaction back, or a moderator removed it.
    MessageReactionRemove(MessageReaction),
    /// A moderator removed every reaction of a message.
    MessageReactionRemoveAll(MessageReactionRemoveAll),
    /// A moderator removed every reaction of one emoji under a message.
    MessageReactionRemoveEmoji(MessageReactionRemoveEmoji),
    /// Someone replaced their vote set of a message's poll (contract
    /// `rich-messages.md` §1.2, ADR-125): the new totals and the voter's
    /// answers. To the channel's viewers or the DM's open participants,
    /// the voter's own sessions included. Older clients decode it as
    /// `Unknown`.
    MessagePollVote(MessagePollVote),
    /// A voice message's transcript is ready, or could not be made
    /// (ADR-136, "Metne çevir"). Sent only to the sessions of the people
    /// who asked for it while it was queued or running (all their
    /// devices); everyone else gets it at once from the REST request,
    /// since the transcript is stored. Older clients decode it as
    /// `Unknown`.
    AttachmentTranscript(AttachmentTranscript),
    /// A guild's tag changed or was removed, or the guild was renamed or
    /// got a new icon while it has a tag (ADR-143). Sent once to every
    /// session that sees a wearer (the wearers' peers, as for
    /// `userUpdate`), not once per wearer: replace `tag` on every cached
    /// user whose `tag.guildId` is `guildId`. Older clients decode it as
    /// `Unknown`.
    GuildTagUpdate(GuildTagUpdate),
    /// A guild's custom emoji changed (ADR-148): one was added, renamed or
    /// deleted. The guild's whole list, which replaces the cached one. To
    /// every session in the guild. Older clients decode it as `Unknown`.
    GuildEmojisUpdate(GuildEmojisUpdate),
    /// A signal of a direct (P2P) share's session (ADR-150, contract
    /// `p2p-streams.md` §3): a viewer asks to watch, the SDP offer and
    /// answer, ICE candidates, the end of the session or a failed
    /// connection. Sent only to the other side's login session (the
    /// sharer endpoint or the viewer's voice device), never to anyone
    /// else. Older clients decode it as `Unknown`.
    P2pSignal(P2pSignal),
    /// A signal of a direct voice room's pair (ADR-159, contract
    /// `direct-voice.md` §3.4): the pair opened, the SDP offer and answer,
    /// ICE candidates, a restart request, a failed connection, the pair's
    /// end. Sent only to one member's login session, never to the room.
    /// Older clients decode it as `Unknown`.
    DirectSignal(DirectSignal),
    /// The voice connections of a room are about to end because the
    /// channel's path changed (ADR-159): to every user with a connection
    /// there. Apps since ADR-159 rejoin in the new mode by themselves.
    /// Older clients decode it as `Unknown`.
    VoiceRoomReset(VoiceRoomReset),
    /// An event type introduced after this build. Produced only when decoding
    /// a dispatch, so older clients can skip new events; never sent (encoding
    /// it fails).
    #[serde(skip)]
    Unknown {
        /// The event's `t` value.
        event_type: String,
    },
}

/// The `t` value of every event this build understands.
const KNOWN_EVENT_TYPES: [&str; 44] = [
    "messageCreate",
    "messageUpdate",
    "messageDelete",
    "channelCreate",
    "channelUpdate",
    "channelDelete",
    "guildMemberAdd",
    "guildMemberRemove",
    "guildMemberUpdate",
    "voiceStateUpdate",
    "presenceUpdate",
    "statusSettingUpdate",
    "userUpdate",
    "typingStart",
    "guildCreate",
    "guildUpdate",
    "guildRoleCreate",
    "guildRoleUpdate",
    "guildRoleDelete",
    "dmCreate",
    "dmUpdate",
    "dmDelete",
    "relationshipAdd",
    "relationshipRemove",
    "nudge",
    "readStateUpdate",
    "interactionCreate",
    "ephemeralMessage",
    "notificationSettingsUpdate",
    "preferencesUpdate",
    "guildDelete",
    "joinRequestCreate",
    "joinRequestUpdate",
    "messageReactionAdd",
    "messageReactionRemove",
    "messageReactionRemoveAll",
    "messageReactionRemoveEmoji",
    "messagePollVote",
    "attachmentTranscript",
    "guildTagUpdate",
    "guildEmojisUpdate",
    "p2pSignal",
    "directSignal",
    "voiceRoomReset",
];

impl Event {
    /// The event's wire type (`t`), e.g. `"messageCreate"`.
    #[must_use]
    pub fn event_type(&self) -> &str {
        match self {
            Self::MessageCreate(_) => "messageCreate",
            Self::MessageUpdate(_) => "messageUpdate",
            Self::MessageDelete(_) => "messageDelete",
            Self::ChannelCreate(_) => "channelCreate",
            Self::ChannelUpdate(_) => "channelUpdate",
            Self::ChannelDelete(_) => "channelDelete",
            Self::GuildMemberAdd(_) => "guildMemberAdd",
            Self::GuildMemberRemove(_) => "guildMemberRemove",
            Self::GuildMemberUpdate(_) => "guildMemberUpdate",
            Self::VoiceStateUpdate(_) => "voiceStateUpdate",
            Self::PresenceUpdate(_) => "presenceUpdate",
            Self::StatusSettingUpdate(_) => "statusSettingUpdate",
            Self::UserUpdate(_) => "userUpdate",
            Self::TypingStart(_) => "typingStart",
            Self::GuildCreate(_) => "guildCreate",
            Self::GuildUpdate(_) => "guildUpdate",
            Self::GuildRoleCreate(_) => "guildRoleCreate",
            Self::GuildRoleUpdate(_) => "guildRoleUpdate",
            Self::GuildRoleDelete(_) => "guildRoleDelete",
            Self::DmCreate(_) => "dmCreate",
            Self::DmUpdate(_) => "dmUpdate",
            Self::DmDelete(_) => "dmDelete",
            Self::RelationshipAdd(_) => "relationshipAdd",
            Self::RelationshipRemove(_) => "relationshipRemove",
            Self::Nudge(_) => "nudge",
            Self::ReadStateUpdate(_) => "readStateUpdate",
            Self::InteractionCreate(_) => "interactionCreate",
            Self::EphemeralMessage(_) => "ephemeralMessage",
            Self::NotificationSettingsUpdate(_) => "notificationSettingsUpdate",
            Self::PreferencesUpdate(_) => "preferencesUpdate",
            Self::GuildDelete(_) => "guildDelete",
            Self::JoinRequestCreate(_) => "joinRequestCreate",
            Self::JoinRequestUpdate(_) => "joinRequestUpdate",
            Self::MessageReactionAdd(_) => "messageReactionAdd",
            Self::MessageReactionRemove(_) => "messageReactionRemove",
            Self::MessageReactionRemoveAll(_) => "messageReactionRemoveAll",
            Self::MessageReactionRemoveEmoji(_) => "messageReactionRemoveEmoji",
            Self::MessagePollVote(_) => "messagePollVote",
            Self::AttachmentTranscript(_) => "attachmentTranscript",
            Self::GuildTagUpdate(_) => "guildTagUpdate",
            Self::GuildEmojisUpdate(_) => "guildEmojisUpdate",
            Self::P2pSignal(_) => "p2pSignal",
            Self::DirectSignal(_) => "directSignal",
            Self::VoiceRoomReset(_) => "voiceRoomReset",
            Self::Unknown { event_type } => event_type,
        }
    }
}

/// Decodes an [`Event`], mapping unknown event types to [`Event::Unknown`]
/// instead of failing. Malformed known events are still errors.
pub(super) fn deserialize_lenient<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Event, D::Error> {
    #[derive(Deserialize)]
    struct RawEvent {
        t: String,
        #[serde(default)]
        d: serde_json::Value,
    }

    let RawEvent { t, d } = RawEvent::deserialize(deserializer)?;
    if !KNOWN_EVENT_TYPES.contains(&t.as_str()) {
        return Ok(Event::Unknown { event_type: t });
    }
    let mut tagged = serde_json::Map::with_capacity(2);
    tagged.insert("t".to_owned(), serde_json::Value::String(t));
    tagged.insert("d".to_owned(), d);
    Event::deserialize(serde_json::Value::Object(tagged)).map_err(D::Error::custom)
}

/// Payload of [`Event::GuildTagUpdate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildTagUpdate {
    /// The guild.
    pub guild_id: Snowflake,
    /// What its wearers now wear; `None` when the guild removed its tag
    /// (nobody wears it any more).
    #[serde(default, deserialize_with = "crate::model::lenient_tag")]
    pub tag: Option<WornTag>,
}

/// Payload of [`Event::GuildEmojisUpdate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildEmojisUpdate {
    /// The guild.
    pub guild_id: Snowflake,
    /// Every custom emoji the guild has now, oldest first.
    pub emojis: Vec<CustomEmoji>,
}

/// What a [`P2pSignal`] is (ADR-150).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum P2pSignalKind {
    /// To the sharer: a viewer asked to watch (the session is new). The
    /// sharer creates a peer connection that sends the share and answers
    /// with an `offer`, or ends the session (`end`, e.g. `refused`).
    Watch,
    /// Sharer to viewer: the SDP offer (`data`).
    Offer,
    /// Viewer to sharer: the SDP answer (`data`).
    Answer,
    /// Either way: one ICE candidate (`data`, opaque JSON of the client).
    Candidate,
    /// Either way, or from the server: the session is over (`reason`).
    End,
    /// Either way: no direct connection could be made (ICE failed). The
    /// session is over; the viewer shows "Doğrudan bağlantı kurulamadı".
    Failed,
    /// A kind introduced after this build: ignore the signal.
    #[serde(other)]
    Unknown,
}

/// Why a P2P session ended ([`P2pSignalKind::End`] and `failed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum P2pEndReason {
    /// The sharer stopped sharing.
    Stopped,
    /// The viewer stopped watching.
    Unwatched,
    /// One side left the room, moved, was disconnected or replaced.
    Left,
    /// The sharer refused (busy encoder, too many viewers on its side).
    Refused,
    /// The share has [`P2P_MAX_VIEWERS`](crate::rest::P2P_MAX_VIEWERS) viewers.
    Full,
    /// One side lost a permission it needs (`STREAM`, `CONNECT`, the room,
    /// or the viewer was server-deafened).
    Permission,
    /// Another share of the sharer replaced this one.
    Replaced,
    /// A phone companion's share was not renewed in time.
    Expired,
    /// ICE failed (with `failed`).
    Unreachable,
    /// A reason introduced after this build.
    #[serde(other)]
    Other,
}

/// Payload of [`Event::P2pSignal`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pSignal {
    /// The session (from the watch request).
    pub session_id: Snowflake,
    /// The guild of the voice room.
    pub guild_id: Snowflake,
    /// The voice channel.
    pub channel_id: Snowflake,
    /// Who shares.
    pub sharer_id: Snowflake,
    /// Who watches.
    pub viewer_id: Snowflake,
    /// Who sent it: the sharer, the viewer, or `None` from the server
    /// itself (an `end` because someone left or lost a permission).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Snowflake>,
    /// What it is.
    pub kind: P2pSignalKind,
    /// The SDP or the candidate, opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Why, with `end` and `failed`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::model::lenient_value"
    )]
    pub reason: Option<P2pEndReason>,
}

/// What a [`DirectSignal`] is (ADR-159).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DirectSignalKind {
    /// From the server to both members: the pair exists. The offerer
    /// creates a peer connection (audio both ways) and sends an `offer`.
    Open,
    /// Offerer to answerer: the SDP offer (`data`); also an ICE restart.
    Offer,
    /// Answerer to offerer: the SDP answer (`data`).
    Answer,
    /// Either way: one ICE candidate (`data`, opaque JSON of the client).
    Candidate,
    /// Answerer to offerer: please send an ICE-restart offer.
    Restart,
    /// A member to the server: its peer connection is up (recorded, not
    /// relayed).
    Connected,
    /// No direct connection could be made: the two do not hear each other
    /// ("X ile doğrudan bağlantı kurulamadı"). From a member (relayed) or
    /// from the server (`timeout`).
    Failed,
    /// From the server to both members: the pair is over (`reason`).
    Close,
    /// A kind introduced after this build: ignore the signal.
    #[serde(other)]
    Unknown,
}

/// Why a direct voice pair closed or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DirectCloseReason {
    /// A member left the room, moved, was replaced, disconnected or logged
    /// out, or the channel was deleted.
    Left,
    /// The channel's path changed (the room was reset).
    PathChanged,
    /// A member lost the room.
    Permission,
    /// A member's lease ran out (its app stopped renewing).
    Expired,
    /// ICE found no path (with `failed`).
    Unreachable,
    /// The pair did not connect in time (with `failed`).
    Timeout,
    /// A reason introduced after this build.
    #[serde(other)]
    Other,
}

/// Payload of [`Event::DirectSignal`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectSignal {
    /// The pair.
    pub pair_id: Snowflake,
    /// The guild of the voice room.
    pub guild_id: Snowflake,
    /// The voice channel.
    pub channel_id: Snowflake,
    /// The member who offers (the newer connection).
    pub offerer_id: Snowflake,
    /// The member who answers.
    pub answerer_id: Snowflake,
    /// Who sent it; `None` from the server itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Snowflake>,
    /// What it is.
    pub kind: DirectSignalKind,
    /// The SDP or the candidate, opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Why, with `failed` and `close`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::model::lenient_value"
    )]
    pub reason: Option<DirectCloseReason>,
}

impl DirectSignal {
    /// The other member, seen from `me`.
    #[must_use]
    pub fn peer_of(&self, me: Snowflake) -> Snowflake {
        if me == self.offerer_id {
            self.answerer_id
        } else {
            self.offerer_id
        }
    }
}

/// Why a room's connections were reset ([`Event::VoiceRoomReset`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceResetReason {
    /// The channel's path changed (server ↔ direct).
    PathChanged,
    /// A reason introduced after this build.
    #[serde(other)]
    Other,
}

/// Payload of [`Event::VoiceRoomReset`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRoomReset {
    /// The guild.
    pub guild_id: Snowflake,
    /// The voice channel.
    pub channel_id: Snowflake,
    /// The channel's path now.
    pub path: crate::model::VoicePath,
    /// Why.
    pub reason: VoiceResetReason,
}

/// Payload of [`Event::Nudge`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nudge {
    /// The guild both are in.
    pub guild_id: Snowflake,
    /// Who is nudging (the guild's owner).
    pub from: User,
}

/// Payload of [`Event::MessageReactionAdd`] and
/// [`Event::MessageReactionRemove`]: one person's reaction.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReaction {
    /// The message's channel (a guild channel or a DM).
    pub channel_id: Snowflake,
    /// The message.
    pub message_id: Snowflake,
    /// The channel's guild; absent in a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// Who reacted (or whose reaction was removed).
    pub user_id: Snowflake,
    /// The emoji.
    pub emoji: ReactionEmoji,
    /// The message's author, on `messageReactionAdd` from servers since
    /// ADR-109 (like Discord's `message_author_id`): the author's clients
    /// notify without knowing the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_author_id: Option<Snowflake>,
}

/// Payload of [`Event::AttachmentTranscript`]: the stored transcript of one
/// voice recording, or `failed`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentTranscript {
    /// The message's channel (a guild channel or a DM).
    pub channel_id: Snowflake,
    /// The voice message.
    pub message_id: Snowflake,
    /// Its recording.
    pub attachment_id: Snowflake,
    /// What was said (empty when `failed`, or when nobody spoke).
    pub text: String,
    /// The language detected, ISO 639-1 (empty when `failed`).
    pub language: String,
    /// The length of the audio transcribed.
    #[serde(default)]
    pub duration_ms: u32,
    /// The model that made it (empty when `failed`).
    #[serde(default)]
    pub model: String,
    /// The recording could not be transcribed (the REST request answers
    /// `422` `TranscriptionFailed` for a few minutes).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
}

/// Payload of [`Event::MessageReactionRemoveAll`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionRemoveAll {
    /// The message's channel.
    pub channel_id: Snowflake,
    /// The message.
    pub message_id: Snowflake,
    /// The channel's guild; absent in a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
}

/// Payload of [`Event::MessageReactionRemoveEmoji`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionRemoveEmoji {
    /// The message's channel.
    pub channel_id: Snowflake,
    /// The message.
    pub message_id: Snowflake,
    /// The channel's guild; absent in a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The emoji whose reactions went.
    pub emoji: ReactionEmoji,
}

/// Payload of [`Event::MessagePollVote`]: one person's new vote set and the
/// poll's totals after it, so a missed event never leaves counts drifting.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePollVote {
    /// The message's channel (a guild channel or a DM).
    pub channel_id: Snowflake,
    /// The channel's guild; absent in a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The poll's message.
    pub message_id: Snowflake,
    /// Who voted.
    pub user_id: Snowflake,
    /// Their whole vote set now (`[]`: withdrawn).
    #[serde(default)]
    pub answer_ids: Vec<u8>,
    /// Every answer's count after the vote (`me` never set).
    #[serde(default)]
    pub results: Vec<PollResult>,
    /// How many people voted after it.
    #[serde(default)]
    pub total_voters: u32,
}

/// Payload of [`Event::MessageDelete`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDelete {
    /// The deleted message.
    pub id: Snowflake,
    /// Its channel.
    pub channel_id: Snowflake,
}

/// Payload of [`Event::ChannelDelete`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDelete {
    /// The deleted channel.
    pub id: Snowflake,
    /// Its guild.
    pub guild_id: Snowflake,
}

/// Payload of [`Event::GuildMemberAdd`]: the membership plus the user, so
/// clients can render the new member without another request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildMemberAdd {
    /// The new membership.
    pub member: Member,
    /// The joining user.
    pub user: User,
}

/// Payload of [`Event::GuildDelete`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildDelete {
    /// The deleted guild.
    pub guild_id: Snowflake,
}

/// Payload of [`Event::JoinRequestCreate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequestCount {
    /// The guild.
    pub guild_id: Snowflake,
    /// Its pending join requests now.
    pub count: u32,
}

/// Payload of [`Event::JoinRequestUpdate`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequestUpdate {
    /// The guild asked to join.
    pub guild_id: Snowflake,
    /// Its name, for the notice ("{Sunucu} katılma isteğini kabul etti"):
    /// the requester has no snapshot of a guild they are not in.
    pub guild_name: String,
    /// What happened: `approved`, `rejected`, `withdrawn` (on another of
    /// our devices) or `closed` (the guild stopped taking requests).
    pub status: JoinRequestStatus,
}

/// Payload of [`Event::GuildMemberRemove`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildMemberRemove {
    /// The guild.
    pub guild_id: Snowflake,
    /// The removed user.
    pub user_id: Snowflake,
}

/// Payload of [`Event::PresenceUpdate`], also the entries of
/// [`GuildSnapshot::presences`].
///
/// `version` grows with every presence change on the server, so a client
/// keeps the newest status per user whatever order snapshots and updates
/// arrive in (§8.4). A device connecting or leaving is a change too when it
/// changes `devices`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceUpdate {
    /// The user.
    pub user_id: Snowflake,
    /// New status.
    pub status: PresenceStatus,
    /// Ordering of presence changes; newer wins.
    #[serde(default)]
    pub version: u64,
    /// The platforms of the user's connected devices, each once, in
    /// [`Platform`] order. Empty (and omitted) while offline or invisible,
    /// for bots, and for devices whose client did not say. Kept for clients
    /// older than [`Self::devices`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<Platform>,
    /// The user's connected devices with their forms, each kind once, in
    /// [`Device`] order (computers first). Empty (and omitted) exactly when
    /// `platforms` is; older servers never send it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
}

/// Payload of [`Event::TypingStart`]. Clients expire the indicator after a
/// few seconds unless it is repeated.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypingStart {
    /// The channel.
    pub channel_id: Snowflake,
    /// The typing user.
    pub user_id: Snowflake,
}

/// Payload of [`Event::GuildRoleDelete`]. Members lose the role implicitly.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildRoleDelete {
    /// The guild.
    pub guild_id: Snowflake,
    /// The deleted role.
    pub role_id: Snowflake,
}

/// Payload of [`Event::RelationshipRemove`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipRemove {
    /// The other user.
    pub user_id: Snowflake,
}

/// Payload of [`Event::DmDelete`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmDelete {
    /// The DM the user left.
    pub id: Snowflake,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_event_types_are_unique_real_variants() {
        let mut seen = std::collections::HashSet::new();
        for name in KNOWN_EVENT_TYPES {
            assert!(seen.insert(name), "duplicate event type {name}");
            // A real variant fails on its (empty) payload, not on the tag
            // (or takes it, when every field has a default).
            let raw = serde_json::json!({"t": name, "d": {}});
            if let Err(error) = Event::deserialize(raw) {
                let error = error.to_string();
                assert!(!error.contains("unknown variant"), "{name}: {error}");
            }
        }
    }
}
