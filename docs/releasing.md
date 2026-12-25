# Releasing

For the maintainer. One command makes a release:

```sh
scripts/release.py 0.2.0 --dry-run   # everything but the commit and the tag on main
scripts/release.py 0.2.0
```

1. Write what is new for users under `## Unreleased` in [CHANGELOG.md](../CHANGELOG.md), as a
   list, and commit it. With nothing there the script stops and lists the commits since the last
   release.
2. Run the script on `main` with nothing uncommitted. It
   - sets the version in `Cargo.toml`, `Cargo.lock` and the manual page,
   - moves the unreleased notes under the version and into `debian/changelog`,
   - runs the format check, clippy and all tests,
   - builds the Debian package, and shows lintian's remarks if it is installed,
   - commits this as `chore(release): 0.2.0` and tags it `v0.2.0`.
3. Try the package: `sudo apt install ./target/dist/0.2.0/specbar_0.2.0_amd64.deb`.
4. Publish: the script pushes nothing. If there is a remote it prints the command. Pushing the tag
   to GitHub makes a [release there](#on-github).

The package, an archive of the source and `SHA256SUMS` are in `target/dist/0.2.0/`. `cargo clean`
deletes them.

The work is done in a separate git worktree, so if a step fails `main` is as before: mend it and
run the script again. If you commit to `main` meanwhile, the script refuses to finish.

The package needs `debhelper` and the other [build dependencies](../README.md#debian-package);
Rust may come from rustup. `--no-package` leaves it out.

## On GitHub

A pushed tag `v0.2.0` starts `.github/workflows/release.yml`. It runs the checks of the CI, builds
a package in a container of each Ubuntu that it lists, installs it there to see that the program
starts, and publishes a release with the notes from `CHANGELOG.md`, the packages and `SHA256SUMS`.
If anything fails, nothing is published; run the failed jobs again, or mend it and release the next
version.

- Every pull request builds and installs the same packages (`.github/workflows/packages.yml`) and
  publishes nothing. They are at the bottom of the run's page for 14 days. The workflow "Packages"
  can also be started by hand.
- **When a new Ubuntu comes out**, change the list `ubuntu` in `packages.yml` and the numbers in the
  [README](../README.md#debian-package). A release must have the Rust that `Cargo.toml` asks for.
- To build one of these packages on your own machine, see the head of `scripts/ubuntu-package.sh`;
  it needs only podman or docker.
- These packages have versions such as `0.2.0+ubuntu26.04`, which apt takes for newer than the
  `0.2.0` that the release script builds.

## Newer dependencies

Dependabot (`.github/dependabot.yml`) opens pull requests for newer crates and actions once a week.
The CI tests each and builds the packages with it; merging is up to you. Look closer at the ones
that change drawing (`cosmic-text`, `resvg`, `tiny-skia`): the tests hardly see a glyph that moved
by a pixel, `scripts/screenshots.sh` shows it. Switch on "Dependabot alerts" and "Dependabot
security updates" in the repository's settings.
