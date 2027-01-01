# ADR 0329: One definition of the small geometry helpers, with hypot and with sqrt

Date: 2027-01-01

Status: Accepted

## Context

The distance between two points stood eight times in the engine, the length of a line several times and
the distance to a line three times (GitLab issue 46, step 4). Some copies of the training map said that
they use `sqrt`, which every system rounds alike, while `hypot` differs between systems. Other places of
the training map still called the shared `distance_to_segment`, which uses `hypot`.

## Decision

`build/geometry.rs` holds these helpers, each in two named forms. `distance`, `line_length`,
`distance_to_line` and `distance_to_segment` use `hypot`. The forms that end in `_by_sqrt` use `sqrt`,
and everything under `build/training/` takes them. A test reads the sources of that folder and fails
on `hypot` and on the `hypot` form of the segment distance.

The base map keeps `hypot`, so that no result moves by the last digit. `render` keeps its own two
helpers, because it does not depend on `build`.

## Consequences

No map of the golden net changes. A new helper of this kind goes into `geometry.rs`.
