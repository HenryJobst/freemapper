# ADR 0322: The engine holds every fetch of an adapter to its hosts

Date: 2026-12-31

Status: Accepted, extends ADR 0106

## Context

ADR 0106 gives every adapter a policy, the hosts of its manifest, and says that whatever is
asked for an adapter goes through a fetcher bound to it. The engine did that for six things
it fetches for an adapter: the point clouds, the sets of extra layers, the raster templates,
the trees, the NAS service and the permit sources (`adapters::asking`). For the two largest it
did not. The raster fetch and the cadastre got the fetcher as it came, and so did the list of
the files a person downloads by hand.

So every adapter put its own fetcher behind its own policy. The review of 2026-12-30 (GitLab
issue 43) found the private structs `GuardedRasters` and `GuardedClouds`, 20 of them in 14
crates when they were taken out, and as many places that built `AdapterEnv` again field by
field around the wrapped fetcher. The cadastre sources and two raster backends wrapped the
fetcher in place. The general wrappers stood in `freemapper-manifest/src/guard.rs`, a crate
most adapter crates may not use.

An adapter that forgot its wrapper had no host list for its largest downloads, and no test
would have said so. The test over the whole registry asked only whether an adapter has a
policy. A new field of `AdapterEnv` meant 20 edits.

## Decision

- The engine binds the fetcher to `RegionAdapter::policy` before it asks any backend of an
  adapter. Three places were missing and have it now: the raster fetch
  (`adapters::fetch_rasters`), the list of manual downloads (`adapters::manual_downloads`) and
  the cadastre, where each region an area touches is asked behind its own policy
  (`sources::alkis`). `adapters::asking_in` does it for a fetch that takes an `AdapterEnv`.
- No adapter puts its fetcher behind its policy. The private structs and `guard.rs` are gone.
- `AdapterEnv::with_fetcher` gives the same surroundings with another fetcher. A backend that
  wraps the fetcher for a reason of its own uses it: Denmark and Finland add their API key to
  every address (`KeyedRasters`, `KeyedClouds`), France asks its rasters in the zone of the
  map (`Wgs84Zone`). No adapter builds an `AdapterEnv` from the fields of another.
- A test that calls a backend of an adapter itself gets the fetcher as the engine hands it
  over with `testing::held(adapter, fetcher)`.

## Consequences

- An adapter cannot forget the host list, because it is not the adapter's to apply. Three
  tests with a probe adapter whose rasters, manual downloads and cadastre ask a host it does
  not name hold the three places: the request is refused and never sent.
- A test over the whole registry runs the raster fetch of every built-in adapter with a
  fetcher that writes down behind which policy each request came. Every request must come
  behind the policy of its adapter. Denmark and Finland ask nothing there, because the test
  has no API key; the probe holds for them as for all.
- A backend called outside the engine, by a test or a tool, asks without a host list unless
  the caller binds the fetcher. The engine is the only caller in the program.
- The policy a backend is held to is the one `policy()` returns. The wrappers used a copy of
  the same policy, so no request is allowed or refused that was not before, and no map
  changes.

Source: GitLab issue 43 (review of 2026-12-30, architecture, finding 1).
