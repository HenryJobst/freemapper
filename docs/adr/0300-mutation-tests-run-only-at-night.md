# ADR 0300: Mutation tests run only at night

Date: 2026-12-29

Status: Accepted, amends ADR 0161, ADR 0165 and ADR 0174; amended by ADR 0302

## Context

Since ADR 0174 the twelve shards of the job `mutants` in a pull request show surviving mutants but
do not stop the merge. They start after `check` and add the baseline plus ten minutes to every pull
request with Rust changes. The nightly run tests the same lines again, with more time.
mergewarden checks mutants on a schedule in GitLab.

## Decision

- The job `mutants` of the pull request workflow is removed.
- `mutants-nightly.yml` stays the only automatic run. Each of its twelve runners now has sixty
  minutes after its baseline instead of forty.
- `scripts/check.sh mutants` stays, for a run on one's own computer before a merge.

## Consequences

- A pull request is done when its checks are; a surviving mutant shows up as an issue the next
  night, after the merge.
- The nightly run looks at the last 24 hours only. A night that fails or is cancelled, and the part
  a runner's hour does not reach, are not tested again.
