//! Direct (P2P) and server shares on the wire (ADR-150, contract
//! `docs/contracts/p2p-streams.md` §3).

use protocol::error::code;
use protocol::rest::{
    CameraJoinRequest, P2pSignalRequest, StartP2pStreamRequest, VoiceGrants, VoiceSource,
};
use protocol::{
    ApiError, AudioProfile, Event, GatewayMessage, P2pEndReason, P2pSignal, P2pSignalKind,
    Snowflake, StreamInfo, StreamMode, Timestamp, VoiceState,
};
use serde_json::json;

fn state() -> VoiceState {
    serde_json::from_value(json!({
        "guildId": "1", "userId": "2", "channelId": "3", "connectionId": "4",
    }))
    .unwrap()
}

#[test]
fn a_p2p_share_rides_on_the_voice_state_and_old_clients_see_no_stream() {
    let mut shared = state();
    shared.stream = Some(StreamInfo {
        mode: StreamMode::P2p,
        companion: false,
        audio: true,
        width: Some(2560),
        height: Some(1440),
        since: Some(Timestamp::from_unix_millis(5)),
    });
    let json = serde_json::to_value(&shared).unwrap();
    assert_eq!(json["streaming"], false, "0.9.8 draws no tile");
    assert_eq!(
        json["stream"],
        json!({"mode": "p2p", "audio": true, "width": 2560, "height": 1440, "since": 5})
    );
    let back: VoiceState = serde_json::from_value(json).unwrap();
    assert_eq!(back, shared);
    assert_eq!(back.shown_stream().unwrap().mode, StreamMode::P2p);
    // A phone companion's share says so.
    let companion = StreamInfo {
        companion: true,
        ..shared.stream.unwrap()
    };
    assert_eq!(serde_json::to_value(companion).unwrap()["companion"], true);
}

#[test]
fn stream_decodes_leniently() {
    // A mode of a later build: kept as unknown (drawn as "update").
    let state: VoiceState = serde_json::from_value(json!({
        "guildId": "1", "userId": "2", "channelId": "3",
        "stream": {"mode": "relay2", "audio": true},
    }))
    .unwrap();
    assert_eq!(state.stream.unwrap().mode, StreamMode::Unknown);
    // A shape that does not decode is dropped, not the whole state.
    let state: VoiceState = serde_json::from_value(json!({
        "guildId": "1", "userId": "2", "channelId": "3", "selfMute": true,
        "stream": "p2p",
    }))
    .unwrap();
    assert!(state.stream.is_none() && state.self_mute);
}

#[test]
fn an_older_servers_streaming_flag_is_a_server_share() {
    let mut old = state();
    old.streaming = true;
    old.streaming_since = Some(Timestamp::from_unix_millis(9));
    let shown = old.shown_stream().unwrap();
    assert_eq!(shown.mode, StreamMode::Server);
    assert!(!shown.companion);
    assert_eq!(shown.since, Some(Timestamp::from_unix_millis(9)));
    assert!(state().shown_stream().is_none());
}

#[test]
fn signals_round_trip_and_unknown_kinds_and_reasons_are_tolerated() {
    let signal = P2pSignal {
        session_id: Snowflake::new(10),
        guild_id: Snowflake::new(1),
        channel_id: Snowflake::new(3),
        sharer_id: Snowflake::new(2),
        viewer_id: Snowflake::new(5),
        from: Some(Snowflake::new(2)),
        kind: P2pSignalKind::Offer,
        data: Some("v=0\r\n".into()),
        reason: None,
    };
    let dispatch = GatewayMessage::Dispatch {
        seq: 1,
        event: Event::P2pSignal(signal),
    };
    let json = serde_json::to_value(&dispatch).unwrap();
    assert_eq!(json["d"]["event"]["t"], "p2pSignal");
    assert_eq!(
        json["d"]["event"]["d"],
        json!({
            "sessionId": "10", "guildId": "1", "channelId": "3", "sharerId": "2",
            "viewerId": "5", "from": "2", "kind": "offer", "data": "v=0\r\n",
        })
    );
    let back: GatewayMessage = serde_json::from_value(json).unwrap();
    assert_eq!(back, dispatch);

    let later: P2pSignal = serde_json::from_value(json!({
        "sessionId": "10", "guildId": "1", "channelId": "3", "sharerId": "2",
        "viewerId": "5", "kind": "renegotiate", "reason": {"code": 1},
    }))
    .unwrap();
    assert_eq!(later.kind, P2pSignalKind::Unknown);
    assert_eq!(later.reason, None);
    let end: P2pSignal = serde_json::from_value(json!({
        "sessionId": "10", "guildId": "1", "channelId": "3", "sharerId": "2",
        "viewerId": "5", "kind": "end", "reason": "solarFlare",
    }))
    .unwrap();
    assert_eq!(end.reason, Some(P2pEndReason::Other));
    assert_eq!(
        serde_json::to_value(P2pEndReason::Unreachable).unwrap(),
        "unreachable"
    );
}

#[test]
fn requests_and_grants() {
    assert_eq!(
        serde_json::to_value(StartP2pStreamRequest::default()).unwrap(),
        json!({"audio": false})
    );
    let request: StartP2pStreamRequest = serde_json::from_value(
        json!({"audio": true, "width": 1920, "height": 1080, "replace": true}),
    )
    .unwrap();
    assert!(request.replace && request.audio);
    let signal: P2pSignalRequest =
        serde_json::from_value(json!({"kind": "candidate", "data": "{}"})).unwrap();
    assert_eq!(signal.kind, P2pSignalKind::Candidate);
    assert_eq!(
        serde_json::to_value(CameraJoinRequest::default()).unwrap(),
        json!({})
    );
    let grants = VoiceGrants {
        can_subscribe: true,
        can_publish_sources: vec![VoiceSource::Microphone],
        max_bitrate_kbps: 64,
        audio_profile: AudioProfile::Voice,
        force_push_to_talk: false,
        max_music_bitrate_kbps: None,
        can_publish_camera: false,
        can_stream_p2p: true,
    };
    assert!(!grants.can_stream_server());
    assert_eq!(serde_json::to_value(&grants).unwrap()["canStreamP2p"], true);
    // Older servers: no P2P.
    let old: VoiceGrants = serde_json::from_value(json!({
        "canSubscribe": true, "canPublishSources": ["microphone", "screenShare"],
        "maxBitrateKbps": 64, "audioProfile": "voice", "forcePushToTalk": false,
    }))
    .unwrap();
    assert!(!old.can_stream_p2p && old.can_stream_server());
}

#[test]
fn new_error_codes() {
    for (error, wire, status) in [
        (ApiError::stream_in_use(), code::STREAM_IN_USE, 409),
        (ApiError::p2p_share_full(), code::P2P_SHARE_FULL, 409),
        (ApiError::not_sharing_p2p(), code::NOT_SHARING_P2P, 409),
        (ApiError::p2p_session_gone(), code::P2P_SESSION_GONE, 404),
    ] {
        assert_eq!(error.code(), wire);
        assert_eq!(error.http_status(), status);
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
    }
}
