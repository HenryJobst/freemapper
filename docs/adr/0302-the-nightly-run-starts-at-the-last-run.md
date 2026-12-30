# ADR 0302: The nightly mutation run starts at the last run that got through

Date: 2026-12-30

Status: Accepted, amends ADR 0174 and ADR 0300

## Context

The nightly run took the lines of the last 24 hours. Since ADR 0300 nothing else tests them, so the
lines of a night that failed or was cancelled were never tested.

## Decision

- The run takes the lines from the commit of the last run on `main` whose twelve shards all got
  through: the check passed, or it ended with surviving mutants. The step `Lines tested` marks this.
- Without such a run among the last thirty, it takes the last 24 hours.

## Consequences

- A broken or cancelled night is made up the next night.
- A surviving mutant does not hold the start back; its issue stays the reminder.
- After several broken nights the diff is larger, and the hour of each runner reaches a smaller part
  of it. What it does not reach is still not tested again.
