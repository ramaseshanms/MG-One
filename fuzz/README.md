# MG-One Fuzz Targets

This directory contains [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz)
targets for the parsers in `mg-one-core`.

---

## Why fuzzing is mandatory for flight-adjacent software

MG-One ingests raw spacecraft telemetry frames from ground antennas and
potentially from onboard links.  **These byte streams are untrusted input**:
they may arrive corrupted, truncated, replayed from an older mission, or
deliberately malformed during integration tests.

A panic, integer overflow, or out-of-bounds access in the parser would:
- crash the ground system during a critical pass (loss of telemetry window),
- in an embedded context (`no_std`), produce undefined behaviour that can
  propagate to adjacent subsystems.

Fuzzing the parsers ahead of any operational deployment is therefore a
hard requirement, not a nice-to-have.

---

## Targets

| Target        | Crate entry point                                 | Input type |
|---------------|---------------------------------------------------|------------|
| `fuzz_ccsds`  | `mg_one_core::ccsds::{parse_packet, nom_parse_packet}` | `&[u8]`  |
| `fuzz_xtce`   | `mg_one_core::xtce::TelemetryDictionary::from_xml_str` | `&str`   |

---

## Prerequisites

```bash
cargo install cargo-fuzz
# cargo-fuzz requires a nightly toolchain for -Zsanitizer support
rustup toolchain install nightly
```

## Running fuzz targets

From the **workspace root**:

```bash
# fuzz the CCSDS parser (Ctrl-C to stop)
cargo +nightly fuzz run fuzz_ccsds --manifest-path fuzz/Cargo.toml

# fuzz the XTCE loader
cargo +nightly fuzz run fuzz_xtce  --manifest-path fuzz/Cargo.toml

# run for exactly 60 seconds (used in CI smoke job)
cargo +nightly fuzz run fuzz_ccsds --manifest-path fuzz/Cargo.toml -- -max_total_time=60
cargo +nightly fuzz run fuzz_xtce  --manifest-path fuzz/Cargo.toml -- -max_total_time=60
```

## Reproducing a crash

When cargo-fuzz finds a crash it writes the minimised input to
`fuzz/artifacts/fuzz_ccsds/` (or `fuzz_xtce/`).  Reproduce with:

```bash
cargo +nightly fuzz run fuzz_ccsds --manifest-path fuzz/Cargo.toml \
    fuzz/artifacts/fuzz_ccsds/crash-<hash>
```

## Corpus

Seed inputs live in `fuzz/corpus/fuzz_ccsds/` and `fuzz/corpus/fuzz_xtce/`.
Interesting inputs discovered during a run are saved there automatically.
Commit high-value corpus entries so future runs start from a richer base.

## CI smoke job

The CI pipeline runs each target for **60 seconds** on every push.  This is
not a substitute for extended fuzzing — it only catches regressions in the
parser that would crash on trivially constructed inputs.  Run the targets
locally for hours before any operational release.
