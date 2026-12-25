#!/usr/bin/env python3
"""Review tables of translations/, as Markdown on standard output.

    scripts/translations.py CODE    key, English, that language, where it appears
    scripts/translations.py all     all languages side by side

Needs Python 3.11.
"""

import pathlib
import sys
import tomllib

FILES = pathlib.Path(__file__).resolve().parent.parent / "translations"


def read(code):
    with open(FILES / f"{code}.toml", "rb") as file:
        return tomllib.load(file)["text"]


def shown(entry):
    """A text as a table cell; the no-break spaces are marked."""
    if entry is None:
        return "*missing*"
    if isinstance(entry, dict):
        text = entry.get("text")
        if text is None:
            forms = ("one", "few", "many", "other")
            text = "<br>".join(f"{f}: {entry[f]}" for f in forms if f in entry)
    else:
        text = entry
    return text.replace("|", "\\|").replace("\u00a0", "⍽").replace("\u202f", "⸱")


def table(codes):
    english = read("en")
    others = {code: read(code) for code in codes}
    head = ["key", "en", *codes, "where it appears"]
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for key, entry in english.items():
        cells = [f"`{key}`", shown(entry)]
        cells += [shown(others[code].get(key)) for code in codes]
        cells.append(entry["where"])
        print("| " + " | ".join(cells) + " |")


def main():
    codes = sorted(p.stem for p in FILES.glob("*.toml") if p.stem != "en")
    if len(sys.argv) != 2 or sys.argv[1] not in [*codes, "all"]:
        sys.exit(f"usage: translations.py {'|'.join([*codes, 'all'])}")
    wanted = codes if sys.argv[1] == "all" else [sys.argv[1]]
    print(f"Generated from translations/ by scripts/translations.py {sys.argv[1]}.")
    print("⍽ is a no-break space, ⸱ a narrow no-break space.\n")
    table(wanted)


main()
