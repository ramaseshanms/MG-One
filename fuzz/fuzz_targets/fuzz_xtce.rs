#![no_main]
//! Fuzz target: feed arbitrary UTF-8 strings to the XTCE dictionary loader.
//!
//! The invariant under test: `TelemetryDictionary::from_xml_str` **must never
//! panic** on any valid UTF-8 input.  Malformed, adversarial, or deeply nested
//! XML must result in an `Err`, not a crash or infinite loop.

use libfuzzer_sys::fuzz_target;
use mg_one_core::xtce::TelemetryDictionary;

fuzz_target!(|data: &str| {
    let _ = TelemetryDictionary::from_xml_str(data);
});
