//! Wire-format tests for rich messages (contract `rich-messages.md` §1):
//! the plain flag, polls, the vote event and voice attachments, and what
//! older peers see.

use protocol::model::MessageReply;
use protocol::rest::{
    CreateMessageRequest, PollVotersQuery, UpdateMessageRequest, UploadQuery, VotePollRequest,
};
use protocol::{
    Attachment, CreatePoll, CreatePollAnswer, Event, GatewayMessage, Message, MessagePollVote,
    Poll, PollAnswer, PollResult, Snowflake, Timestamp, VoiceInfo,
};
use serde_json::{Value, json};

fn base() -> Value {
    json!({
        "id": "5", "channelId": "1", "authorId": "2", "content": "**yıldız**",
        "nonce": null, "editedAt": null, "mentions": []
    })
}

fn poll() -> Poll {
    Poll {
        question: "Akşam ne oynayalım?".into(),
        answers: vec![
            PollAnswer {
                id: 1,
                text: "CS".into(),
                emoji: None,
            },
            PollAnswer {
                id: 2,
                text: "LoL".into(),
                emoji: Some("🎮".into()),
            },
        ],
        allow_multiselect: true,
        expires_at: Timestamp::from_unix_millis(1_800_000_000_000),
        closed: false,
        results: vec![
            PollResult {
                answer_id: 1,
                count: 2,
                me: true,
            },
            PollResult {
                answer_id: 2,
                count: 0,
                me: false,
            },
        ],
        total_voters: 2,
    }
}

#[test]
fn older_messages_decode_with_defaults_and_defaults_are_left_out() {
    let message: Message = serde_json::from_value(base()).unwrap();
    assert!(!message.plain);
    assert!(message.poll.is_none());
    let json = serde_json::to_value(&message).unwrap();
    for field in ["plain", "poll"] {
        assert!(json.get(field).is_none(), "{field} in {json}");
    }
}

#[test]
fn plain_messages_and_polls_round_trip() {
    let mut message: Message = serde_json::from_value(base()).unwrap();
    message.plain = true;
    message.poll = Some(poll());
    let json = serde_json::to_value(&message).unwrap();
    assert_eq!(json["plain"], true);
    assert_eq!(
        json["poll"],
        json!({
            "question": "Akşam ne oynayalım?",
            "answers": [{"id": 1, "text": "CS"}, {"id": 2, "text": "LoL", "emoji": "🎮"}],
            "allowMultiselect": true,
            "expiresAt": 1_800_000_000_000_u64,
            "results": [{"answerId": 1, "count": 2, "me": true}, {"answerId": 2, "count": 0}],
            "totalVoters": 2
        })
    );
    assert_eq!(serde_json::from_value::<Message>(json).unwrap(), message);

    // A closed single-choice poll: `closed` present, `allowMultiselect` not.
    let mut closed = poll();
    closed.allow_multiselect = false;
    closed.closed = true;
    let json = serde_json::to_value(&closed).unwrap();
    assert_eq!(json["closed"], true);
    assert!(json.get("allowMultiselect").is_none());
    // A minimal poll from a peer decodes.
    let minimal: Poll = serde_json::from_value(json!({
        "question": "?", "answers": [], "expiresAt": 0
    }))
    .unwrap();
    assert!(minimal.results.is_empty() && minimal.total_voters == 0 && !minimal.closed);
}

#[test]
fn requests_carry_plain_and_polls_only_when_set() {
    let text = CreateMessageRequest::text("selam");
    let json = serde_json::to_value(&text).unwrap();
    assert!(
        json.get("plain").is_none() && json.get("poll").is_none(),
        "{json}"
    );

    let mut request = CreateMessageRequest::text("");
    request.plain = true;
    request.poll = Some(CreatePoll {
        question: "Pizza mı?".into(),
        answers: vec![
            CreatePollAnswer {
                text: "Evet".into(),
                emoji: Some("🍕".into()),
            },
            CreatePollAnswer {
                text: "Hayır".into(),
                emoji: None,
            },
        ],
        allow_multiselect: false,
        duration_hours: 4,
    });
    let json = serde_json::to_value(&request).unwrap();
    assert_eq!(
        json,
        json!({
            "content": "", "nonce": null, "plain": true,
            "poll": {
                "question": "Pizza mı?",
                "answers": [{"text": "Evet", "emoji": "🍕"}, {"text": "Hayır"}],
                "durationHours": 4
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<CreateMessageRequest>(json).unwrap(),
        request
    );
    // `durationHours` defaults to 24, `allowMultiselect` to false.
    let poll: CreatePoll =
        serde_json::from_value(json!({"question": "?", "answers": [{"text": "a"}]})).unwrap();
    assert_eq!(poll.duration_hours, 24);
    assert!(!poll.allow_multiselect);
    assert_eq!(CreatePoll::new("?", ["a", "b"]).answers.len(), 2);
    // The builders bots use.
    let built = CreateMessageRequest::text("**düz**")
        .plain(true)
        .reply_to(Snowflake::new(4), true)
        .with_poll(
            CreatePoll::new("?", ["a", "b"])
                .multiselect(true)
                .hours(2)
                .emoji(1, "🍕")
                .emoji(9, "x"),
        );
    assert!(built.plain && built.mention_replied);
    assert_eq!(built.reply_to, Some(Snowflake::new(4)));
    let poll = built.poll.unwrap();
    assert!(poll.allow_multiselect);
    assert_eq!(poll.duration_hours, 2);
    assert_eq!(poll.answers[1].emoji.as_deref(), Some("🍕"));

    // Edits: absent keeps the mode.
    let keep = UpdateMessageRequest::text("x");
    assert!(serde_json::to_value(&keep).unwrap().get("plain").is_none());
    let edit: UpdateMessageRequest =
        serde_json::from_value(json!({"content": "x", "plain": false})).unwrap();
    assert_eq!(edit.plain, Some(false));
    let edit: UpdateMessageRequest = serde_json::from_value(json!({"content": "x"})).unwrap();
    assert_eq!(edit.plain, None);
}

#[test]
fn votes_and_voter_queries() {
    let vote: VotePollRequest = serde_json::from_value(json!({"answerIds": [1, 3]})).unwrap();
    assert_eq!(vote.answer_ids, vec![1, 3]);
    let empty: VotePollRequest = serde_json::from_value(json!({})).unwrap();
    assert!(empty.answer_ids.is_empty());
    let query = PollVotersQuery {
        after: Some(Snowflake::new(9)),
        limit: Some(50),
    };
    assert_eq!(
        serde_json::to_value(query).unwrap(),
        json!({"after": "9", "limit": 50})
    );
}

#[test]
fn poll_vote_event_shape() {
    let event = Event::MessagePollVote(MessagePollVote {
        channel_id: Snowflake::new(1),
        guild_id: Some(Snowflake::new(9)),
        message_id: Snowflake::new(5),
        user_id: Snowflake::new(2),
        answer_ids: vec![2],
        results: vec![
            PollResult {
                answer_id: 1,
                count: 2,
                me: false,
            },
            PollResult {
                answer_id: 2,
                count: 1,
                me: false,
            },
        ],
        total_voters: 3,
    });
    assert_eq!(event.event_type(), "messagePollVote");
    let json = serde_json::to_value(GatewayMessage::Dispatch {
        seq: 4,
        event: event.clone(),
    })
    .unwrap();
    assert_eq!(
        json["d"]["event"],
        json!({
            "t": "messagePollVote",
            "d": {
                "channelId": "1", "guildId": "9", "messageId": "5", "userId": "2",
                "answerIds": [2],
                "results": [{"answerId": 1, "count": 2}, {"answerId": 2, "count": 1}],
                "totalVoters": 3
            }
        })
    );
    let back: GatewayMessage = serde_json::from_value(json).unwrap();
    assert_eq!(back, GatewayMessage::Dispatch { seq: 4, event });
}

#[test]
fn voice_attachments_and_reply_fields() {
    let attachment = Attachment {
        processing: false,
        hd: None,
        placeholder: None,
        id: Snowflake::new(7),
        filename: "ses.m4a".into(),
        content_type: Some("audio/mp4".into()),
        size_bytes: 12_345,
        width: None,
        height: None,
        url: None,
        voice: Some(VoiceInfo {
            duration_ms: 42_000,
            waveform: "AAEC".into(),
        }),
    };
    let json = serde_json::to_value(&attachment).unwrap();
    assert_eq!(
        json["voice"],
        json!({"durationMs": 42_000, "waveform": "AAEC"})
    );
    assert_eq!(
        serde_json::from_value::<Attachment>(json).unwrap(),
        attachment
    );
    let file = Attachment {
        voice: None,
        ..attachment.clone()
    };
    assert!(serde_json::to_value(&file).unwrap().get("voice").is_none());

    let mut message: Message = serde_json::from_value(base()).unwrap();
    assert!(message.voice().is_none());
    message.attachments = vec![attachment];
    assert_eq!(message.voice().unwrap().id, Snowflake::new(7));

    let mut reply = MessageReply::deleted(Snowflake::new(3), false);
    let json = serde_json::to_value(&reply).unwrap();
    assert!(json.get("plain").is_none() && json.get("voiceDurationMs").is_none());
    reply.deleted = false;
    reply.plain = true;
    reply.voice_duration_ms = Some(42_000);
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["plain"], true);
    assert_eq!(json["voiceDurationMs"], 42_000);
    assert_eq!(serde_json::from_value::<MessageReply>(json).unwrap(), reply);
}

#[test]
fn voice_upload_query() {
    let query = UploadQuery {
        voice_duration_ms: Some(1500),
        voice_waveform: Some("AAEC".into()),
        ..UploadQuery::default()
    };
    assert_eq!(
        serde_json::to_value(&query).unwrap(),
        json!({"voiceDurationMs": 1500, "voiceWaveform": "AAEC"})
    );
    assert_eq!(
        serde_json::to_value(UploadQuery::default()).unwrap(),
        json!({})
    );
    let hd = UploadQuery {
        hd_of: Some(Snowflake::new(77)),
        ..UploadQuery::default()
    };
    assert_eq!(serde_json::to_value(&hd).unwrap(), json!({"hdOf": "77"}));
    let placeholder: UploadQuery =
        serde_json::from_value(json!({"placeholder": "1QcSHQRnh493V4dIh4eXh1h4kJUI"})).unwrap();
    assert!(placeholder.placeholder.is_some());
}

#[test]
fn placeholders_hd_originals_and_the_hd_flag() {
    use protocol::{ApiError, HdImage, User};
    let attachment: Attachment = serde_json::from_value(json!({
        "id": "7", "filename": "IMG_1.jpg", "contentType": "image/jpeg", "sizeBytes": 300_000,
        "width": 2048, "height": 1536,
        "placeholder": "1QcSHQRnh493V4dIh4eXh1h4kJUI",
        "hd": {"id": "8", "filename": "IMG_1.jpg", "url": "/v1/attachments/8/IMG_1.jpg?exp=1&sig=x",
               "size": 6_200_000, "width": 4032, "height": 3024, "contentType": "image/jpeg"}
    }))
    .unwrap();
    assert_eq!(
        attachment.hd,
        Some(HdImage {
            id: Snowflake::new(8),
            filename: "IMG_1.jpg".into(),
            url: Some("/v1/attachments/8/IMG_1.jpg?exp=1&sig=x".into()),
            size: 6_200_000,
            width: 4032,
            height: 3024,
            content_type: "image/jpeg".into(),
        })
    );
    let back = serde_json::to_value(&attachment).unwrap();
    assert_eq!(back["hd"]["size"], 6_200_000);
    assert_eq!(back["placeholder"], "1QcSHQRnh493V4dIh4eXh1h4kJUI");
    let plain = Attachment {
        placeholder: None,
        hd: None,
        ..attachment
    };
    let json = serde_json::to_value(&plain).unwrap();
    assert!(json.get("hd").is_none() && json.get("placeholder").is_none());

    // `hdMedia` only when true (the server sends it to the user alone).
    let mut user: User = serde_json::from_value(json!({
        "id": "1", "username": "kaan", "displayName": null, "avatar": null,
        "banner": null, "bio": null
    }))
    .unwrap();
    assert!(!user.hd_media);
    assert!(
        serde_json::to_value(&user)
            .unwrap()
            .get("hdMedia")
            .is_none()
    );
    user.hd_media = true;
    assert_eq!(serde_json::to_value(&user).unwrap()["hdMedia"], true);

    // `HdNotAllowed`: a stable code, 403, through `Unknown`.
    let error = ApiError::hd_not_allowed();
    assert_eq!(error.code(), protocol::error::code::HD_NOT_ALLOWED);
    assert_eq!(error.http_status(), 403);
    let wire = serde_json::to_value(&error).unwrap();
    assert_eq!(wire["code"], 40_305);
    assert_eq!(serde_json::from_value::<ApiError>(wire).unwrap(), error);
}
