# ADR 0331: One definition of a closed map object

Date: 2027-01-01

Status: Accepted

## Context

`MapObject` had four public fields and no methods (GitLab issue 46, step 1). Seven places asked in
their own words whether an object is closed, with different answers, six files carried their own
copy of the tag lookup, and about fifty places searched the tags by hand. The fence ring bug of
GitLab issue 24 followed this pattern, and a test fixture that closed its ring differently from the
program hid it.

## Decision

`MapObject` answers these questions itself, and no module keeps a copy.

- `is_closed`: the last coordinate carries the close flag. This is what OOM means by closed.
- `ends_meet`: the first and the last coordinate lie on each other, closed or not.
- `is_loop`: either of the two. The training map and the cliffs use it, because a line from a survey
  that ends where it starts acts as a ring there.
- `rings`, `tag`, `has_tag` and `is_point` for the remaining copies.

Test fixtures build rings with `closed_ring`, as the program does.

The functions that read OSM features keep their own lookup. An `OsmFeature` is not a map object.

## Consequences

No map of the golden net changes. A new rule picks one of two named questions instead of writing an
eighth. If a case turns out to need a third meaning, it gets a method of its own here.
