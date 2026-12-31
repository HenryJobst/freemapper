# ADR 0323: A country adapter is a shell and what is its own

Date: 2026-12-31

Status: Accepted

## Context

The review of 2026-12-30 (GitLab issue 48) counted what a new country costs. Its crate repeated
the same fields, the reading of the OSM extract from the outline, the host policy and the
registration, and about thirteen files outside the crate changed, most of them for bookkeeping:
tests that counted the registry or took adapters by position, and a row per crate in the
architecture gate. The adapters of Norway, Denmark and Emilia-Romagna were between a third and
two thirds such scaffolding, and the next one was copied from the last.

## Decision

`freemapper_sources::shell` holds `RegionShell` (info, declared, policy, boundary), built from
`RegionFacts`, the outline and the hosts, and a `register_with_hosts` for any adapter. A country
with one region keeps its zone, its credits and its backends. `RegionShell::new` takes the boundary
and the extract apart, for Austria and Czechia, which keep them in two files.

It lives with the source readers and not in the api crate, as the issue first proposed: the
outline is read and projected there already, and the api crate would gain a GeoJSON dependency.

Tests find adapters by id and compare with `builtin()`. The architecture gate gives every
`freemapper-adapters-*` crate the api and the source readers; a crate that needs more has its own
row. The name of a cadastre stands beside the variants of `Country`.

`adapters/mod.rs` keeps the written list of registrations, without a macro, and one test pins the
registry order.

## Consequences

A new country changes outside its crate the registration and the id in the order test, `Country`,
the Cargo files and the documentation. Adapters with several regions (France, Spain, Great
Britain, the German states) keep their own shape.
