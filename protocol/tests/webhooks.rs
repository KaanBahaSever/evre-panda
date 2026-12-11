//! Wire shapes of webhooks and embeds (ADR-138).

use protocol::rest::{
    CreateMessageRequest, EditWebhookMessageRequest, ExecuteWebhookQuery, ExecuteWebhookRequest,
    UpdateMessageRequest, UpdateWebhookRequest, Webhook, WebhookToken, webhook_execute_path,
};
use protocol::{
    AllowedMentions, Embed, EmbedAuthor, EmbedField, EmbedFooter, EmbedMedia, MentionParse,
    Message, Permissions, Snowflake, Timestamp, Token,
};
use serde_json::{Value, json};

fn id(raw: u64) -> Snowflake {
    Snowflake::new(raw)
}

fn full_embed() -> Embed {
    Embed {
        title: Some("main'e 3 commit".into()),
        description: Some("**kaan** pushed".into()),
        url: Some("https://example.com/c/1".into()),
        color: Some(0x2B_A4_4E),
        author: Some(EmbedAuthor {
            name: "GitHub".into(),
            url: Some("https://github.com".into()),
            icon_url: Some("https://example.com/gh.png".into()),
        }),
        fields: vec![
            EmbedField {
                name: "Dal".into(),
                value: "main".into(),
                inline: true,
            },
            EmbedField {
                name: "Not".into(),
                value: "uzun".into(),
                inline: false,
            },
        ],
        image: Some(EmbedMedia {
            url: "https://example.com/i.png".into(),
        }),
        thumbnail: Some(EmbedMedia {
            url: "https://example.com/t.png".into(),
        }),
        footer: Some(EmbedFooter {
            text: "evre/ci".into(),
            icon_url: None,
        }),
        timestamp: Some(Timestamp::from_unix_millis(1_794_139_200_000)),
    }
}

#[test]
fn embeds_are_camel_case_and_leave_out_what_is_empty() {
    let value = serde_json::to_value(full_embed()).unwrap();
    assert_eq!(
        value,
        json!({
            "title": "main'e 3 commit",
            "description": "**kaan** pushed",
            "url": "https://example.com/c/1",
            "color": 0x2B_A4_4E,
            "author": {"name": "GitHub", "url": "https://github.com", "iconUrl": "https://example.com/gh.png"},
            "fields": [
                {"name": "Dal", "value": "main", "inline": true},
                {"name": "Not", "value": "uzun"}
            ],
            "image": {"url": "https://example.com/i.png"},
            "thumbnail": {"url": "https://example.com/t.png"},
            "footer": {"text": "evre/ci"},
            "timestamp": 1_794_139_200_000_u64
        })
    );
    assert_eq!(
        serde_json::from_value::<Embed>(value).unwrap(),
        full_embed()
    );
    assert_eq!(serde_json::to_value(Embed::default()).unwrap(), json!({}));
}

#[test]
fn embed_timestamps_accept_rfc3339_from_discord_tools() {
    let embed: Embed =
        serde_json::from_value(json!({"timestamp": "2026-11-08T15:00:00+03:00"})).unwrap();
    assert_eq!(
        embed.timestamp,
        Some(Timestamp::from_unix_millis(1_794_139_200_000))
    );
    // Written back as milliseconds, like every timestamp.
    assert_eq!(
        serde_json::to_value(&embed).unwrap(),
        json!({"timestamp": 1_794_139_200_000_u64})
    );
    assert!(serde_json::from_value::<Embed>(json!({"timestamp": "dün"})).is_err());
    let none: Embed = serde_json::from_value(json!({"timestamp": null})).unwrap();
    assert_eq!(none.timestamp, None);
}

#[test]
fn messages_leave_out_webhook_fields_when_empty() {
    let plain = Message {
        id: id(5),
        channel_id: id(2),
        author_id: id(3),
        content: "selam".into(),
        ..Message::default()
    };
    let value = serde_json::to_value(&plain).unwrap();
    for key in ["embeds", "webhookId", "webhookAvatarUrl"] {
        assert!(value.get(key).is_none(), "{key} in {value}");
    }
    let webhook = Message {
        embeds: vec![Embed {
            title: Some("t".into()),
            ..Embed::default()
        }],
        webhook_id: Some(id(3)),
        webhook_avatar_url: Some("https://example.com/a.png".into()),
        ..plain
    };
    let value = serde_json::to_value(&webhook).unwrap();
    assert_eq!(value["embeds"], json!([{"title": "t"}]));
    assert_eq!(value["webhookId"], json!("3"));
    assert_eq!(
        value["webhookAvatarUrl"],
        json!("https://example.com/a.png")
    );
    assert_eq!(serde_json::from_value::<Message>(value).unwrap(), webhook);
    // An older server's message decodes without them.
    let old: Message = serde_json::from_value(json!({
        "id": "5", "channelId": "2", "authorId": "3", "content": "x",
        "nonce": null, "editedAt": null
    }))
    .unwrap();
    assert!(old.embeds.is_empty() && old.webhook_id.is_none());
}

#[test]
fn webhook_bodies() {
    let webhook = Webhook {
        id: id(10),
        guild_id: id(1),
        channel_id: id(2),
        name: "CI".into(),
        avatar: None,
        creator_id: Some(id(4)),
        created_at: Timestamp::from_unix_millis(7),
    };
    assert_eq!(
        serde_json::to_value(&webhook).unwrap(),
        json!({"id": "10", "guildId": "1", "channelId": "2", "name": "CI", "creatorId": "4", "createdAt": 7})
    );
    assert_eq!(webhook.avatar_path(), None);
    let with_avatar = Webhook {
        avatar: Some("0123456789abcdef".into()),
        ..webhook.clone()
    };
    assert_eq!(
        with_avatar.avatar_path().as_deref(),
        Some("/v1/media/avatars/10/0123456789abcdef")
    );
    let token = WebhookToken {
        webhook,
        token: Token::new("erawh_x"),
    };
    let value = serde_json::to_value(&token).unwrap();
    assert_eq!(value["token"], json!("erawh_x"));
    // The token never reaches a log line.
    assert!(!format!("{token:?}").contains("erawh_x"));
    assert_eq!(
        webhook_execute_path(id(10), "erawh_x"),
        "/v1/webhooks/10/erawh_x"
    );

    assert_eq!(
        serde_json::to_value(UpdateWebhookRequest::default()).unwrap(),
        json!({})
    );
    let moved: UpdateWebhookRequest = serde_json::from_value(json!({"channelId": "9"})).unwrap();
    assert_eq!(moved.channel_id, Some(id(9)));
}

#[test]
fn execute_bodies_take_discord_shaped_payloads() {
    // What a tool written for Discord sends (unknown fields ignored).
    let body: ExecuteWebhookRequest = serde_json::from_value(json!({
        "content": "derleme bitti",
        "username": "CI",
        "avatarUrl": "https://example.com/ci.png",
        "tts": false,
        "embeds": [{"title": "ok", "color": 65280}],
        "allowedMentions": {"parse": ["users", "roles"], "users": ["7"]}
    }))
    .unwrap();
    assert_eq!(body.username.as_deref(), Some("CI"));
    assert_eq!(body.embeds[0].color, Some(65280));
    let allowed = body.allowed_mentions.unwrap();
    assert_eq!(allowed.parse, [MentionParse::Users, MentionParse::Unknown]);
    assert!(allowed.allows_user(id(99)));
    assert!(!AllowedMentions::none().allows_user(id(7)));
    let only: AllowedMentions =
        serde_json::from_value(json!({"parse": [], "users": ["7"]})).unwrap();
    assert!(only.allows_user(id(7)) && !only.allows_user(id(8)));

    // The minimal body, and the default query.
    let empty: ExecuteWebhookRequest = serde_json::from_value(json!({})).unwrap();
    assert_eq!(empty, ExecuteWebhookRequest::default());
    assert_eq!(
        serde_json::to_value(&empty).unwrap(),
        json!({"content": ""})
    );
    let query: ExecuteWebhookQuery = serde_json::from_value(json!({})).unwrap();
    assert!(!query.wait);

    let edit: EditWebhookMessageRequest = serde_json::from_value(json!({"embeds": []})).unwrap();
    assert_eq!(edit.embeds, Some(Vec::new()));
    assert_eq!(edit.content, None);
}

#[test]
fn message_requests_without_embeds_are_unchanged() {
    // Older servers see exactly the old bodies.
    let create = CreateMessageRequest::text("x");
    let value: Value = serde_json::to_value(&create).unwrap();
    assert!(value.get("embeds").is_none());
    let edit = UpdateMessageRequest::text("y");
    assert_eq!(
        serde_json::to_value(&edit).unwrap(),
        json!({"content": "y"})
    );
}

#[test]
fn manage_webhooks_is_a_guild_bit() {
    assert_eq!(Permissions::MANAGE_WEBHOOKS.bits(), 1 << 26);
    assert!(Permissions::GUILD_ONLY.contains(Permissions::MANAGE_WEBHOOKS));
    assert!(!Permissions::CHANNEL_SCOPED.contains(Permissions::MANAGE_WEBHOOKS));
}
