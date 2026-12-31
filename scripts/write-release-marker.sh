#!/bin/sh
# Writes the marker that lets `zetta update` replace an installation.
#
#   scripts/write-release-marker.sh PATH LAYOUT TARGET VERSION
#
# LAYOUT is what the package is: `PackageFormat` in crates/zetta_release. The
# channel follows from the version, as it does there.
set -eu

path=$1
layout=$2
target=$3
version=$4
case "$version" in
*-*) channel=beta ;;
*) channel=stable ;;
esac
printf '{"layout":%s,"channel":"%s","target":"%s","version":"%s"}\n' \
	"$layout" "$channel" "$target" "$version" >"$path"
chmod 644 "$path"
