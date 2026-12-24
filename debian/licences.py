#!/usr/bin/env python3
"""Collects the licence files of the crates that are linked into the program.

Usage: licences.py OUTPUT [CARGO OPTION...]
"""

import json
import pathlib
import re
import subprocess
import sys

NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.IGNORECASE)


def cargo(*args):
    return subprocess.run(
        ["cargo", *args], check=True, capture_output=True, text=True
    ).stdout


def main():
    output, options = pathlib.Path(sys.argv[1]), sys.argv[2:]
    version = subprocess.run(
        ["rustc", "-vV"], check=True, capture_output=True, text=True
    ).stdout
    host = re.search(r"^host: (\S+)$", version, re.MULTILINE).group(1)
    linked = set()
    tree = cargo("tree", "-e", "normal", "--target", host, "--prefix", "none",
                 "--format", "{p}", *options)
    for line in tree.splitlines():
        name, number = line.split()[:2]
        linked.add((name, number.removeprefix("v")))
    metadata = json.loads(cargo("metadata", "--format-version", "1", *options))

    parts = ["Licences of the Rust libraries linked into specbar.\n"]
    bare = []
    for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        key = (package["name"], package["version"])
        if key not in linked or package["name"] == "specbar":
            continue
        directory = pathlib.Path(package["manifest_path"]).parent
        parts.append(
            f"\n{'=' * 72}\n{key[0]} {key[1]}\n"
            f"Licence: {package['license'] or 'see the files below'}\n"
            f"Authors: {', '.join(package['authors']) or 'not named'}\n"
            f"Source: {package['repository'] or 'crates.io'}\n"
        )
        files = sorted(f for f in directory.iterdir() if f.is_file() and NOTICE.match(f.name))
        for file in files:
            parts.append(f"\n--- {file.name} ---\n{file.read_text(errors='replace')}")
        if not files:
            bare.append(f"{key[0]} {key[1]}")
            parts.append("The crate ships no licence file.\n")
    output.write_text("".join(parts))
    if bare:
        print(f"licences.py: no licence file in: {', '.join(bare)}", file=sys.stderr)


if __name__ == "__main__":
    main()
