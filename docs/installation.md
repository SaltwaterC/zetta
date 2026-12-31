# Installing Zetta

Packages are on the [releases page](https://github.com/SaltwaterC/zetta/releases).
To build Zetta yourself, see [Building from source](building.md).

## Debian and Ubuntu

For x86-64, Debian 12 or Ubuntu 22.04 and newer. Download the `.deb`, then:

```sh
sudo apt install ./zetta-VERSION-x86_64-unknown-linux-gnu.deb
```

The `./` matters: without it, apt looks for a package of that name.

## Other Linux, or without root

For x86-64 with glibc 2.35 or newer. Run the `install.sh` of the release you
want:

```sh
curl -fsSL https://github.com/SaltwaterC/zetta/releases/download/vVERSION/install.sh | sh
```

Once there is a stable release, `releases/latest/download/install.sh` always
installs the newest one.

It installs to `~/.local/zetta.app`, links the programs into `~/.local/bin`, and
adds a menu entry. If a library is missing, it says which and installs nothing.
You need fontconfig, ALSA, libxkbcommon with its X11 library, and Vulkan with a
driver. A Wayland session also needs the Wayland client library.

| Option | Does |
| --- | --- |
| `--package FILE` | Installs a `.tar.gz` you already downloaded |
| `--uninstall` | Removes Zetta and keeps your configuration |

To pass options through a pipe, end it with `sh -s -- --uninstall`.

## macOS

For Apple Silicon. Open the `.dmg` and drag Zetta to Applications.

macOS blocks the first launch, because Zetta has no Apple Developer ID. Open
System Settings > Privacy & Security and choose **Open Anyway**, or run:

```sh
xattr -dr com.apple.quarantine /Applications/Zetta.app
```

The command-line programs are in `Zetta.app/Contents/MacOS`.

## Windows

For x64, Windows 10 1809 and newer. Run the `-setup.exe`. It installs for your
account only, and adds a Start menu entry and the command-line programs to
`PATH`.

SmartScreen may stop it, because it has no Windows certificate: choose **More
info**, then **Run anyway**. Uninstall it from Settings > Apps.

## Updating

```sh
zetta update --check   # is there a newer version?
zetta update           # install it
```

Zetta also checks shortly after it starts and every six hours, and shows an
**Update** button in the title bar when there is one. In compact mode and in
narrow windows it is only an icon. Nothing is downloaded until you click it; the
**×** beside it hides it until Zetta restarts. To stop the checks, turn off
**Check for updates** in Settings.

- A beta updates to newer betas, and to the release they lead to. A stable
  version only updates to stable versions.
- The Debian package asks for `sudo`. The others don't.
- Background sessions carry on. Open windows use the old version until you
  reopen them.
- On Linux and macOS the previous version is kept beside the new one, as
  `.zetta.app.previous` or `.Zetta.app.previous`.
- If you use the TFTP server on port 69 from a Linux user install, run
  `zetta tftp setcap` again afterwards.

Every update is checked against signing keys built into Zetta before it is
installed. A check sends nothing about you beyond Zetta's version.

`zetta update` won't replace a version you built with `make install`. To switch
that one to release packages, run `zetta update --migrate` once.
