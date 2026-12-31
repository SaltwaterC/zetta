#!/bin/sh
# Writes the desktop entry of a Linux user install, naming its program and icon
# by path, so that it works whatever PATH the desktop session has.
#
#   install-desktop-entry.sh TEMPLATE ZETTA ICON ENTRY
#
# Run by `make install`, and from the release package by scripts/install.sh.
# A running Zetta keeps the user's profiles in ENTRY as actions, so one that has
# them is repointed rather than replaced with TEMPLATE.
set -eu

if [ "$#" -ne 4 ]; then
	echo "usage: $0 TEMPLATE ZETTA ICON ENTRY" >&2
	exit 2
fi
source=$1
zetta=$2
icon=$3
entry=$4

if [ -f "$entry" ] &&
	grep -Fqx "# ZETTA MANAGED PROFILE ACTIONS BEGIN" "$entry" &&
	grep -Fqx "# ZETTA MANAGED PROFILE GROUPS BEGIN" "$entry"; then
	source=$entry
fi

mkdir -p "$(dirname "$entry")"
new="$entry.tmp.$$"
trap 'rm -f "$new"' EXIT
trap 'exit 1' HUP INT TERM
sed -e "s|^TryExec=.*|TryExec=$zetta|" \
	-e "s|^Exec=[^[:space:]]*\(.*\)$|Exec=$zetta\1|" \
	-e "s|^Icon=.*|Icon=$icon|" "$source" >"$new"
chmod 644 "$new"
if [ -f "$entry" ] && cmp -s "$new" "$entry"; then
	chmod 644 "$entry"
else
	mv -f "$new" "$entry"
fi
