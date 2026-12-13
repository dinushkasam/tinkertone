#!/usr/bin/env bash
# Builds LAME, the MP3 encoder (GNU LGPL 2.0 or later), as a shared library from its 3.100
# release tarball, pinned by SHA-256, and puts the library beside the app, where the app
# loads it from (beta design §4.1). Linux and macOS; tools/build-lame.ps1 builds it on
# Windows.
#
#   tools/build-lame.sh            beside the debug and release builds in target/, where
#                                  `cargo run` and the tests find it
#   tools/build-lame.sh <folder>   into <folder>, as the release workflow does
#
# To cross-compile, set LAME_HOST to configure's --host and CC to the compiler, as the
# macOS release does for Apple silicon. It builds in target/lame/. Each release package
# carries this script in LAME-source/ with the tarball and the patch beside it, which it
# then uses rather than downloading.
set -euo pipefail

version=3.100
sha256=ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e
url=https://downloads.sourceforge.net/project/lame/lame/$version/lame-$version.tar.gz

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
work=$target/lame
mkdir -p "$work"
tarball=$work/lame-$version.tar.gz
if [ -f "$here/lame-$version.tar.gz" ]; then
    cp "$here/lame-$version.tar.gz" "$tarball"
elif [ ! -f "$tarball" ]; then
    curl -fsSL --retry 3 -o "$tarball.part" "$url"
    mv "$tarball.part" "$tarball"
fi
if command -v sha256sum >/dev/null; then
    echo "$sha256  $tarball" | sha256sum -c --quiet -
else
    echo "$sha256  $tarball" | shasum -a 256 -c --quiet -
fi

# Where the library goes, as absolute paths, before the build changes folder.
if [ $# -gt 0 ]; then
    destinations=("$1")
else
    destinations=("$target/debug" "$target/release")
fi
for i in "${!destinations[@]}"; do
    mkdir -p "${destinations[$i]}"
    destinations[i]=$(cd "${destinations[$i]}" && pwd)
done

rm -rf "$work/lame-$version"
# Flatpak's build sandbox runs as root, where tar would try to keep the archive's owner and fail.
tar --no-same-owner -xzf "$tarball" -C "$work"
cd "$work/lame-$version"
# The one change: a name newer linkers refuse taken out of the export list (see the patch).
patch --quiet -p1 < "$here/lame-$version-export-list.patch"
./configure --quiet --enable-shared --disable-static --disable-frontend \
    --disable-gtktest --disable-dependency-tracking ${LAME_HOST:+--host="$LAME_HOST"} >/dev/null
make --quiet -j"$(getconf _NPROCESSORS_ONLN)" >/dev/null

case "$(uname -s)" in
    Darwin) library=libmp3lame.0.dylib ;;
    *) library=libmp3lame.so.0 ;;
esac
for destination in "${destinations[@]}"; do
    cp -L "libmp3lame/.libs/$library" "$destination/$library"
    # The build's probe (crates/lame/probe.rs) looks again for the library once this changes.
    touch "$destination/libmp3lame.stamp"
    echo "$destination/$library"
done
