# ADR 0333: English is the first language of the repositories and the website

Date: 2027-01-01

Status: Accepted

## Context

German stood under the plain name (`README.md`, `CHANGELOG.md`, `freemapper.de/`), English beside it
(`README.en.md`, `freemapper.de/en/`). freemapper now maps many countries, and most of its readers do not
read German.

## Decision

`X.md` is English and `X.de.md` German, in all code repositories of the suite. `freemapper.de/` is English,
German is under `/de/`, and every former address leads on. The user manual keeps `docs/manual/en.md` and
`de.md`. A one-line `README.en.md` stays in the root and in `examples/` for links from outside.

## Consequences

A changelog entry from an older branch lands in the file of the other language after a merge and has to be
moved. German links in posts and in released programs show English pages, with the switch to German in the
header. ADRs and plans keep the file names they were written with, only their links follow.

Source: `docs/superpowers/specs/2027-01-01-english-first-design.md`
