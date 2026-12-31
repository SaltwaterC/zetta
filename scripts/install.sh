#!/bin/sh
# Installs Zetta for the current user on Linux, from a release package. Needs no
# root, and leaves what a user-local `make install` leaves:
#
#   ~/.local/zetta.app                             the application
#   ~/.local/bin                                   links to its programs
#   ~/.local/share/applications/Zetta.desktop      its menu entry
#   the shell's startup file                       ~/.local/bin on PATH
#
# Every release has its own copy, which installs that release: packaging fills
# in the three values below. The checksum catches a damaged download. It is no
# signature: this script and the package come from the same place, and both are
# trusted because GitHub served them over HTTPS. Updates are checked against the
# release keys built into the installed Zetta.
set -eu

version=
target=
sha512=

usage() {
	cat <<USAGE
Install Zetta${version:+ $version} for the current user

Usage: install.sh [OPTIONS]
       curl -fsSL URL/install.sh | sh -s -- [OPTIONS]

Options:
  -p, --package FILE  Install from this copy of the release's .tar.gz instead
                      of downloading it
  -u, --uninstall     Remove Zetta again, but not its configuration
  -h, --help          Print help

Everything goes into ~/.local, and nothing needs root. Run it again to repair
an installation; \`zetta update\` updates one.
USAGE
}

die() {
	echo "zetta install: $*" >&2
	exit 1
}

fetch() { # URL FILE
	if command -v curl >/dev/null 2>&1; then
		curl -fL --proto '=https' --progress-bar -o "$2" "$1"
	elif command -v wget >/dev/null 2>&1; then
		wget -q -O "$2" "$1"
	else
		die "needs curl or wget"
	fi || die "cannot download $1"
}

# Whether the link $1 leads into the installation, however it was written.
is_ours() {
	[ -L "$1" ] || return 1
	case $(readlink "$1") in
	"$app"/* | ../zetta.app/*) return 0 ;;
	*) return 1 ;;
	esac
}

# Two installations, or an installation and an update, must not run at once.
# `zetta update` takes the same lock.
lock() {
	command -v flock >/dev/null 2>&1 || return 0
	exec 9>>"$prefix/.zetta.app.lock"
	flock -n 9 || die "another installation or update of $app is running"
}

refresh_menu() {
	if command -v update-desktop-database >/dev/null 2>&1; then
		update-desktop-database "$(dirname "$entry")" || true
	fi
}

# Explains why the unpacked zetta did not start.
cannot_run() {
	missing=$(ldd "$1" 2>&1 | grep 'not found' || true)
	[ -z "$missing" ] || printf '%s\n' "$missing" >&2
	die "Zetta does not run on this system; it needs glibc 2.35 or newer, fontconfig, ALSA (libasound) and libxkbcommon with its X11 library"
}

# Zetta opens these when it starts a window, so `zetta --version` misses them.
warn_about_missing_libraries() {
	libraries=$(PATH="$PATH:/usr/sbin:/sbin" ldconfig -p 2>/dev/null) || return 0
	for library in libwayland-client.so.0 libvulkan.so.1; do
		case $libraries in
		*"$library"*) ;;
		*)
			case $library in
			libwayland-*) purpose='open a window on Wayland' ;;
			*) purpose='open a window' ;;
			esac
			echo "Zetta needs $library to $purpose; install it with your package manager."
			;;
		esac
	done
}

link_programs() {
	mkdir -p "$bin"
	for program in "$app"/bin/*; do
		link=$bin/${program##*/}
		if is_ours "$link" || [ ! -e "$link" ]; then
			rm -f "$link"
			ln -s "$program" "$link"
		else
			echo "Left $link alone, because it is not Zetta's; $program is not linked."
		fi
	done
}

# Background sessions move to the new multiplexer, as after `zetta update`. It
# keeps running, so it must not inherit the lock.
upgrade_multiplexer() {
	if output=$("$app/bin/zmux" --upgrade 2>&1 </dev/null 9>&-); then
		printf '%s\n' "$output"
	else
		case $output in
		*"no multiplexer is running"*) ;;
		*)
			printf '%s\n' "$output" >&2
			echo "Background sessions are still on the old multiplexer; run \`$app/bin/zmux --upgrade\` to move them." >&2
			;;
		esac
	fi
}

install_zetta() { # PACKAGE, or nothing to download it
	[ -n "$version" ] || die "this copy belongs to no release; take install.sh from https://github.com/SaltwaterC/zetta/releases"
	[ "$(uname -s)" = Linux ] || die "this installs Zetta on Linux; for other systems see https://github.com/SaltwaterC/zetta/releases"
	[ "$(uname -m)" = "${target%%-*}" ] || die "there is no package for $(uname -m); build Zetta from source instead"

	mkdir -p "$prefix"
	lock
	# Beside the installation, so that it is renamed into place. `zetta update`
	# clears directories of this name if one is ever left behind.
	staging=$(mktemp -d "$prefix/.zetta.app.update-XXXXXX")
	trap 'rm -rf "$staging"' EXIT
	trap 'exit 1' HUP INT TERM

	package=${1:-}
	if [ -z "$package" ]; then
		name=zetta-$version-$target.tar.gz
		package=$staging/$name
		echo "Downloading Zetta $version"
		fetch "https://github.com/SaltwaterC/zetta/releases/download/v$version/$name" "$package"
	fi
	[ "$(sha512sum <"$package" | cut -d ' ' -f 1)" = "$sha512" ] ||
		die "$package is not the package of Zetta $version, or is damaged"
	tar -xzf "$package" -C "$staging"
	"$staging/zetta.app/bin/zetta" --version >/dev/null 2>&1 ||
		cannot_run "$staging/zetta.app/bin/zetta"

	# Kept until the next update, as `zetta update` keeps it.
	if [ -e "$app" ] || [ -L "$app" ]; then
		rm -rf "$previous"
		mv "$app" "$previous"
		mv "$staging/zetta.app" "$app" || {
			mv "$previous" "$app"
			die "cannot replace $app"
		}
		echo "The version that was installed is in $previous"
	else
		mv "$staging/zetta.app" "$app"
	fi

	link_programs
	sh "$app/share/zetta/install-desktop-entry.sh" "$app/share/applications/Zetta.desktop" \
		"$app/bin/zetta" "$app/share/icons/hicolor/512x512/apps/Zetta.png" "$entry"
	refresh_menu
	sh "$app/share/zetta/install-user-path.sh" "$bin"
	upgrade_multiplexer
	warn_about_missing_libraries
	"$app/bin/zetta" tftp setcap --check >/dev/null 2>&1 ||
		echo "The TFTP server cannot bind port 69 until you run: zetta tftp setcap"
	other=$(command -v zetta || true)
	case $other in
	"" | "$bin/zetta" | "$app/bin/zetta") ;;
	*) echo "Note: \"zetta\" currently runs another copy, $other" ;;
	esac
	echo "Installed Zetta $version in $app"
}

uninstall_zetta() {
	[ -d "$app" ] || die "there is no Zetta in $app"
	[ -f "$app/.zetta-release.json" ] ||
		die "$app was installed from source; remove it with \`make uninstall\`"
	lock
	for program in "$app"/bin/*; do
		link=$bin/${program##*/}
		if is_ours "$link"; then rm -f "$link"; fi
	done
	if grep -Fqx "TryExec=$app/bin/zetta" "$entry" 2>/dev/null; then
		rm -f "$entry"
		refresh_menu
	fi
	if [ -f "$app/share/zetta/install-user-path.sh" ]; then
		sh "$app/share/zetta/install-user-path.sh" "$bin" uninstall
	fi
	rm -rf "$app" "$previous" "$prefix/.zetta.app.lock"
	echo "Removed Zetta from $app. Your configuration is still there."
}

# In a function, so that a download cut short runs nothing.
main() {
	action=install
	package=
	while [ "$#" -gt 0 ]; do
		case $1 in
		-p | --package)
			[ "$#" -ge 2 ] || die "$1 needs a file"
			package=$2
			shift
			;;
		-u | --uninstall) action=uninstall ;;
		-h | --help)
			usage
			exit 0
			;;
		*) die "unknown option $1; see --help" ;;
		esac
		shift
	done
	if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ]; then
		die "this installs Zetta for one user, so run it as that user, without sudo"
	fi

	prefix=${HOME:?HOME is not set}/.local
	app=$prefix/zetta.app
	previous=$prefix/.zetta.app.previous
	bin=$prefix/bin
	entry=$prefix/share/applications/Zetta.desktop

	case $action in
	install) install_zetta "$package" ;;
	uninstall) uninstall_zetta ;;
	esac
}

main "$@"
