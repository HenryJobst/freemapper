# 0295. A project to an Android tablet and back

Date: 2026-12-28

## Status

Accepted

## Context

A mapper corrects the base map in the terrain with OpenOrienteering Mapper (OOM) on an Android tablet and goes on in OOM on
the desktop. Until now the files went there and back by hand. OOM looks for its maps in the folder `OOMapper`, rewrites
the whole file on every save and cannot merge two states of a map.

Three ways were considered: a folder kept in step by Syncthing (set up by hand on every device, conflicts become
copies), the browser alone (each ZIP file is unpacked by hand) and a small app of our own. The user picked the app, with
the browser as the fallback. A prototype on 2026-12-27 showed that OOM opens and saves files another app put there.

## Decision

- `freemapper share <dir>` serves one project over HTTP on an address of the local network, until Ctrl+C. The protocol is in
  [docs/transfer-protocol.md](../transfer-protocol.md). The app lives in the repository freemapper-transfer.
- Two servers run. The tablet's has a token in its paths. The page with the QR code and the code of six digits stays on
  127.0.0.1 with a token of its own. The code can be tried five times.
- Only addresses of private ranges are taken. The default is the address the system would send from.
- A return is written to `returns/<date-time>/` and flushed to the disk before anything else happens. freemapper never
  deletes that folder. Then it is applied under the project lock (ADR 0090). While a run holds the lock it waits, over the end
  of the share too.
- A returned file replaces the desktop's only if that one still has the hash it had when the tablet fetched it, and only
  after a backup. Otherwise it is stored beside it. Files freemapper writes itself, maps that cannot be read to their end and
  files from the browser never replace anything. The hash is taken once more after the backup, in case OOM saved meanwhile.
- `qrcodegen` draws the QR code, on the page and in the terminal (black on white, only when the output is a terminal). It has
  no dependencies.

## Consequences

Work is not lost on either side, but nothing is merged: after changes on both sides there are two maps, and the person joins
them in OOM.

The transfer is not encrypted. A certificate for an address in a home network would only bring browser warnings. The page,
the terminal and the manual say to use one's own network.

A device in the same network can keep the share from answering by opening many connections, also without the token. No
work is lost then: a return counts as sent only after the answer. A limit belongs in freemapper-core's web server.

`returns/` grows until the person deletes it.

A map that is open in OOM on the desktop does not notice that it was replaced, and saving there writes the old state over
the new one. The page says so, and the return is still in `returns/`.

Source: `docs/superpowers/specs/2026-12-27-transfer-design.md`
