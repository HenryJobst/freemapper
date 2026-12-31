# ADR 0314: A stopped program stops its run and frees the folder

Date: 2026-12-31

Status: Accepted, extends ADR 0090

## Context

One run per project folder is kept by the file `.freemapper-run.lock` (ADR 0090). A lock nobody
touches for 60 seconds is stale. Until then the folder is taken, also when the process that
wrote the lock is gone. The review of 2026-12-30 (GitLab issue 33) found five ways to stop the
program that left a run going, a lock behind or a panic text. A test confirmed each:

- **Ctrl+C in `select` under a run.** The run of the page is a blocking task. Ctrl+C ended the
  page, and the process waited for the task: the terminal was silent, a second Ctrl+C did
  nothing, and the run went on to its end, with a first download for many minutes.
- **An MCP client that goes away under a run.** The server stood until the run ended and held
  the folder as "an AI agent (MCP)". A new server was refused for the folder and had no job to
  ask for.
- **SIGTERM and SIGHUP.** Only Ctrl+C freed the lock. The time limit of an agent ends `run`
  with SIGTERM; its next try was refused for a minute though nothing ran.
- **A closed pipe.** `freemapper run d | head -3` ended in a panic with its text and exit code
  101. The exit codes the program promises are 0, 1, 2 and 10.
- **"Done" under a run.** Only the script of the page kept the button from ending the page.

## Decision

- **The process knows its locks.** Every `FolderLock` is listed for as long as it lives.
  `lock::release_all` removes the files of all of them, for a process that ends with
  `std::process::exit`, where no destructor runs and a run on another thread owns its lock.
- **Three signals stop the program:** Ctrl+C, SIGTERM and SIGHUP; on Windows Ctrl+C, Ctrl+Break
  and the closed console window. A command that takes a lock listens for them before it takes
  it, frees the locks and ends with 128 plus the number of the signal (130, 143, 129). The
  window (`gui`) does the same from its start.
- **The area page and the MCP server stop their run first.** They ask every run to stop and
  wait up to 5 seconds. A run looks for the request between its steps, and what it wrote before
  is whole (ADR 0060). A run in the middle of a long step is left behind: the locks are
  freed and the process ends. `select` ends with the code of the signal when it stopped a run;
  Ctrl+C beside an idle page ends it with 0, as "Done" does. The MCP server does the same when
  its input closes and ends with 0.
- **"Done" is refused under a run** with the message of a second run (409).
- **A panic is an error like any other.** `main` catches it, prints `error: internal error: …`
  with the place in the code and ends with 1; the locks are freed on the way out. A print that
  failed prints nothing, because its reader is gone, and ends the same way.

## Alternatives

- Going on without output when the pipe closes. The map would still be made, but every print
  of the program would have to go through one writer, and a person who cut the output short
  with `head` usually wants the program to end.
- Asking the system whether the process of a lock still lives. It needs `unsafe` or a
  platform crate, which the lock does without.
- Waiting for the run without a limit after Ctrl+C. A run looks for the request only between
  its steps, so under a long step the terminal would stay silent as before.

## Consequences

- After Ctrl+C, a `kill` or a closed terminal the folder is free at once.
- A run that was left behind may be in the middle of a file when the process ends. Files are
  written to a partial file and renamed (ADR 0060), so the next run finds the old file or none,
  and beside it a `.part` file that nothing reads.
- `kill -9` and a power cut still leave the lock for 60 seconds.
- The progress lines of a job that panics on the area page or in the MCP server now also give
  one `error: internal error` line on stderr, in place of the panic text of the runtime.
