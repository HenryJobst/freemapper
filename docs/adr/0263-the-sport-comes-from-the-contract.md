# 0263. The sport comes from the contract

Date: 2026-12-20
Status: Accepted, extends ADR 0257 and ADR 0067

freemapper kept its own `Sport` (`foot`, `mtbo`) in `project.rs` and wrote `sport = "mtbo"` into
`freemapper.toml`, but the shared contract knew only the kind of map. freemapper-print and
freemapper-courseplan could not tell an MTBO map from a foot map (#560, part a).

## Decision

- freemapper pins freemapper-core v0.48.0, which has `Sport` and the sidecar key `sport` in
  `freemapper-contract` (core ADR 0061).
- `freemapper::project::Sport` is that type. The default scale of a sport and kind, which reads
  environment variables and is freemapper's own, stays here as the trait `SportScale`.
- Nothing in the file changes: the key was already written for MTBO and left out for foot.

## Consequences

- The apps of the suite read the sport from the same place as the kind.
- Call sites that ask a sport for its default scale import `SportScale`.
