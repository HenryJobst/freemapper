# ADR 0341: An adapter writes the hints of its country

Date: 2027-01-02

Status: Accepted, extends ADR 0339

## Context

The permit notes of a country outside Germany were code of the engine: one function per country, picked by
a list of country codes (GitLab issue 51). The notes for Norway changed 40 files, 4 of them in the crate of
the adapter.

## Decision

* The contract crate holds `Hint`, `HintFacts` (what the sources found, as far as a country's hints need
  it) and `HintRules`.
* `RegionAdapter::hint_rules` returns the rules of a region. They name their country, list the ids they can
  write and hold a function from the facts to the hints.
* Where sources of several countries are on one map, the rules with the highest `rank` write the hints. The
  ranks keep the order the engine had. Sources that name no country get the rules without one (Poland).
* The engine puts the operators of parks and schools from OpenStreetMap between the leading and the
  trailing hints and drops repeated hints.
* The German hints stay in the engine.
* `RegionAdapter::admin_code_label` says which register the code of an administrative unit belongs to. It
  replaces a `match` over adapter ids in the CLI, which labelled every other code "TERYT", the Polish
  register, also the codes of Belgium and Austria.

There is no rule language for hints, and the manifest format is unchanged.

## Consequences

The hints of a new country change its crate, the catalogs of the program and the documentation. The four ids
whose missing arguments the CLI fills in, and the ids that name municipalities, stay in the contract crate.
`permits.json` keeps schema 1. The tests of the hints stay in the engine.
