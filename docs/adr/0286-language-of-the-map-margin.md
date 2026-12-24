# ADR 0286: The language of the map margin is a setting of the project

Status: Accepted, 2026-12-24. Changes `build::peripheral` and the project file.

## Context

The text on the margin of a map (the line "Maßstab 1:4000 · Äquidistanz 2 m" and the credit lines of OpenStreetMap
and freemapper) was German in the code. A person who ran freemapper with `--lang en` got an English program and a
German margin. The margin belongs to the map, not to the program: a map keeps the language it was made in when it is
passed on or exported again later, and the golden files and the examples must not change with the language of the
call.

## Decision

`freemapper.toml` has an optional key `map_language` (`de` or `en`). Without it the margin is German, as before, so
every existing project and every example stays as it is. `init` writes the key: the value of `--map-language de|en`
(also on `derive` and `run`), else the program language of the call (`--lang`, `FREEMAPPER_LANG`, the system
language; German for German, English for every other language). The margin has two languages only; the credit
lines of the data adapters are not translated.

In English the margin reads "Scale 1:4000 · Contour interval 2.5 m", "© OpenStreetMap contributors, ODbL" and
"Created with freemapper – <repository>". The key is part of the fingerprint of the project, so the map preview
notices a change. The area page, the MCP tool `create_project` and the CLI write the key through the same helper. The MCP tools
`create_project` and `start_pipeline` also take the parameter `map_language` (`de` or `en`).

## Consequences

- A new project made with `--lang en` has an English margin; one made with `--lang de` a German one. Changing the key
  and exporting again with `--force` renews the margin.
- A project of an older version has no key and stays German, whatever language the program runs in.
- The PDF source block accepts the freemapper credit line in either language as its last line.
