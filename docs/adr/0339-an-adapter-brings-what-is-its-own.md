# ADR 0339: An adapter brings its names, its cadastre label and its messages

Date: 2027-01-01

Status: Accepted

## Context

The contract crate `freemapper-adapter-api` changed with almost every new country and every new
warning (GitLab issue 50). The name of the cadastre stood in a `match` over `Country`, `Names` had six
fixed language fields, and all messages lay in one catalog of the contract crate. One Italian warning
touched 21 files there and rebuilt every crate.

## Decision

* `RegionInfo::cadastre_label` names the source of the buildings and the land use.
* `Names` holds the English name and a map from language code to name.
* A message that only one adapter says lies in `i18n/<language>/notes.ftl` of its crate.
  `adapter_catalog!()` declares the catalog, `note!(in …, "id")` names it, and `Note` carries it.
  Sets of extra layers and templates hand their catalog over with their message ids (`Messages`).
* What the engine or more than one adapter says stays in the shared catalog, and so do the messages of
  Berlin's sets, which the engine's tests name too.
* `testing::assert_catalog` checks a catalog in its own crate: complete in every language, used, not
  also in the shared one, and named by each of its notes. The test of the contract crate reads the
  adapter folders instead of naming them.

`Country` stays the key that tells whether an area reaches over a border. No language is dropped.

## Consequences

A new warning of an adapter changes no file of the contract crate. An id that the engine makes into a
note and that lies in an adapter's catalog needs that catalog beside it; otherwise the note reads as
its id, which the tests catch in a debug build.
