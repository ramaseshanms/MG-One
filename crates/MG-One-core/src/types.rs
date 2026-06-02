//! Core telemetry domain types.
//!
//! All types in this module are `no_std` + `alloc`-compatible; the only
//! heap dependency is `String` for [`ChannelId::Name`].

#[cfg(not(feature = "std"))]
use alloc::string::String;

use crate::error::ApidRangeError;

// ── Timestamp ────────────────────────────────────────────────────────────────

/// Nanoseconds since the **CCSDS epoch** (1958-01-01T00:00:00 TAI).
///
/// CCSDS uses TAI with the epoch defined in CCSDS 301.0-B "Time Code Formats".
/// All MG-One timestamps are stored in this representation to avoid conversions
/// at the parser hot-path; helpers convert to/from the Unix epoch on demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct Timestamp(pub u64);

impl Timestamp {
    /// Offset from CCSDS epoch to Unix epoch in nanoseconds.
    ///
    /// 1970-01-01 − 1958-01-01 = 4383 days = 378 691 200 seconds.
    pub const CCSDS_TO_UNIX_OFFSET_NS: u64 = 378_691_200 * 1_000_000_000;

    /// Construct from nanoseconds since the CCSDS epoch.
    #[inline]
    pub const fn from_ccsds_ns(ns: u64) -> Self {
        Self(ns)
    }

    /// Return nanoseconds since the CCSDS epoch.
    #[inline]
    pub const fn as_ccsds_ns(self) -> u64 {
        self.0
    }

    /// Convert to nanoseconds since the Unix epoch (returns `None` before 1970-01-01).
    #[inline]
    pub fn to_unix_ns(self) -> Option<u64> {
        self.0.checked_sub(Self::CCSDS_TO_UNIX_OFFSET_NS)
    }

    /// Construct from nanoseconds since the Unix epoch.
    ///
    /// Saturates at `u64::MAX` rather than wrapping.
    #[inline]
    pub fn from_unix_ns(unix_ns: u64) -> Self {
        Self(unix_ns.saturating_add(Self::CCSDS_TO_UNIX_OFFSET_NS))
    }
}

// ── Apid ─────────────────────────────────────────────────────────────────────

/// CCSDS Application Process Identifier — an 11-bit value (0x000 – 0x7FF).
///
/// Defined in CCSDS 133.0-B §4.1.3.4. The idle packet APID is 0x7FF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct Apid(u16);

impl Apid {
    /// Maximum legal APID value (11 bits).
    pub const MAX: u16 = 0x7FF;

    /// Idle-packet APID per CCSDS 133.0-B §4.1.3.4.
    pub const IDLE: Self = Self(0x7FF);

    /// Construct and validate; returns [`ApidRangeError`] if `value > MAX`.
    #[inline]
    pub fn new(value: u16) -> Result<Self, ApidRangeError> {
        if value > Self::MAX {
            Err(ApidRangeError(value))
        } else {
            Ok(Self(value))
        }
    }

    /// Construct without bounds-checking (caller guarantees `value ≤ 0x7FF`).
    #[inline]
    pub const fn new_unchecked(value: u16) -> Self {
        Self(value)
    }

    /// Return the raw 11-bit value.
    #[inline]
    pub const fn get(self) -> u16 {
        self.0
    }
}

// ── ChannelId ─────────────────────────────────────────────────────────────────

/// Channel identifier — either a compact numeric handle or a named channel.
///
/// Numeric IDs are cheap to copy and compare; named channels come from XTCE
/// dictionary lookups where a human-readable name is required.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub enum ChannelId {
    /// Compact u32 channel index (e.g. packet field position).
    Id(u32),
    /// Human-readable channel name sourced from an XTCE dictionary.
    Name(String),
}

// ── EngineeringValue ─────────────────────────────────────────────────────────

/// A calibrated (engineering-unit) or raw telemetry value.
///
/// The `Enumerated` variant carries the raw discriminant; callers look up the
/// label via the XTCE dictionary.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub enum EngineeringValue {
    F64(f64),
    I64(i64),
    U64(u64),
    Bool(bool),
    /// Raw enumeration discriminant; resolve the label with the XTCE dictionary.
    Enumerated(u32),
}

// ── Quality ──────────────────────────────────────────────────────────────────

/// Data quality indicator attached to every [`TelemetrySample`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub enum Quality {
    /// Value received, in limits, freshness OK.
    Nominal,
    /// Value not updated within the expected cadence.
    Stale,
    /// Value received but outside one or more alarm limits.
    OutOfLimits,
    /// Value could not be decoded or calibrated.
    Invalid,
}

// ── TelemetrySample ──────────────────────────────────────────────────────────

/// A single discrete telemetry observation.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "std", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    all(not(feature = "std"), feature = "alloc"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct TelemetrySample {
    pub channel: ChannelId,
    pub time: Timestamp,
    pub value: EngineeringValue,
    pub quality: Quality,
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Apid ──────────────────────────────────────────────────────────────

    #[test]
    fn apid_zero_is_valid() {
        assert_eq!(Apid::new(0).unwrap().get(), 0);
    }

    #[test]
    fn apid_max_is_valid() {
        assert_eq!(Apid::new(0x7FF).unwrap().get(), 0x7FF);
    }

    #[test]
    fn apid_over_max_is_rejected() {
        assert!(Apid::new(0x800).is_err());
        assert!(Apid::new(u16::MAX).is_err());
    }

    #[test]
    fn apid_error_carries_value() {
        let err = Apid::new(0xFFFF).unwrap_err();
        assert_eq!(err.0, 0xFFFF);
    }

    // ── Timestamp ─────────────────────────────────────────────────────────

    #[test]
    fn timestamp_round_trip_ccsds() {
        let ns = 42_000_000_000u64;
        let ts = Timestamp::from_ccsds_ns(ns);
        assert_eq!(ts.as_ccsds_ns(), ns);
    }

    #[test]
    fn timestamp_unix_round_trip() {
        // A Unix timestamp of 1_000_000_000 ns (1 Jan 1970 + 1 second)
        let unix_ns = 1_000_000_000u64;
        let ts = Timestamp::from_unix_ns(unix_ns);
        assert_eq!(ts.to_unix_ns().unwrap(), unix_ns);
    }

    #[test]
    fn timestamp_before_unix_epoch_returns_none() {
        // CCSDS epoch is before Unix epoch; a small CCSDS ns value has no Unix equivalent.
        let ts = Timestamp::from_ccsds_ns(1);
        assert!(ts.to_unix_ns().is_none());
    }

    #[test]
    fn timestamp_ccsds_offset_is_correct() {
        // 1970-01-01 as a CCSDS timestamp should equal the offset constant.
        let unix_zero = Timestamp::from_unix_ns(0);
        assert_eq!(unix_zero.as_ccsds_ns(), Timestamp::CCSDS_TO_UNIX_OFFSET_NS);
    }

    // ── ChannelId ─────────────────────────────────────────────────────────

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn channel_id_variants_are_distinct() {
        let a = ChannelId::Id(1);
        let b = ChannelId::Name("TEMP_1".into());
        assert_ne!(a, b);
    }
}
