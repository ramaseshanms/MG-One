#![no_main]
//! Fuzz target: feed arbitrary bytes to the CCSDS Space Packet parser.
//!
//! The invariant under test: `parse_packet` **must never panic** regardless of
//! input.  It may return `Ok` or `Err`, but a panic (including index
//! out-of-bounds, integer overflow, or unwrap on None) is a fuzz failure.

use libfuzzer_sys::fuzz_target;
use mg_one_core::ccsds::{nom_parse_packet, parse_packet};

fuzz_target!(|data: &[u8]| {
    // High-level API — must not panic.
    let _ = parse_packet(data);

    // nom combinator API — must not panic.
    let _ = nom_parse_packet(data);
});
