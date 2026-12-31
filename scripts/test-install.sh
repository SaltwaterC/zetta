#!/usr/bin/env bash
# Tests install.sh on a package of stand-in programs, in a temporary home.
set -euo pipefail
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'xargs -r kill <"$tmp/daemons" 2>/dev/null || true; rm -rf "$tmp"' EXIT
touch "$tmp/daemons"
fail() {
	echo "test-install: $*" >&2
	exit 1
}

target=$(uname -m)-unknown-linux-gnu
export HOME="$tmp/home" SHELL=/bin/bash SOURCE_DATE_EPOCH=0
unset SUDO_USER XDG_CONFIG_HOME ZDOTDIR
app=$HOME/.local/zetta.app
bin=$HOME/.local/bin
entry=$HOME/.local/share/applications/Zetta.desktop
mkdir -p "$HOME" "$tmp/tools"
printf 'export KEPT=1\n' >"$HOME/.bashrc"

# Packages version $1 into $tmp/$1.
package() {
	mkdir -p "$tmp/build"
	# shellcheck disable=SC2016 # for the stand-in to expand
	printf '#!/bin/sh\n[ "$1" != --version ] || echo "Zetta %s"\n' "$1" >"$tmp/build/zetta"
	# Like the real one, it leaves a daemon behind.
	printf '#!/bin/sh\nsleep 30 >/dev/null 2>&1 &\necho $! >>"%s/daemons"\n' "$tmp" >"$tmp/build/zmux"
	printf '#!/bin/sh\n' >"$tmp/build/zcopy"
	sh scripts/package-release.sh "$tmp/build" "$target" "$1" "$tmp/$1" zetta zmux zcopy >/dev/null
}
package 1.0.0-beta1
package 1.0.0-beta2

# Stands in for GitHub: serves the package a release URL names.
cat >"$tmp/tools/curl" <<CURL
#!/bin/sh
last=
for argument; do
	[ "\$last" != -o ] || out=\$argument
	last=\$argument
done
exec cp "$tmp/\${last#https://github.com/SaltwaterC/zetta/releases/download/v}" "\$out"
CURL
chmod +x "$tmp/tools/curl"

runs() { # PROGRAM VERSION
	[ "$("$1" --version)" = "Zetta $2" ] || fail "$1 is not $2"
}

# Piped into a shell, as the documentation says to run it.
PATH="$tmp/tools:$PATH" sh <"$tmp/1.0.0-beta1/install.sh" >"$tmp/log" 2>&1 || fail "$(cat "$tmp/log")"
runs "$bin/zetta" 1.0.0-beta1
[ "$(readlink "$bin/zcopy")" = "$app/bin/zcopy" ] || fail "zcopy is not linked"
grep -Fqx "Exec=$app/bin/zetta" "$entry" || fail "the menu entry does not start the installation"
grep -Fqx "Exec=$app/bin/zetta --new-window" "$entry" || fail "a menu action does not start the installation"
[ -f "$(sed -n 's/^Icon=//p' "$entry")" ] || fail "the menu entry has no icon"
grep -Fq "$bin" "$HOME/.bashrc" || fail "PATH is not set up"
grep -Fqx 'export KEPT=1' "$HOME/.bashrc" || fail ".bashrc lost a line"

# Again, over an installation with a user's own program and menu actions.
rm "$bin/zcopy"
echo mine >"$bin/zcopy"
sed -i 's/^Actions=.*/Actions=new-window;mine;/' "$entry"
unchanged=$(stat -c %i "$entry")
sh "$tmp/1.0.0-beta2/install.sh" -p "$tmp/1.0.0-beta2/zetta-1.0.0-beta2-$target.tar.gz" >"$tmp/log" 2>&1 ||
	fail "$(cat "$tmp/log")"
[ "$(stat -c %i "$entry")" = "$unchanged" ] || fail "an unchanged menu entry was rewritten"
runs "$bin/zetta" 1.0.0-beta2
runs "$HOME/.local/.zetta.app.previous/bin/zetta" 1.0.0-beta1
[ "$(cat "$bin/zcopy")" = mine ] || fail "another program was replaced"
grep -q "Left $bin/zcopy alone" "$tmp/log" || fail "the program left alone was not reported"
grep -Fqx 'Actions=new-window;mine;' "$entry" || fail "the menu actions were lost"
[ "$(grep -c 'ZETTA MANAGED PATH BEGIN' "$HOME/.bashrc")" = 1 ] || fail "PATH was set up twice"

# A package it was not made for changes nothing.
if sh "$tmp/1.0.0-beta1/install.sh" -p "$tmp/1.0.0-beta2/zetta-1.0.0-beta2-$target.tar.gz" >"$tmp/log" 2>&1; then
	fail "installed another release's package"
fi
runs "$bin/zetta" 1.0.0-beta2
if sh scripts/install.sh >"$tmp/log" 2>&1; then fail "the unreleased script installed something"; fi

# An update holds this lock while it works.
(
	flock -n 8 || fail "the installer left its lock held"
	if sh "$tmp/1.0.0-beta1/install.sh" --uninstall 8>&- >"$tmp/log" 2>&1; then fail "ignored a running update"; fi
) 8>>"$HOME/.local/.zetta.app.lock"
leftovers=$(find "$HOME/.local" -maxdepth 1 -name '.zetta.app.update-*')
[ -z "$leftovers" ] || fail "left $leftovers"

# An installation from source is not its to remove.
mv "$app/.zetta-release.json" "$tmp/marker"
if sh "$tmp/1.0.0-beta2/install.sh" -u >"$tmp/log" 2>&1; then fail "removed an installation from source"; fi
mv "$tmp/marker" "$app/.zetta-release.json"

sh "$tmp/1.0.0-beta2/install.sh" --uninstall >"$tmp/log" 2>&1 || fail "$(cat "$tmp/log")"
[ "$(cat "$HOME/.bashrc")" = 'export KEPT=1' ] || fail ".bashrc was not restored"
remaining=$(cd "$HOME/.local" && find . ! -type d ! -name mimeinfo.cache | sort)
[ "$remaining" = ./bin/zcopy ] || fail "uninstalling left: $remaining"

echo "Linux installer tests passed."
