# ADR 0291: Ranges of a file are read in parallel

Status: Accepted, 2026-12-27, extends ADR 0265.

## Context

A small map in Delft needed about nine minutes, most of it for the AHN point cloud: 1522 range requests for 360 MB,
one after another. Measured, three things cost the time. The reads were sequential. Every request first asked
`basisdata.nl`, which only redirects to the object storage that holds the file; about one request in fifty waited
20 s there, while the storage answered in 71 ms (median). And the body of the redirect was not read, so ureq closed
that connection and opened a new one for the next request.

## Decision

- `Fetcher::get_ranges` reads a list of ranges and hands them over in order. By default it asks one after another; a
  fetcher that wraps another passes the call on. `HttpFetcher` asks eight at once, one thread each, and holds at most
  one answer per thread that was not taken yet. Sixteen were no faster than eight. The trait needs no `Sync`.
- The target of a redirect is kept for the further ranges of the same address, the hierarchy chunks included. The
  policy judges it on every request as before. When it fails (a signed link that ran out), the address is asked again.
- The body of a followed redirect is read, so the connection stays open.
- The Dutch point cloud uses `get_ranges`; decoding and writing stay on one thread, so a tile is the same as before.

## Consequences

The server of a point cloud sees up to eight requests at once from one user. Other adapters that read ranges one by
one (France, Great Britain, Sweden, Switzerland) gain from the kept redirect target where their service redirects,
and can move to `get_ranges` later.
