# 0244. Security fixes are exempt from the two-week rule

Date: 2026-12-07
Status: Accepted

Amends ADR 0012, as freemapper-core ADR 0052 amends its ADR 0004.

## Context

ADR 0012 holds every dependency at least two weeks old. On 2026-12-07 RustSec published RUSTSEC-2026-0649 for
`serde_json` 1.0.131 to 1.0.156: deserializing a `RawValue` from a `Map` skips the JSON check. The fix, 1.0.157,
appeared the same day. `cargo deny` fails every branch until the lock moves, and freemapper-core pinned
`serde_json = "=1.0.154"` exactly, so freemapper could not move on its own.

freemapper is not affected: both places that read a `RawValue` (`geojson_permits.rs` in the German adapter,
`permits.rs` in the Polish one) take it from JSON text with `from_slice`, which the advisory names as safe.

## Decision

A version that fixes a RustSec advisory against a dependency in use may be taken on the day it appears. The
changelog names the advisory. The exemption covers the fixing release only; the next ordinary update follows
the two-week rule again.

For RUSTSEC-2026-0649 freemapper moves to freemapper-core v0.39.0, which pins `serde_json` 1.0.157, from v0.35.0.
The versions in between change `freemapper-course` (not used here) and add an OCAD reader and `import_notes` to
`freemapper-omap`; `cargo check --workspace --all-targets` passes against them without a change.

## Consequences

- `cargo deny` turns green again on every branch once this is on `main`.
- Cost if wrong: a fault in a fresh fix release reaches freemapper at once; the tests and `cargo deny` stay the
  guard, as for a fresh core release under ADR 0067.

Source: user decision, 2026-12-07; RUSTSEC-2026-0649; freemapper-core ADR 0052.
