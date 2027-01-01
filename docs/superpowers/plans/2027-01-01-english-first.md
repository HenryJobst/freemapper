# English First Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** English is the first language of freemapper.de and of the five code repositories; every old address keeps working.

**Architecture:** The site first learns to read both file layouts of a repository, then switches its default language and writes redirect pages from a snapshot of the old addresses. The repositories are renamed afterwards, one PR each, with one rename script.

**Tech Stack:** Zola 0.23.6, Python 3 (stdlib only, `unittest`), Bash, GitHub Actions.

**Spec:** `docs/superpowers/specs/2027-01-01-english-first-design.md`

## Global Constraints

- `https://freemapper.de/en` and every other address of today's site stays reachable (page or redirect).
- Slugs do not change; German gets the prefix `/de/`.
- Old layout: `X.md` German, `X.en.md` English. New layout: `X.md` English, `X.de.md` German. A checkout is in the new layout when `README.de.md` (or `CHANGELOG.de.md`) exists.
- Worktrees only; other sessions use the main checkouts. Merge `main`, never rebase after a push, never force.
- Before a task starts in a repository: no other branch or PR there with changes to the files the task renames. Ask the sessions "Suedtirol-Trentino", "Review" and "Worktree mit Belgien".
- Commit and PR trailers as the session defines them.

## Review Focus

- A manual built from an old release tag after the switch: links to README and changelog still land on the site page of the right language.
- `/en/...#anchor` and `?query`: the redirect keeps both.
- An old address whose page no longer exists (renamed manual chapter): it leads to the nearest parent, not to a 404.
- A German chapter link whose path English also has (`11-ocad`): no redirect page overwrites the English page.
- A changelog entry merged from an older branch lands in the file of its language.

---

### Task 1: Site reads both layouts (`freemapper-site`) — done, site PR #82

Wait for "Suedtirol-Trentino" to report its site change on `main`.

**Files:** Create `scripts/layout.py`, `scripts/test_layout.py`. Modify `scripts/examples.py`, `scripts/fetch-examples.sh`, `scripts/docs.py`, `scripts/fetch-docs.sh`, `templates/example-card.html`, `templates/changelog.html`, `.github/workflows/deploy.yml`.

**Interfaces — Produces:**
- `layout.pair(root: Path, stem: str) -> dict[str, str]`: file names `{"de": ..., "en": ...}` for `README`, `CHANGELOG`, `layers`.
- `layout.first(root: Path, *names: str) -> Path`: the first that exists.
- `data/examples.json` gains `"layers": {"de": name, "en": name}`.
- Changelog pages carry `extra.source`, the file name in the repository.

- [ ] Test: `pair(new_checkout, "CHANGELOG") == {"de": "CHANGELOG.de.md", "en": "CHANGELOG.md"}`; `pair(old_checkout, "CHANGELOG") == {"de": "CHANGELOG.md", "en": "CHANGELOG.en.md"}`; for `layers` the checkout's `README.de.md` decides; `first(dir, "germany.md", "germany.en.md")` finds the old name when only it exists.
- [ ] Run `python3 -m unittest discover -s scripts`: fails, no module `layout`.
- [ ] Implement `layout.py`; use it in `examples.py` (README, `germany`, `layers`) and `docs.py` (changelog input, link targets for README and CHANGELOG, `extra.source`).
- [ ] Fetch scripts: sparse checkout lists the files of both layouts. Templates take the names from the data. `deploy.yml` runs the unittest command.
- [ ] Verify: `scripts/fetch-releases.sh && scripts/fetch-examples.sh && scripts/fetch-status.sh && scripts/fetch-docs.sh && zola build` on the old layout; `diff -r` of `public/` before and after this task shows no change.
- [ ] Commit.

### Task 2: English at the root, redirects (`freemapper-site`) — done, live 2027-01-01

**Files:** Create `scripts/redirects.py`, `scripts/test_redirects.py`, `scripts/old-urls.txt`. Modify `config.toml`, all `content/**/*.md` (renames), `templates/{base,404,docs-index,manual,status-notice}.html` as needed, `scripts/docs.py`, `.github/workflows/deploy.yml`.

**Interfaces — Consumes:** `layout.pair`. **Produces:** `redirects.target(old: str, new: set[str]) -> str | None` and `redirects.write(public: Path, old_urls: list[str]) -> int` (pages written).

- [ ] Snapshot before any change: build `main`, write every directory with an `index.html` as a path (`/en/app/` included) to `scripts/old-urls.txt`, sorted.
- [ ] Tests:
```python
new = {"/", "/examples/", "/handbuch/", "/handbuch/freemapper/", "/handbuch/freemapper/11-ocad/", "/de/", "/de/beispiele/", "/app/"}
assert target("/en/", new) == "/"
assert target("/en/examples/", new) == "/examples/"
assert target("/en/app/", new) == "/app/"
assert target("/beispiele/", new) == "/de/beispiele/"
assert target("/handbuch/freemapper/11-ocad/", new) is None      # English page has the address
assert target("/en/handbuch/freemapper/99-gone/", new) == "/handbuch/freemapper/"
```
  and for `write`: an existing `index.html` is never overwritten; the stub holds `<meta http-equiv="refresh" content="0; url=/examples/">`, `<link rel="canonical" href="https://freemapper.de/examples/">` and `location.replace("/examples/" + location.search + location.hash)`, the script ahead of the meta tag.
- [ ] Run the tests: fail. Implement `redirects.py`; run: pass.
- [ ] Switch: `default_language = "en"`; `[translations]` becomes English and `[languages.de]` gets the German strings; `git mv X.md X.de.md`, then `git mv X.en.md X.md`. Paths: states page `examples/states` and `de/beispiele/bundeslaender`; aliases `["app"]` (English) and `["de/app"]` (German). German content links that name `/app/` get `/de/app/`. Suffixes in `docs.py` and `docs-index.html` flip to `.de`. `base.html`: home is `/` or `/de/`. `404.html`: `lang="en"`, English first.
- [ ] `deploy.yml`: run `python3 scripts/redirects.py public scripts/old-urls.txt` after `zola check`.
- [ ] Verify: every line of `old-urls.txt` has `public<line>index.html`; every refresh target exists; `grep -l 'lang="de"'` finds nothing outside `public/de/` except 404 and redirects to it; `zola check` and the size budget pass.
- [ ] Commit, PR, merge when green. After the deploy: `curl` `/`, `/en/`, `/en/examples/`, `/de/`, `/beispiele/`.

### Task 3: Rename `freemapper`

Needs Task 2 live and a window without an open changelog branch.

**Files:** Create `docs/adr/<next>-english-first.md` and, outside the repository, `<scratchpad>/rename-docs.py`. Rename every `X.md`/`X.en.md` pair outside `docs/superpowers` and `docs/adr`, plus `germany.en.md`, `background.en.md`, `compare.en.md`, `international.en.md` to names without `.en`. Modify `scripts/{badges.sh,check.sh,layer-pages.py}`, `.github/workflows/release.yml` (lines 97, 261–273), `AGENTS.md`, `crates/freemapper-cli/i18n/de/freemapper.ftl`.

**Interfaces — Produces:** `rename-docs.py <repo dir>`: renames the pairs with `git mv` and rewrites relative links in all tracked Markdown so that German pages keep pointing at German pages and English at English; prints each change. Used again in Task 4.

- [ ] Write and run the script; add the one-line `README.en.md` stub: `This page moved to [README.md](README.md).`
- [ ] Ruling from the site review: `examples/README.en.md` gets the same one-line stub (the English manual of v0.42.0 links it on `main`). Check that the link of `freemapper-site`'s support page to `#readme` still names the badge. Run the site deploy right after the merge, else the "Layers" links of the gallery 404 until the next daily build.
- [ ] Adapt the scripts: `badges.sh` handles `README.md` (English) and `README.de.md`; `gate_changelog` reads the German headings from `CHANGELOG.de.md`; release archives hold `README.md README.de.md CHANGELOG.md CHANGELOG.de.md`; release notes read `CHANGELOG.md`.
- [ ] German message: `https://freemapper.de/de/`. ADR, changelog entry in both files.
- [ ] Verify: `git grep -n '\.en\.md'` shows only history (ADRs, superpowers, old changelog entries) and the stub; `scripts/check.sh`, `scripts/layer-pages.py` without a diff, `cargo test --workspace --locked`; site build against this branch's checkout.
- [ ] Commit, PR, merge when green; watch `ci.yml` on `main`; run the site deploy. Tell the sessions: German entries now go into `CHANGELOG.de.md`.

### Task 4: Rename `freemapper-core`, `-courseplan`, `-print`, `-transfer`

One worktree and PR per repository, same steps as Task 3 with `rename-docs.py`.

- core: `scripts/{badges.sh,check.sh}`.
- courseplan, print: `scripts/{badges.sh,check.sh}`, `release.yml` (archive contents, notes source, the sentence naming the READMEs), `AGENTS.md`.
- transfer: `scripts/{badges.sh,check.sh,release-tag.sh}`, `release.yml` line 92, `AGENTS.md`.
- [ ] Per repository: the `git grep` check, `scripts/check.sh`, the repository's tests, CI green, site deploy green.

### Task 5: Descriptions and notes

- [ ] `gh repo edit` for the six public repositories: English sentence first.
- [ ] Project memory: the new layout and where German changelog entries go.
