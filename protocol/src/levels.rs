//! Community XP, leveling curve, and multi-modal activity scoring (ADR-180).
//!
//! Pure, deterministic integer arithmetic shared between the server (which
//! awards XP) and clients (which render level badges and progress bars).
//!
//! # Leveling Curve
//!
//! Advancing from level $L$ to level $L + 1$ costs:
//!
//! $$\Delta\text{XP}(L) = 100 + 60 L + 12 L^2$$
//!
//! The closed-form cumulative XP required to reach level $L$ is therefore an
//! exact integer for every $L$:
//!
//! $$\text{XP}_{\text{total}}(L) = 4 L^3 + 24 L^2 + 72 L$$
//!
//! - Level 0 → 1: 100 XP (snappy first level-up)
//! - Level 5: 1,460 total XP
//! - Level 10: 7,120 total XP
//! - Level 20: 43,040 total XP
//! - Level 50: 563,600 total XP

/// Cooldown between XP-earning text messages per `(guild, user)`, in seconds.
pub const MESSAGE_XP_COOLDOWN_SECS: u64 = 45;

/// Cooldown between XP-earning outgoing reactions per `(guild, user)`, in seconds.
pub const REACTION_GIVE_COOLDOWN_SECS: u64 = 30;

/// Cooldown between XP-earning incoming reactions per `(guild, author)`, in seconds.
pub const REACTION_RECEIVE_COOLDOWN_SECS: u64 = 20;

/// Base XP awarded for a non-empty text message outside cooldown.
pub const MESSAGE_BASE_XP: u64 = 12;

/// Maximum logarithmic length bonus added on top of [`MESSAGE_BASE_XP`].
pub const MESSAGE_MAX_LENGTH_BONUS_XP: u64 = 10;

/// XP awarded for adding a reaction to another member's message.
pub const REACTION_GIVE_XP: u64 = 4;

/// XP awarded to the author when another member reacts to their message.
pub const REACTION_RECEIVE_XP: u64 = 6;

/// XP per minute of active (non-deafened) voice presence with at least two
/// non-deafened people in the room.
pub const VOICE_SOCIAL_XP_PER_MIN: u64 = 6;

/// XP per minute of active (non-deafened) voice presence when listening with
/// an active music bot in a room without other people.
pub const VOICE_MUSIC_SOLO_XP_PER_MIN: u64 = 3;

/// Extra XP per minute of verified active speaking time in a social room.
pub const SPEAKING_XP_PER_MIN: u64 = 10;

/// Extra XP per minute of active screen sharing when at least one viewer is
/// watching.
pub const STREAM_WATCHED_XP_PER_MIN: u64 = 8;

/// Extra XP per minute of active screen sharing in a populated room with no
/// active viewers yet.
pub const STREAM_IDLE_XP_PER_MIN: u64 = 2;

/// Extra XP per minute of listening in a room with an unmuted music bot.
pub const MUSIC_LISTENING_XP_PER_MIN: u64 = 2;

/// Daily XP threshold before soft fatigue reduces earn rate to 50%.
pub const DAILY_SOFT_CAP_1: u64 = 1_500;

/// Daily XP threshold before soft fatigue reduces earn rate to 20%.
pub const DAILY_SOFT_CAP_2: u64 = 3_000;

/// Highest level handled by the curve (guards against overflow).
pub const MAX_LEVEL: u32 = 1_000;

/// Progress within the current level for a given cumulative XP total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LevelProgress {
    /// Current level (`0..=MAX_LEVEL`).
    pub level: u32,
    /// Total cumulative XP.
    pub xp: u64,
    /// XP earned inside the current level (`xp - total_xp_for_level(level)`).
    pub level_xp: u64,
    /// XP span required to advance from `level` to `level + 1`.
    pub next_level_xp: u64,
}

/// XP required to advance from `level` to `level + 1`.
#[must_use]
pub const fn xp_for_next_level(level: u32) -> u64 {
    let l = level as u64;
    100u64
        .saturating_add(60u64.saturating_mul(l))
        .saturating_add(12u64.saturating_mul(l).saturating_mul(l))
}

/// Cumulative total XP required to reach `level`.
#[must_use]
pub const fn total_xp_for_level(level: u32) -> u64 {
    let l = level as u64;
    let l2 = l.saturating_mul(l);
    let l3 = l2.saturating_mul(l);
    4u64.saturating_mul(l3)
        .saturating_add(24u64.saturating_mul(l2))
        .saturating_add(72u64.saturating_mul(l))
}

/// Level reached at `xp` cumulative points (`0..=MAX_LEVEL`).
#[must_use]
pub const fn level_for_xp(xp: u64) -> u32 {
    let mut lo = 0u32;
    let mut hi = MAX_LEVEL;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if total_xp_for_level(mid) <= xp {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Computes full [`LevelProgress`] for `xp`.
#[must_use]
pub const fn level_progress(xp: u64) -> LevelProgress {
    let level = level_for_xp(xp);
    let floor = total_xp_for_level(level);
    let next_level_xp = xp_for_next_level(level);
    LevelProgress {
        level,
        xp,
        level_xp: xp.saturating_sub(floor),
        next_level_xp,
    }
}

/// XP earned for a text message of `char_count` trimmed characters (when outside
/// the message cooldown). Uses a capped logarithmic length bonus so normal
/// conversation earns more than 1-word spam without rewarding walls of text.
#[must_use]
pub fn message_xp(char_count: usize) -> u64 {
    if char_count == 0 {
        return 0;
    }
    let ratio = (char_count as f64) / 15.0;
    let bonus = (3.0 * (1.0 + ratio).ln()).floor().max(0.0) as u64;
    MESSAGE_BASE_XP + bonus.min(MESSAGE_MAX_LENGTH_BONUS_XP)
}

/// Raw XP earned during one server voice-accounting tick of `tick_secs` seconds
/// for a non-deafened member.
///
/// - `speaking_secs`: server-clamped active speaking seconds during this tick.
/// - `social`: at least two non-deafened people are in the same voice room.
/// - `streaming`: the member is actively screen sharing (server or P2P).
/// - `viewers`: number of other members currently watching this member's share.
/// - `with_music_bot`: an unmuted bot (e.g. Panda) is in the same voice room.
#[must_use]
pub const fn voice_tick_xp(
    tick_secs: u64,
    speaking_secs: u64,
    social: bool,
    streaming: bool,
    viewers: usize,
    with_music_bot: bool,
) -> u64 {
    if tick_secs == 0 {
        return 0;
    }
    let capped_speaking = if speaking_secs > tick_secs {
        tick_secs
    } else {
        speaking_secs
    };

    let presence_rate = if social {
        VOICE_SOCIAL_XP_PER_MIN
    } else if with_music_bot {
        VOICE_MUSIC_SOLO_XP_PER_MIN
    } else {
        0
    };
    let speaking_rate = if social { SPEAKING_XP_PER_MIN } else { 0 };
    let stream_rate = if streaming {
        if viewers > 0 {
            STREAM_WATCHED_XP_PER_MIN
        } else if social {
            STREAM_IDLE_XP_PER_MIN
        } else {
            0
        }
    } else {
        0
    };
    let music_rate = if with_music_bot {
        MUSIC_LISTENING_XP_PER_MIN
    } else {
        0
    };

    // Combine all per-minute rates in numerator before dividing by 60 so small
    // ticks do not suffer repeated integer truncation.
    let weighted = tick_secs
        .saturating_mul(presence_rate + stream_rate + music_rate)
        .saturating_add(capped_speaking.saturating_mul(speaking_rate));
    // Round to nearest integer XP when weighted >= 30 (i.e. >= 0.5 XP).
    weighted.saturating_add(30) / 60
}

/// Applies smooth daily soft-fatigue diminishing returns to `raw_xp` given the
/// member already earned `daily_xp_before` today (UTC) in this guild:
/// - `0..1500`: 100%
/// - `1500..3000`: 50%
/// - `3000+`: 20%
///
/// Any positive `raw_xp` always yields at least `1` XP so activity never feels
/// completely frozen.
#[must_use]
pub const fn apply_daily_fatigue(daily_xp_before: u64, raw_xp: u64) -> u64 {
    if raw_xp == 0 {
        return 0;
    }
    let scaled = if daily_xp_before < DAILY_SOFT_CAP_1 {
        raw_xp
    } else if daily_xp_before < DAILY_SOFT_CAP_2 {
        raw_xp / 2
    } else {
        raw_xp / 5
    };
    if scaled == 0 { 1 } else { scaled }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_form_matches_step_sum() {
        let mut cumulative = 0u64;
        for level in 0..=120 {
            assert_eq!(total_xp_for_level(level), cumulative, "level {level}");
            assert_eq!(level_for_xp(cumulative), level);
            if level > 0 {
                assert_eq!(level_for_xp(cumulative - 1), level - 1);
            }
            cumulative += xp_for_next_level(level);
        }
        assert_eq!(total_xp_for_level(1), 100);
        assert_eq!(total_xp_for_level(2), 272);
        assert_eq!(total_xp_for_level(5), 1_460);
        assert_eq!(total_xp_for_level(10), 7_120);
        assert_eq!(total_xp_for_level(50), 563_600);
    }

    #[test]
    fn progress_fields_are_consistent() {
        let p = level_progress(150);
        assert_eq!(p.level, 1);
        assert_eq!(p.level_xp, 50);
        assert_eq!(p.next_level_xp, 172);
    }

    #[test]
    fn message_xp_scales_logarithmically_and_caps() {
        assert_eq!(message_xp(0), 0);
        assert_eq!(message_xp(3), 12);
        assert!(message_xp(50) > message_xp(5));
        assert!(message_xp(250) <= MESSAGE_BASE_XP + MESSAGE_MAX_LENGTH_BONUS_XP);
        assert_eq!(
            message_xp(4_000),
            MESSAGE_BASE_XP + MESSAGE_MAX_LENGTH_BONUS_XP
        );
    }

    #[test]
    fn voice_tick_xp_rewards_social_speaking_streaming_and_music() {
        // Solo in room with no bot: zero XP (anti-AFK farming).
        assert_eq!(voice_tick_xp(30, 30, false, true, 0, false), 0);
        // Solo with music bot: 3 + 2 = 5 XP/min → 30s = 2.5 → rounds to 3 XP.
        assert_eq!(voice_tick_xp(30, 0, false, false, 0, true), 3);
        // Social room, silent for 30s: 6 XP/min → 3 XP.
        assert_eq!(voice_tick_xp(30, 0, true, false, 0, false), 3);
        // Social room, speaking 15s of 30s: 3 + 2.5 = 5.5 → 6 XP.
        assert_eq!(voice_tick_xp(30, 15, true, false, 0, false), 6);
        // Social room, speaking 30s + streaming with 2 viewers + music bot:
        // (6 + 10 + 8 + 2) / 2 = 13 XP per 30s.
        assert_eq!(voice_tick_xp(30, 30, true, true, 2, true), 13);
        // Speaking beyond tick duration is clamped to tick_secs.
        assert_eq!(
            voice_tick_xp(30, 999, true, false, 0, false),
            voice_tick_xp(30, 30, true, false, 0, false)
        );
    }

    #[test]
    fn daily_fatigue_tapers_without_zeroing() {
        assert_eq!(apply_daily_fatigue(0, 20), 20);
        assert_eq!(apply_daily_fatigue(1_500, 20), 10);
        assert_eq!(apply_daily_fatigue(3_000, 20), 4);
        assert_eq!(apply_daily_fatigue(5_000, 2), 1);
        assert_eq!(apply_daily_fatigue(5_000, 0), 0);
    }
}
