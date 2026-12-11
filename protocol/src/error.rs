//! API errors with stable numeric codes.
//!
//! On the wire (REST error bodies and gateway close reasons) an error is
//! `{"code": 40400, "message": "not found"}` plus variant-specific fields.
//! Codes are `HTTP status × 100 + n`; clients branch on `code`, never on
//! `message`, which is informational English text.

use entitlements::{LimitError, LimitKey};
use serde::{Deserialize, Serialize};

use crate::rest::EmailVerification;

/// Stable numeric error codes. Never change or reuse a value.
pub mod code {
    /// [`ApiError::Validation`](super::ApiError::Validation).
    pub const VALIDATION: u32 = 40_000;
    /// [`ApiError::Unauthorized`](super::ApiError::Unauthorized).
    pub const UNAUTHORIZED: u32 = 40_100;
    /// [`ApiError::Forbidden`](super::ApiError::Forbidden).
    pub const FORBIDDEN: u32 = 40_300;
    /// [`ApiError::PlanLimitReached`](super::ApiError::PlanLimitReached).
    pub const PLAN_LIMIT_REACHED: u32 = 40_301;
    /// [`ApiError::EmailNotVerified`](super::ApiError::EmailNotVerified).
    pub const EMAIL_NOT_VERIFIED: u32 = 40_302;
    /// [`ApiError::AccountPendingDeletion`](super::ApiError::AccountPendingDeletion).
    pub const ACCOUNT_PENDING_DELETION: u32 = 40_303;
    /// [`ApiError::GuildClosed`](super::ApiError::GuildClosed).
    pub const GUILD_CLOSED: u32 = 40_304;
    /// The caller may not share HD originals (`HdNotAllowed`, contract
    /// `image-compression.md` §3, ADR-127; HTTP 403). Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::hd_not_allowed`](super::ApiError::hd_not_allowed)), so
    /// existing matches keep compiling; clients hide the HD option.
    pub const HD_NOT_ALLOWED: u32 = 40_305;
    /// Translation is not allowed here (`TranslationNotAllowed`, ADR-140;
    /// HTTP 403): the guild's plan has no `translation` entitlement, or in
    /// a DM the caller has no translation switch from an operator. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::translation_not_allowed`](super::ApiError::translation_not_allowed));
    /// clients hide "Çevir" there.
    pub const TRANSLATION_NOT_ALLOWED: u32 = 40_306;
    /// The caller has not given the translation consent yet
    /// (`TranslationConsentRequired`, ADR-140; HTTP 403): the text would
    /// leave the country. Clients show the consent dialog and repeat the
    /// request after `PUT /v1/users/@me/translation-consent`. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::translation_consent_required`](super::ApiError::translation_consent_required)).
    pub const TRANSLATION_CONSENT_REQUIRED: u32 = 40_307;
    /// The guild may not use this tag look (`TagStyleNotAllowed`, ADR-143;
    /// HTTP 403): anything beyond the basic look (a pill in sans, one
    /// background colour, the automatic text colour) needs the guild's
    /// `tag_styling` key, which every standard community has (ADR-146), so
    /// only an operator's exception turns it off. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::tag_style_not_allowed`](super::ApiError::tag_style_not_allowed)).
    pub const TAG_STYLE_NOT_ALLOWED: u32 = 40_309;
    /// [`ApiError::NotFound`](super::ApiError::NotFound).
    pub const NOT_FOUND: u32 = 40_400;
    /// The translation could not be made (`TranslationFailed`, ADR-140;
    /// HTTP 422): every configured provider failed, or its answer broke
    /// the protected parts (code, math, mentions, links) twice. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::translation_failed`](super::ApiError::translation_failed)).
    /// Trying again later may work.
    pub const TRANSLATION_FAILED: u32 = 42_201;
    /// The voice recording could not be transcribed (`TranscriptionFailed`,
    /// ADR-136; HTTP 422): not decodable, or the worker failed on it. Sent
    /// as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::transcription_failed`](super::ApiError::transcription_failed)).
    /// The same recording is tried again after a few minutes.
    pub const TRANSCRIPTION_FAILED: u32 = 42_200;
    /// [`ApiError::OtherDeviceInRoom`](super::ApiError::OtherDeviceInRoom).
    pub const OTHER_DEVICE_IN_ROOM: u32 = 40_921;
    /// [`ApiError::CameraNotPaired`](super::ApiError::CameraNotPaired).
    pub const CAMERA_NOT_PAIRED: u32 = 40_922;
    /// [`ApiError::CameraInUse`](super::ApiError::CameraInUse).
    pub const CAMERA_IN_USE: u32 = 40_923;
    /// [`ApiError::OwnsGuilds`](super::ApiError::OwnsGuilds).
    pub const OWNS_GUILDS: u32 = 40_924;
    /// [`ApiError::JoinRequestRequired`](super::ApiError::JoinRequestRequired).
    pub const JOIN_REQUEST_REQUIRED: u32 = 40_925;
    /// Another screen share of the person runs in that room (ADR-150: one
    /// share per person, both modes and both devices): `StreamInUse`, HTTP
    /// 409. Repeat with `replace` (a direct share) or stop the other share
    /// first. Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::stream_in_use`](super::ApiError::stream_in_use)).
    pub const STREAM_IN_USE: u32 = 40_926;
    /// The direct share has its most viewers
    /// ([`P2P_MAX_VIEWERS`](crate::rest::P2P_MAX_VIEWERS)): `P2pShareFull`,
    /// HTTP 409. Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::p2p_share_full`](super::ApiError::p2p_share_full)).
    pub const P2P_SHARE_FULL: u32 = 40_927;
    /// That person shares nothing directly in this room (no share, or a
    /// server share): `NotSharingP2p`, HTTP 409. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::not_sharing_p2p`](super::ApiError::not_sharing_p2p)).
    pub const NOT_SHARING_P2P: u32 = 40_928;
    /// The P2P session is over or unknown (it ended, or the server
    /// restarted): `P2pSessionGone`, HTTP 404. Watch again if still wanted.
    /// Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::p2p_session_gone`](super::ApiError::p2p_session_gone)).
    pub const P2P_SESSION_GONE: u32 = 40_401;
    /// A bot joins a direct voice channel (ADR-159: no bots in a mesh):
    /// `DirectVoiceNoBots`, HTTP 403. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::direct_voice_no_bots`](super::ApiError::direct_voice_no_bots)).
    pub const DIRECT_VOICE_NO_BOTS: u32 = 40_310;
    /// The direct voice pair is over or unknown, or the caller is not one
    /// of its members: `DirectPairGone`, HTTP 404. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::direct_pair_gone`](super::ApiError::direct_pair_gone)).
    pub const DIRECT_PAIR_GONE: u32 = 40_402;
    /// The direct voice room has its most people
    /// ([`DIRECT_VOICE_MAX_MEMBERS`](crate::rest::DIRECT_VOICE_MAX_MEMBERS)):
    /// `DirectRoomFull`, HTTP 409. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::direct_room_full`](super::ApiError::direct_room_full)).
    pub const DIRECT_ROOM_FULL: u32 = 40_929;
    /// A camera or an SFU companion in a direct voice room, which has no
    /// SFU: `DirectRoomNoSfu`, HTTP 409. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::direct_room_no_sfu`](super::ApiError::direct_room_no_sfu)).
    pub const DIRECT_ROOM_NO_SFU: u32 = 40_930;
    /// An app that cannot do direct voice joins a direct channel (the
    /// released apps): `DirectVoiceUnsupported`, HTTP 426. Its message is
    /// written for the app's generic error line, in the request's language.
    /// Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::direct_voice_unsupported`](super::ApiError::direct_voice_unsupported)).
    pub const DIRECT_VOICE_UNSUPPORTED: u32 = 42_600;
    /// [`ApiError::RateLimited`](super::ApiError::RateLimited).
    pub const RATE_LIMITED: u32 = 42_900;
    /// [`ApiError::UploadBudget`](super::ApiError::UploadBudget).
    pub const UPLOAD_BUDGET: u32 = 42_901;
    /// [`ApiError::UploadsBusy`](super::ApiError::UploadsBusy).
    pub const UPLOADS_BUSY: u32 = 42_902;
    /// A daily translation budget is used up (`TranslationBudget`,
    /// ADR-140; HTTP 429): the caller's own
    /// (`ERA_TRANSLATE_USER_DAILY_CHARS`) or the whole server's
    /// (`ERA_TRANSLATE_DAILY_CHARS`), counted per UTC day. Cached
    /// translations still come. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::translation_budget`](super::ApiError::translation_budget)).
    pub const TRANSLATION_BUDGET: u32 = 42_904;
    /// The transcription queue of the whole server is full
    /// (`TranscriptionBusy`, ADR-136; HTTP 429): try again in a minute.
    /// Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::transcription_busy`](super::ApiError::transcription_busy)).
    pub const TRANSCRIPTION_BUSY: u32 = 42_903;
    /// The server's daily GIF budget is used up, or the GIF provider
    /// itself refused for too many requests (`GifsBudget`, ADR-144; HTTP
    /// 429). Results already cached still come; try again later (the
    /// budget resets at 00:00 UTC). A person's own per-minute limit is a
    /// plain `RateLimited` with `retryAfterMs`. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::gifs_budget`](super::ApiError::gifs_budget)).
    pub const GIFS_BUDGET: u32 = 42_905;
    /// [`ApiError::Internal`](super::ApiError::Internal).
    pub const INTERNAL: u32 = 50_000;
    /// The GIF provider failed or did not answer in time (`GifsFailed`,
    /// ADR-144; HTTP 502). Trying again may work. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::gifs_failed`](super::ApiError::gifs_failed)).
    pub const GIFS_FAILED: u32 = 50_200;
    /// The bot that owns the message is not connected, so nobody can
    /// answer the interaction (HTTP 503). Sent as [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::bot_unavailable`](super::ApiError::bot_unavailable)).
    pub const BOT_UNAVAILABLE: u32 = 50_300;
    /// [`ApiError::StorageFull`](super::ApiError::StorageFull). Replaces
    /// `50700` (HTTP 507, the 2026-10-25 disk reserve), which is retired.
    pub const STORAGE_FULL: u32 = 50_301;
    /// This server does not translate messages (`TranslationUnavailable`,
    /// ADR-140; HTTP 503): no provider is configured
    /// (`ERA_TRANSLATE_PROVIDERS`). Clients hide "Çevir". Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::translation_unavailable`](super::ApiError::translation_unavailable)).
    pub const TRANSLATION_UNAVAILABLE: u32 = 50_303;
    /// This server does not transcribe voice messages
    /// (`TranscriptionUnavailable`, ADR-136; HTTP 503): no model is
    /// configured (`ERA_TRANSCRIBE_MODEL`) or the binary was built without
    /// the engine. Clients hide "Metne çevir". Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::transcription_unavailable`](super::ApiError::transcription_unavailable)).
    pub const TRANSCRIPTION_UNAVAILABLE: u32 = 50_302;
    /// This server offers no GIF search (`GifsUnavailable`, ADR-144; HTTP
    /// 503): no provider is configured (`ERA_GIF_PROVIDER`). Clients hide
    /// or explain the GIF tab (`GET /v1/gifs` says so up front). Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::gifs_unavailable`](super::ApiError::gifs_unavailable)).
    pub const GIFS_UNAVAILABLE: u32 = 50_304;
    /// This server cannot take custom emoji right now (`EmojiUnavailable`,
    /// ADR-148; HTTP 503): its image worker is off (`ERA_IMAGE_WORKERS=0`),
    /// so uploads cannot be re-encoded. Existing emoji still work. Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::emoji_unavailable`](super::ApiError::emoji_unavailable)).
    pub const EMOJI_UNAVAILABLE: u32 = 50_305;
    /// The bot did not answer the interaction in time (HTTP 504). Sent as
    /// [`ApiError::Unknown`](super::ApiError::Unknown)
    /// ([`ApiError::interaction_timeout`](super::ApiError::interaction_timeout)).
    pub const INTERACTION_TIMEOUT: u32 = 50_400;
}

/// An error returned by the REST API or the gateway.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(into = "ErrorBody", from = "ErrorBody")]
pub enum ApiError {
    /// The request is malformed or a field is invalid.
    #[error("invalid request")]
    Validation {
        /// Per-field problems; may be empty.
        errors: Vec<FieldError>,
    },
    /// Missing, expired or invalid credentials.
    #[error("unauthorized")]
    Unauthorized,
    /// Authenticated, but missing a permission.
    #[error("missing permissions")]
    Forbidden,
    /// The guild's plan does not allow this (clients show an upsell).
    #[error("plan limit reached: {key}")]
    PlanLimitReached {
        /// The exceeded entitlement.
        key: LimitKey,
    },
    /// The password was right, but the account's e-mail is not verified
    /// yet: no session until the code from the mail is entered (a login's
    /// answer, §11.7). Older clients see code `40302` as unknown.
    #[error("email not verified")]
    EmailNotVerified {
        /// Where the code went and the ticket to verify it with.
        verification: Box<EmailVerification>,
    },
    /// The password was right, but the account is closed and waits for
    /// its deletion (ADR-090): no session. `POST /v1/auth/restore` with the
    /// same credentials brings it back until `deletion_due_at`.
    #[error("the account is to be deleted")]
    AccountPendingDeletion {
        /// When the worker purges the account.
        deletion_due_at: crate::Timestamp,
    },
    /// The guild takes no new members (`closed`, ADR-095): its invites and
    /// `POST /v1/guilds/{guild}/join` refuse everyone who is not a member.
    /// Clients say "Bu sunucu şu an yeni üye almıyor."
    #[error("the guild takes no new members")]
    GuildClosed,
    /// The resource does not exist or is not visible to the caller.
    #[error("not found")]
    NotFound,
    /// A voice join while the account's connection of the other device
    /// class is in that room (ADR-076): ask the user, then repeat it with
    /// `replaceOtherDevice` (or, on a phone, make it the camera).
    #[error("the account is in this room on another device")]
    OtherDeviceInRoom {
        /// The class of the connection in the room.
        other_device: crate::VoiceDevice,
    },
    /// A camera companion request while the account's desktop voice
    /// connection is not in that channel (ADR-076).
    #[error("no desktop voice connection in this channel")]
    CameraNotPaired,
    /// A camera companion request while the desktop's own camera runs in
    /// that room (ADR-076: one camera per user and room).
    #[error("the desktop camera is on")]
    CameraInUse,
    /// An account deletion while the caller owns guilds (ADR-090): transfer
    /// or delete them first.
    #[error("the account owns guilds")]
    OwnsGuilds {
        /// The guilds the caller owns.
        guild_ids: Vec<crate::Snowflake>,
    },
    /// `POST /v1/guilds/{guild}/join` on a guild in `request` mode
    /// (ADR-095): send a join request instead
    /// (`POST /v1/guilds/{guild}/join-requests`).
    #[error("this guild is joined by request")]
    JoinRequestRequired,
    /// Too many requests.
    #[error("rate limited, retry after {retry_after_ms} ms")]
    RateLimited {
        /// How long to wait before retrying.
        retry_after_ms: u64,
    },
    /// The person's rolling 24-hour upload budget is used up (ADR-130,
    /// `ERA_DAILY_UPLOAD_BYTES`; every upload counts: guilds, DMs, voice
    /// messages, HD originals, profile images). Clients say "Bugünlük
    /// yükleme sınırına ulaştın, yarın tekrar dene."
    #[error("daily upload budget used up, retry after {retry_after_ms} ms")]
    UploadBudget {
        /// When enough of the budget is free again for this upload.
        retry_after_ms: u64,
    },
    /// Too many uploads at once: the person's own (3) or the whole
    /// server's (`ERA_MAX_CONCURRENT_UPLOADS`). client-core queues its own
    /// uploads, so this is mostly the server's cap. Clients say "Şu an çok
    /// fazla yükleme var, biraz sonra tekrar dene."
    #[error("too many uploads at once, retry after {retry_after_ms} ms")]
    UploadsBusy {
        /// How long to wait before retrying.
        retry_after_ms: u64,
    },
    /// The server's file disk is nearly full (the ADR-130 disk guard, HTTP
    /// 503): nobody can upload until an operator makes room. Clients say
    /// "Sunucuda şu an yer yok, dosya yüklenemiyor. Daha sonra tekrar
    /// dene."
    #[error("the server is out of storage space")]
    StorageFull,
    /// Something went wrong on the server.
    #[error("internal server error")]
    Internal,
    /// A code this build does not know, or a known code with missing fields.
    #[error("{message} (code {code})")]
    Unknown {
        /// The numeric code.
        code: u32,
        /// The server's message.
        message: String,
    },
}

impl ApiError {
    /// A validation error for a single field.
    #[must_use]
    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            errors: vec![FieldError {
                field: field.into(),
                message: message.into(),
            }],
        }
    }

    /// [`code::BOT_UNAVAILABLE`]: the message's bot is offline.
    #[must_use]
    pub fn bot_unavailable() -> Self {
        Self::Unknown {
            code: code::BOT_UNAVAILABLE,
            message: "the bot is not connected".to_owned(),
        }
    }

    /// [`code::INTERACTION_TIMEOUT`]: the bot did not answer in time.
    #[must_use]
    pub fn interaction_timeout() -> Self {
        Self::Unknown {
            code: code::INTERACTION_TIMEOUT,
            message: "the bot did not answer in time".to_owned(),
        }
    }

    /// `HdNotAllowed` ([`code::HD_NOT_ALLOWED`], HTTP 403): an `hdOf`
    /// upload by someone who may not share HD originals.
    #[must_use]
    pub fn hd_not_allowed() -> Self {
        Self::Unknown {
            code: code::HD_NOT_ALLOWED,
            message: "HdNotAllowed".to_owned(),
        }
    }

    /// `TagStyleNotAllowed` ([`code::TAG_STYLE_NOT_ALLOWED`], HTTP 403): a
    /// styled guild tag the guild's limits do not allow (ADR-143, ADR-146).
    #[must_use]
    pub fn tag_style_not_allowed() -> Self {
        Self::Unknown {
            code: code::TAG_STYLE_NOT_ALLOWED,
            message: "TagStyleNotAllowed".to_owned(),
        }
    }

    /// `TranslationNotAllowed` ([`code::TRANSLATION_NOT_ALLOWED`], HTTP
    /// 403): no translation in this guild or DM.
    #[must_use]
    pub fn translation_not_allowed() -> Self {
        Self::Unknown {
            code: code::TRANSLATION_NOT_ALLOWED,
            message: "TranslationNotAllowed".to_owned(),
        }
    }

    /// `TranslationConsentRequired` ([`code::TRANSLATION_CONSENT_REQUIRED`],
    /// HTTP 403): the caller has not given the translation consent.
    #[must_use]
    pub fn translation_consent_required() -> Self {
        Self::Unknown {
            code: code::TRANSLATION_CONSENT_REQUIRED,
            message: "TranslationConsentRequired".to_owned(),
        }
    }

    /// `TranslationFailed` ([`code::TRANSLATION_FAILED`], HTTP 422): no
    /// usable translation came back.
    #[must_use]
    pub fn translation_failed() -> Self {
        Self::Unknown {
            code: code::TRANSLATION_FAILED,
            message: "TranslationFailed".to_owned(),
        }
    }

    /// `TranslationBudget` ([`code::TRANSLATION_BUDGET`], HTTP 429): a
    /// daily translation budget is used up.
    #[must_use]
    pub fn translation_budget() -> Self {
        Self::Unknown {
            code: code::TRANSLATION_BUDGET,
            message: "TranslationBudget".to_owned(),
        }
    }

    /// `TranslationUnavailable` ([`code::TRANSLATION_UNAVAILABLE`], HTTP
    /// 503): this server has no translation provider.
    #[must_use]
    pub fn translation_unavailable() -> Self {
        Self::Unknown {
            code: code::TRANSLATION_UNAVAILABLE,
            message: "TranslationUnavailable".to_owned(),
        }
    }

    /// `GifsUnavailable` ([`code::GIFS_UNAVAILABLE`], HTTP 503): no GIF
    /// provider on this server.
    #[must_use]
    pub fn gifs_unavailable() -> Self {
        Self::Unknown {
            code: code::GIFS_UNAVAILABLE,
            message: "GifsUnavailable".to_owned(),
        }
    }

    /// `EmojiUnavailable` ([`code::EMOJI_UNAVAILABLE`], HTTP 503): no
    /// image worker re-encodes emoji uploads on this server.
    #[must_use]
    pub fn emoji_unavailable() -> Self {
        Self::Unknown {
            code: code::EMOJI_UNAVAILABLE,
            message: "EmojiUnavailable".to_owned(),
        }
    }

    /// `StreamInUse` ([`code::STREAM_IN_USE`], HTTP 409, ADR-150).
    #[must_use]
    pub fn stream_in_use() -> Self {
        Self::Unknown {
            code: code::STREAM_IN_USE,
            message: "StreamInUse".to_owned(),
        }
    }

    /// `P2pShareFull` ([`code::P2P_SHARE_FULL`], HTTP 409, ADR-150).
    #[must_use]
    pub fn p2p_share_full() -> Self {
        Self::Unknown {
            code: code::P2P_SHARE_FULL,
            message: "P2pShareFull".to_owned(),
        }
    }

    /// `NotSharingP2p` ([`code::NOT_SHARING_P2P`], HTTP 409, ADR-150).
    #[must_use]
    pub fn not_sharing_p2p() -> Self {
        Self::Unknown {
            code: code::NOT_SHARING_P2P,
            message: "NotSharingP2p".to_owned(),
        }
    }

    /// `P2pSessionGone` ([`code::P2P_SESSION_GONE`], HTTP 404, ADR-150).
    #[must_use]
    pub fn p2p_session_gone() -> Self {
        Self::Unknown {
            code: code::P2P_SESSION_GONE,
            message: "P2pSessionGone".to_owned(),
        }
    }

    /// `DirectVoiceNoBots` ([`code::DIRECT_VOICE_NO_BOTS`], HTTP 403,
    /// ADR-159).
    #[must_use]
    pub fn direct_voice_no_bots() -> Self {
        Self::Unknown {
            code: code::DIRECT_VOICE_NO_BOTS,
            message: "DirectVoiceNoBots: bots cannot join a direct voice channel".to_owned(),
        }
    }

    /// `DirectPairGone` ([`code::DIRECT_PAIR_GONE`], HTTP 404, ADR-159).
    #[must_use]
    pub fn direct_pair_gone() -> Self {
        Self::Unknown {
            code: code::DIRECT_PAIR_GONE,
            message: "DirectPairGone".to_owned(),
        }
    }

    /// `DirectRoomFull` ([`code::DIRECT_ROOM_FULL`], HTTP 409, ADR-159).
    #[must_use]
    pub fn direct_room_full() -> Self {
        Self::Unknown {
            code: code::DIRECT_ROOM_FULL,
            message: "DirectRoomFull".to_owned(),
        }
    }

    /// `DirectRoomNoSfu` ([`code::DIRECT_ROOM_NO_SFU`], HTTP 409, ADR-159).
    #[must_use]
    pub fn direct_room_no_sfu() -> Self {
        Self::Unknown {
            code: code::DIRECT_ROOM_NO_SFU,
            message: "DirectRoomNoSfu".to_owned(),
        }
    }

    /// `DirectVoiceUnsupported` ([`code::DIRECT_VOICE_UNSUPPORTED`], HTTP
    /// 426, ADR-159), with `message` for the app's error line.
    #[must_use]
    pub fn direct_voice_unsupported(message: impl Into<String>) -> Self {
        Self::Unknown {
            code: code::DIRECT_VOICE_UNSUPPORTED,
            message: message.into(),
        }
    }

    /// `GifsBudget` ([`code::GIFS_BUDGET`], HTTP 429): the server's daily
    /// GIF budget, or the provider's own limit.
    #[must_use]
    pub fn gifs_budget() -> Self {
        Self::Unknown {
            code: code::GIFS_BUDGET,
            message: "GifsBudget".to_owned(),
        }
    }

    /// `GifsFailed` ([`code::GIFS_FAILED`], HTTP 502): the GIF provider
    /// failed or timed out.
    #[must_use]
    pub fn gifs_failed() -> Self {
        Self::Unknown {
            code: code::GIFS_FAILED,
            message: "GifsFailed".to_owned(),
        }
    }

    /// `TranscriptionUnavailable` ([`code::TRANSCRIPTION_UNAVAILABLE`],
    /// HTTP 503): this server does not transcribe voice messages.
    #[must_use]
    pub fn transcription_unavailable() -> Self {
        Self::Unknown {
            code: code::TRANSCRIPTION_UNAVAILABLE,
            message: "TranscriptionUnavailable".to_owned(),
        }
    }

    /// `TranscriptionBusy` ([`code::TRANSCRIPTION_BUSY`], HTTP 429): the
    /// server's transcription queue is full.
    #[must_use]
    pub fn transcription_busy() -> Self {
        Self::Unknown {
            code: code::TRANSCRIPTION_BUSY,
            message: "TranscriptionBusy".to_owned(),
        }
    }

    /// `TranscriptionFailed` ([`code::TRANSCRIPTION_FAILED`], HTTP 422): the
    /// recording could not be transcribed.
    #[must_use]
    pub fn transcription_failed() -> Self {
        Self::Unknown {
            code: code::TRANSCRIPTION_FAILED,
            message: "TranscriptionFailed".to_owned(),
        }
    }

    /// The stable numeric code (see [`code`]).
    #[must_use]
    pub const fn code(&self) -> u32 {
        match self {
            Self::Validation { .. } => code::VALIDATION,
            Self::Unauthorized => code::UNAUTHORIZED,
            Self::Forbidden => code::FORBIDDEN,
            Self::PlanLimitReached { .. } => code::PLAN_LIMIT_REACHED,
            Self::EmailNotVerified { .. } => code::EMAIL_NOT_VERIFIED,
            Self::AccountPendingDeletion { .. } => code::ACCOUNT_PENDING_DELETION,
            Self::GuildClosed => code::GUILD_CLOSED,
            Self::NotFound => code::NOT_FOUND,
            Self::OtherDeviceInRoom { .. } => code::OTHER_DEVICE_IN_ROOM,
            Self::CameraNotPaired => code::CAMERA_NOT_PAIRED,
            Self::CameraInUse => code::CAMERA_IN_USE,
            Self::OwnsGuilds { .. } => code::OWNS_GUILDS,
            Self::JoinRequestRequired => code::JOIN_REQUEST_REQUIRED,
            Self::RateLimited { .. } => code::RATE_LIMITED,
            Self::UploadBudget { .. } => code::UPLOAD_BUDGET,
            Self::UploadsBusy { .. } => code::UPLOADS_BUSY,
            Self::StorageFull => code::STORAGE_FULL,
            Self::Internal => code::INTERNAL,
            Self::Unknown { code, .. } => *code,
        }
    }

    /// The HTTP status code to respond with.
    #[must_use]
    pub const fn http_status(&self) -> u16 {
        match self.code() / 100 {
            status @ 400..=599 => status as u16,
            _ => 500,
        }
    }
}

impl From<LimitError> for ApiError {
    fn from(error: LimitError) -> Self {
        Self::PlanLimitReached { key: error.key }
    }
}

/// A problem with one request field.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    /// Field path, e.g. `"name"` or `"voice.maxBitrateKbps"`.
    pub field: String,
    /// What is wrong.
    pub message: String,
}

/// Flat wire representation of [`ApiError`].
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    code: u32,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retry_after_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    errors: Vec<FieldError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verification: Option<Box<EmailVerification>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    other_device: Option<crate::VoiceDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deletion_due_at: Option<crate::Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guild_ids: Option<Vec<crate::Snowflake>>,
}

impl From<ApiError> for ErrorBody {
    fn from(error: ApiError) -> Self {
        let mut body = Self {
            code: error.code(),
            message: error.to_string(),
            retry_after_ms: None,
            key: None,
            errors: Vec::new(),
            verification: None,
            other_device: None,
            deletion_due_at: None,
            guild_ids: None,
        };
        match error {
            ApiError::Validation { errors } => body.errors = errors,
            ApiError::PlanLimitReached { key } => body.key = Some(key.as_str().to_owned()),
            ApiError::EmailNotVerified { verification } => body.verification = Some(verification),
            ApiError::RateLimited { retry_after_ms }
            | ApiError::UploadBudget { retry_after_ms }
            | ApiError::UploadsBusy { retry_after_ms } => {
                body.retry_after_ms = Some(retry_after_ms);
            }
            ApiError::Unknown { message, .. } => body.message = message,
            ApiError::OtherDeviceInRoom { other_device } => body.other_device = Some(other_device),
            ApiError::AccountPendingDeletion { deletion_due_at } => {
                body.deletion_due_at = Some(deletion_due_at);
            }
            ApiError::OwnsGuilds { guild_ids } => body.guild_ids = Some(guild_ids),
            ApiError::Unauthorized
            | ApiError::Forbidden
            | ApiError::NotFound
            | ApiError::CameraNotPaired
            | ApiError::CameraInUse
            | ApiError::GuildClosed
            | ApiError::JoinRequestRequired
            | ApiError::StorageFull
            | ApiError::Internal => {}
        }
        body
    }
}

impl From<ErrorBody> for ApiError {
    fn from(body: ErrorBody) -> Self {
        match body.code {
            code::VALIDATION => Self::Validation {
                errors: body.errors,
            },
            code::UNAUTHORIZED => Self::Unauthorized,
            code::FORBIDDEN => Self::Forbidden,
            code::NOT_FOUND => Self::NotFound,
            code::CAMERA_NOT_PAIRED => Self::CameraNotPaired,
            code::CAMERA_IN_USE => Self::CameraInUse,
            code::GUILD_CLOSED => Self::GuildClosed,
            code::JOIN_REQUEST_REQUIRED => Self::JoinRequestRequired,
            code::OTHER_DEVICE_IN_ROOM => match body.other_device {
                Some(other_device) => Self::OtherDeviceInRoom { other_device },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::INTERNAL => Self::Internal,
            code::STORAGE_FULL => Self::StorageFull,
            code::UPLOAD_BUDGET => match body.retry_after_ms {
                Some(retry_after_ms) => Self::UploadBudget { retry_after_ms },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::UPLOADS_BUSY => match body.retry_after_ms {
                Some(retry_after_ms) => Self::UploadsBusy { retry_after_ms },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::PLAN_LIMIT_REACHED => match body.key.as_deref().map(str::parse) {
                Some(Ok(key)) => Self::PlanLimitReached { key },
                _ => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::EMAIL_NOT_VERIFIED => match body.verification {
                Some(verification) => Self::EmailNotVerified { verification },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::ACCOUNT_PENDING_DELETION => match body.deletion_due_at {
                Some(deletion_due_at) => Self::AccountPendingDeletion { deletion_due_at },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::OWNS_GUILDS => match body.guild_ids {
                Some(guild_ids) => Self::OwnsGuilds { guild_ids },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code::RATE_LIMITED => match body.retry_after_ms {
                Some(retry_after_ms) => Self::RateLimited { retry_after_ms },
                None => Self::Unknown {
                    code: body.code,
                    message: body.message,
                },
            },
            code => Self::Unknown {
                code,
                message: body.message,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use entitlements::LimitValue;

    use super::*;

    #[test]
    fn codes_and_statuses() {
        let cases = [
            (ApiError::validation("name", "too long"), 40_000, 400),
            (ApiError::Unauthorized, 40_100, 401),
            (ApiError::Forbidden, 40_300, 403),
            (
                ApiError::PlanLimitReached {
                    key: LimitKey::MaxMembers,
                },
                40_301,
                403,
            ),
            (ApiError::NotFound, 40_400, 404),
            (ApiError::RateLimited { retry_after_ms: 5 }, 42_900, 429),
            (ApiError::Internal, 50_000, 500),
            (
                ApiError::Unknown {
                    code: 41_800,
                    message: "teapot".into(),
                },
                41_800,
                418,
            ),
            (
                ApiError::Unknown {
                    code: 7,
                    message: "odd".into(),
                },
                7,
                500,
            ),
        ];
        for (error, code, status) in cases {
            assert_eq!(error.code(), code, "{error}");
            assert_eq!(error.http_status(), status, "{error}");
        }
    }

    #[test]
    fn email_not_verified_carries_its_verification() {
        let verification = EmailVerification {
            ticket: Some(crate::Token::new("evv_ticket")),
            email: "k***@g***.com".into(),
            expires_at: crate::Timestamp::from_unix_millis(1_000),
            resend_after_ms: 60_000,
            verified: false,
        };
        let error = ApiError::EmailNotVerified {
            verification: Box::new(verification.clone()),
        };
        assert_eq!(error.code(), 40_302);
        assert_eq!(error.http_status(), 403);
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], 40_302);
        assert_eq!(json["verification"]["email"], "k***@g***.com");
        assert_eq!(json["verification"]["ticket"], "evv_ticket");
        assert_eq!(json["verification"]["resendAfterMs"], 60_000);
        assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        // Without its verification the code is unknown, like on older clients.
        let bare: ApiError =
            serde_json::from_value(serde_json::json!({"code": 40_302, "message": "x"})).unwrap();
        assert!(matches!(bare, ApiError::Unknown { code: 40_302, .. }));
    }

    #[test]
    fn other_device_in_room_carries_the_class() {
        let error = ApiError::OtherDeviceInRoom {
            other_device: crate::VoiceDevice::Mobile,
        };
        assert_eq!((error.code(), error.http_status()), (40_921, 409));
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], 40_921);
        assert_eq!(json["otherDevice"], "mobile");
        assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        for (error, code) in [
            (ApiError::CameraNotPaired, 40_922),
            (ApiError::CameraInUse, 40_923),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, 409));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
    }

    #[test]
    fn account_deletion_errors_carry_their_fields() {
        let pending = ApiError::AccountPendingDeletion {
            deletion_due_at: crate::Timestamp::from_unix_millis(1_790_000_000_000),
        };
        assert_eq!((pending.code(), pending.http_status()), (40_303, 403));
        let json = serde_json::to_value(&pending).unwrap();
        assert_eq!(json["deletionDueAt"], 1_790_000_000_000_u64);
        assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), pending);
        let owns = ApiError::OwnsGuilds {
            guild_ids: vec![crate::Snowflake::new(7), crate::Snowflake::new(8)],
        };
        assert_eq!((owns.code(), owns.http_status()), (40_924, 409));
        let json = serde_json::to_value(&owns).unwrap();
        assert_eq!(json["guildIds"], serde_json::json!(["7", "8"]));
        assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), owns);
        // Without their fields the codes are unknown, as on older clients.
        for code in [40_303, 40_924] {
            let bare: ApiError =
                serde_json::from_value(serde_json::json!({"code": code, "message": "x"})).unwrap();
            assert!(matches!(bare, ApiError::Unknown { .. }), "{code}");
        }
    }

    #[test]
    fn guild_access_errors() {
        for (error, code, status) in [
            (ApiError::GuildClosed, 40_304, 403),
            (ApiError::JoinRequestRequired, 40_925, 409),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, status));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(json["code"], code);
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
    }

    /// ADR-130: the upload limits have stable codes and round-trip.
    #[test]
    fn upload_limit_errors() {
        for (error, code, status) in [
            (
                ApiError::UploadBudget {
                    retry_after_ms: 3_600_000,
                },
                42_901,
                429,
            ),
            (
                ApiError::UploadsBusy {
                    retry_after_ms: 1_000,
                },
                42_902,
                429,
            ),
            (ApiError::StorageFull, 50_301, 503),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, status));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(json["code"], code);
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
        let json = serde_json::to_value(ApiError::UploadBudget { retry_after_ms: 9 }).unwrap();
        assert_eq!(json["retryAfterMs"], 9);
        // Without the wait the codes are unknown, as on older clients.
        let bare: ApiError =
            serde_json::from_value(serde_json::json!({"code": 42_901, "message": "x"})).unwrap();
        assert!(matches!(bare, ApiError::Unknown { code: 42_901, .. }));
    }

    /// ADR-140: the translation errors keep their codes and statuses.
    #[test]
    fn translation_errors() {
        for (error, code, status) in [
            (ApiError::translation_not_allowed(), 40_306, 403),
            (ApiError::translation_consent_required(), 40_307, 403),
            (ApiError::translation_failed(), 42_201, 422),
            (ApiError::translation_budget(), 42_904, 429),
            (ApiError::translation_unavailable(), 50_303, 503),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, status));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(json["code"], code);
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
    }

    /// ADR-144: the GIF errors keep their codes and statuses.
    #[test]
    fn gif_errors() {
        for (error, code, status) in [
            (ApiError::gifs_unavailable(), 50_304, 503),
            (ApiError::gifs_budget(), 42_905, 429),
            (ApiError::gifs_failed(), 50_200, 502),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, status));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(json["code"], code);
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
    }

    /// ADR-136: the transcription errors keep their codes and statuses.
    #[test]
    fn transcription_errors() {
        for (error, code, status) in [
            (ApiError::transcription_unavailable(), 50_302, 503),
            (ApiError::transcription_busy(), 42_903, 429),
            (ApiError::transcription_failed(), 42_200, 422),
        ] {
            assert_eq!((error.code(), error.http_status()), (code, status));
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(json["code"], code);
            assert_eq!(serde_json::from_value::<ApiError>(json).unwrap(), error);
        }
    }

    #[test]
    fn limit_error_converts_to_plan_limit_reached() {
        let error = LimitError {
            key: LimitKey::MaxBots,
            limit: LimitValue::Number(0),
            requested: LimitValue::Number(1),
        };
        assert_eq!(
            ApiError::from(error),
            ApiError::PlanLimitReached {
                key: LimitKey::MaxBots
            }
        );
    }
}
