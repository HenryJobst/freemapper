# English first: website and repositories

Date: 2027-01-01. Status: proposed.

## Intent

The focus of the suite is international, but freemapper.de and the repositories show German first and English
behind `/en/` and `.en.md`. A visitor who follows the outage link in a Czech or French program message lands on a
German page. English becomes the first language; German stays complete.

The address `https://freemapper.de/en` is advertised in international posts and must keep working.

## Approaches

1. **English at the root, German under `/de/`, redirects from `/en/`** (chosen). Every English page exists once.
2. English stays under `/en/`, the root redirects there. Little work, but the root is not a page of its own.
3. Both `/` and `/en/` serve English. Two copies of every page and canonical links to keep right.

## Website (`freemapper-site`)

- `default_language = "en"`. Content files are renamed (`X.md` to `X.de.md`, `X.en.md` to `X.md`). Base names stay
  (`beispiele.md` then holds the English text), so `get_url(path='@/…')` does not change.
- Slugs stay as they are. English: `/examples/`, `/support/`, `/legal-notice/`, `/privacy/`, `/handbuch/`,
  `/aenderungen/`, `/freemapper/`. German: the same paths as today with `/de/` in front. No other renaming.
- A script after `zola build` writes redirect pages (GitHub Pages has no 301): meta refresh, canonical link, and a
  script line that keeps query and fragment.
  - `/en/<path>` to `/<path>` for every English page, the alias `/en/app/` included.
  - Every old German address to `/de/<path>`, unless an English page now has that address. There (`/`,
    `/freemapper/`, `/handbuch/`, chapters with the same slug such as `11-ocad`) English shows, with the language
    switch.
- `/app/` leads to the English page; German texts link `/de/app/`.
- The 404 page is English first. The start-page test in `base.html` uses `/de/`.
- No redirect by browser language.
- `docs.py`, `examples.py` and the templates accept both file layouts of a repository: German is `X.de.md` if it
  exists, else `X.md`; English is `X.md` if `X.de.md` exists, else `X.en.md`. Manuals are built from release tags,
  so the old layout stays until every program has a release. Files with names of their own per language
  (`deutschland.md`, `germany.en.md`) are looked up under both English names.

## Repositories

`freemapper`, `freemapper-core`, `freemapper-courseplan`, `freemapper-print`, `freemapper-transfer`.

- Every pair `X.md` (German) and `X.en.md` becomes `X.md` (English) and `X.de.md`: README, CHANGELOG, CONTRIBUTING,
  the example pages (`layers.md` too) and `rules/README.md`. Pairs with two names keep the German name and drop
  `.en` from the English one (`germany.md`, `background.md`). Files already named `de`/`en` (manuals, adapter docs)
  stay.
- A one-line `README.en.md` at each repository root points to `README.md`, for links from outside.
- Scripts that name the files follow: `badges.sh`, `check.sh`, `layer-pages.py`, the release workflows (archive
  contents, release notes from `CHANGELOG.md`, the sentence that names the READMEs), `release-tag.sh`, tests that
  read a README, and `AGENTS.md`.
- The German program messages link `https://freemapper.de/de/`; the other languages keep `https://freemapper.de/`.
- GitHub repository descriptions put English first.
- One ADR in `freemapper` records the rule; each changelog gets an entry.

## Order

1. Website, able to read both layouts. Deploy.
2. `freemapper`, then the other four, one PR each. A repository is switched only when no other branch or PR with
   changelog changes is open there: the two changelogs swap names, and git would merge text into the wrong language.
3. Descriptions.

## Checks

- Before the change, save the addresses of the live sitemap and the aliases. After it, every one of them exists in
  the build, as a page or as a redirect to an existing page; all `/en/` ones lead to English.
- `zola check`, the start-page size budget, each repository's `scripts/check.sh` and CI.

## Out of scope

New or changed translations, the program's language choice, ADRs, issue texts, `freemapper-instagram`.

## Accepted costs

The address bar shows `freemapper.de/` after `/en`. Search engines may rank the German pages lower for a while.
