# 0301. Open in Gratic without a key

Date: 2026-12-30

## Status

Accepted

## Context

[Gratic](https://gratic.app) is a map editor in the browser that reads `.omap` files. A map of freemapper could be
loaded there by hand. Its partner API needs a secret key on a server, which freemapper does not have: it runs on the
computer of the person, and its source is public. Since 2026-12-30 Gratic also takes a map
[without a key](https://gratic.app/partners#4-without-a-key): the program makes up a one-time code, the person presses
"Accept" in the browser, and the program sends the file with the code (#700).

## Decision

- The area page and the native window have the button "Open in Gratic" as soon as the project has a map. A dialog says
  what is sent and that an account is needed. Without the click there is no request to Gratic.
- Only the base map goes, as it lies in the project folder, with the corrections of the person. Gratic leaves templates
  behind, so the candidate layers do not arrive (#703). The training map is not offered: it is made for printing.
- The link in the browser carries the SHA-256 of the code. The code goes only into the `Authorization` header of the two
  requests to `api.gratic.app`. Neither is logged, and the link is not shown when the browser does not open, because
  whoever opens it first can take the map into their own account. The page gets the link once, in the answer to the start.
- A map that may hold data with a restriction on publication (ADR 0292) gives a warning in the dialog and goes all the
  same: it lands in the account of the person, who answers for it. The warning follows the region and the map file, not the
  settings, because a kept map can be older than they are. So a Swedish map from open sources only gives it too.
- The agent connects to public addresses only (ADR 0106) and follows no redirect. After a lost answer Gratic is asked
  what became of the map before it is sent again.
- On Windows links open through `rundll32 url.dll,FileProtocolHandler`, no longer through `explorer`.

There is no command and no MCP tool for it. Both can be added when someone asks.

## Consequences

Every transfer makes a new map in Gratic, and changes made there do not come back. Maps above 13 MB are refused before
the browser opens. The limits and the wording of refusals are those of Gratic and can change without a release of freemapper.

Source: issue #700, the description of Gratic read on 2026-12-30, decisions of the user on 2026-12-30.
