# ADR 0345: Wallonia: pinned GlobalSign anchors for one host

Date: 2027-01-02

Status: Accepted, follows ADR 0023

## Context

`geoservices.wallonie.be` sends its leaf certificate without the intermediate. rustls does not fetch it, so
every request failed (`invalid peer certificate: UnknownIssuer`). curl on macOS hides this, because the system
fetches the intermediate. Orthophoto, buildings and permit notes of Wallonia come from this host.

## Decision

The same way as for Schleswig-Holstein (ADR 0023): `assets/tls/` holds the intermediate
`GlobalSign GCC R46 OV TLS CA 2025` (from the address in the certificate, checked against the root) and the
root `GlobalSign Root R46`. They are the only trust anchors of that one host, which follows no redirect.

## Consequences

The intermediate expires on 2029-06-23. If the SPW changes the CA before that, the requests fail with a
certificate error until `assets/tls/` is updated, even if the server then sends a full chain.
