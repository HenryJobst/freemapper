#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Takes a symbol set template for the `.gratic` export out of a file saved by gratic.app.

    gratic-symbols.py EXPORT.gratic NAME OUT.json

`crates/freemapper/src/gratic/sets/README.md` says when and how.
"""

import json
import sys
import zipfile


def main(export: str, name: str, out: str) -> None:
    with zipfile.ZipFile(export) as archive:
        document = json.loads(archive.read("gratic.json"))
    sets = [c["embedded"] for c in document["classifiers"].values() if "embedded" in c]
    if len(sets) != 1:
        sys.exit(f"{export} holds {len(sets)} symbol sets of its own, expected one")
    sets[0]["name"] = name
    with open(out, "w", encoding="utf-8", newline="\n") as file:
        file.write(json.dumps(sets[0], ensure_ascii=False, separators=(",", ":")) + "\n")
    print(f"{out}: {len(sets[0]['symbols'])} symbols, {len(sets[0]['colors'])} colours")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
