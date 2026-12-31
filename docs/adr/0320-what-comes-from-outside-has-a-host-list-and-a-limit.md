# ADR 0320: What comes from outside has a host list and a limit

Date: 2026-12-31

Status: Accepted, extends ADR 0106 and ADR 0295

## Context

The security review of 2026-12-30 (GitLab issue 38) found nothing it could exploit. It found
four places where a rule the program states did not hold everywhere. A test showed each before
the fix.

- **Requests without an adapter.** ADR 0106 gives the requests that belong to no adapter a
  fixed list of hosts (`UrlPolicy::core()`). Nothing used it. The place search and the OSM
  extract went through a fetcher without a policy, whose HTTP client follows ten redirects
  and takes `http` as well. On 2026-12-04 Geofabrik answered its `-latest` files with a
  redirect to `http` (ADR 0234); on 2026-12-31 it redirects to `https`. While a server sends
  such a redirect, the extract comes without TLS, and whoever sits on the way can hand
  freemapper another one. The aerial photo of the window was asked the same way, though it is
  a request for an adapter.
- **A login and a folder adapter.** A folder adapter may not declare `[auth]`. It could name
  the login host of a built-in adapter in `[net] hosts` all the same, and its requests to that
  host then carried the login of the person. The login went to the real host only; what the
  folder asked there, it asked in the person's name.
- **The path `geojson` of the MCP tool `create_project`.** The server read the file whole,
  whatever it was. A device or a pipe is read without end, on the thread that answers the
  other calls. The rule that refuses the home folder compared the path as written, so
  `~/maps/..` passed.
- **A return of `share`.** It had a limit for its bytes and none for the number of its files.
  A device with the token could send a hundred thousand empty files with accepted names.

## Decision

- The place search (`find_places`, `place_area`) and the OSM extract (`fetch_extract`) bind
  the fetcher they are handed to `UrlPolicy::core()` themselves. Whoever calls them cannot
  leave it out. The requests and their redirects stay on the three core hosts; a redirect to
  `http` on the same host is asked over `https` (ADR 0234), any other is refused.
- An aerial photo layer of the window carries the policy of the first region that names its
  service, and its tiles are asked under it. A region whose policy does not name the host of
  its service has no layer; a test holds that no region of the program loses one. A region
  without a policy is held to the host of its service alone.
- The agents of a fetcher ask over `https` only (`https_only`), with a policy or without one.
  What the client refuses for that is `FetchError::NotAllowed`, as for every other request
  freemapper does not send, so it is not asked again.
- A login carries the policy of the adapter that declares it. A fetcher bound to another
  policy does not get it, though that policy names the host.
- The file of a map area the MCP server reads is a regular file of at most 4 MiB, read on a
  blocking thread. An area of 4 km with a corner every metre is far below that. A path is
  compared with the home folder after `.` and `..` are taken out of it, by its text alone;
  links are not followed.
- A return holds at most 1000 files. The count is judged from the directory of the ZIP,
  before the folder of the return exists. The app gets the code `too-large`, which it knows,
  with a text of its own.

## Consequences

- A service of the place search or of Geofabrik that moves to another host fails with "the
  host is not one of the declared hosts" until a release names it. There is no `allow-host`
  for the core list.
- A fetcher without a policy is still built by the commands, and the adapters bind it. No
  request of the program is left that goes through it unbound; `https_only` holds for the day
  one is added.
- The command line reads `--geojson` as before, also from a pipe: there the person names the
  file.
- A return is not refused for little free space. A return that does not fit fails while it is
  written and leaves nothing (ADR 0295), and a refusal by a reserve would turn away the work
  of a day in the terrain on a computer that could still hold it.
- A folder adapter that needs the data of a login host has to be built in.
