//! Wire shapes of direct voice (ADR-159, `docs/contracts/direct-voice.md`
//! §3): a server channel looks exactly as before, a direct one says so,
//! the join's new fields are additive, the events decode, and older
//! clients' payloads still decode.

use protocol::rest::{
    DirectPair, DirectPairState, DirectSignalRequest, DirectVoiceJoin, VoiceJoinRequest,
    VoiceJoinResponse,
};
use protocol::{
    ApiError, AudioProfile, DirectCloseReason, DirectSignal, DirectSignalKind, Event, Snowflake,
    VoicePath, VoiceResetReason, VoiceSettings,
};
use serde_json::json;

fn settings(path: Option<VoicePath>) -> VoiceSettings {
    VoiceSettings {
        max_users: None,
        audio_profile: AudioProfile::Voice,
        max_bitrate_kbps: 64,
        force_push_to_talk: false,
        path,
    }
}

#[test]
fn a_server_channel_reads_as_before() {
    let value = serde_json::to_value(settings(None)).unwrap();
    assert_eq!(
        value,
        json!({"maxUsers": null, "audioProfile": "voice", "maxBitrateKbps": 64,
               "forcePushToTalk": false})
    );
    let old: VoiceSettings = serde_json::from_value(value).unwrap();
    assert_eq!(old.path(), VoicePath::Server);
    assert!(!old.is_direct());
}

#[test]
fn a_direct_channel_says_so_and_unknown_paths_decode() {
    let value = serde_json::to_value(settings(Some(VoicePath::Direct))).unwrap();
    assert_eq!(value["path"], "direct");
    let back: VoiceSettings = serde_json::from_value(value).unwrap();
    assert!(back.is_direct());
    let later: VoiceSettings = serde_json::from_value(
        json!({"maxUsers": null, "audioProfile": "voice", "maxBitrateKbps": 64,
               "path": "mesh2"}),
    )
    .unwrap();
    assert_eq!(later.path(), VoicePath::Unknown);
}

#[test]
fn the_join_is_additive() {
    // A released app's request decodes without `direct`.
    let old: VoiceJoinRequest = serde_json::from_value(json!({"selfMute": true})).unwrap();
    assert!(!old.direct);
    // And a request without it serializes without it.
    let value = serde_json::to_value(VoiceJoinRequest::default()).unwrap();
    assert!(value.get("direct").is_none());
    let new = VoiceJoinRequest {
        direct: true,
        ..VoiceJoinRequest::default()
    };
    assert_eq!(serde_json::to_value(new).unwrap()["direct"], true);
    // A server answer without `direct` decodes as before.
    let response: VoiceJoinResponse = serde_json::from_value(json!({
        "url": "wss://x", "token": "t", "room": "v_1_2", "identity": "3",
        "expiresAt": 1_763_000_000_000_u64, "iceServers": [],
        "grants": {"canSubscribe": true, "canPublishSources": ["microphone"],
                   "maxBitrateKbps": 64, "audioProfile": "voice",
                   "forcePushToTalk": false}
    }))
    .unwrap();
    assert!(response.direct.is_none());
}

#[test]
fn the_direct_block_round_trips() {
    let join = DirectVoiceJoin {
        ice_servers: Vec::new(),
        max_members: 8,
        lease_secs: 60,
        renew_secs: 20,
        connect_timeout_secs: 15,
        pairs: vec![DirectPair {
            pair_id: Snowflake::new(10),
            peer_id: Snowflake::new(2),
            offerer_id: Snowflake::new(1),
            state: DirectPairState::Connecting,
        }],
    };
    let value = serde_json::to_value(&join).unwrap();
    assert_eq!(value["pairs"][0]["state"], "connecting");
    assert_eq!(value["pairs"][0]["pairId"], "10");
    assert_eq!(
        serde_json::from_value::<DirectVoiceJoin>(value).unwrap(),
        join
    );
    let later: DirectPair = serde_json::from_value(
        json!({"pairId": "1", "peerId": "2", "offererId": "2", "state": "relayed"}),
    )
    .unwrap();
    assert_eq!(later.state, DirectPairState::Unknown);
}

#[test]
fn signals_decode_and_unknown_kinds_and_reasons_are_tolerated() {
    let event: Event = serde_json::from_value(json!({
        "t": "directSignal",
        "d": {"pairId": "9", "guildId": "1", "channelId": "2", "offererId": "3",
              "answererId": "4", "from": "3", "kind": "offer", "data": "v=0"}
    }))
    .unwrap();
    let Event::DirectSignal(signal) = event else {
        panic!("a direct signal");
    };
    assert_eq!(signal.kind, DirectSignalKind::Offer);
    assert_eq!(signal.peer_of(Snowflake::new(3)), Snowflake::new(4));
    assert_eq!(signal.peer_of(Snowflake::new(4)), Snowflake::new(3));
    let later: DirectSignal = serde_json::from_value(json!({
        "pairId": "9", "guildId": "1", "channelId": "2", "offererId": "3",
        "answererId": "4", "kind": "hologram", "reason": {"weird": true}
    }))
    .unwrap();
    assert_eq!(later.kind, DirectSignalKind::Unknown);
    assert_eq!(later.reason, None);
    let closed: DirectSignal = serde_json::from_value(json!({
        "pairId": "9", "guildId": "1", "channelId": "2", "offererId": "3",
        "answererId": "4", "kind": "close", "reason": "solarFlare"
    }))
    .unwrap();
    assert_eq!(closed.reason, Some(DirectCloseReason::Other));
    let request: DirectSignalRequest =
        serde_json::from_value(json!({"kind": "failed", "reason": "unreachable"})).unwrap();
    assert_eq!(request.reason, Some(DirectCloseReason::Unreachable));
}

#[test]
fn the_reset_event_decodes() {
    let event: Event = serde_json::from_value(json!({
        "t": "voiceRoomReset",
        "d": {"guildId": "1", "channelId": "2", "path": "direct", "reason": "pathChanged"}
    }))
    .unwrap();
    let Event::VoiceRoomReset(reset) = event else {
        panic!("a reset");
    };
    assert_eq!(reset.path, VoicePath::Direct);
    assert_eq!(reset.reason, VoiceResetReason::PathChanged);
    assert_eq!(Event::VoiceRoomReset(reset).event_type(), "voiceRoomReset");
}

#[test]
fn the_new_codes_have_their_statuses() {
    for (error, code, status) in [
        (ApiError::direct_voice_no_bots(), 40_310, 403),
        (ApiError::direct_pair_gone(), 40_402, 404),
        (ApiError::direct_room_full(), 40_929, 409),
        (ApiError::direct_room_no_sfu(), 40_930, 409),
        (ApiError::direct_voice_unsupported("güncelle"), 42_600, 426),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.http_status(), status);
    }
}
