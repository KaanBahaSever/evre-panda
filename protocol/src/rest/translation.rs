//! Automatic message translation (ADR-140, architecture.md §8.1
//! "Translation").
//!
//! - `POST /v1/channels/{channel}/messages/{message}/translation`
//!   [`TranslateRequest`] → [`Translation`]: one message's text (or, with
//!   `attachmentId`, its voice transcript, ADR-136) in the reader's
//!   language. Anyone who can read the message may ask; the server keeps
//!   one translation per message and target language and drops it when the
//!   message is edited or deleted.
//! - `GET /v1/users/@me/translation` → [`TranslationSettings`]: whether the
//!   server translates, the caller's consent, their languages and the
//!   automatic switch, the DM switch an operator gave and today's budget.
//! - `PATCH /v1/users/@me/translation` [`UpdateTranslationSettings`] →
//!   [`TranslationSettings`]: the reader's languages ("Okuduğum diller")
//!   and "Diğer dillerdeki mesajları otomatik çevir", synced across
//!   devices.
//! - `PUT /v1/users/@me/translation-consent` [`TranslationConsentRequest`]
//!   → [`TranslationSettings`]: the one-time consent
//!   ([`legal::TRANSLATION_CONSENT_VERSION`](super::legal::TRANSLATION_CONSENT_VERSION));
//!   `DELETE` withdraws it.
//!
//! Errors: `TranslationUnavailable` (503, no provider configured),
//! `TranslationNotAllowed` (403, the guild's plan or, in a DM, the
//! operator switch), `TranslationConsentRequired` (403),
//! `TranslationBudget` (429, a daily budget), `TranslationFailed` (422),
//! `404` for a message the caller cannot read, `400` on `lang` or for a
//! message without text.

use serde::{Deserialize, Serialize};

use crate::snowflake::Snowflake;
use crate::timestamp::Timestamp;

/// The longest text the server translates, in characters (a message's
/// whole length, `MAX_MESSAGE_LEN`).
pub const MAX_TRANSLATION_INPUT_CHARS: usize = 4000;

/// The most reading languages a person may list.
pub const MAX_TRANSLATION_LANGUAGES: usize = 10;

/// `POST …/messages/{message}/translation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateRequest {
    /// The target language: an ISO 639-1 code (`tr`, `en`, `fr`, …),
    /// optionally with a region or script (`pt-br`, `zh-hant`); lower case
    /// on the wire (the server lowers it).
    pub lang: String,
    /// Translate the transcript of this voice attachment of the message
    /// (ADR-136) instead of its text. Left out for the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<Snowflake>,
}

/// A translation. The same for everyone who asks in that language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    /// The translated text, in the message's own mode (Markdown or plain):
    /// code, math, mentions, links and emoji exactly as in the original.
    pub text: String,
    /// The original's language as detected (ISO 639-1), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_lang: Option<String>,
    /// The target language, as asked (lowered).
    pub lang: String,
    /// The configured provider that made it (`claude`, `deepseek`, …;
    /// `none` when the text needed no translation).
    pub provider: String,
    /// The provider's model.
    pub model: String,
    /// The voice attachment whose transcript this is, when asked so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<Snowflake>,
}

/// `GET /v1/users/@me/translation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationSettings {
    /// The server translates at all (a provider is configured). Clients
    /// offer nothing without it.
    pub available: bool,
    /// The consent version the server asks for now.
    pub consent_version: String,
    /// The caller gave that version's consent.
    pub consented: bool,
    /// When, while given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consented_at: Option<Timestamp>,
    /// The reader's languages (ISO 639-1, most preferred first; at most
    /// [`MAX_TRANSLATION_LANGUAGES`]). Empty means "the app language".
    #[serde(default)]
    pub languages: Vec<String>,
    /// Translate messages in other languages automatically as they come
    /// into view (off by default).
    #[serde(default)]
    pub auto: bool,
    /// Translation is allowed in the caller's DMs (an operator switch for
    /// now, ADR-140). In guilds the plan decides (`translation`).
    #[serde(default)]
    pub direct_messages: bool,
    /// The caller's daily budget in characters.
    pub daily_chars: u64,
    /// Characters translated for the caller today (UTC).
    pub used_today: u64,
}

/// `PATCH /v1/users/@me/translation`: absent fields stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTranslationSettings {
    /// Replaces the reader's languages (codes as in [`TranslateRequest::lang`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    /// Turns automatic translation on or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<bool>,
}

/// `PUT /v1/users/@me/translation-consent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationConsentRequest {
    /// The version the person read and agreed to; must be
    /// [`TRANSLATION_CONSENT_VERSION`](super::legal::TRANSLATION_CONSENT_VERSION)
    /// (`400` otherwise: the app is too old).
    pub version: String,
}

/// Whether `lang` is a language code the server accepts (after lowering):
/// two or three letters, optionally `-` and 2 to 8 letters or digits.
#[must_use]
pub fn is_language_code(lang: &str) -> bool {
    let mut parts = lang.split('-');
    let primary = parts.next().unwrap_or_default();
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    match (parts.next(), parts.next()) {
        (None, _) => true,
        (Some(sub), None) => {
            (2..=8).contains(&sub.len())
                && sub
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        }
        _ => false,
    }
}

/// The primary language of a code (`pt-br` → `pt`), for comparing with
/// [`Message::language`](crate::Message::language).
#[must_use]
pub fn primary_language(lang: &str) -> &str {
    lang.split('-').next().unwrap_or(lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_shapes() {
        let request: TranslateRequest = serde_json::from_str(r#"{"lang":"en"}"#).unwrap();
        assert_eq!(request.attachment_id, None);
        let translation = Translation {
            text: "hello".into(),
            source_lang: Some("tr".into()),
            lang: "en".into(),
            provider: "claude".into(),
            model: "claude-haiku-5-5".into(),
            attachment_id: None,
        };
        let json = serde_json::to_value(&translation).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"text": "hello", "sourceLang": "tr", "lang": "en",
                               "provider": "claude", "model": "claude-haiku-5-5"})
        );
        // Settings without the optional fields still decode.
        let settings: TranslationSettings = serde_json::from_str(
            r#"{"available":true,"consentVersion":"v","consented":false,"dailyChars":1,"usedToday":0}"#,
        )
        .unwrap();
        assert!(settings.languages.is_empty() && !settings.auto && !settings.direct_messages);
        // `Message.language` is left out when unknown.
        let mut message = crate::Message::default();
        assert!(
            serde_json::to_value(&message)
                .unwrap()
                .get("language")
                .is_none()
        );
        message.language = Some("fr".into());
        let json = serde_json::to_value(&message).unwrap();
        assert_eq!(json["language"], "fr");
        assert_eq!(
            serde_json::from_value::<crate::Message>(json).unwrap(),
            message
        );
    }

    #[test]
    fn language_codes() {
        for ok in ["tr", "en", "fr", "fil", "pt-br", "zh-hant", "es-419"] {
            assert!(is_language_code(ok), "{ok}");
        }
        for bad in [
            "", "t", "türk", "EN", "en_US", "en-", "en-a", "en-us-x", "1a", "en-üs",
        ] {
            assert!(!is_language_code(bad), "{bad}");
        }
        assert_eq!(primary_language("pt-br"), "pt");
        assert_eq!(primary_language("tr"), "tr");
    }
}
