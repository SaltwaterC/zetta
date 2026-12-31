#!/bin/sh
# Builds the macOS packages: a disk image to install from, and the archive of
# the same bundle that `zetta update` replaces an installation with.
#
#   scripts/package-macos.sh BUILD_DIR TARGET VERSION OUTPUT_DIR BINARY...
#
# The bundle is signed ad hoc, not with a Developer ID, and is not notarized.
# macOS therefore asks for confirmation before it first opens a copy that was
# downloaded with a browser; docs/installation.md says how to give it.
set -eu

if [ "$#" -lt 5 ]; then
	echo "usage: $0 BUILD_DIR TARGET VERSION OUTPUT_DIR BINARY..." >&2
	exit 2
fi
build_dir=$1
target=$2
version=$3
output_dir=$4
shift 4

case "$target" in
*-apple-darwin) ;;
*)
	echo "$0: $target is not a macOS target" >&2
	exit 1
	;;
esac

staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT INT TERM
image="$staging/image"
app="$image/Zetta.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
for binary in "$@"; do
	install -m 755 "$build_dir/$binary" "$app/Contents/MacOS/$binary"
done
# Before the bundle is signed: its signature covers every file in it.
sh scripts/write-release-marker.sh \
	"$app/Contents/Resources/.zetta-release.json" 2 "$target" "$version"
scripts/bundle-macos.sh "$app" "$version"
codesign --verify --deep --strict "$app"

mkdir -p "$output_dir"
name="$output_dir/zetta-$version-$target"
# Plain files and directories only, which is all `zetta update` unpacks:
# COPYFILE_DISABLE and the options keep extended attributes out.
COPYFILE_DISABLE=1 tar --format ustar --no-xattrs --no-mac-metadata \
	--uid 0 --gid 0 --uname '' --gname '' \
	-C "$image" -cf - Zetta.app | gzip -9n >"$name.tar.gz"
echo "$name.tar.gz"

ln -s /Applications "$image/Applications"
rm -f "$name.dmg"
hdiutil create -quiet -volname Zetta -srcfolder "$image" -fs HFS+ -format UDZO "$name.dmg"
echo "$name.dmg"
