# ADR 0328: The tag keys of map objects live in one module

Date: 2027-01-01

Status: Accepted

## Context

Some thirty `freemapper:*` tag keys stood as string literals in about 200 places of the engine and the
German adapter (GitLab issue 46, step 2). The readers of a map compare against these words, so a typo
compiled and dropped data without a message. The issue asked for the keys in one place and for an enum
`Source`.

## Decision

`freemapper_adapter_api::tags` holds every tag key, and the production code names the constant. The
words that `freemapper-contract` already defines come from there, so a word still exists once. The
module sits in the adapter API because both the engine and the adapters write tags, and a change there
needs no release of `freemapper-core`.

There is no enum `Source`. Almost every value of `freemapper:source` is the identifier of a data source,
which each adapter names for itself. Only the four values that the code compares against have constants.

Tests keep the literal words. They pin what is written into the files.

## Consequences

No map changes. A test in the module holds the written words, so a renamed value shows up at once.
Nothing stops a new literal; review has to catch it.
