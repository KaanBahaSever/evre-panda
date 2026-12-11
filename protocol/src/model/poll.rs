//! Polls (contract `docs/contracts/rich-messages.md` §1.2, ADR-125).
//!
//! A poll belongs to one message: it is created with it
//! ([`CreateMessageRequest::poll`](crate::rest::CreateMessageRequest::poll))
//! and read from [`Message::poll`](crate::Message::poll). Votes are public
//! (the voter list is readable) and replaced as a whole per person
//! (`PUT …/poll/votes`); every change reaches the channel as
//! `messagePollVote` with the new totals.

use serde::{Deserialize, Serialize};

use crate::timestamp::Timestamp;

/// The default of [`CreatePoll::duration_hours`].
pub const DEFAULT_POLL_DURATION_HOURS: u32 = 24;

const fn default_duration_hours() -> u32 {
    DEFAULT_POLL_DURATION_HOURS
}

/// A poll as it is created with its message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePoll {
    /// The question, [`POLL_QUESTION_LEN`](crate::rest::limits::POLL_QUESTION_LEN)
    /// characters.
    pub question: String,
    /// The answers in their order,
    /// [`POLL_ANSWERS`](crate::rest::limits::POLL_ANSWERS) of them. They get
    /// the IDs 1, 2, … in this order.
    pub answers: Vec<CreatePollAnswer>,
    /// Whether a person may vote for several answers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_multiselect: bool,
    /// How long the poll is open,
    /// [`POLL_DURATION_HOURS`](crate::rest::limits::POLL_DURATION_HOURS)
    /// (default [`DEFAULT_POLL_DURATION_HOURS`]).
    #[serde(default = "default_duration_hours")]
    pub duration_hours: u32,
}

impl CreatePoll {
    /// A single-choice poll open for the default 24 hours.
    #[must_use]
    pub fn new<Q, I, A>(question: Q, answers: I) -> Self
    where
        Q: Into<String>,
        I: IntoIterator<Item = A>,
        A: Into<String>,
    {
        Self {
            question: question.into(),
            answers: answers
                .into_iter()
                .map(|text| CreatePollAnswer {
                    text: text.into(),
                    emoji: None,
                })
                .collect(),
            allow_multiselect: false,
            duration_hours: DEFAULT_POLL_DURATION_HOURS,
        }
    }

    /// Lets people pick several answers.
    #[must_use]
    pub const fn multiselect(mut self, allow: bool) -> Self {
        self.allow_multiselect = allow;
        self
    }

    /// Keeps it open for `hours` (1 to 168).
    #[must_use]
    pub const fn hours(mut self, hours: u32) -> Self {
        self.duration_hours = hours;
        self
    }

    /// Gives the answer at `index` (0-based) an emoji; an index past the
    /// answers changes nothing.
    #[must_use]
    pub fn emoji(mut self, index: usize, emoji: impl Into<String>) -> Self {
        if let Some(answer) = self.answers.get_mut(index) {
            answer.emoji = Some(emoji.into());
        }
        self
    }
}

/// One answer of a [`CreatePoll`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePollAnswer {
    /// The answer's text,
    /// [`POLL_ANSWER_LEN`](crate::rest::limits::POLL_ANSWER_LEN) characters.
    pub text: String,
    /// An optional Unicode emoji shown before it (one emoji, at most
    /// [`POLL_EMOJI_LEN`](crate::rest::limits::POLL_EMOJI_LEN) characters;
    /// the server stores it fully qualified, like a reaction's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
}

/// A message's poll, as the caller sees it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    /// The question.
    pub question: String,
    /// The answers in their order.
    pub answers: Vec<PollAnswer>,
    /// Whether a person may vote for several answers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_multiselect: bool,
    /// When voting ends.
    pub expires_at: Timestamp,
    /// Voting has ended (expired, or the author or a moderator ended it).
    /// A poll past `expires_at` is closed even before the server's minute
    /// job marked it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// One entry per answer, in the answers' order (also for answers
    /// nobody voted for, with `count` 0).
    #[serde(default)]
    pub results: Vec<PollResult>,
    /// How many people voted (each counted once, however many answers
    /// they picked).
    #[serde(default)]
    pub total_voters: u32,
}

impl Poll {
    /// The result of `answer_id`, if the poll has that answer.
    #[must_use]
    pub fn result(&self, answer_id: u8) -> Option<&PollResult> {
        self.results
            .iter()
            .find(|result| result.answer_id == answer_id)
    }

    /// The answers the caller voted for (`me`).
    #[must_use]
    pub fn my_votes(&self) -> Vec<u8> {
        self.results
            .iter()
            .filter(|result| result.me)
            .map(|result| result.answer_id)
            .collect()
    }

    /// Whether the caller voted at all.
    #[must_use]
    pub fn voted(&self) -> bool {
        self.results.iter().any(|result| result.me)
    }

    /// Clears every `me` (what the gateway carries: `me` differs per
    /// viewer).
    pub fn clear_me(&mut self) {
        for result in &mut self.results {
            result.me = false;
        }
    }

    /// Sets `me` from `answer_ids` (the caller's whole vote set).
    pub fn set_mine(&mut self, answer_ids: &[u8]) {
        for result in &mut self.results {
            result.me = answer_ids.contains(&result.answer_id);
        }
    }

    /// Takes `me` from `previous` (the same poll as the client had it):
    /// clients keep their own `me` across `messageUpdate`, which carries
    /// none, as for reactions.
    pub fn keep_me_from(&mut self, previous: &Self) {
        self.set_mine(&previous.my_votes());
    }

    /// Applies a `messagePollVote`: the counts and voters from the event,
    /// `me` from its `answerIds` when `mine` (the voter is the caller).
    pub fn apply_vote(&mut self, vote: &crate::MessagePollVote, mine: bool) {
        for result in &mut self.results {
            if let Some(count) = vote
                .results
                .iter()
                .find(|counted| counted.answer_id == result.answer_id)
            {
                result.count = count.count;
            }
            if mine {
                result.me = vote.answer_ids.contains(&result.answer_id);
            }
        }
        self.total_voters = vote.total_voters;
    }
}

/// One answer of a [`Poll`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollAnswer {
    /// The answer's ID: 1, 2, … in the order of the answers.
    pub id: u8,
    /// Its text.
    pub text: String,
    /// Its emoji, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
}

/// How many voted for one answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollResult {
    /// The answer.
    pub answer_id: u8,
    /// Its votes.
    pub count: u32,
    /// The caller voted for it. Per caller: REST answers set it,
    /// `messageCreate`, `messageUpdate` and `messagePollVote` never do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub me: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll() -> Poll {
        Poll {
            question: "Akşam?".into(),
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
            allow_multiselect: false,
            expires_at: Timestamp::from_unix_millis(1),
            closed: false,
            results: vec![
                PollResult {
                    answer_id: 1,
                    count: 0,
                    me: false,
                },
                PollResult {
                    answer_id: 2,
                    count: 0,
                    me: false,
                },
            ],
            total_voters: 0,
        }
    }

    #[test]
    fn votes_set_counts_and_me() {
        let mut poll = poll();
        let vote = crate::MessagePollVote {
            channel_id: crate::Snowflake::new(1),
            guild_id: None,
            message_id: crate::Snowflake::new(2),
            user_id: crate::Snowflake::new(3),
            answer_ids: vec![2],
            results: vec![
                PollResult {
                    answer_id: 1,
                    count: 4,
                    me: false,
                },
                PollResult {
                    answer_id: 2,
                    count: 1,
                    me: false,
                },
            ],
            total_voters: 5,
        };
        poll.apply_vote(&vote, false);
        assert_eq!(poll.result(1).unwrap().count, 4);
        assert!(!poll.voted());
        poll.apply_vote(&vote, true);
        assert_eq!(poll.my_votes(), vec![2]);
        assert_eq!(poll.total_voters, 5);
        let mut update = poll.clone();
        update.clear_me();
        assert!(!update.voted());
        update.keep_me_from(&poll);
        assert_eq!(update.my_votes(), vec![2]);
    }
}
