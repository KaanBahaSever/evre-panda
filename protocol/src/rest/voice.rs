use serde::{Deserialize, Serialize};

use crate::gateway::Token;
use crate::model::AudioProfile;
use crate::timestamp::Timestamp;

/// `POST /v1/channels/{channel}/voice/join` (needs `CONNECT`).
///
/// This is the **only** way into a voice room, and clients call it only on an
/// explicit user action or to rejoin the same room after a dropped connection
/// (§6.6, ADR-019). The server never issues tokens on its own. The voice
/// state appears once the client actually connects to the room. An account
/// holds one voice connection per device class (ADR-076): once connected,
/// this connection replaces the account's connection on any other device of
/// the same class (ADR-050). While the other class's connection is in this
/// room the join answers `409`/`40921` unless `replaceOtherDevice`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceJoinRequest {
    /// Join with the microphone muted (toggled before joining).
    #[serde(default)]
    pub self_mute: bool,
    /// Join deafened.
    #[serde(default)]
    pub self_deaf: bool,
    /// The account's connection of the other device class is in this room
    /// (`409` with code `40921`, ADR-076): take voice over from it. That
    /// connection ends like an ADR-050 replacement once this one connects.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replace_other_device: bool,
    /// This app can do direct (P2P) voice (ADR-159, contract
    /// `docs/contracts/direct-voice.md`): a join into a direct channel
    /// without it answers `426`/`42600` `DirectVoiceUnsupported` (the
    /// released apps never send it). Ignored for a server channel.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct: bool,
}

/// A track source a participant may publish. Wire names are camelCase;
/// [`VoiceSource::livekit_name`] gives LiveKit's grant name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceSource {
    /// Microphone audio (`SPEAK`).
    Microphone,
    /// Screen or window video (`STREAM`).
    ScreenShare,
    /// Audio of a screen share (`STREAM`).
    ScreenShareAudio,
}

impl VoiceSource {
    /// The source name in LiveKit's `canPublishSources` grant.
    #[must_use]
    pub const fn livekit_name(self) -> &'static str {
        match self {
            Self::Microphone => "microphone",
            Self::ScreenShare => "screen_share",
            Self::ScreenShareAudio => "screen_share_audio",
        }
    }
}

/// What the issued voice token allows, derived from the caller's channel
/// permissions and the guild's plan. The token enforces it on the SFU; the
/// client uses it to grey out controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGrants {
    /// May receive others' tracks (`false` while server-deafened).
    pub can_subscribe: bool,
    /// Sources the caller may publish, sorted. Empty means listen-only.
    pub can_publish_sources: Vec<VoiceSource>,
    /// Highest voice bitrate (kbit/s): the channel setting capped by the plan.
    pub max_bitrate_kbps: u32,
    /// The channel's default codec profile for voice tracks.
    pub audio_profile: AudioProfile,
    /// Voice activation is not allowed; the client must use push-to-talk.
    pub force_push_to_talk: bool,
    /// Bots only (§4.4): the highest bitrate (kbit/s) for a music track, the
    /// plan's `max_music_bitrate_kbps`. Not capped by the channel's voice
    /// bitrate, which is meant for speech. `None` (absent on the wire) for
    /// people. The bot SDK publishes at most this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_music_bitrate_kbps: Option<u32>,
    /// May publish a camera (`STREAM`, desktop sessions, ADR-076): the
    /// token's LiveKit grant then lists the `camera` source too. A field of
    /// its own rather than a [`VoiceSource`], so older clients still read
    /// the grants. Publish at most `max_camera_resolution`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_publish_camera: bool,
    /// May share a screen directly (P2P, ADR-150): `STREAM` in the channel,
    /// whatever the plan. A server share is the `screenShare` source above,
    /// which also needs the person's `server_stream` key. Absent from older
    /// servers (they had no P2P shares).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_stream_p2p: bool,
}

impl VoiceGrants {
    /// Whether a server share (through the SFU) may be published.
    #[must_use]
    pub fn can_stream_server(&self) -> bool {
        self.can_publish_sources.contains(&VoiceSource::ScreenShare)
    }
}

/// An ICE server for a WebRTC connection. For the SFU (`iceServers`) only
/// Era's own STUN/TURN servers are ever listed and clients must not add
/// third-party defaults (§4.3). For direct shares (`p2pIceServers`,
/// ADR-150) the list is STUN only, ours first, then public fallbacks the
/// operator configured (`ERA_P2P_STUN_URLS`); never TURN.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IceServer {
    /// `stun:`, `turn:` or `turns:` URLs.
    pub urls: Vec<String>,
    /// TURN username, if the server needs one.
    #[serde(default)]
    pub username: Option<String>,
    /// TURN credential, if the server needs one.
    #[serde(default)]
    pub credential: Option<String>,
}

/// Response of [`VoiceJoinRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceJoinResponse {
    /// LiveKit URL to connect to (`wss://…`).
    pub url: String,
    /// Short-lived LiveKit access token for this room only. LiveKit refreshes
    /// it while connected, so it only has to be valid at connect time.
    pub token: Token,
    /// The LiveKit room, `v_{guild_id}_{channel_id}`.
    pub room: String,
    /// The participant identity (the user ID).
    pub identity: String,
    /// When the token stops being accepted for new connections.
    pub expires_at: Timestamp,
    /// The ICE servers to use instead of any SDK default.
    pub ice_servers: Vec<IceServer>,
    /// What the token allows.
    pub grants: VoiceGrants,
    /// The ID of the connection this token makes, new with every join and
    /// growing (a Snowflake). The voice state of the connection carries it
    /// ([`VoiceState::connection_id`](crate::VoiceState)), so this device
    /// knows that state is its own. Connecting replaces the account's voice
    /// connection on any other device (§6.6, ADR-050). Absent from older
    /// servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
    /// The STUN servers of direct (P2P) shares (ADR-150): one entry with
    /// every URL, STUN only. Empty from older servers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub p2p_ice_servers: Vec<IceServer>,
    /// A direct room (ADR-159): there is no SFU (`url` and `token` are
    /// empty, `iceServers` too), the voice state exists already, and the
    /// app connects to every other member directly. Absent for a server
    /// channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<DirectVoiceJoin>,
}

/// Most people in a direct voice room (ADR-159): a full mesh, one peer
/// connection per pair, so every member encodes and uploads its voice once
/// per other member. The seventeenth join answers `409`/`40929`
/// `DirectRoomFull`. 8 until the owner raised it on 2026-11-15 ("8 kişi az
/// geldi"); above 8 the apps step the per-pair voice bitrate down so a
/// member's upload stays modest (contract §3.6a).
pub const DIRECT_VOICE_MAX_MEMBERS: u32 = 16;

/// How long a direct voice connection lives without being renewed
/// (`PUT …/voice/direct`): a crashed app leaves the room within it.
pub const DIRECT_VOICE_LEASE_SECS: u64 = 60;

/// How often an app in a direct room renews its lease.
pub const DIRECT_VOICE_RENEW_SECS: u64 = 20;

/// How long a pair may take from `open` (or a restart offer) to a
/// connected peer connection before a side reports `failed`.
pub const DIRECT_CONNECT_TIMEOUT_SECS: u64 = 15;

/// A pair still `connecting` this long after its last `open` or offer is
/// marked `failed` by the server (`timeout`), in case neither app said so.
pub const DIRECT_PAIR_STALE_SECS: u64 = 45;

/// Signals of direct voice pairs one person may send per minute, all pairs
/// together (a full room is 15 pairs).
pub const DIRECT_SIGNALS_PER_MINUTE: u32 = 1200;

/// Renewals, room reads and leaves of direct rooms one person may make per
/// minute (one renewal every 20 s is 3).
pub const DIRECT_ROOM_CALLS_PER_MINUTE: u32 = 60;

/// [`VoiceJoinResponse::direct`]: what an app needs in a direct room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectVoiceJoin {
    /// The STUN servers (the direct shares' list, `ERA_P2P_STUN_URLS`);
    /// never TURN.
    pub ice_servers: Vec<IceServer>,
    /// [`DIRECT_VOICE_MAX_MEMBERS`].
    pub max_members: u32,
    /// [`DIRECT_VOICE_LEASE_SECS`].
    pub lease_secs: u64,
    /// [`DIRECT_VOICE_RENEW_SECS`].
    pub renew_secs: u64,
    /// [`DIRECT_CONNECT_TIMEOUT_SECS`].
    pub connect_timeout_secs: u64,
    /// The pairs this join opened, one per member already there; we offer
    /// in each (our connection is the newest). Their `open` signals come
    /// too.
    #[serde(default)]
    pub pairs: Vec<DirectPair>,
}

/// One pair of a direct room as one of its two members sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectPair {
    /// The pair; every signal of it names it.
    pub pair_id: crate::Snowflake,
    /// The other member.
    pub peer_id: crate::Snowflake,
    /// Who offers: the member whose voice connection is newer.
    pub offerer_id: crate::Snowflake,
    /// Where the pair is.
    pub state: DirectPairState,
}

/// The state of a direct voice pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DirectPairState {
    /// Opened or renegotiating; not connected yet.
    Connecting,
    /// A side said its peer connection is up.
    Connected,
    /// No direct connection could be made ("X ile doğrudan bağlantı
    /// kurulamadı"): the two do not hear each other.
    Failed,
    /// A state introduced after this build.
    #[serde(other)]
    Unknown,
}

/// `PUT /v1/channels/{channel}/voice/direct`: renews the caller's direct
/// voice connection there (every [`DIRECT_VOICE_RENEW_SECS`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewDirectVoice {
    /// The connection (its join's `connectionId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// `DELETE /v1/channels/{channel}/voice/direct?connectionId=…`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaveDirectVoiceQuery {
    /// Leave only while this is our connection there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// The answer of `PUT` and `GET /v1/channels/{channel}/voice/direct`: the
/// caller's own pairs, never anyone else's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectVoiceRoom {
    /// Our pairs.
    pub pairs: Vec<DirectPair>,
    /// [`DIRECT_VOICE_LEASE_SECS`].
    pub lease_secs: u64,
}

/// `POST /v1/voice/direct/{pair}`: one signal to the other member of a
/// pair (ADR-159), relayed as a `directSignal` event to that member's login
/// session only. The server reads nothing of `data` but its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectSignalRequest {
    /// `offer` (the offerer only), `answer` and `restart` (the answerer
    /// only), `candidate`, `connected` (recorded, not relayed), `failed`.
    pub kind: crate::gateway::DirectSignalKind,
    /// The SDP or the candidate, opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Why, with `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<crate::gateway::DirectCloseReason>,
}

/// `PATCH /v1/guilds/{guild}/voice-states/@me`: the caller's own mute and
/// deafen flags and watched streams while in voice. Absent fields stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateVoiceStateRequest {
    /// Microphone muted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_mute: Option<bool>,
    /// Deafened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_deaf: Option<bool>,
    /// The streams being watched (replaces the list). Users who are not
    /// streaming in the caller's channel are dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watching: Option<Vec<crate::Snowflake>>,
    /// Era is not in front (see [`VoiceState::away`](crate::VoiceState)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<bool>,
    /// Change the state only while it is this connection's (the
    /// `connectionId` of the caller's join), else `404`: a device whose
    /// connection another device replaced cannot change the new one
    /// (ADR-050). Absent (older clients): whatever connection is current.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// Body of `POST /v1/channels/{channel}/voice/camera` (optional; no body is
/// a camera companion as before).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraJoinRequest {
    /// Join as the phone's *screen* companion instead of its camera
    /// (ADR-150, contract `p2p-streams.md` §3.7): the phone's screen is the
    /// person's server share. Needs `STREAM`, the person's `server_stream`
    /// (`403` `PlanLimitReached { server_stream }`), and no other share of
    /// the person in the room (`409`/`40926` `StreamInUse`). The token may
    /// publish `screen_share` and `screen_share_audio` only. A direct (P2P)
    /// phone share needs no token: `PUT …/voice/p2p` from the phone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub screen: bool,
}

/// Response of `POST /v1/channels/{channel}/voice/camera` (ADR-076): a
/// mobile session's token to join the room of its account's desktop voice
/// connection as that connection's camera companion. Video only: the token
/// may publish the `camera` source and nothing else, and may not subscribe.
/// `409`/`40922` while the account's desktop connection is not in that
/// channel, `409`/`40923` while the desktop's own camera runs there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraJoinResponse {
    /// LiveKit URL to connect to (`wss://…`).
    pub url: String,
    /// Short-lived LiveKit access token for this room only.
    pub token: Token,
    /// The LiveKit room, `v_{guild_id}_{channel_id}`.
    pub room: String,
    /// The companion's identity, `<userId>#cam`.
    pub identity: String,
    /// When the token stops being accepted for new connections.
    pub expires_at: Timestamp,
    /// The ICE servers to use instead of any SDK default.
    pub ice_servers: Vec<IceServer>,
    /// The companion's own connection ID (a Snowflake).
    pub connection_id: crate::Snowflake,
    /// The desktop connection it belongs to.
    pub paired_connection_id: crate::Snowflake,
    /// The plan's `max_camera_resolution`, e.g. `"720p30"`: publish at most
    /// this (simulcast 720p / 360p / 180p).
    pub max_resolution: String,
    /// A screen companion (ADR-150): the token publishes the screen, not
    /// the camera; share at most the person's `max_stream`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub screen: bool,
}

/// Most viewers of one direct (P2P) share at a time (ADR-150): the sharer
/// encodes once per viewer (one peer connection each), so a hardware
/// encoder's sessions and the sharer's upload run out. The ninth watch
/// request answers `409`/`40927` `P2pShareFull`; the UI says so.
pub const P2P_MAX_VIEWERS: u32 = 8;

/// Largest SDP offer or answer relayed (bytes of UTF-8).
pub const P2P_MAX_SDP_BYTES: usize = 32 * 1024;

/// Largest ICE candidate relayed (bytes; the client's JSON of one
/// candidate, `{"candidate": …, "sdpMid": …, "sdpMLineIndex": …}`).
pub const P2P_MAX_CANDIDATE_BYTES: usize = 2 * 1024;

/// Most ICE candidates each side of one session may send.
pub const P2P_MAX_CANDIDATES: u32 = 64;

/// Signals (offer, answer, candidates, end, failed) one person may send per
/// minute, all sessions together.
pub const P2P_SIGNALS_PER_MINUTE: u32 = 600;

/// Watch requests one person may send per minute.
pub const P2P_WATCHES_PER_MINUTE: u32 = 30;

/// Starts, updates and stops of direct shares one person may send per
/// minute (a phone companion renews its share with them).
pub const P2P_STREAM_UPDATES_PER_MINUTE: u32 = 30;

/// How long a phone companion's direct share lives without being renewed
/// (`PUT …/voice/p2p` again; the phone renews every 20 s). A voice
/// connection's own share ends with the connection instead.
pub const P2P_COMPANION_LEASE_SECS: u64 = 60;

/// Largest width or height a direct share may announce.
pub const P2P_MAX_DIMENSION: u32 = 16_384;

/// `PUT /v1/channels/{channel}/voice/p2p`: start (or update) the caller's
/// direct (P2P) share in that voice channel (ADR-150). The sharer endpoint
/// is the calling login session: its own voice connection in the channel,
/// or a phone whose account's desktop connection is in the channel (the
/// phone companion, §3.7). Needs `CONNECT` and `STREAM`; no plan key. The
/// share goes on the voice state as `stream: {mode: "p2p", …}` and every
/// viewer of the channel gets the `voiceStateUpdate`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartP2pStreamRequest {
    /// The share carries audio.
    #[serde(default)]
    pub audio: bool,
    /// The picture's width, if known (1–[`P2P_MAX_DIMENSION`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The picture's height, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Another share of the person runs in the room (the other device's,
    /// or a server share): end it and take over. Without it that answers
    /// `409`/`40926` `StreamInUse`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replace: bool,
    /// The caller's voice connection (its join's `connectionId`), so a
    /// device whose connection another device replaced cannot share for
    /// the new one (ADR-050). Absent for a phone companion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// Response of [`StartP2pStreamRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pStreamResponse {
    /// The voice state carrying the share (the desktop connection's for a
    /// phone companion).
    pub state: crate::VoiceState,
    /// The STUN servers to use (as [`VoiceJoinResponse::p2p_ice_servers`]).
    pub ice_servers: Vec<IceServer>,
    /// [`P2P_MAX_VIEWERS`].
    pub max_viewers: u32,
    /// A phone companion's share ends unless renewed within this many
    /// seconds ([`P2P_COMPANION_LEASE_SECS`]); `None` for a connection's
    /// own share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_secs: Option<u64>,
}

/// `POST /v1/channels/{channel}/voice/p2p/watch`: ask to watch `userId`'s
/// direct share there (ADR-150). The caller's own voice connection must be
/// in the channel and may subscribe (not server-deafened). The server opens
/// a session and sends the sharer endpoint a `p2pSignal` of kind `watch`;
/// the sharer answers with an `offer`. Nothing connects before the viewer
/// asks (contract decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pWatchRequest {
    /// The sharer.
    pub user_id: crate::Snowflake,
}

/// Response of [`P2pWatchRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pWatchResponse {
    /// The session; every signal of this viewer and sharer names it.
    pub session_id: crate::Snowflake,
    /// The sharer.
    pub sharer_id: crate::Snowflake,
    /// The STUN servers to use.
    pub ice_servers: Vec<IceServer>,
}

/// `POST /v1/voice/p2p/{session}`: one signal to the other side of a
/// session (ADR-150), relayed as a `p2pSignal` event to that side's login
/// session only. The server reads nothing of `data` but its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pSignalRequest {
    /// What it is. `watch` is not sent here (the watch request opens the
    /// session); `offer` comes from the sharer only, `answer` from the
    /// viewer only.
    pub kind: crate::gateway::P2pSignalKind,
    /// The SDP (`offer`, `answer`) or the candidate (`candidate`), opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Why, with `end` and `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<crate::gateway::P2pEndReason>,
}

/// `POST /v1/guilds/{guild}/voice-states/{user}/move`: a moderator moves a
/// member who is already in voice to another voice channel (§6.6). Needs
/// `MOVE_MEMBERS` in the member's current channel and in `channel_id` (which
/// implies `CONNECT` there), a higher rank than the member (the owner may
/// move anyone), and a free seat. The member's own sessions get a
/// `voiceStateUpdate` with the new `channelId` and `movedBy`; their client
/// then switches rooms with a normal join, which the move authorises.
/// `DELETE /v1/guilds/{guild}/voice-states/{user}` disconnects instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveVoiceMemberRequest {
    /// The destination voice channel.
    pub channel_id: crate::Snowflake,
    /// Move this connection of the member (ADR-076). Absent: the member's
    /// desktop connection if the caller sees it, else their mobile one (two
    /// connections of one account cannot share a room).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// `DELETE /v1/guilds/{guild}/voice-states/{user}?connectionId=…`: which
/// connection to disconnect (ADR-076); absent, every connection of the
/// member in the guild that the caller sees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectVoiceMemberQuery {
    /// The connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
}

/// `PATCH /v1/guilds/{guild}/voice-states/{user}`: a moderator server-mutes
/// or server-deafens a member who is in voice (§6.6, ADR-068). Absent fields
/// stay. `serverMute` needs `MUTE_MEMBERS` and `serverDeaf` needs
/// `DEAFEN_MEMBERS`, both in the member's current channel, and a higher rank
/// than the member (the owner may act on anyone, nobody on the owner;
/// oneself skips the rank check). A member in a channel the caller cannot
/// see is not in voice to them (`400`).
///
/// The flags belong to the membership, not to the connection: they stay
/// through moves, leaving and rejoining voice and other devices, until a
/// moderator clears them or the member leaves the guild. The SFU applies
/// them at once: a server-muted member cannot publish their microphone, a
/// server-deafened one receives nothing. Everyone who sees the channel gets
/// the `voiceStateUpdate`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerateVoiceStateRequest {
    /// Server mute: no microphone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_mute: Option<bool>,
    /// Server deafen: hears nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_deaf: Option<bool>,
}

/// How often a client in a voice room reports its connection numbers
/// (ADR-158, `docs/contracts/voice-stats.md`).
pub const VOICE_STATS_REPORT_SECS: u64 = 5;

/// A report at most this old counts as live: two missed reports and slack.
pub const VOICE_STATS_LIVE_SECS: u64 = 12;

/// The server never serves numbers older than this and erases them.
pub const VOICE_STATS_TTL_SECS: u64 = 20;

/// Reports one person may send per minute (one every 5 s is 12).
pub const VOICE_STATS_REPORTS_PER_MINUTE: u32 = 30;

/// Reads of a room's numbers one person may make per minute (an open panel
/// polls every 2.5 s, 24 a minute).
pub const VOICE_STATS_READS_PER_MINUTE: u32 = 60;

/// Largest round trip or jitter kept, ms; larger values are clamped.
pub const VOICE_STATS_MAX_MS: u32 = 10_000;

/// The state of a connection in words: what the person's own signal bars
/// show (`good`, `fair` shown as "dalgalı", `poor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceHealth {
    /// Low ping, little loss.
    Good,
    /// Ping over 80 ms or loss over 2 % for most of the last 10 s.
    Fair,
    /// Ping over 150 ms or loss over 6 %.
    Poor,
}

/// `PUT /v1/channels/{channel}/voice/stats`: the caller's own connection
/// numbers in that voice room, every [`VOICE_STATS_REPORT_SECS`] while
/// connected (ADR-158). Only the caller's own login session's connection in
/// the channel may report. The server clamps the values and keeps only the
/// latest report, in memory. Nothing else is sent: no address, no location.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatsReport {
    /// Media round trip to the voice server, ms; `None` until measured.
    #[serde(default)]
    pub rtt_ms: Option<f64>,
    /// Packets lost on what the caller receives, % over the window.
    pub loss_in_pct: f64,
    /// Packets lost on what the caller sends, %.
    pub loss_out_pct: f64,
    /// Network jitter of received audio, ms.
    pub jitter_ms: f64,
    /// The state the caller's own bars show.
    pub health: VoiceHealth,
    /// The caller's voice connection (its join's `connectionId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
    /// Active local speaking time accumulated since the previous stats report,
    /// in milliseconds (ADR-180). Clamped server-side against real elapsed
    /// time and mute/deafen state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaking_ms: Option<u32>,
}

/// One connection's numbers as the server keeps them (clamped).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatsNumbers {
    /// Round trip to the voice server, ms (0–[`VOICE_STATS_MAX_MS`]).
    pub rtt_ms: Option<u32>,
    /// Loss on what the person receives, % (0–100, one decimal).
    pub loss_in_pct: f32,
    /// Loss on what the person sends, %.
    pub loss_out_pct: f32,
    /// Jitter, ms (0–[`VOICE_STATS_MAX_MS`]).
    pub jitter_ms: u32,
    /// The person's own state.
    pub health: VoiceHealth,
}

/// Whether a connection's numbers are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceStatsStatus {
    /// A report at most [`VOICE_STATS_LIVE_SECS`] old: `stats` is present.
    Live,
    /// This connection reported before, but not lately: no numbers.
    Stale,
    /// This connection never reported (an older app, a bot, just joined).
    None,
}

/// One voice connection in [`VoiceRoomStats`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberVoiceStats {
    /// The person.
    pub user_id: crate::Snowflake,
    /// Which of their devices.
    #[serde(default)]
    pub device: crate::VoiceDevice,
    /// The connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<crate::Snowflake>,
    /// Live, stale or none.
    pub status: VoiceStatsStatus,
    /// How long ago the last report came, ms (`live` and `stale`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_ms: Option<u64>,
    /// The numbers, only while `live`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<VoiceStatsNumbers>,
}

/// `GET /v1/channels/{channel}/voice/stats`: the latest numbers of every
/// voice connection in that room (ADR-158). Only for callers with a voice
/// connection of their own in the room; clients poll it only while a panel
/// showing it is open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRoomStats {
    /// Every connection in the room, the caller's included, by user and
    /// device.
    pub members: Vec<MemberVoiceStats>,
    /// [`VOICE_STATS_LIVE_SECS`].
    pub live_secs: u64,
}
