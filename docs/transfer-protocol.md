# Transfer protocol, version 1

`freemapper share <dir>` offers one project on the local network. The Android app
[freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) and the browser of a tablet speak this
protocol to it. ADR 0295 has the reasons.

## Server and access

- HTTP without encryption, on one IPv4 address of the local network (10/8, 172.16/12, 192.168/16, 169.254/16; 127/8 for
  tests). The port is 8770, or one of the next twenty when it is taken, or any free one.
- The `Host` header must be `<address>:<port>`. An `Origin` header, if one is sent, must be `http://<address>:<port>`.
  Anything else gets 403.
- A connection has 15 seconds to send the head of a request, and at most 64 connections are open at once. The server
  also closes a connection that stays idle for 15 seconds, so a client that reuses one has to be ready to open a new one.
- Every path below starts with `/<token>/`. The token has 32 hex digits and is new with each start. A wrong token gets 404.
- The QR code, on the page of the desktop and in its terminal, holds `http://<address>:<port>/<token>/`.

Without the QR code a person types the address and a code of six digits:

`POST /code` with `Content-Type: application/json` and `{"code":"123456"}`

| Status | Body |
|---|---|
| 200 | `{"token":"<32 hex digits>"}` |
| 403 | `{"code":"wrong","error":"…"}` |
| 429 | `{"code":"locked","error":"…"}`: five wrong codes were sent. The right one is refused too until the next start. |

`GET /` is a page that asks for the code.

## Fetching

`GET info`

```json
{
  "protocol": 1,
  "program": "0.42.0",
  "project": { "id": "<32 hex digits>", "name": "school" },
  "files": [{ "path": "templates/slope.png", "size": 12345, "sha256": "<64 hex digits>" }]
}
```

`files` holds the `.omap` files in the project folder and all files of `templates/`, sorted by path. Backups, hidden files
and links are left out. The project id is random, stays with the project (`data/transfer-id`) and goes with every return.

`GET file/<path>` answers the bytes of one listed file, with `Content-Length`. Encode the path for a URL. Any other path
gets 404. Compare the SHA-256: the file may have changed since `info`.

`GET project.zip` answers all of them in one ZIP file, below a folder with the project's name.

## Returning

`POST return` with a ZIP file as the body: the changed files under their paths, and `return.json`:

```json
{ "protocol": 1, "project_id": "<32 hex digits>", "bases": { "school.omap": "<64 hex digits>" } }
```

`bases` holds the SHA-256 each file had when the tablet fetched it. A file without a base never replaces another.

Accepted are `.omap`, `.xmap`, `.ocd`, `.gpx`, `.png`, `.jpg`, `.pgw` and `.jgw`, in the project folder and in `templates/`,
together at most 1 GiB unpacked. One other name refuses the whole return.

The desktop first keeps the return in `returns/<date-time>/`, then applies it, then answers:

```json
{
  "protocol": 1,
  "return": "2026-12-28-141500",
  "state": "applied",
  "time": "14:15",
  "lines": ["school.omap: replaced; the old file is school.omap.bak. Objects: 1 new, 0 gone."],
  "files": [{
    "path": "school.omap", "action": "replaced", "stored_as": "school.omap",
    "new_base": "<64 hex digits>", "added": 1, "gone": 0, "unreadable": false
  }]
}
```

| `action` | When |
|---|---|
| `replaced` | The desktop's file still was the base. It is kept as `<file>.bak`. |
| `beside` | It was another one, there was no base, freemapper writes the file itself, or the map cannot be read (`unreadable`). `stored_as` names the copy, `<name>-tablet-<date-time>.<ext>`. |
| `unchanged` | The project holds the same content already, under `stored_as`. |
| `stored` | The project had no such file. |

`new_base` is the base for the next return. It is `null` when the desktop's file is another one; the old base stays then.
`added` and `gone` count map objects and are `null` where there are no two maps to compare. An edited object counts in
both. `lines` says the same for a person, in the language of `Accept-Language` or of the program.

Status 202 with `"state": "waiting"` means that the return is kept but not applied yet, for example because a map run
holds the project. `files` is missing then. The files count as sent. `GET return/<return>` answers the same way as
`POST return` until the share ends, so the app can ask later for the new bases.

A return may be sent again when its answer got lost: its files are `unchanged` then.

`POST upload?name=<file name>` takes one file as the body, for a browser. It has no base.

## Refusals

A refused request gets `{"code":"…","error":"…"}`; `error` is a sentence for the person. Nothing is kept.

| Status | `code` | Meaning |
|---|---|---|
| 409 | `other-project` | The project id is another one. |
| 400 | `other-protocol` | The sentence says whether the app or freemapper must be updated. |
| 400 | `not-accepted` | A name in the ZIP is not accepted. |
| 400 | `damaged` | The body is no whole ZIP file, or `return.json` is missing or cannot be read. |
| 413 | `too-large` | More than 1 GiB. |
| 500 | `failed` | The desktop could not read or write a file. |

## Versions

A change that an older partner would misread raises `protocol`. New fields do not; ignore the ones you do not know.
