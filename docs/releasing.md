# Releasing Zetta

1. Set the new version in the root `Cargo.toml`, build once so that `Cargo.lock`
   follows, and commit both. A version with a suffix, like `0.2.0-beta1`, is
   released on the beta channel. Suffixes are compared as text, so `beta10`
   would be older than `beta2`; from the tenth on, write `beta.10`.
2. Write what users will notice, and anything they have to do before they
   update, in `docs/release-notes/VERSION.md`. The release shows it above the
   notes GitHub generates.
3. Check that the **Tests** workflow passed for the commit; the release doesn't
   run them.
4. Tag the commit `vVERSION` and push the tag. `main` is the branch stable
   releases are made from, so a version without a suffix is refused unless its
   commit is on `main`. A beta can be tagged on any branch.

`.github/workflows/release.yml` does the rest. It builds the Linux, macOS and
Windows packages and installs each on its own system, signs the manifest, and
publishes everything as a GitHub release, together with an `install.sh` that
installs that release's Linux package. It then deploys the manifest to the
update site, which is what makes `zetta update` see the release, and finally
has the previous release update itself to the new one on every system. A
version that is not newer than what its channel offers is refused before
anything is published.

The workflow's header lists the variable and secrets it needs.
Started by hand from the Actions tab on a branch, it only builds and tries the
packages.

`make package` builds the host's packages into `target/package/`; add
`RELEASE=1` for an optimized build. On Windows it needs
[Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`).

The update site is static files on [ShipStatic](https://shipstatic.com):
`stable/zetta-update.json`, `beta/zetta-update.json`, and an unsigned
`latest.json` for scripts. A deployment replaces the whole site, so
`zetta-release site` carries the other channel's manifest forward.
`scripts/update-site.sh` fetches the live manifests and deploys the new ones.
A manifest expires 180 days after it was signed. If a channel goes that long
without a release, `zetta update` reports that until the next one.

## Signing keys

Official builds trust a list of release keys, `ZETTA_RELEASE_PUBLIC_KEYS`
(`KEY_ID=ed25519+ml-dsa-87:BASE64,...`), and accept a manifest signed by any of
them. A key is an Ed25519 key and an ML-DSA-87 key used together, and a
manifest verifies only if both of its signatures do: forging one takes breaking
both schemes, so it stays safe against a quantum attacker as long as ML-DSA
holds, and against a flaw in ML-DSA as long as Ed25519 holds. No key in the list
is special: the one the release workflow holds is the one in use, and the rest
are spares kept offline. The build refuses a list of
fewer than two keys, or any key the updater could not verify with, so there is
always a usable spare every installed build already trusts.

Set up with two keys, made with the signing tool in `crates/zetta_release`:

```sh
cargo build --release --manifest-path crates/zetta_release/Cargo.toml
zetta_release=crates/zetta_release/target/release/zetta-release
"$zetta_release" keygen --key-id release-1 --out release-1.json
"$zetta_release" keygen --key-id release-2 --out release-2.json
```

Each key file holds both private keys and is created readable by its owner
alone. Join the two printed lines with a comma into the
`ZETTA_RELEASE_PUBLIC_KEYS` variable of the repository's `release` environment,
store the contents of `release-1.json` as that environment's
`ZETTA_RELEASE_SIGNING_KEY` secret, and move
`release-2.json` to cold storage. Delete both key files from the machine they
were made on once they are stored.

To rotate, because the key in use was compromised or on a schedule:

1. Make a new spare, `release-3`, offline, and put it in cold storage.
2. Change the variable to the spare and the new key, dropping the old one:
   `release-2=...,release-3=...`.
3. Store `release-2.json` as `ZETTA_RELEASE_SIGNING_KEY`, then destroy
   `release-1.json`.
4. Tag and publish a release. It is signed with `release-2`, which every
   installed build trusts; installing it leaves a build trusting `release-2`
   and `release-3`, and no longer the old key.

`sign` names the signing key by finding it in `--public-keys`, so a key the
builds do not trust is refused before anything is published.

What this does not do:

- **A build that skipped every release since a rotation** still updates as long
  as it trusts the key now in use. That holds across one rotation. After two,
  the key in use is one it never saw, and it has to be reinstalled by hand.
  Keeping more spares in the list stretches that.
- **A compromised key stays trusted** by every build that has not yet
  installed the release that drops it. Signing a manifest is not enough on its
  own to push an update to those builds; an attacker would also have to
  publish that manifest on the update site. Rotate as soon as a
  compromise is known all the same.

## Trying a release before publishing it

To try one locally, serve its manifest and packages from
this machine and point the updater at them:

```sh
"$zetta_release" sign --key KEY.json --public-keys "$ZETTA_RELEASE_PUBLIC_KEYS" \
  --version VERSION --tag vVERSION --base-url http://127.0.0.1:8000 \
  --output target/package/zetta-update.json target/package/zetta-VERSION-*
(cd target/package && python3 -m http.server 8000) &
ZETTA_UPDATE_URL=http://127.0.0.1:8000/zetta-update.json zetta update --check
```

## What an update trusts

Which release is the newest comes from a `zetta-update.json` manifest on
<https://zetta.saltwaterc.net>, and the packages it names from GitHub. Neither
place is trusted by itself. The manifest is signed with a release key that
official builds embed. Each release key is a pair, Ed25519 and ML-DSA-87 (the
post-quantum FIPS 204 scheme), and the manifest carries a signature from each
half; `zetta update` requires both to verify before it reads anything else from
the manifest, and checks the package it downloads against the size and SHA-512
the manifest signs. It never installs an older release and, except for the
Debian package, refuses a manifest older than the last it installed from.

A check sends nothing about you or your machine beyond the request itself and a
user agent naming Zetta's version.
