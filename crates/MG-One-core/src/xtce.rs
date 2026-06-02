//! Minimal XTCE (CCSDS 660.0-B-2) telemetry dictionary loader.
//!
//! Parses a subset of the OMG XTCE 1.2 XML schema using [`quick_xml`] + serde:
//!
//! - `ParameterTypeSet`: `IntegerParameterType`, `FloatParameterType`,
//!   `EnumeratedParameterType` — each with optional `PolynomialCalibrator`,
//!   `EnumerationList`, and `StaticAlarmRanges`.
//! - `ParameterSet`: maps a parameter name to a type reference.
//!
//! The resulting [`TelemetryDictionary`] answers two queries:
//! 1. *Does this channel exist?* → `channel_for(name)`
//! 2. *What is the engineering value for this raw integer?* → `calibrate(raw, channel)`

use std::collections::HashMap;

use quick_xml::de::from_str;
use serde::Deserialize;

use crate::error::XtceError;
use crate::types::{ChannelId, EngineeringValue};

// ── XML serde structs (internal) ─────────────────────────────────────────────
//
// quick-xml serde maps:
//   XML attribute  → `#[serde(rename = "@attr_name")]`
//   XML element    → `#[serde(rename = "ElementName")]`
//   Text content   → `#[serde(rename = "$text")]`

#[derive(Debug, Deserialize)]
struct XmlSpaceSystem {
    #[serde(rename = "TelemetryMetaData")]
    telemetry_meta_data: XmlTelemetryMetaData,
}

#[derive(Debug, Deserialize)]
struct XmlTelemetryMetaData {
    #[serde(rename = "ParameterTypeSet", default)]
    parameter_type_set: XmlParameterTypeSet,
    #[serde(rename = "ParameterSet", default)]
    parameter_set: XmlParameterSet,
}

// ── ParameterTypeSet ──────────────────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
struct XmlParameterTypeSet {
    #[serde(rename = "IntegerParameterType", default)]
    integer_types: Vec<XmlIntegerParameterType>,
    #[serde(rename = "FloatParameterType", default)]
    float_types: Vec<XmlFloatParameterType>,
    #[serde(rename = "EnumeratedParameterType", default)]
    enumerated_types: Vec<XmlEnumeratedParameterType>,
}

#[derive(Debug, Deserialize)]
struct XmlIntegerParameterType {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "Calibrator")]
    calibrator: Option<XmlCalibrator>,
    #[serde(rename = "DefaultAlarm")]
    default_alarm: Option<XmlDefaultAlarm>,
}

#[derive(Debug, Deserialize)]
struct XmlFloatParameterType {
    #[serde(rename = "@name")]
    name: String,
    // No calibrator for float types in our minimal schema.
}

#[derive(Debug, Deserialize)]
struct XmlEnumeratedParameterType {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "EnumerationList")]
    enumeration_list: Option<XmlEnumerationList>,
}

// ── Calibration ───────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct XmlCalibrator {
    #[serde(rename = "PolynomialCalibrator")]
    polynomial: Option<XmlPolynomialCalibrator>,
}

#[derive(Debug, Deserialize)]
struct XmlPolynomialCalibrator {
    #[serde(rename = "Term", default)]
    terms: Vec<XmlPolynomialTerm>,
}

#[derive(Debug, Deserialize)]
struct XmlPolynomialTerm {
    #[serde(rename = "@coefficient")]
    coefficient: f64,
    #[serde(rename = "@exponent")]
    exponent: u32,
}

// ── Alarm limits ──────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct XmlDefaultAlarm {
    #[serde(rename = "StaticAlarmRanges")]
    static_alarm_ranges: Option<XmlStaticAlarmRanges>,
}

#[derive(Debug, Deserialize)]
struct XmlStaticAlarmRanges {
    #[serde(rename = "WarningRange")]
    warning: Option<XmlAlarmRange>,
    #[serde(rename = "CriticalRange")]
    critical: Option<XmlAlarmRange>,
}

#[derive(Debug, Deserialize)]
struct XmlAlarmRange {
    #[serde(rename = "@minInclusive")]
    min_inclusive: Option<f64>,
    #[serde(rename = "@maxInclusive")]
    max_inclusive: Option<f64>,
}

// ── Enumeration ───────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct XmlEnumerationList {
    #[serde(rename = "Enumeration", default)]
    items: Vec<XmlEnumeration>,
}

#[derive(Debug, Deserialize)]
struct XmlEnumeration {
    #[serde(rename = "@label")]
    label: String,
    #[serde(rename = "@value")]
    value: u32,
}

// ── ParameterSet ──────────────────────────────────────────────────────────────

#[derive(Debug, Default, Deserialize)]
struct XmlParameterSet {
    #[serde(rename = "Parameter", default)]
    parameters: Vec<XmlParameter>,
}

#[derive(Debug, Deserialize)]
struct XmlParameter {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "@parameterTypeRef")]
    parameter_type_ref: String,
}

// ── Domain model ──────────────────────────────────────────────────────────────

/// A polynomial calibration: `y = Σ (coefficient_i × raw^exponent_i)`.
#[derive(Debug, Clone)]
pub struct PolynomialCalibration {
    /// `(exponent, coefficient)` pairs.
    pub terms: Vec<(u32, f64)>,
}

impl PolynomialCalibration {
    pub fn apply(&self, raw: i64) -> f64 {
        self.terms.iter().fold(0.0_f64, |acc, &(exp, coef)| {
            acc + coef * (raw as f64).powi(exp as i32)
        })
    }
}

/// Alarm limit thresholds.
#[derive(Debug, Clone)]
pub struct LimitSet {
    pub warning_min: Option<f64>,
    pub warning_max: Option<f64>,
    pub critical_min: Option<f64>,
    pub critical_max: Option<f64>,
}

/// Label–value pair from an XTCE `EnumerationList`.
#[derive(Debug, Clone)]
pub struct EnumEntry {
    pub label: String,
    pub value: u32,
}

/// Resolved parameter type in the dictionary.
#[derive(Debug, Clone)]
pub enum ParameterKind {
    Integer {
        calibration: Option<PolynomialCalibration>,
        limits: Option<LimitSet>,
    },
    Float,
    Enumerated {
        entries: Vec<EnumEntry>,
    },
}

/// An entry in the telemetry dictionary.
#[derive(Debug, Clone)]
pub struct DictionaryEntry {
    pub channel_id: ChannelId,
    pub kind: ParameterKind,
}

// ── TelemetryDictionary ───────────────────────────────────────────────────────

/// In-memory telemetry dictionary built from an XTCE file.
///
/// Maps parameter names to [`DictionaryEntry`] values containing calibration
/// and limit information.  Use [`calibrate`][Self::calibrate] to convert a raw
/// integer count to an [`EngineeringValue`].
#[derive(Debug)]
pub struct TelemetryDictionary {
    entries: HashMap<String, DictionaryEntry>,
}

impl TelemetryDictionary {
    /// Parse an XTCE XML document and build the dictionary.
    ///
    /// # Errors
    /// Returns [`XtceError::Xml`] on malformed XML or [`XtceError::UnknownTypeRef`]
    /// if a parameter references an undefined type.
    pub fn from_xml_str(xml: &str) -> Result<Self, XtceError> {
        let sys: XmlSpaceSystem = from_str(xml)?;
        Self::build(sys)
    }

    /// Load an XTCE dictionary from a file path.
    pub fn from_file(path: &std::path::Path) -> Result<Self, XtceError> {
        let xml = std::fs::read_to_string(path)
            .map_err(|e| XtceError::CalibrationFailed("(file)".into(), e.to_string()))?;
        Self::from_xml_str(&xml)
    }

    /// Resolve a parameter by name.
    pub fn channel_for(&self, name: &str) -> Option<&DictionaryEntry> {
        self.entries.get(name)
    }

    /// Calibrate a raw integer value for the named channel.
    ///
    /// - `Integer` parameters with a `PolynomialCalibration` → [`EngineeringValue::F64`]
    /// - `Integer` parameters without calibration             → [`EngineeringValue::I64`]
    /// - `Float` parameters                                   → [`EngineeringValue::F64`] (raw reinterpreted)
    /// - `Enumerated` parameters                              → [`EngineeringValue::Enumerated`]
    ///
    /// Returns `None` if the channel name is unknown.
    pub fn calibrate(&self, raw: i64, channel: &ChannelId) -> Option<EngineeringValue> {
        let name = match channel {
            ChannelId::Name(n) => n.as_str(),
            ChannelId::Id(_) => return None,
        };

        let entry = self.entries.get(name)?;
        let value = match &entry.kind {
            ParameterKind::Integer { calibration, .. } => {
                if let Some(cal) = calibration {
                    EngineeringValue::F64(cal.apply(raw))
                } else {
                    EngineeringValue::I64(raw)
                }
            }
            ParameterKind::Float => {
                // Float parameters arrive pre-decoded; raw is reinterpreted.
                EngineeringValue::F64(raw as f64)
            }
            ParameterKind::Enumerated { .. } => EngineeringValue::Enumerated(raw as u32),
        };
        Some(value)
    }

    // ── Internal builder ──────────────────────────────────────────────────

    fn build(sys: XmlSpaceSystem) -> Result<Self, XtceError> {
        let tmd = sys.telemetry_meta_data;
        let pts = tmd.parameter_type_set;

        // Build type lookup table.
        let mut type_map: HashMap<String, ParameterKind> = HashMap::new();

        for it in pts.integer_types {
            let calibration =
                it.calibrator
                    .and_then(|c| c.polynomial)
                    .map(|p| PolynomialCalibration {
                        terms: p
                            .terms
                            .into_iter()
                            .map(|t| (t.exponent, t.coefficient))
                            .collect(),
                    });
            let limits = it
                .default_alarm
                .and_then(|a| a.static_alarm_ranges)
                .map(|r| LimitSet {
                    warning_min: r.warning.as_ref().and_then(|w| w.min_inclusive),
                    warning_max: r.warning.as_ref().and_then(|w| w.max_inclusive),
                    critical_min: r.critical.as_ref().and_then(|c| c.min_inclusive),
                    critical_max: r.critical.as_ref().and_then(|c| c.max_inclusive),
                });
            type_map.insert(
                it.name,
                ParameterKind::Integer {
                    calibration,
                    limits,
                },
            );
        }

        for ft in pts.float_types {
            type_map.insert(ft.name, ParameterKind::Float);
        }

        for et in pts.enumerated_types {
            let entries = et
                .enumeration_list
                .map(|l| {
                    l.items
                        .into_iter()
                        .map(|e| EnumEntry {
                            label: e.label,
                            value: e.value,
                        })
                        .collect()
                })
                .unwrap_or_default();
            type_map.insert(et.name, ParameterKind::Enumerated { entries });
        }

        // Build parameter entries.
        let mut entries: HashMap<String, DictionaryEntry> = HashMap::new();
        for param in tmd.parameter_set.parameters {
            let kind = type_map
                .remove(&param.parameter_type_ref)
                .or_else(|| type_map.get(&param.parameter_type_ref).cloned())
                .ok_or_else(|| XtceError::UnknownTypeRef(param.parameter_type_ref.clone()))?;
            entries.insert(
                param.name.clone(),
                DictionaryEntry {
                    channel_id: ChannelId::Name(param.name),
                    kind,
                },
            );
        }

        Ok(Self { entries })
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_path() -> std::path::PathBuf {
        let mut p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        p.push("tests/fixtures/example.xtce");
        p
    }

    #[test]
    fn loads_fixture_without_error() {
        TelemetryDictionary::from_file(&fixture_path()).unwrap();
    }

    #[test]
    fn resolves_temp1_channel() {
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        let entry = dict.channel_for("TEMP_1").expect("TEMP_1 not found");
        assert!(matches!(entry.channel_id, ChannelId::Name(ref n) if n == "TEMP_1"));
    }

    #[test]
    fn linear_calibration_applies_correctly() {
        // TEMP_1: y = 0 + 0.1 × raw
        // raw = 250 → expected = 25.0 °C
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        let ch = ChannelId::Name("TEMP_1".into());
        let ev = dict.calibrate(250, &ch).expect("calibrate failed");
        match ev {
            EngineeringValue::F64(v) => assert!((v - 25.0).abs() < 1e-9, "got {v}"),
            other => panic!("expected F64, got {other:?}"),
        }
    }

    #[test]
    fn zero_raw_gives_zero_calibrated() {
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        let ch = ChannelId::Name("TEMP_1".into());
        if let EngineeringValue::F64(v) = dict.calibrate(0, &ch).unwrap() {
            assert!(v.abs() < 1e-15);
        }
    }

    #[test]
    fn float_parameter_is_present() {
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        assert!(dict.channel_for("BATT_VOLT").is_some());
    }

    #[test]
    fn enumerated_parameter_returns_discriminant() {
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        let ch = ChannelId::Name("OP_MODE".into());
        let ev = dict.calibrate(2, &ch).unwrap();
        assert_eq!(ev, EngineeringValue::Enumerated(2));
    }

    #[test]
    fn unknown_channel_returns_none() {
        let dict = TelemetryDictionary::from_file(&fixture_path()).unwrap();
        let ch = ChannelId::Name("DOES_NOT_EXIST".into());
        assert!(dict.calibrate(0, &ch).is_none());
    }

    #[test]
    fn malformed_xml_returns_error() {
        let result = TelemetryDictionary::from_xml_str("<not valid xtce>");
        assert!(result.is_err());
    }
}
