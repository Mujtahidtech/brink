#!/bin/sh
# Collects what a release hands out, in one folder: the app as .dmg and .zip, its Corresponding
# Source, the licences and the checksums. Uploads nothing. See docs/RELEASING.md.
#
#     pnpm build:universal && scripts/release-files.sh [output folder]
#
# The source archive is this commit plus the source of every Rust crate in Cargo.lock, set up so
# that cargo builds from it offline: whoever has the app can get all of its source in one file.
set -eu
cd "$(dirname "$0")/.."
root=$(pwd -P)
out=${1:-dist}
bundle=${HAFFA_BUNDLE_DIR:-src-tauri/target/universal-apple-darwin/release/bundle}
version=$(node -p "require('./package.json').version")
name="Haffa-$version"

test -z "$(git status --porcelain)" || { echo "release-files: commit everything first: the source must be what was built" >&2; exit 1; }
rm -rf "$out"
mkdir -p "$out"
out=$(cd "$out" && pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# No ._ files in the archives.
export COPYFILE_DISABLE=1

ditto -c -k --keepParent "$bundle/macos/Haffa.app" "$out/$name-universal.zip"
set -- "$bundle"/dmg/*.dmg
test $# -eq 1 && test -f "$1" || { echo "release-files: expected one .dmg in $bundle/dmg" >&2; exit 1; }
cp "$1" "$out/$name-universal.dmg"

src="$tmp/$name-source"
git archive --prefix="$name-source/" HEAD | tar -x -C "$tmp"
cargo vendor --quiet --locked --versioned-dirs --manifest-path "$src/src-tauri/Cargo.toml" "$src/src-tauri/vendor" > /dev/null
cat >> "$src/src-tauri/.cargo/config.toml" <<'C'

# Added to the source archive: build from the crates in vendor/, without a network.
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
C
git rev-parse HEAD > "$src/COMMIT"
# Everything Cargo.lock names is there, or this fails.
(cd "$src/src-tauri" && cargo metadata --format-version 1 --locked --offline > /dev/null)
tar -c -z -f "$out/$name-source.tar.gz" -C "$tmp" "$name-source"

cp LICENSE NOTICE THIRD_PARTY_LICENSES.md THIRD_PARTY_LICENSE_TEXTS.txt "$out/"
cd "$out"
shasum -a 256 -- * > "$tmp/SHA256SUMS"
mv "$tmp/SHA256SUMS" .
shasum -a 256 -c SHA256SUMS
echo "release-files: $version is in ${out#"$root"/}"
