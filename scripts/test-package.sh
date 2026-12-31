#!/usr/bin/env bash
# Installs release packages the way a person would, and optionally has the
# installed Zetta update itself.
#
#   scripts/test-package.sh install DIR TARGET VERSION
#   scripts/test-package.sh update DIR TARGET VERSION NEW_VERSION
#
# DIR holds TARGET's packages of VERSION. For throwaway machines such as CI
# runners and containers: it installs for real, over anything already there.
set -euo pipefail

[ $# -ge 4 ] || {
	sed -n '2,/^set -/s/^# \{0,1\}//p' "$0" >&2
	exit 2
}
mode=$1
directory=$2
target=$3
version=$4
new_version=${5:-}
package="$directory/zetta-$version-$target"

fail() {
	echo "::error::$*" >&2
	exit 1
}

# Checks that the zetta at $1 is version $2.
is_version() {
	local reported
	# Read whole before it is cut: zetta fails if the pipe closes early.
	reported=$("$1" --version | tr -d '\r')
	reported=${reported%%$'\n'*}
	[ "$reported" = "Zetta $2" ] || fail "$1 reports '$reported', not Zetta $2"
	echo "$1 is $reported"
}

# Updates the zetta at $1, run through the command in the other arguments, and
# checks that it is then current.
update() {
	local zetta=$1
	shift
	"$@" "$zetta" update --check
	"$@" "$zetta" update
	is_version "$zetta" "$new_version"
	"$@" "$zetta" update | tee updated.txt
	grep -q "is up to date" updated.txt || fail "$zetta still offers an update"
}

case "$target" in
*-linux-gnu)
	sudo=sudo
	[ "$(id -u)" -ne 0 ] || sudo="env"
	$sudo apt-get update -qq
	# With a slash, or apt looks for a package of that name.
	$sudo apt-get install --yes --no-install-recommends "$(realpath "$package.deb")"
	is_version /usr/bin/zetta "$version"

	app="$HOME/.local/zetta.app"
	rm -rf "$app"
	if [ "$mode" = install ]; then
		sh "$directory/install.sh" --package "$package.tar.gz"
		is_version "$HOME/.local/bin/zetta" "$version"
	else
		mkdir -p "$HOME/.local"
		tar -xzf "$package.tar.gz" -C "$HOME/.local"
	fi
	is_version "$app/bin/zetta" "$version"

	if [ "$mode" = update ]; then
		update /usr/bin/zetta $sudo
		dpkg-query -W zetta
		update "$app/bin/zetta" env
		is_version "$HOME/.local/.zetta.app.previous/bin/zetta" "$version"
	fi
	;;
*-apple-darwin)
	applications="$HOME/Applications"
	app="$applications/Zetta.app"
	image=$(mktemp -d)
	hdiutil attach -quiet -nobrowse -readonly -mountpoint "$image" "$package.dmg"
	rm -rf "$app"
	mkdir -p "$applications"
	ditto "$image/Zetta.app" "$app"
	hdiutil detach -quiet "$image"
	codesign --verify --deep --strict "$app"
	is_version "$app/Contents/MacOS/zetta" "$version"

	if [ "$mode" = update ]; then
		update "$app/Contents/MacOS/zetta" env
		codesign --verify --deep --strict "$app"
		is_version "$applications/.Zetta.app.previous/Contents/MacOS/zetta" "$version"
	fi
	;;
*-windows-*)
	root="$(cygpath -u "$LOCALAPPDATA")/Programs/Zetta"
	# Without this, Git Bash rewrites /OPTIONS as paths.
	export MSYS2_ARG_CONV_EXCL='*'
	"$package-setup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$PWD/setup.log")" || {
		status=$?
		tail -n 60 setup.log
		fail "the installer exited with $status"
	}
	is_version "$root/zetta.exe" "$version"
	[ "$mode" != update ] || update "$root/zetta.exe" env

	"$root/setup/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
	# The uninstaller finishes in a copy of itself that outlives it.
	for _ in $(seq 1 30); do
		[ -e "$root" ] || break
		sleep 1
	done
	[ ! -e "$root" ] || {
		ls -la "$root"
		fail "uninstalling left $root behind"
	}
	;;
*) fail "no package is tested for $target" ;;
esac
