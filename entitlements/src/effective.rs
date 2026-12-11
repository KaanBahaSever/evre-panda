//! Effective entitlements of a person or a guild and the checks that
//! enforce them.

use crate::OPUS_MAX_BITRATE_KBPS;
use crate::limit::{Limit, LimitError, LimitKey, LimitValue};
use crate::overrides::{AddOn, AddOns, Overrides};
use crate::plan::PlanId;
use crate::stream::{StreamLimit, StreamQuality, StreamResolution};
use crate::tier::TierId;

/// The limits that apply to one person or one guild (ADR-142, ADR-146).
///
/// A person's are built with [`Entitlements::for_tier`], a guild's with
/// [`Entitlements::for_guild`]; both are enforced with the `check_*`
/// methods. Fields marked "personal" follow the person who acts (their
/// plan); the others are a guild's and come from the standard community
/// and the operator's exceptions for that guild, never from anyone's plan.
/// In a person's value the guild fields are the standard community's, in a
/// guild's the personal fields are the free plan's; neither is read. Count
/// checks take the total *after* the operation, e.g. `current + 1` for a
/// join.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entitlements {
    /// Members in the guild.
    pub max_members: Limit,
    /// Users connected to voice in the guild at the same time.
    pub max_concurrent_voice: Limit,
    /// Highest voice track bitrate a channel may be set to (kbit/s).
    pub max_voice_bitrate_kbps: u32,
    /// Highest music bitrate for bots (kbit/s); 0 when bots are not allowed.
    pub max_music_bitrate_kbps: u32,
    /// Customer-run bots in the guild.
    pub max_bots: Limit,
    /// Personal: highest screen share qualities of the streamer.
    pub max_stream: StreamLimit,
    /// Screen shares running in the guild at the same time.
    pub max_concurrent_streams: Limit,
    /// Personal: viewers of one of the person's screen shares at the same
    /// time.
    pub max_stream_viewers: Limit,
    /// Personal: size of a single uploaded file (bytes).
    pub max_file_size_bytes: Limit,
    /// Personal: total stored attachment bytes of the uploader.
    pub storage_quota_bytes: Limit,
    /// Custom emoji in the guild.
    pub custom_emoji_slots: Limit,
    /// How far back (days) the owner can see the audit log.
    pub audit_log_retention_days: Limit,
    /// Whether the guild may set a vanity invite.
    pub vanity_invite: bool,
    /// Whether the guild may have a banner (cover image, ADR-118). Without
    /// it the clients show the theme colour; a stored banner is kept but
    /// not shown until the plan allows it again.
    pub guild_banner: bool,
    /// Personal: whether the person may have messages translated
    /// automatically (ADR-140), with Dolunay.
    pub translation: bool,
    /// Personal: highest quality of a camera's video (ADR-076); `720p30`
    /// on every plan for now.
    pub max_camera: StreamQuality,
    /// Personal: whether the person may share HD image originals
    /// (ADR-127), with Dolunay.
    pub hd_media: bool,
    /// Personal: whether the person may set a profile banner, with
    /// Dolunay. A stored banner is kept either way.
    pub profile_banner: bool,
    /// Personal: whether the person may set a per-server avatar and banner
    /// (ADR-131), with Dolunay. Per-server nicknames are free.
    pub guild_profile: bool,
    /// Personal: whether the person may set their own tag in a guild
    /// (ADR-147), on every plan by default so the operator can lock it to
    /// Dolunay from the panel without a release.
    pub member_tag: bool,
    /// Personal: whether the person may use a guild's custom emoji outside
    /// that guild (other guilds, DMs; ADR-148), like Discord Nitro: with
    /// Dolunay. Every member uses their guild's own emoji there for free.
    pub external_emoji: bool,
    /// Personal: whether the person may share a screen through the server
    /// (the SFU, ADR-150), with Dolunay. Everyone may share directly (P2P),
    /// which no plan limits; `max_stream` and `max_stream_viewers` apply to
    /// server shares only.
    pub server_stream: bool,
    /// Personal: guilds the person may own.
    pub max_owned_guilds: Limit,
    /// Whether the guild's tag may be styled beyond its text and one colour
    /// (ADR-143); on in the standard community (ADR-146).
    pub tag_styling: bool,
    /// Personal: whether the person may pick a decorative background pattern
    /// on their member-list row (ADR-182), with Dolunay.
    pub card_pattern: bool,
}

impl Entitlements {
    /// The standard community's code defaults (ADR-146): every guild's
    /// limits unless the operator set an exception for it. They are safety
    /// margins against abuse, not product limits; the voice bitrate is the
    /// Opus maximum. The personal fields are the free plan's and unused.
    #[must_use]
    pub fn standard_community() -> Self {
        Self {
            max_members: Limit::Max(5_000),
            max_concurrent_voice: Limit::Max(250),
            max_voice_bitrate_kbps: OPUS_MAX_BITRATE_KBPS,
            max_music_bitrate_kbps: 256,
            max_bots: Limit::Max(10),
            max_concurrent_streams: Limit::Max(10),
            custom_emoji_slots: Limit::Max(100),
            audit_log_retention_days: Limit::Max(90),
            // Kept for the community levels of later (Destek).
            vanity_invite: false,
            guild_banner: false,
            tag_styling: true,
            // Unused for a guild: the free plan's.
            max_stream: StreamLimit::new(StreamQuality::new(StreamResolution::P720, 30)),
            max_stream_viewers: Limit::Max(5),
            max_file_size_bytes: Limit::Max(25 * crate::MIB),
            storage_quota_bytes: Limit::Max(crate::GIB),
            translation: false,
            max_camera: StreamQuality::new(StreamResolution::P720, 30),
            hd_media: false,
            profile_banner: false,
            guild_profile: false,
            member_tag: true,
            external_emoji: false,
            server_stream: false,
            max_owned_guilds: Limit::Max(10),
            card_pattern: false,
        }
    }

    /// A person's effective entitlements (ADR-142): the plan's code
    /// defaults, then the operator's values for the plan (`tier_row`, the
    /// `tiers` table), then the person's own exceptions (`personal`). Only
    /// the personal keys of either are read.
    #[must_use]
    pub fn for_tier(tier: TierId, tier_row: &Overrides, personal: &Overrides) -> Self {
        tier.entitlements()
            .with_overrides(&tier_row.only(true))
            .with_overrides(&personal.only(true))
    }

    /// A guild's effective entitlements (ADR-146): the standard
    /// community's code defaults, then the operator's standard row
    /// (`standard`), then the operator's exceptions for this guild
    /// (`exceptions`). Only the guild keys of either are read; no person's
    /// plan is involved.
    #[must_use]
    pub fn for_guild(standard: &Overrides, exceptions: &Overrides) -> Self {
        Self::standard_community()
            .with_overrides(&standard.only(false))
            .with_overrides(&exceptions.only(false))
    }

    /// The personal keys as a full set ([`Overrides`] with every personal
    /// field set): a plan's limits on the wire and in the `tiers` table.
    #[must_use]
    pub fn personal_limits(&self) -> Overrides {
        self.to_overrides().only(true)
    }

    /// The guild keys as a full set: a guild's limits on the wire and the
    /// standard community's row.
    #[must_use]
    pub fn community_limits(&self) -> Overrides {
        self.to_overrides().only(false)
    }

    /// Effective entitlements: plan base values, then `overrides` (which
    /// replace values), then `add_ons` (which add on top).
    #[must_use]
    pub fn resolve(plan: PlanId, overrides: &Overrides, add_ons: &AddOns) -> Self {
        plan.entitlements()
            .with_overrides(overrides)
            .with_add_ons(add_ons)
    }

    /// Replaces every value that `overrides` sets.
    #[must_use]
    pub fn with_overrides(mut self, overrides: &Overrides) -> Self {
        fn set<T: Clone>(target: &mut T, value: Option<&T>) {
            if let Some(value) = value {
                *target = value.clone();
            }
        }

        set(&mut self.max_members, overrides.max_members.as_ref());
        set(
            &mut self.max_concurrent_voice,
            overrides.max_concurrent_voice.as_ref(),
        );
        set(
            &mut self.max_voice_bitrate_kbps,
            overrides.max_voice_bitrate_kbps.as_ref(),
        );
        set(
            &mut self.max_music_bitrate_kbps,
            overrides.max_music_bitrate_kbps.as_ref(),
        );
        set(&mut self.max_bots, overrides.max_bots.as_ref());
        set(&mut self.max_stream, overrides.max_stream.as_ref());
        set(
            &mut self.max_concurrent_streams,
            overrides.max_concurrent_streams.as_ref(),
        );
        set(
            &mut self.max_file_size_bytes,
            overrides.max_file_size_bytes.as_ref(),
        );
        set(
            &mut self.storage_quota_bytes,
            overrides.storage_quota_bytes.as_ref(),
        );
        set(
            &mut self.custom_emoji_slots,
            overrides.custom_emoji_slots.as_ref(),
        );
        set(
            &mut self.audit_log_retention_days,
            overrides.audit_log_retention_days.as_ref(),
        );
        set(&mut self.vanity_invite, overrides.vanity_invite.as_ref());
        set(&mut self.guild_banner, overrides.guild_banner.as_ref());
        set(&mut self.translation, overrides.translation.as_ref());
        set(&mut self.max_camera, overrides.max_camera.as_ref());
        set(
            &mut self.max_stream_viewers,
            overrides.max_stream_viewers.as_ref(),
        );
        set(&mut self.hd_media, overrides.hd_media.as_ref());
        set(&mut self.profile_banner, overrides.profile_banner.as_ref());
        set(&mut self.guild_profile, overrides.guild_profile.as_ref());
        set(&mut self.member_tag, overrides.member_tag.as_ref());
        set(&mut self.external_emoji, overrides.external_emoji.as_ref());
        set(&mut self.server_stream, overrides.server_stream.as_ref());
        set(
            &mut self.max_owned_guilds,
            overrides.max_owned_guilds.as_ref(),
        );
        set(&mut self.tag_styling, overrides.tag_styling.as_ref());
        set(&mut self.card_pattern, overrides.card_pattern.as_ref());
        self
    }

    /// The value of a switch key, `None` for keys that are not switches.
    #[must_use]
    pub const fn flag(&self, key: LimitKey) -> Option<bool> {
        Some(match key {
            LimitKey::VanityInvite => self.vanity_invite,
            LimitKey::GuildBanner => self.guild_banner,
            LimitKey::Translation => self.translation,
            LimitKey::HdMedia => self.hd_media,
            LimitKey::ProfileBanner => self.profile_banner,
            LimitKey::GuildProfile => self.guild_profile,
            LimitKey::MemberTag => self.member_tag,
            LimitKey::ExternalEmoji => self.external_emoji,
            LimitKey::ServerStream => self.server_stream,
            LimitKey::TagStyling => self.tag_styling,
            LimitKey::CardPattern => self.card_pattern,
            _ => return None,
        })
    }

    /// Checks the number of guilds the person owns after creating one.
    pub fn check_owned_guilds(&self, total: u64) -> Result<(), LimitError> {
        self.max_owned_guilds.check(LimitKey::MaxOwnedGuilds, total)
    }

    /// Checks the number of viewers of one stream after one more joins.
    pub fn check_stream_viewers(&self, total: u64) -> Result<(), LimitError> {
        self.max_stream_viewers
            .check(LimitKey::MaxStreamViewers, total)
    }

    /// Checks a switch key (`vanity_invite`, `hd_media`, …).
    pub fn check_flag(&self, key: LimitKey) -> Result<(), LimitError> {
        check_flag(key, self.flag(key).unwrap_or(false))
    }

    /// Adds purchased add-on packs. Unlimited values stay unlimited.
    #[must_use]
    pub fn with_add_ons(mut self, add_ons: &AddOns) -> Self {
        self.max_concurrent_voice = self
            .max_concurrent_voice
            .saturating_add(add_ons.total(AddOn::VoiceSlots));
        self.storage_quota_bytes = self
            .storage_quota_bytes
            .saturating_add(add_ons.total(AddOn::Storage));
        self.max_concurrent_streams = self
            .max_concurrent_streams
            .saturating_add(add_ons.total(AddOn::ConcurrentStream));
        self
    }

    /// Checks the member count after a join.
    pub fn check_member_count(&self, total: u64) -> Result<(), LimitError> {
        self.max_members.check(LimitKey::MaxMembers, total)
    }

    /// Checks the number of users in voice (guild-wide) after a join.
    pub fn check_concurrent_voice(&self, total: u64) -> Result<(), LimitError> {
        self.max_concurrent_voice
            .check(LimitKey::MaxConcurrentVoice, total)
    }

    /// Checks a voice bitrate (channel setting or track grant).
    pub fn check_voice_bitrate(&self, kbps: u32) -> Result<(), LimitError> {
        check_bitrate(
            LimitKey::MaxVoiceBitrateKbps,
            self.max_voice_bitrate_kbps,
            kbps,
        )
    }

    /// Checks a bot music bitrate.
    pub fn check_music_bitrate(&self, kbps: u32) -> Result<(), LimitError> {
        check_bitrate(
            LimitKey::MaxMusicBitrateKbps,
            self.max_music_bitrate_kbps,
            kbps,
        )
    }

    /// Checks the number of bots after adding one.
    pub fn check_bot_count(&self, total: u64) -> Result<(), LimitError> {
        self.max_bots.check(LimitKey::MaxBots, total)
    }

    /// Checks a stream permit request: quality first, then the number of
    /// concurrent streams in the guild including the new one.
    pub fn check_stream(
        &self,
        resolution: StreamResolution,
        fps: u32,
        concurrent_total: u64,
    ) -> Result<(), LimitError> {
        self.max_stream.check(resolution, fps)?;
        self.max_concurrent_streams
            .check(LimitKey::MaxConcurrentStreams, concurrent_total)
    }

    /// Checks the size of a single file (bytes).
    pub fn check_file_size(&self, bytes: u64) -> Result<(), LimitError> {
        self.max_file_size_bytes
            .check(LimitKey::MaxFileSizeBytes, bytes)
    }

    /// Checks whether `additional_bytes` fit next to `used_bytes` of storage.
    pub fn check_storage(&self, used_bytes: u64, additional_bytes: u64) -> Result<(), LimitError> {
        self.storage_quota_bytes.check(
            LimitKey::StorageQuotaBytes,
            used_bytes.saturating_add(additional_bytes),
        )
    }

    /// Checks the number of custom emoji after adding one.
    pub fn check_custom_emoji_count(&self, total: u64) -> Result<(), LimitError> {
        self.custom_emoji_slots
            .check(LimitKey::CustomEmojiSlots, total)
    }

    /// Checks whether an audit log entry `age_days` old is visible to the owner.
    pub fn check_audit_log_age(&self, age_days: u64) -> Result<(), LimitError> {
        self.audit_log_retention_days
            .check(LimitKey::AuditLogRetentionDays, age_days)
    }

    /// The camera companion's quality cap as its wire name, e.g. `"720p30"`
    /// (`max_camera_resolution`, ADR-076).
    #[must_use]
    pub fn camera_resolution(&self) -> String {
        format!("{}{}", self.max_camera.resolution, self.max_camera.fps)
    }

    /// Checks whether the guild may set a vanity invite.
    pub fn check_vanity_invite(&self) -> Result<(), LimitError> {
        check_flag(LimitKey::VanityInvite, self.vanity_invite)
    }

    /// Checks whether the guild may set a banner (ADR-118).
    pub fn check_guild_banner(&self) -> Result<(), LimitError> {
        check_flag(LimitKey::GuildBanner, self.guild_banner)
    }

    /// Checks whether the guild's messages may be translated (ADR-140).
    pub fn check_translation(&self) -> Result<(), LimitError> {
        check_flag(LimitKey::Translation, self.translation)
    }
}

fn check_flag(key: LimitKey, enabled: bool) -> Result<(), LimitError> {
    if enabled {
        Ok(())
    } else {
        Err(LimitError {
            key,
            limit: LimitValue::Flag(false),
            requested: LimitValue::Flag(true),
        })
    }
}

fn check_bitrate(key: LimitKey, max_kbps: u32, kbps: u32) -> Result<(), LimitError> {
    Limit::Max(u64::from(max_kbps)).check(key, u64::from(kbps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::StreamQuality;
    use crate::{GIB, MIB, OPUS_MAX_BITRATE_KBPS};
    use StreamResolution::*;

    fn err(key: LimitKey, limit: u64, requested: u64) -> Result<(), LimitError> {
        Err(LimitError {
            key,
            limit: LimitValue::Number(limit),
            requested: LimitValue::Number(requested),
        })
    }

    /// Asserts that a `Limit::Max(max)` check passes at `max` and fails at
    /// `max + 1`, or that an unlimited check passes for `u64::MAX`.
    fn assert_boundary(limit: Limit, key: LimitKey, check: impl Fn(u64) -> Result<(), LimitError>) {
        match limit {
            Limit::Max(max) => {
                assert_eq!(check(max), Ok(()), "{key} at limit {max}");
                assert_eq!(check(max + 1), err(key, max, max + 1), "{key} above {max}");
            }
            Limit::Unlimited => assert_eq!(check(u64::MAX), Ok(()), "{key} unlimited"),
        }
    }

    /// One row of the tier table (§12.2, defaults of 2026-11-11), by the
    /// plan of before ADR-142 with the same row.
    struct Row {
        plan: PlanId,
        members: Limit,
        voice: Limit,
        voice_kbps: u32,
        bots: Limit,
        music_kbps: u32,
        stream: StreamLimit,
        streams: Limit,
        file: Limit,
        storage: Limit,
        emoji: Limit,
        audit_days: Limit,
        vanity: bool,
        banner: bool,
    }

    fn table() -> Vec<Row> {
        use Limit::{Max, Unlimited};
        let q = StreamQuality::new;
        vec![
            Row {
                plan: PlanId::Free,
                members: Max(25),
                voice: Max(10),
                voice_kbps: 64,
                bots: Max(0),
                music_kbps: 0,
                stream: StreamLimit::new(q(P720, 30)),
                streams: Max(1),
                file: Max(8 * MIB),
                storage: Max(250 * MIB),
                emoji: Max(10),
                audit_days: Max(7),
                vanity: false,
                banner: false,
            },
            Row {
                plan: PlanId::Standard,
                members: Max(150),
                voice: Max(25),
                voice_kbps: 96,
                bots: Max(3),
                music_kbps: 192,
                stream: StreamLimit::new(q(P1080, 60)),
                streams: Max(2),
                file: Max(25 * MIB),
                storage: Max(GIB),
                emoji: Max(50),
                audit_days: Max(30),
                vanity: false,
                banner: false,
            },
            Row {
                plan: PlanId::Pro,
                members: Max(500),
                voice: Max(75),
                voice_kbps: 128,
                bots: Max(10),
                music_kbps: 256,
                stream: StreamLimit::new(q(P1440, 60)),
                streams: Max(5),
                file: Max(50 * MIB),
                storage: Max(3 * GIB),
                emoji: Max(150),
                audit_days: Max(90),
                vanity: true,
                banner: true,
            },
            Row {
                plan: PlanId::Community,
                members: Max(2_000),
                voice: Max(200),
                voice_kbps: 256,
                bots: Max(25),
                music_kbps: 256,
                stream: StreamLimit::new(q(P1440, 60)),
                streams: Max(10),
                file: Max(100 * MIB),
                storage: Max(10 * GIB),
                emoji: Max(300),
                audit_days: Max(365),
                vanity: true,
                banner: true,
            },
            Row {
                plan: PlanId::Internal,
                members: Unlimited,
                voice: Unlimited,
                voice_kbps: OPUS_MAX_BITRATE_KBPS,
                bots: Unlimited,
                music_kbps: OPUS_MAX_BITRATE_KBPS,
                stream: StreamLimit::new(q(Source, 60)),
                streams: Unlimited,
                file: Max(10 * GIB),
                storage: Unlimited,
                emoji: Unlimited,
                audit_days: Unlimited,
                vanity: true,
                banner: true,
            },
        ]
    }

    #[test]
    fn plans_match_the_architecture_table() {
        for row in table() {
            let e = row.plan.entitlements();
            let name = row.plan;
            assert_eq!(e.max_members, row.members, "{name} members");
            assert_eq!(e.max_concurrent_voice, row.voice, "{name} voice");
            assert_eq!(
                e.max_voice_bitrate_kbps, row.voice_kbps,
                "{name} voice kbps"
            );
            assert_eq!(e.max_bots, row.bots, "{name} bots");
            assert_eq!(e.max_music_bitrate_kbps, row.music_kbps, "{name} music");
            assert_eq!(e.max_stream, row.stream, "{name} stream");
            assert_eq!(e.max_concurrent_streams, row.streams, "{name} streams");
            assert_eq!(e.max_file_size_bytes, row.file, "{name} file size");
            assert_eq!(e.storage_quota_bytes, row.storage, "{name} storage");
            assert_eq!(e.custom_emoji_slots, row.emoji, "{name} emoji");
            assert_eq!(e.audit_log_retention_days, row.audit_days, "{name} audit");
            assert_eq!(e.vanity_invite, row.vanity, "{name} vanity");
            assert_eq!(e.guild_banner, row.banner, "{name} banner");
        }
    }

    #[test]
    fn count_checks_enforce_every_plan_boundary() {
        for row in table() {
            let e = row.plan.entitlements();
            assert_boundary(row.members, LimitKey::MaxMembers, |n| {
                e.check_member_count(n)
            });
            assert_boundary(row.voice, LimitKey::MaxConcurrentVoice, |n| {
                e.check_concurrent_voice(n)
            });
            assert_boundary(row.bots, LimitKey::MaxBots, |n| e.check_bot_count(n));
            assert_boundary(row.file, LimitKey::MaxFileSizeBytes, |n| {
                e.check_file_size(n)
            });
            assert_boundary(row.storage, LimitKey::StorageQuotaBytes, |n| {
                e.check_storage(0, n)
            });
            assert_boundary(row.emoji, LimitKey::CustomEmojiSlots, |n| {
                e.check_custom_emoji_count(n)
            });
            assert_boundary(row.audit_days, LimitKey::AuditLogRetentionDays, |n| {
                e.check_audit_log_age(n)
            });
            assert_boundary(row.streams, LimitKey::MaxConcurrentStreams, |n| {
                e.check_stream(P720, 30, n)
            });
        }
    }

    #[test]
    fn bitrate_checks_enforce_every_plan_boundary() {
        for row in table() {
            let e = row.plan.entitlements();
            let voice = row.voice_kbps;
            assert_eq!(e.check_voice_bitrate(voice), Ok(()));
            assert_eq!(
                e.check_voice_bitrate(voice + 1),
                err(
                    LimitKey::MaxVoiceBitrateKbps,
                    voice.into(),
                    (voice + 1).into()
                )
            );
            let music = row.music_kbps;
            assert_eq!(e.check_music_bitrate(music), Ok(()));
            assert_eq!(
                e.check_music_bitrate(music + 1),
                err(
                    LimitKey::MaxMusicBitrateKbps,
                    music.into(),
                    (music + 1).into()
                )
            );
        }
    }

    #[test]
    fn free_plan_has_no_bots() {
        let free = PlanId::Free.entitlements();
        assert_eq!(free.check_bot_count(0), Ok(()));
        assert_eq!(free.check_bot_count(1), err(LimitKey::MaxBots, 0, 1));
        assert!(free.check_music_bitrate(1).is_err());
    }

    #[test]
    fn stream_checks_per_plan() {
        use LimitKey::{MaxStreamFps, MaxStreamResolution};
        // (plan, resolution, fps, expected failing key)
        let cases = [
            (PlanId::Free, P720, 30, None),
            (PlanId::Free, P720, 15, None),
            (PlanId::Free, P720, 60, Some(MaxStreamFps)),
            (PlanId::Free, P1080, 30, Some(MaxStreamResolution)),
            (PlanId::Standard, P1080, 60, None),
            (PlanId::Standard, P1440, 30, Some(MaxStreamResolution)),
            (PlanId::Pro, P1440, 60, None),
            (PlanId::Pro, P2160, 30, Some(MaxStreamResolution)),
            (PlanId::Community, P1440, 60, None),
            (PlanId::Community, P2160, 30, Some(MaxStreamResolution)),
            (PlanId::Community, Source, 30, Some(MaxStreamResolution)),
            (PlanId::Internal, P2160, 60, None),
            (PlanId::Internal, Source, 60, None),
            (PlanId::Internal, Source, 120, Some(MaxStreamFps)),
        ];
        for (plan, resolution, fps, expected) in cases {
            let result = plan.entitlements().check_stream(resolution, fps, 1);
            assert_eq!(
                result.err().map(|e| e.key),
                expected,
                "{plan} {resolution}@{fps}"
            );
        }
    }

    #[test]
    fn stream_quality_is_checked_before_concurrency() {
        let free = PlanId::Free.entitlements();
        let error = free.check_stream(P1080, 30, 99).unwrap_err();
        assert_eq!(error.key, LimitKey::MaxStreamResolution);
        assert_eq!(
            free.check_stream(P720, 30, 2),
            err(LimitKey::MaxConcurrentStreams, 1, 2)
        );
    }

    #[test]
    fn storage_check_adds_used_and_additional_without_overflow() {
        let free = PlanId::Free.entitlements();
        assert_eq!(free.check_storage(200 * MIB, 50 * MIB), Ok(()));
        assert_eq!(
            free.check_storage(200 * MIB, 50 * MIB + 1),
            err(LimitKey::StorageQuotaBytes, 250 * MIB, 250 * MIB + 1)
        );
        assert_eq!(
            free.check_storage(u64::MAX, u64::MAX),
            err(LimitKey::StorageQuotaBytes, 250 * MIB, u64::MAX)
        );
        let internal = PlanId::Internal.entitlements();
        assert_eq!(internal.check_storage(u64::MAX, u64::MAX), Ok(()));
    }

    #[test]
    fn vanity_invite_check() {
        for row in table() {
            let result = row.plan.entitlements().check_vanity_invite();
            assert_eq!(result.is_ok(), row.vanity, "{}", row.plan);
        }
        assert_eq!(
            PlanId::Standard.entitlements().check_vanity_invite(),
            Err(LimitError {
                key: LimitKey::VanityInvite,
                limit: LimitValue::Flag(false),
                requested: LimitValue::Flag(true),
            })
        );
    }

    #[test]
    fn guild_banner_only_on_pro_and_above() {
        for row in table() {
            let result = row.plan.entitlements().check_guild_banner();
            assert_eq!(result.is_ok(), row.banner, "{}", row.plan);
        }
        for plan in [PlanId::Free, PlanId::Standard] {
            assert_eq!(
                plan.entitlements().check_guild_banner(),
                Err(LimitError {
                    key: LimitKey::GuildBanner,
                    limit: LimitValue::Flag(false),
                    requested: LimitValue::Flag(true),
                }),
                "{plan}"
            );
        }
    }

    #[test]
    fn overrides_switch_the_guild_banner() {
        let on = Overrides {
            guild_banner: Some(true),
            ..Overrides::default()
        };
        let standard = Entitlements::resolve(PlanId::Standard, &on, &AddOns::default());
        assert_eq!(standard.check_guild_banner(), Ok(()));
        let off = Overrides {
            guild_banner: Some(false),
            ..Overrides::default()
        };
        let pro = Entitlements::resolve(PlanId::Pro, &off, &AddOns::default());
        assert!(pro.check_guild_banner().is_err());
        // Add-ons never change it.
        let add_ons = AddOns {
            storage_packs: 3,
            ..AddOns::default()
        };
        let free = Entitlements::resolve(PlanId::Free, &Overrides::default(), &add_ons);
        assert!(!free.guild_banner);
    }

    #[test]
    fn empty_overrides_and_add_ons_keep_plan_values() {
        for plan in PlanId::ALL {
            assert_eq!(
                Entitlements::resolve(plan, &Overrides::default(), &AddOns::default()),
                plan.entitlements()
            );
        }
    }

    #[test]
    fn overrides_replace_only_the_values_they_set() {
        let overrides = Overrides {
            max_members: Some(Limit::Max(50)),
            max_bots: Some(Limit::Unlimited),
            max_voice_bitrate_kbps: Some(128),
            vanity_invite: Some(true),
            max_stream: Some(StreamLimit::new(StreamQuality::new(P1080, 60))),
            ..Overrides::default()
        };
        let e = Entitlements::resolve(PlanId::Free, &overrides, &AddOns::default());
        let free = PlanId::Free.entitlements();

        assert_eq!(e.max_members, Limit::Max(50));
        assert_eq!(e.max_bots, Limit::Unlimited);
        assert_eq!(e.max_voice_bitrate_kbps, 128);
        assert!(e.vanity_invite);
        assert_eq!(e.check_stream(P1080, 60, 1), Ok(()));
        // Untouched values come from the plan.
        assert_eq!(e.max_concurrent_voice, free.max_concurrent_voice);
        assert_eq!(e.storage_quota_bytes, free.storage_quota_bytes);
        assert_eq!(e.max_file_size_bytes, free.max_file_size_bytes);
        assert_eq!(e.audit_log_retention_days, free.audit_log_retention_days);
    }

    #[test]
    fn overrides_can_lower_limits() {
        let overrides = Overrides {
            max_file_size_bytes: Some(Limit::Max(MIB)),
            max_concurrent_streams: Some(Limit::Max(0)),
            vanity_invite: Some(false),
            ..Overrides::default()
        };
        let e = Entitlements::resolve(PlanId::Internal, &overrides, &AddOns::default());
        assert_eq!(
            e.check_file_size(MIB + 1),
            err(LimitKey::MaxFileSizeBytes, MIB, MIB + 1)
        );
        assert_eq!(
            e.check_stream(P720, 30, 1),
            err(LimitKey::MaxConcurrentStreams, 0, 1)
        );
        assert!(e.check_vanity_invite().is_err());
        // Everything else is still unlimited.
        assert_eq!(e.check_member_count(u64::MAX), Ok(()));
    }

    #[test]
    fn add_ons_stack_on_plan_values() {
        let add_ons = AddOns {
            voice_slot_packs: 2,
            storage_packs: 1,
            stream_packs: 3,
        };
        let e = Entitlements::resolve(PlanId::Standard, &Overrides::default(), &add_ons);
        assert_eq!(e.max_concurrent_voice, Limit::Max(25 + 20));
        assert_eq!(e.storage_quota_bytes, Limit::Max(GIB + 10 * GIB));
        assert_eq!(e.max_concurrent_streams, Limit::Max(2 + 3));
        assert_eq!(e.check_concurrent_voice(45), Ok(()));
        assert!(e.check_concurrent_voice(46).is_err());
        assert_eq!(e.check_stream(P1080, 60, 5), Ok(()));
        assert!(e.check_stream(P1080, 60, 6).is_err());
        // Add-ons do not touch unrelated limits.
        assert_eq!(e.max_members, Limit::Max(150));
    }

    #[test]
    fn add_ons_stack_on_top_of_overrides() {
        let overrides = Overrides {
            max_concurrent_voice: Some(Limit::Max(50)),
            ..Overrides::default()
        };
        let add_ons = AddOns {
            voice_slot_packs: 1,
            ..AddOns::default()
        };
        let e = Entitlements::resolve(PlanId::Pro, &overrides, &add_ons);
        assert_eq!(e.max_concurrent_voice, Limit::Max(60));
    }

    #[test]
    fn add_ons_keep_unlimited_and_saturate() {
        let add_ons = AddOns {
            voice_slot_packs: u32::MAX,
            storage_packs: u32::MAX,
            stream_packs: u32::MAX,
        };
        let internal = Entitlements::resolve(PlanId::Internal, &Overrides::default(), &add_ons);
        assert_eq!(internal.max_concurrent_voice, Limit::Unlimited);
        assert_eq!(internal.storage_quota_bytes, Limit::Unlimited);
        assert_eq!(internal.max_concurrent_streams, Limit::Unlimited);

        let overrides = Overrides {
            storage_quota_bytes: Some(Limit::Max(u64::MAX - 1)),
            ..Overrides::default()
        };
        let free = Entitlements::resolve(PlanId::Free, &overrides, &add_ons);
        assert_eq!(free.storage_quota_bytes, Limit::Max(u64::MAX));
        assert_eq!(
            free.max_concurrent_voice,
            Limit::Max(10 + 10 * u64::from(u32::MAX))
        );
    }

    #[test]
    fn the_standard_community_of_adr_146() {
        use Limit::Max;
        let e = Entitlements::standard_community();
        assert_eq!(e.max_members, Max(5_000));
        assert_eq!(e.max_concurrent_voice, Max(250));
        assert_eq!(e.max_concurrent_streams, Max(10));
        assert_eq!(e.max_voice_bitrate_kbps, OPUS_MAX_BITRATE_KBPS);
        assert_eq!(e.max_bots, Max(10));
        assert_eq!(e.max_music_bitrate_kbps, 256);
        assert_eq!(e.custom_emoji_slots, Max(100));
        assert_eq!(e.audit_log_retention_days, Max(90));
        assert!(e.tag_styling);
        assert!(!e.vanity_invite);
        assert!(!e.guild_banner);
    }

    #[test]
    fn a_guild_reads_the_standard_row_then_its_exceptions() {
        let standard = Overrides {
            max_members: Some(Limit::Max(1_000)),
            max_bots: Some(Limit::Max(2)),
            // A personal key in the standard row is ignored.
            max_file_size_bytes: Some(Limit::Max(1)),
            ..Overrides::default()
        };
        let exceptions = Overrides {
            max_bots: Some(Limit::Unlimited),
            guild_banner: Some(true),
            hd_media: Some(true),
            ..Overrides::default()
        };
        let plain = Entitlements::for_guild(&standard, &Overrides::default());
        assert_eq!(plain.max_members, Limit::Max(1_000));
        assert_eq!(plain.max_bots, Limit::Max(2));
        assert_eq!(
            plain.max_file_size_bytes,
            Entitlements::standard_community().max_file_size_bytes
        );
        let special = Entitlements::for_guild(&standard, &exceptions);
        assert_eq!(special.max_members, Limit::Max(1_000));
        assert_eq!(special.max_bots, Limit::Unlimited);
        assert!(special.guild_banner);
        assert!(!special.hd_media, "personal keys never reach a guild");
        // A plan's row (all keys) never changes a person's guild keys.
        let row = PlanId::Internal.entitlements().to_overrides();
        let mine = Entitlements::for_tier(TierId::Efsane, &row, &Overrides::default());
        assert_eq!(
            mine.community_limits(),
            Entitlements::standard_community().community_limits()
        );
    }
}
