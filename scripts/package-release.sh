#!/bin/sh
# Builds the Linux package of a user install: the zetta.app directory a user install
# lives in, plus the marker that lets `zetta update` replace it.
#
#   scripts/package-release.sh BUILD_DIR TARGET VERSION OUTPUT_DIR BINARY...
#
# The archive holds exactly zetta.app/bin/BINARY..., zetta.app/share/ and
# zetta.app/.zetta-release.json, as plain files and directories owned by root:
# `zetta update` refuses links and anything outside zetta.app/. Entries are
# sorted and stamped with SOURCE_DATE_EPOCH (default: the last commit's time),
# so the same binaries give the same archive. package-deb.sh builds the package
# for a system installation.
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
*-linux-*) ;;
*)
	echo "$0: $target is not a Linux target; see package-macos.sh for macOS" >&2
	exit 1
	;;
esac

: "${SOURCE_DATE_EPOCH:=$(git log -1 --format=%ct 2>/dev/null || date +%s)}"

staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT INT TERM
app="$staging/zetta.app"

for binary in "$@"; do
	install -Dm755 "$build_dir/$binary" "$app/bin/$binary"
done
install -Dm644 resources/linux/Zetta.desktop "$app/share/applications/Zetta.desktop"
install -Dm644 assets/icons/zetta-terminal-icon-128.png "$app/share/icons/hicolor/128x128/apps/Zetta.png"
install -Dm644 assets/icons/zetta-terminal-icon-512.png "$app/share/icons/hicolor/512x512/apps/Zetta.png"
sh scripts/write-release-marker.sh "$app/.zetta-release.json" 1 "$target" "$version"

mkdir -p "$output_dir"
archive="$output_dir/zetta-$version-$target.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
	-C "$staging" -cf - zetta.app | gzip -9n >"$archive"
echo "$archive"
