# ADR 0330: The engine compares land use by class

Date: 2027-01-01

Status: Accepted

## Context

The land use classes were German strings, compared in three ways: by spelling key, as the exact text,
and read back from a tag by its beginning (GitLab issue 46, step 5). A misspelt name in a table of the
engine gave no object and no message.

## Decision

`freemapper_sources::land_class` holds the enum `LandClass` with the `nutzart` of each class and
`land_class(&LandUse)`. The tables of the engine compare classes. A name is recognised by its spelling
key everywhere, as the open land table did before. Where a tag of a map object is read back, the text
comes from `LandClass::name`.

The adapters keep writing the `nutzart` as text. It is also the label on the map object, and an
unknown name still gives no object. The refinement `bez` stays text, because only single tables
read it.

## Consequences

No map of the golden net changes. A data source that spells a `nutzart` differently (case, hyphens,
`ae` for `ä`) now counts in every table, not in the open land alone.
