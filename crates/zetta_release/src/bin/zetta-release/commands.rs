//! What `zetta-release`'s commands do: write a signing key, sign a release's
//! manifest, and check one.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, ensure};
use aws_lc_rs::digest::{Context as Digest, SHA512};
use zeroize::Zeroizing;
use zetta_release::{
    MANIFEST_SCHEMA, Package, PackageFormat, Release, SigningKey, channel_for, check_release,
    parse_release_keys, sign_payload, verify_release,
};

use crate::args::{KeygenArgs, SignArgs, VerifyArgs};
use crate::private_file;

const SECONDS_PER_DAY: u64 = 86_400;

pub(crate) fn keygen(args: &KeygenArgs) -> Result<()> {
    let key = SigningKey::generate()?;
    // Checks the ID before anything is written.
    let public = key.public_key(&args.key_id)?;
    let contents = key.to_key_file()?;
    let mut file = private_file::create(&args.out)
        .with_context(|| format!("creating {}", args.out.display()))?;
    file.write_all(contents.as_bytes())
        .and_then(|()| file.sync_all())
        .with_context(|| format!("writing {}", args.out.display()))?;
    println!("{}", public.to_spec());
    Ok(())
}

pub(crate) fn sign(args: &SignArgs) -> Result<()> {
    let keys = parse_release_keys(&args.public_keys).context("--public-keys")?;
    let key_text = Zeroizing::new(
        fs::read_to_string(&args.key).with_context(|| format!("reading {}", args.key.display()))?,
    );
    let key = SigningKey::from_key_file(&key_text)
        .with_context(|| format!("reading {}", args.key.display()))?;
    let now = unix_now()?;
    let release = describe_release(args, now)?;
    check_release(&release, now).context("the manifest this would sign")?;
    let payload = serde_json::to_vec_pretty(&release)?;
    let envelope = sign_payload(&key, &keys, &payload)?;
    fs::write(&args.output, &envelope)
        .with_context(|| format!("writing {}", args.output.display()))?;
    let signer = key.find_in(&keys)?;
    println!(
        "{}: {}, sequence {}, signed by {}, targets {}",
        args.output.display(),
        release.version,
        release.sequence,
        signer.id,
        release
            .packages
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

pub(crate) fn verify(args: &VerifyArgs) -> Result<()> {
    let keys = parse_release_keys(&args.public_keys).context("--public-keys")?;
    let envelope =
        fs::read(&args.manifest).with_context(|| format!("reading {}", args.manifest.display()))?;
    let release = verify_release(&envelope, &keys, unix_now()?)?;
    println!("{}", serde_json::to_string_pretty(&release)?);
    Ok(())
}

/// The release `args` describe, published at `now`.
pub(crate) fn describe_release(args: &SignArgs, now: u64) -> Result<Release> {
    let mut packages = BTreeMap::new();
    for path in &args.packages {
        let (key, package) = describe_package(path, args)?;
        ensure!(!packages.contains_key(&key), "two packages are for {key}");
        packages.insert(key, package);
    }
    let expires_in = args
        .expires_days
        .checked_mul(SECONDS_PER_DAY)
        .context("--expires-days is too large")?;
    Ok(Release {
        schema: MANIFEST_SCHEMA,
        channel: channel_for(&args.version).to_owned(),
        // Publication time is monotonic across releases, which is all the
        // sequence has to be.
        sequence: args.sequence.unwrap_or(now),
        version: args.version.clone(),
        tag: args.tag.clone(),
        commit: args.commit.clone(),
        published_at: now,
        expires_at: now.saturating_add(expires_in),
        release_notes: args.release_notes.clone(),
        packages,
    })
}

/// What the manifest files a package under, read from its name, and what it
/// says about it.
fn describe_package(path: &Path, args: &SignArgs) -> Result<(String, Package)> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("{} has no UTF-8 file name", path.display()))?;
    let (target, format) = package_target(name, &args.version.to_string())?;
    let size = fs::metadata(path)
        .with_context(|| format!("reading {}", path.display()))?
        .len();
    let package = Package {
        url: format!("{}/{name}", args.base_url.trim_end_matches('/')),
        size,
        sha512: sha512_hex(path)?,
        layout: format.layout(),
    };
    Ok((format.manifest_key(target), package))
}

/// How the name of each kind of package ends, after `zetta-VERSION-TARGET`.
const PACKAGE_SUFFIXES: [&str; 4] = [".tar.gz", ".deb", "-setup.exe", ".dmg"];

/// `TARGET` and the format out of `zetta-VERSION-TARGET` and one of
/// [`PACKAGE_SUFFIXES`].
pub(crate) fn package_target<'a>(name: &'a str, version: &str) -> Result<(&'a str, PackageFormat)> {
    name.strip_prefix("zetta-")
        .and_then(|rest| rest.strip_prefix(version))
        .and_then(|rest| rest.strip_prefix('-'))
        .and_then(|rest| {
            PACKAGE_SUFFIXES
                .into_iter()
                .find_map(|suffix| Some((rest.strip_suffix(suffix)?, suffix)))
        })
        .filter(|(target, _)| {
            !target.is_empty()
                && target
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
        })
        .map(|(target, suffix)| {
            let format = match suffix {
                ".deb" => PackageFormat::Deb,
                "-setup.exe" => PackageFormat::WindowsSetup,
                ".dmg" => PackageFormat::DiskImage,
                _ if target.ends_with("-apple-darwin") => PackageFormat::AppBundle,
                _ => PackageFormat::Directory,
            };
            (target, format)
        })
        .with_context(|| {
            format!(
                "{name} is not named zetta-{version}-TARGET followed by {}",
                PACKAGE_SUFFIXES.join(", ")
            )
        })
}

fn sha512_hex(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut digest = Digest::new(&SHA512);
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("reading {}", path.display()))?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(crate) fn unix_now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("the clock is before 1970")?
        .as_secs())
}

#[cfg(test)]
#[path = "../../tests/bin/commands.rs"]
mod tests;
