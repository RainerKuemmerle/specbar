#!/bin/sh
# Build the Debian package for the Ubuntu release that this runs in, install it and see that the
# program starts. For a throwaway container, as root: it installs packages. The workflow
# .github/workflows/packages.yml runs it; to try it, from a clean checkout:
#
#   mkdir -p target/dist/ubuntu
#   git archive HEAD | podman run --rm -i -v ./target/dist/ubuntu:/out docker.io/library/ubuntu:26.04 \
#       sh -c 'mkdir /src && tar -x -C /src && cd /src && scripts/ubuntu-package.sh /out'
#
# Usage: scripts/ubuntu-package.sh OUTPUT-DIRECTORY
#
# Everything comes from the Ubuntu archive, Rust too, except the crates. The tests are not run:
# the CI does that in a job of its own.
set -eu
[ $# -eq 1 ] || { sed -n '2,15p' "$0"; exit 2; }
# It installs packages and changes debian/changelog.
if [ ! -e /.dockerenv ] && [ ! -e /run/.containerenv ]; then
    echo "$0: only for a container" >&2
    exit 1
fi

out=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
. /etc/os-release
export DEBIAN_FRONTEND=noninteractive
export DEB_BUILD_OPTIONS=nocheck DEB_BUILD_PROFILES=nocheck

apt-get update -qq
# For the crates; not needed to build with a `vendor` directory.
apt-get install -y -qq --no-install-recommends ca-certificates dpkg-dev >/dev/null
apt-get build-dep -y -qq --no-install-recommends ./ >/dev/null

# 0.2.0+ubuntu26.04: apt replaces it by that of a later Ubuntu, and by the next version.
version=$(dpkg-parsechangelog -S Version)
sed -i "1s/($version)/($version+ubuntu$VERSION_ID)/" debian/changelog
dpkg-buildpackage -b -us -uc

arch=$(dpkg --print-architecture)
built=$(realpath "../specbar_$version+ubuntu${VERSION_ID}_$arch.deb")
apt-get install -y -qq --no-install-recommends "$built" >/dev/null
# A preview such as 0.2.0~pre1 calls itself by the version that it leads to.
[ "$(/usr/bin/specbar --version)" = "specbar ${version%%~*}" ]
# Without a compositor it reads its configuration and then says that there is none.
said=$(env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET /usr/bin/specbar -c examples/config.toml 2>&1) || true
echo "$said"
case $said in
*Wayland*) ;;
*) echo "$0: the installed program does not start" >&2; exit 1 ;;
esac

# A download's name says which Ubuntu it is for; GitHub does not keep every character.
cp "$built" "$out/specbar_${version}_ubuntu${VERSION_ID}_$arch.deb"
