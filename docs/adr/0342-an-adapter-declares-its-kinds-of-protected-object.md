# ADR 0342: An adapter declares its kinds of protected object

Date: 2027-01-02

Status: Accepted, extends ADR 0341

## Context

`ProtectedObjectKind` had 76 variants in the contract crate, most of them with a country suffix (GitLab
issue 51). A new country changed the contract, and the engine named single variants.

## Decision

* The enum keeps the four kinds of German nature conservation law, which a manifest can declare, and one
  open variant `Regional(&'static RegionalKind)`.
* A `RegionalKind` holds its key (the name in `permits.json` and in the catalogs), its `order` in the notes
  and what the engine needs to know: whether the nature authority looks after the object, whether it is a
  public forest, and whether a Polish gmina establishes it. Two kinds with the same key are equal.
* Each adapter declares its kinds in `src/kinds.rs` and lists them in `ALL`.
* A manifest accepts only the four national kinds.
* A kind read back from `permits.json` is known by its key alone.

## Consequences

`permits.json` keeps schema 1, the same names and the same order; a test of the engine holds names, order
and authority of every kind. A new kind changes its adapter, the catalogs of the program and one line of
that test.
