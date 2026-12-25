#!/usr/bin/env python3
"""Make a release: version numbers, changelogs, checks, Debian package, commit and tag.

    scripts/release.py VERSION [--dry-run] [--no-package]

    --dry-run      do everything but the last step: `main` gets no commit and no tag
    --no-package   leave the Debian package out (it needs debhelper)

What is new comes from "## Unreleased" in CHANGELOG.md, which is written by hand. Everything is
done in a git worktree of its own under target/dist/, so when a step fails nothing has changed.
Only at the end does `main` move to the release's commit and get the tag vVERSION. Nothing is ever
pushed. The files are left in target/dist/VERSION/. See docs/releasing.md.
"""

import argparse
import datetime
import email.utils
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import sys
import textwrap
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
UNRELEASED = "## Unreleased\n"


def run(*command, cwd=ROOT, **more):
    print("+", " ".join(map(str, command)), flush=True)
    subprocess.run(command, cwd=cwd, check=True, **more)


def output(*command, cwd=ROOT):
    return subprocess.run(command, cwd=cwd, check=True, text=True, stdout=subprocess.PIPE).stdout


def number(version):
    return tuple(map(int, version.split(".")))


def once(path, pattern, new):
    """Replaces the one place in a file that `pattern` finds."""
    text, count = re.subn(pattern, lambda _: new, path.read_text(), flags=re.M)
    if count != 1:
        sys.exit(f"{path.name}: expected one {pattern!r}, found {count}")
    path.write_text(text)


def notes():
    """What CHANGELOG.md has under "Unreleased"."""
    _, found, rest = (ROOT / "CHANGELOG.md").read_text().partition(UNRELEASED)
    if not found:
        sys.exit('CHANGELOG.md has no "## Unreleased"')
    return re.split(r"^## ", rest, flags=re.M)[0].strip()


def bullets(text):
    """The items of a Markdown list, each as one plain line."""
    items = []
    for line in text.splitlines():
        if line.startswith("- "):
            items.append(line[2:].strip())
        elif line.startswith("  ") and items:
            items[-1] += " " + line.strip()
    plain = [re.sub(r"\[([^]]*)\]\([^)]*\)", r"\1", item) for item in items]
    return [re.sub(r"\*\*|`", "", item) for item in plain]


def check_start(version, package):
    """Ends the program if there cannot be a release. Returns the options for the package."""
    if not re.fullmatch(r"(0|[1-9]\d*)(\.(0|[1-9]\d*)){2}", version):
        sys.exit(f"{version}: expected MAJOR.MINOR.PATCH, such as 0.2.0")
    if output("git", "branch", "--show-current").strip() != "main":
        sys.exit("not on the branch main")
    if changed := output("git", "status", "--porcelain"):
        sys.exit(f"there are changes that are not committed:\n{changed}")
    tags = output("git", "tag", "--list", "v*").split()
    released = [t[1:] for t in tags if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    last = max(released, key=number, default=None)
    if last and number(version) <= number(last):
        sys.exit(f"{version} is not newer than the last release, {last}")
    current = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    if number(version) < number(current):
        sys.exit(f"{version} is older than the {current} of Cargo.toml")
    if not bullets(notes()):
        since = [f"v{last}..HEAD"] if last else []
        print(output("git", "log", "--format=  %h %s", *since))
        sys.exit('Nothing is under "## Unreleased" in CHANGELOG.md. The commits are above.')
    return package_options() if package else None


def package_options():
    for tool in ("dpkg-buildpackage", "dpkg-checkbuilddeps"):
        if not shutil.which(tool):
            sys.exit(f"{tool} is missing: install dpkg-dev, or use --no-package")
    result = subprocess.run(["dpkg-checkbuilddeps"], cwd=ROOT, text=True, stderr=subprocess.PIPE)
    if result.returncode == 0:
        return []
    names = result.stderr.rpartition("dependencies:")[2]
    missing = set(re.sub(r"\([^)]*\)", "", names).split())
    # These may come from rustup. An old one is refused by cargo itself (`rust-version`).
    if missing and missing <= {"cargo", "rustc"} and shutil.which("cargo"):
        return ["-d"]
    sys.exit(f"{result.stderr.strip()}\nInstall what is missing, or use --no-package.")


def write_version(tree, version, now):
    old = tomllib.loads((tree / "Cargo.toml").read_text())["package"]["version"]
    dotted = re.escape(old)
    once(tree / "Cargo.toml", rf'^version = "{dotted}"$', f'version = "{version}"')
    once(
        tree / "Cargo.lock",
        rf'^name = "specbar"\nversion = "{dotted}"$',
        f'name = "specbar"\nversion = "{version}"',
    )
    once(
        tree / "debian/specbar.1",
        r'^\.TH SPECBAR 1 "[^"]*" "specbar [^"]*"',
        f'.TH SPECBAR 1 "{now:%Y-%m-%d}" "specbar {version}"',
    )
    once(
        tree / "CHANGELOG.md",
        rf"^{UNRELEASED}",
        f"{UNRELEASED}\n## {version} ({now:%Y-%m-%d})\n",
    )
    changelog = tree / "debian/changelog"
    old = changelog.read_text()
    # An entry that was never released gives way to this one.
    if re.match(r"\S+ \([^)]*\) UNRELEASED;", old):
        old = re.split(r"^ -- .*\n\n?", old, maxsplit=1, flags=re.M)[1]
    maintainer = re.search(r"^Maintainer: (.*)$", (tree / "debian/control").read_text(), re.M)[1]
    items = [
        textwrap.fill(item, 78, initial_indent="  * ", subsequent_indent="    ")
        for item in bullets(notes())
    ]
    entry = [f"specbar ({version}) unstable; urgency=medium", "", *items, ""]
    entry += [f" -- {maintainer}  {email.utils.format_datetime(now)}", ""]
    changelog.write_text("\n".join(entry) + ("\n" + old if old.strip() else ""))


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("version")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--no-package", action="store_true")
    args = parser.parse_args()
    version, tag = args.version, f"v{args.version}"
    options = check_start(version, not args.no_package)

    dist = ROOT / "target/dist" / version
    tree = dist / f"specbar-{version}"
    # Of an earlier try.
    if dist.exists():
        shutil.rmtree(dist)
    run("git", "worktree", "prune")
    dist.mkdir(parents=True)
    run("git", "worktree", "add", "--quiet", "--detach", tree, "HEAD")
    try:
        write_version(tree, version, datetime.datetime.now().astimezone().replace(microsecond=0))
        run("git", "--no-pager", "diff", "--stat", cwd=tree)
        shared = {**os.environ, "CARGO_TARGET_DIR": str(ROOT / "target")}
        run("cargo", "fmt", "--check", cwd=tree, env=shared)
        run(
            *("cargo", "clippy", "--locked", "--all-targets", "--", "-D", "warnings"),
            cwd=tree,
            env=shared,
        )
        run("cargo", "test", "--locked", cwd=tree, env=shared)
        run("git", "commit", "--quiet", "--all", "-m", f"chore(release): {version}", cwd=tree)
        commit = output("git", "rev-parse", "HEAD", cwd=tree).strip()
        if options is not None:
            # The tests have just passed on the same files.
            profile = {**os.environ, "DEB_BUILD_OPTIONS": "nocheck"}
            run("dpkg-buildpackage", "-b", "-us", "-uc", *options, cwd=tree, env=profile)
            if shutil.which("lintian"):
                # For the eye: its opinion does not stop a release.
                changes = [path.name for path in dist.glob("*.changes")]
                subprocess.run(["lintian", *changes], cwd=dist)
        name = f"specbar-{version}"
        run(
            *("git", "archive", f"--prefix={name}/", "-o", dist / f"{name}.tar.gz", commit),
        )
    finally:
        run("git", "worktree", "remove", "--force", tree)

    files = sorted([*dist.glob("*.deb"), *dist.glob("*.tar.gz")])
    sums = [f"{hashlib.sha256(file.read_bytes()).hexdigest()}  {file.name}\n" for file in files]
    (dist / "SHA256SUMS").write_text("".join(sums))

    if args.dry_run:
        print(f"\nDry run: main is as it was. The commit would be {commit[:12]}.")
    else:
        # Refuses if `main` has moved since the start.
        run("git", "merge", "--quiet", "--ff-only", commit)
        message = f"specbar {version}\n\n{notes_of(version)}\n"
        # Not the default clean-up, which would drop the headings as comments.
        run(
            *("git", "tag", "--annotate", "--cleanup=whitespace", "--file=-", tag, commit),
            input=message,
            text=True,
        )
        print(f"\nReleased {version} on main, with the tag {tag}. Nothing was pushed.")
        for remote in output("git", "remote").split():
            print(f"To publish: git push {remote} main {tag}")
    for path in sorted(dist.iterdir()):
        print(f"  {path.relative_to(ROOT)}")


def notes_of(version):
    text = (ROOT / "CHANGELOG.md").read_text()
    body = re.split(rf"^## {re.escape(version)} .*$", text, flags=re.M)[1]
    return re.split(r"^## ", body, flags=re.M)[0].strip()


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as e:
        sys.exit(f"\nFailed: {' '.join(map(str, e.cmd))}")
    except KeyboardInterrupt:
        sys.exit("\nInterrupted.")
