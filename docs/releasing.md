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
4. Publish: the script pushes nothing. If there is a remote it prints the command.

The package, an archive of the source and `SHA256SUMS` are in `target/dist/0.2.0/`. `cargo clean`
deletes them.

The work is done in a separate git worktree, so if a step fails `main` is as before: mend it and
run the script again. If you commit to `main` meanwhile, the script refuses to finish.

The package needs `debhelper` and the other [build dependencies](../README.md#debian-package);
Rust may come from rustup. `--no-package` leaves it out.
