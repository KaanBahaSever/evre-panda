//! Wire-format tests for reactions (§8.1 reactions, ADR-108):
//! `Message.reactions`, the emoji's two shapes, the four gateway events and
//! what older peers see.

use protocol::rest::ReactionUsersQuery;
use protocol::{
    Event, GatewayMessage, Message, MessageReaction, MessageReactionRemoveAll,
    MessageReactionRemoveEmoji, Reaction, ReactionEmoji, Snowflake,
};
use serde_json::{Value, json};

fn message(reactions: Vec<Reaction>) -> Message {
    serde_json::from_value::<Message>(json!({
        "id": "5", "channelId": "1", "authorId": "2", "content": "oyla",
        "nonce": null, "editedAt": null, "mentions": []
    }))
    .map(|mut message| {
        message.reactions = reactions;
        message
    })
    .unwrap()
}

#[test]
fn messages_carry_aggregated_reactions() {
    let with = message(vec![
        Reaction {
            emoji: ReactionEmoji::unicode("👍"),
            count: 3,
            me: true,
        },
        Reaction {
            emoji: ReactionEmoji::Custom {
                id: Snowflake::new(77),
                name: "parti".into(),
            },
            count: 1,
            me: false,
        },
    ]);
    let json = serde_json::to_value(&with).unwrap();
    assert_eq!(
        json["reactions"],
        json!([
            {"emoji": {"name": "👍"}, "count": 3, "me": true},
            {"emoji": {"id": "77", "name": "parti"}, "count": 1},
        ])
    );
    assert_eq!(serde_json::from_value::<Message>(json).unwrap(), with);
    // None: left out, and older servers' messages decode without it.
    let without = serde_json::to_value(message(Vec::new())).unwrap();
    assert!(without.get("reactions").is_none(), "{without}");
}

#[test]
fn reaction_events_shapes() {
    let add = Event::MessageReactionAdd(MessageReaction {
        channel_id: Snowflake::new(1),
        message_id: Snowflake::new(5),
        guild_id: Some(Snowflake::new(9)),
        user_id: Snowflake::new(2),
        emoji: ReactionEmoji::unicode("❤️"),
        message_author_id: Some(Snowflake::new(3)),
    });
    let frame = GatewayMessage::Dispatch {
        seq: 4,
        event: add.clone(),
    };
    let json: Value = serde_json::to_value(&frame).unwrap();
    assert_eq!(json["d"]["event"]["t"], "messageReactionAdd");
    assert_eq!(
        json["d"]["event"]["d"],
        json!({"channelId": "1", "messageId": "5", "guildId": "9", "userId": "2",
               "emoji": {"name": "❤️"}, "messageAuthorId": "3"})
    );
    let back: GatewayMessage = serde_json::from_value(json).unwrap();
    assert_eq!(back, frame);

    // In a DM there is no guild.
    let all = Event::MessageReactionRemoveAll(MessageReactionRemoveAll {
        channel_id: Snowflake::new(1),
        message_id: Snowflake::new(5),
        guild_id: None,
    });
    assert_eq!(
        serde_json::to_value(&all).unwrap(),
        json!({"t": "messageReactionRemoveAll", "d": {"channelId": "1", "messageId": "5"}})
    );
    let emoji = Event::MessageReactionRemoveEmoji(MessageReactionRemoveEmoji {
        channel_id: Snowflake::new(1),
        message_id: Snowflake::new(5),
        guild_id: None,
        emoji: ReactionEmoji::unicode("🤡"),
    });
    assert_eq!(emoji.event_type(), "messageReactionRemoveEmoji");
    let remove = serde_json::to_value(Event::MessageReactionRemove(MessageReaction {
        channel_id: Snowflake::new(1),
        message_id: Snowflake::new(5),
        guild_id: None,
        user_id: Snowflake::new(2),
        emoji: ReactionEmoji::unicode("🤡"),
        message_author_id: None,
    }))
    .unwrap();
    assert_eq!(remove["t"], "messageReactionRemove");
    assert!(remove["d"].get("messageAuthorId").is_none(), "{remove}");
    // Older servers' adds have no author.
    let old: MessageReaction = serde_json::from_value(
        json!({"channelId": "1", "messageId": "5", "userId": "2", "emoji": {"name": "👍"}}),
    )
    .unwrap();
    assert_eq!(old.message_author_id, None);
}

#[test]
fn a_newer_emoji_shape_still_decodes() {
    // A custom emoji with fields this build does not know.
    let emoji: ReactionEmoji =
        serde_json::from_value(json!({"id": "3", "name": "kedi", "animated": true})).unwrap();
    assert_eq!(
        emoji,
        ReactionEmoji::Custom {
            id: Snowflake::new(3),
            name: "kedi".into()
        }
    );
    // A custom emoji whose name is unknown (deleted) has an empty one.
    let nameless: ReactionEmoji = serde_json::from_value(json!({"id": "3"})).unwrap();
    assert_eq!(nameless.key(), "c:3");
}

#[test]
fn user_list_query() {
    let query = ReactionUsersQuery {
        after: Some(Snowflake::new(8)),
        limit: Some(50),
    };
    assert_eq!(
        serde_json::to_value(query).unwrap(),
        json!({"after": "8", "limit": 50})
    );
    assert_eq!(
        serde_json::to_value(ReactionUsersQuery::default()).unwrap(),
        json!({})
    );
}
