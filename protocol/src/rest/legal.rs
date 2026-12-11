//! The legal texts a new account accepts (architecture.md §11.7), in one
//! place for the server and every client.
//!
//! Registration sends the versions the person accepted
//! ([`RegisterRequest::terms_version`](super::RegisterRequest::terms_version)
//! and [`privacy_version`](super::RegisterRequest::privacy_version)); the
//! server refuses any other version, so bumping a constant here makes older
//! clients ask for an update. Asking existing accounts again after a bump
//! is later work.
//!
//! 2026-10-28: all three texts revised (clarifications that match what the
//! service already does; architecture.md §14 "28 Ekim revizyonu"), so
//! accounts that accepted `2026-10-25` are not asked again.
//!
//! 2026-10-29: the terms and the privacy policy revised for account
//! deletion, reports and the two-year retention of deleted content
//! (architecture.md §14 "29 Ekim revizyonu", ADR-091). The Açık Rıza Metni
//! did not change, so [`CONSENT_VERSION`] stays `2026-10-28` (the Android app
//! compares its stored push consent with it).
//!
//! 2026-10-30: the privacy policy and the Açık Rıza Metni revised for the
//! password reset (ADR-103) and the in-app e-mail consent switch (ADR-104);
//! the recipients, data and purposes did not widen, so nobody is asked
//! again (architecture.md §14 "30 Ekim revizyonu"). The push part of the
//! Açık Rıza Metni did not change, so [`PUSH_CONSENT_VERSION`] stays
//! `2026-10-28` and the Android app does not ask for the push consent again.
//!
//! 2026-11-14: the terms and the privacy policy revised for direct (P2P)
//! screen shares (ADR-150, architecture.md §14 "14 Kasım revizyonu"): an
//! optional mode, chosen per share, in which the sharer and the viewer
//! learn each other's IP address; voice, cameras and server shares are
//! unchanged. A new feature that takes no right away (Kullanım Koşulları
//! §16.3), so nobody is asked again and the released apps, which send
//! `2026-10-29` and `2026-10-30`, keep signing up. The Açık Rıza Metni did
//! not change: [`CONSENT_VERSION`] and [`PUSH_CONSENT_VERSION`] stay.
//!
//! 2026-11-14.2: the second revision of that day. The live host moved to
//! Germany (netcup, Nürnberg; ADR-155) and downloads come from Cloudflare R2,
//! so the privacy policy and the Açık Rıza Metni no longer say the
//! infrastructure is in Türkiye (architecture.md §14 "14 Kasım revizyonu
//! (2)"). A suffix after the date keeps one version per revision and sorts
//! after `2026-11-14`. Facts only: the terms did not change and stay
//! `2026-11-14`; the consent's scope did not change, nor its push part
//! ([`PUSH_CONSENT_VERSION`]); nobody is asked again, and the apps that send
//! `2026-11-14` keep signing up. The legal basis of the transfer to Germany
//! is open (a lawyer's question; the texts carry a placeholder).
//!
//! 2026-11-15: the terms and the privacy policy revised for direct (P2P)
//! voice per channel (ADR-159, architecture.md §14 "15 Kasım revizyonu"): in
//! a voice channel whose connection path is direct, everyone in the room
//! learns everyone else's IP address, the audio does not pass through our
//! servers and a server mute or deafen is applied by the apps. A new feature
//! that takes no right away (Kullanım Koşulları §16.3), so nobody is asked
//! again: the 0.9.10 apps (`2026-11-14` for both texts) and builds since
//! the second revision of 2026-11-14 (`2026-11-14.2` for the privacy policy)
//! keep signing up. The Açık Rıza Metni did not change: [`CONSENT_VERSION`]
//! stays `2026-11-14.2` and [`PUSH_CONSENT_VERSION`] stays.

/// Earlier versions the server still takes at registration, recording the
/// current one: the 0.8.0 apps went out with `2026-10-25` hours before the
/// 28 Ekim revision, the 0.8.x apps with `2026-10-28`, the apps up to
/// 0.9.8 with `2026-10-29` (terms) and `2026-10-30` (privacy), the 0.9.9
/// and 0.9.10 apps with `2026-11-14` (both) and builds after the second
/// revision of that day with `2026-11-14.2` (privacy), and every client only links
/// to the live pages, so the person read the current text either way. A
/// version belongs here only when its successor added no obligation for the
/// person (architecture.md §14).
pub const STILL_ACCEPTED: &[&str] = &[
    "2026-10-25",
    "2026-10-28",
    "2026-10-29",
    "2026-10-30",
    "2026-11-14",
    "2026-11-14.2",
];

/// Version of the Kullanım Koşulları (terms of use).
pub const TERMS_VERSION: &str = "2026-11-15";

/// Version of the Gizlilik Politikası ve KVKK Aydınlatma Metni (privacy
/// policy and the KVKK information notice).
pub const PRIVACY_VERSION: &str = "2026-11-15";

/// Version of the Açık Rıza Metni (the explicit consent to transferring the
/// e-mail address to Resend, US). The server records it with the consent.
pub const CONSENT_VERSION: &str = "2026-11-14.2";

/// The version of the Açık Rıza Metni whose push part (Android
/// notifications, Google Firebase) the apps ask for and register with
/// (ADR-087). It moves only when that part changes, so a revision of the
/// e-mail part does not ask everyone for the push consent again.
pub const PUSH_CONSENT_VERSION: &str = "2026-10-28";

/// The version of the consent to automatic translation (ADR-140): the
/// text of a message the person asks to translate goes to an AI provider
/// abroad (Anthropic or DeepSeek, as configured). Given once in the app
/// (`PUT /v1/users/@me/translation-consent`) and recorded with the time.
/// TODO-legal: the owner finalises the wording of this part of the Açık
/// Rıza Metni; bump this when it changes.
pub const TRANSLATION_CONSENT_VERSION: &str = "2026-11-09";

/// Where the terms of use are published.
pub const TERMS_URL: &str = "https://evre.chat/kosullar/";

/// Where the privacy policy is published.
pub const PRIVACY_URL: &str = "https://evre.chat/gizlilik/";

/// Where the Açık Rıza Metni (the explicit consent to transferring the
/// e-mail address to Resend, US) is published.
pub const CONSENT_URL: &str = "https://evre.chat/acik-riza/";
