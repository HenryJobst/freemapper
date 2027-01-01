# ADR 0332: One constant for each symbol code

Date: 2027-01-01

Status: Accepted

## Context

The engine and the German adapters wrote symbol codes as string literals, 136 different codes in 42
files (GitLab issue 46, step 3). A slip in a code was silent: the symbol set has no such symbol, so the
rule skips its work.

## Decision

`freemapper_adapter_api::codes` holds one constant for each code, beside the tag keys, so that the
adapters can use them. The text behind a constant is the name of its symbol. Where two norms use one
code with different meanings, there is still one constant, because the code picks its symbol through
the set and `isom-aliases.toml`.

`omap/code_guard.rs` fails when a code is written as a literal in the engine or the German adapters,
when two constants have the same code, and when the symbol files do not give a code the name of its
constant. It replaces `build/code_constants.rs`, which only checked that a constant was a symbol of
some set. The tests keep their numbers and so check the constants from outside.

## Consequences

No map changes. A new code needs a constant with the name of its symbol.
