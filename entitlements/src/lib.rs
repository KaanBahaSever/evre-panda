//! Plan definitions and entitlement checks shared by server and clients.
//!
//! Since ADR-142 plans are per person, and since ADR-146 there is one paid
//! plan, Dolunay, and every community is standard (architecture.md §12.2).
//! The keys marked personal ([`LimitKey::is_personal`]) follow whoever
//! acts; the others are a guild's. A person's effective [`Entitlements`]
//! are resolved in three steps ([`Entitlements::for_tier`]):
//!
//! 1. the code defaults of their plan ([`TierId::entitlements`]),
//! 2. the operator's values for that plan (the `tiers` table, as
//!    [`Overrides`]) replace individual values,
//! 3. the person's own exceptions (also [`Overrides`]) replace those.
//!
//! A guild's are resolved the same way from the standard community
//! ([`Entitlements::standard_community`]), the operator's standard row and
//! the guild's own exceptions ([`Entitlements::for_guild`]); no person's
//! plan is read. Purchased [`AddOns`] (none sold yet) would stack on top.
//! [`PlanId`] is the per-guild plan of before ADR-142, kept on the wire for
//! older clients.
//!
//! The server enforces limits with the `check_*` methods on [`Entitlements`];
//! clients use the same values to show locked options with an upsell.
//!
//! Units: sizes are bytes, using binary multiples ([`MIB`], [`GIB`]); the
//! "MB"/"GB" in §12.1 mean MiB/GiB. Bitrates are kbit/s.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod document;
mod effective;
mod limit;
mod overrides;
mod plan;
mod stream;
mod tier;

pub use document::{Field, FieldError, FieldKind, FieldValue};
pub use effective::Entitlements;
pub use limit::{Limit, LimitError, LimitKey, LimitValue, ParseLimitKeyError};
pub use overrides::{AddOn, AddOns, Overrides};
pub use plan::{Plan, PlanId};
pub use stream::{StreamLimit, StreamQuality, StreamResolution};
pub use tier::TierId;

/// One mebibyte (2^20 bytes).
pub const MIB: u64 = 1024 * 1024;

/// One gibibyte (2^30 bytes).
pub const GIB: u64 = 1024 * MIB;

/// Highest bitrate Opus can encode, in kbit/s. Used where §12.1 says "256+".
pub const OPUS_MAX_BITRATE_KBPS: u32 = 510;
