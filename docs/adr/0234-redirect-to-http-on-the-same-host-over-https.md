# 0234. A redirect to `http` on the same host is asked over `https`

Date: 2026-12-04
Status: Accepted

## Context

Every request of an adapter goes over `https`, and each redirect target passes the same rule. On 2026-12-04
`download.geofabrik.de` began to answer its `-latest` files with `307` and a `Location` that starts with `http://`,
on its own host. freemapper refused it, so a project without a cached OSM extract could not be made. The same
file is served over `https`.

## Decision

When an `https` request is redirected to `http` on the same host, without a port, freemapper asks the target over
`https`. The rewritten address then passes the policy like any other. The rule holds for every host, not only
Geofabrik, because the mistake is one any server behind a proxy can make.

A redirect to `http` on another host, or with a port, stays refused.

## Consequences

Nothing is sent unencrypted, and the set of hosts does not grow. A server that really serves the target only over
`http` now fails with the error of the `https` request instead of "not https".
