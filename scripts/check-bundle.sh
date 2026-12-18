#!/bin/sh
# Checks a built Haffa.app before anyone gets it: identity, version, licences, and that nothing
# in it names a folder of the Mac that built it.
#
#     scripts/check-bundle.sh path/to/Haffa.app [architecture ...]
set -eu
app=$1
shift
root=$(cd "$(dirname "$0")/.." && pwd -P)
fail() { echo "check-bundle: $*" >&2; exit 1; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$app/Contents/Info.plist"; }

version=$(node -p "require('$root/package.json').version")
test "$(plist CFBundleIdentifier)" = tech.mujtahid.haffa || fail "wrong bundle id"
test "$(plist CFBundleName)" = Haffa || fail "wrong name"
test "$(plist CFBundleShortVersionString)" = "$version" || fail "the app is not version $version"

for f in icon.icns LICENSE NOTICE THIRD_PARTY_LICENSES.md THIRD_PARTY_LICENSE_TEXTS.txt LICENSE-liquid-glass; do
  test -f "$app/Contents/Resources/$f" || fail "missing $f"
done

for arch in "$@"; do
  lipo "$app/Contents/MacOS/haffa" -verify_arch "$arch" || fail "the app has no $arch code"
  lipo "$app/Contents/Frameworks/libhaffanp.dylib" -verify_arch "$arch" || fail "the helper has no $arch code"
done

found=$(LC_ALL=C grep -raoE "(/Users|/home)/[A-Za-z0-9._-]+/[A-Za-z0-9._/-]*|$root[A-Za-z0-9._/-]*" "$app/Contents" | sort -u | head -20) || true
test -z "$found" || { echo "$found" >&2; fail "the app holds paths of the Mac that built it"; }

echo "check-bundle: Haffa $version is fine ($(lipo -archs "$app/Contents/MacOS/haffa"))"
