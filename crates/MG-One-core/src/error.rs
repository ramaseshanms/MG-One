//! Typed error types for MG-One-core parsers.

use core::fmt;

// ── CCSDS parser errors ──────────────────────────────────────────────────────

/// Errors produced by the CCSDS Space Packet parser.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CcsdsError {
    /// Input ended before the 6-byte primary header was complete.
    #[error("incomplete input: need at least {needed} more bytes")]
    Incomplete { needed: usize },

    /// APID field value exceeds the 11-bit maximum (0x7FF = 2047).
    #[error("invalid APID {value}: must be ≤ 0x7FF (2047)")]
    InvalidApid { value: u16 },

    /// The data field available in the buffer does not match what the header declares.
    #[error("data length mismatch: header declares {expected} bytes, buffer has {actual}")]
    LengthMismatch { expected: usize, actual: usize },

    /// A low-level nom parse error (unrecognised field encoding etc.).
    #[error("packet parse error")]
    Parse,
}

// ── XTCE loader errors ───────────────────────────────────────────────────────

/// Errors produced by the XTCE telemetry dictionary loader.
#[cfg(feature = "xtce")]
#[derive(Debug, thiserror::Error)]
pub enum XtceError {
    #[error("XML deserialization error: {0}")]
    Xml(#[from] quick_xml::DeError),

    #[error("unknown parameter type reference '{0}'")]
    UnknownTypeRef(String),

    #[error("parameter '{0}' not found in dictionary")]
    UnknownParameter(String),

    #[error("calibration failed for channel '{0}': {1}")]
    CalibrationFailed(String, String),
}

// ── ApidError (used by the Apid newtype) ─────────────────────────────────────

/// Returned when constructing an `Apid` from a value > 0x7FF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApidRangeError(pub u16);

impl fmt::Display for ApidRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "APID value {} exceeds 11-bit maximum (0x7FF = 2047)",
            self.0
        )
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ApidRangeError {}
