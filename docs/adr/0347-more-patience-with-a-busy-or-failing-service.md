# ADR 0347: More patience with a busy or failing service

Date: 2027-01-02

Status: Accepted, extends ADR 0186

## Context

A request of a run waited 2 and 4 seconds between its three attempts, also when the service said it was busy.
A short outage of a geodata service often lasts longer. The service check asked every address once.

## Decision

* Every request that meets 503, 429 or 408 waits 5 and 15 seconds, as large downloads already did. A
  `Retry-After` of the service still counts, up to 10 seconds for a small request.
* The service check asks a service that answers an error twice more, after 5 and 15 seconds. A missing
  address, a refusal and a connection that never came about are not asked again.

## Consequences

When a service is gone, the warning comes up to 14 seconds later per request, and the place search waits as
long on a busy service. A nightly check with many failing services takes a few minutes longer.
