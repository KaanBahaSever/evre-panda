//! Wire format of voice message transcripts (ADR-136, "Metne çevir").

use protocol::rest::{Transcript, TranscriptPending, TranscriptState};
use protocol::{ApiError, AttachmentTranscript, Event, GatewayMessage, Snowflake};
use serde_json::json;

#[test]
fn transcript_answers() {
    let done = Transcript {
        text: "Yarın sekizde buluşalım.".into(),
        language: "tr".into(),
        duration_ms: 4_200,
        model: "whisper-small-q5_1".into(),
    };
    let wire = serde_json::to_value(&done).unwrap();
    assert_eq!(
        wire,
        json!({
            "text": "Yarın sekizde buluşalım.", "language": "tr",
            "durationMs": 4_200, "model": "whisper-small-q5_1"
        })
    );
    assert_eq!(serde_json::from_value::<Transcript>(wire).unwrap(), done);
    let pending = TranscriptPending {
        state: TranscriptState::Running,
    };
    assert_eq!(
        serde_json::to_value(pending).unwrap(),
        json!({"state": "running"})
    );
    assert_eq!(
        serde_json::from_value::<TranscriptPending>(json!({"state": "queued"}))
            .unwrap()
            .state,
        TranscriptState::Queued
    );
}

#[test]
fn transcript_event_shape() {
    let event = Event::AttachmentTranscript(AttachmentTranscript {
        channel_id: Snowflake::new(1),
        message_id: Snowflake::new(5),
        attachment_id: Snowflake::new(7),
        text: "merhaba".into(),
        language: "tr".into(),
        duration_ms: 1_000,
        model: "whisper-small-q5_1".into(),
        failed: false,
    });
    assert_eq!(event.event_type(), "attachmentTranscript");
    let json = serde_json::to_value(GatewayMessage::Dispatch {
        seq: 3,
        event: event.clone(),
    })
    .unwrap();
    assert_eq!(
        json["d"]["event"],
        json!({
            "t": "attachmentTranscript",
            "d": {
                "channelId": "1", "messageId": "5", "attachmentId": "7",
                "text": "merhaba", "language": "tr", "durationMs": 1_000,
                "model": "whisper-small-q5_1"
            }
        })
    );
    let back: GatewayMessage = serde_json::from_value(json).unwrap();
    assert_eq!(back, GatewayMessage::Dispatch { seq: 3, event });
    // A failure: only the IDs and the flag are needed.
    let failed: Event = serde_json::from_value(json!({
        "t": "attachmentTranscript",
        "d": {"channelId": "1", "messageId": "5", "attachmentId": "7",
              "text": "", "language": "", "failed": true}
    }))
    .unwrap();
    assert!(matches!(failed, Event::AttachmentTranscript(t) if t.failed && t.model.is_empty()));
}

#[test]
fn transcription_error_codes() {
    let unavailable = ApiError::transcription_unavailable();
    assert_eq!(
        unavailable.code(),
        protocol::error::code::TRANSCRIPTION_UNAVAILABLE
    );
    assert_eq!(unavailable.http_status(), 503);
    assert_eq!(ApiError::transcription_busy().http_status(), 429);
    assert_eq!(ApiError::transcription_failed().http_status(), 422);
}
