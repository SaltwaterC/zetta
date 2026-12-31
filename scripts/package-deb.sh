#!/bin/sh
# Builds the Debian package: Zetta for every user of a machine.
#
#   scripts/package-deb.sh BUILD_DIR TARGET VERSION OUTPUT_DIR BINARY...
#
# The programs are kept together in /usr/lib/zetta/bin, because they look for
# each other beside themselves, and linked from /usr/bin. The marker in
# /usr/lib/zetta tells `zetta update` that apt-get replaces this installation.
#
# Built with dpkg-deb rather than a debian/ source package: the binaries come
# from `make build`, and there is nothing else to describe. Its members are
# stamped with SOURCE_DATE_EPOCH (default: the last commit's time).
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
x86_64-unknown-linux-gnu) architecture=amd64 ;;
aarch64-unknown-linux-gnu) architecture=arm64 ;;
*)
	echo "$0: no Debian architecture for $target" >&2
	exit 1
	;;
esac
# `~` sorts before the end of the version, so 0.1.0 is newer than 0.1.0~beta1.
debian_version=$(printf '%s' "$version" | sed 's/-/~/')

: "${SOURCE_DATE_EPOCH:=$(git log -1 --format=%ct 2>/dev/null || date +%s)}"
export SOURCE_DATE_EPOCH

staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT INT TERM
root="$staging/root"
library="$root/usr/lib/zetta"
# dpkg-deb refuses group-writable control directories, and mktemp's own is
# private; neither may depend on the caller's umask.
umask 022
mkdir -p "$library/bin" "$root/usr/bin" "$root/DEBIAN" "$staging/debian"

for binary in "$@"; do
	install -m755 "$build_dir/$binary" "$library/bin/$binary"
	ln -s "../lib/zetta/bin/$binary" "$root/usr/bin/$binary"
done
sh scripts/write-release-marker.sh "$library/.zetta-release.json" 3 "$target" "$version"
install -Dm644 resources/linux/Zetta.desktop "$root/usr/share/applications/Zetta.desktop"
install -Dm644 assets/icons/zetta-terminal-icon-128.png "$root/usr/share/icons/hicolor/128x128/apps/Zetta.png"
install -Dm644 assets/icons/zetta-terminal-icon-512.png "$root/usr/share/icons/hicolor/512x512/apps/Zetta.png"
install -Dm644 LICENSE-GPL "$root/usr/share/doc/zetta/copyright"

# The libraries the binaries link. dpkg-shlibdeps wants a debian/control to
# exist, and nothing in it.
printf 'Source: zetta\n\nPackage: zetta\nArchitecture: %s\n' "$architecture" >"$staging/debian/control"
linked=$(cd "$staging" && dpkg-shlibdeps -O --ignore-missing-info root/usr/lib/zetta/bin/* |
	sed -n 's/^shlibs:Depends=//p')
test -n "$linked" || {
	echo "$0: dpkg-shlibdeps found no library dependencies" >&2
	exit 1
}
# Opened at run time, so not linked: the Wayland client and the Vulkan loader.
# libcap2-bin is for `zetta tftp setcap`, which the package runs once installed.
loaded="libwayland-client0, libvulkan1, libcap2-bin"

cat >"$root/DEBIAN/control" <<CONTROL
Package: zetta
Version: $debian_version
Architecture: $architecture
Maintainer: Zetta <noreply@github.com>
Installed-Size: $(du -ks "$root/usr" | cut -f1)
Depends: $linked, $loaded
Recommends: mesa-vulkan-drivers, libegl1, ca-certificates
Suggests: xdg-desktop-portal
Section: x11
Priority: optional
Homepage: https://github.com/SaltwaterC/zetta
Description: GPU-accelerated terminal emulator
 Zetta is a terminal emulator with split panes, background sessions that
 outlive its windows, and sessions shared over SSH.
CONTROL

# A new binary loses the capability the old one had, so this runs on upgrades
# as well. Without it only the TFTP server's port is affected.
cat >"$root/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = configure ] && [ -x /usr/lib/zetta/bin/ztftp ]; then
	/usr/lib/zetta/bin/zetta tftp setcap >/dev/null 2>&1 ||
		echo "zetta: the TFTP server cannot bind port 69 until you run: sudo zetta tftp setcap" >&2
fi
POSTINST
chmod 755 "$root/DEBIAN/postinst"

mkdir -p "$output_dir"
package="$output_dir/zetta-$version-$target.deb"
# xz rather than the zstd that Ubuntu defaults to, which Debian 11 cannot read.
dpkg-deb --root-owner-group -Zxz --build "$root" "$package" >/dev/null
echo "$package"
