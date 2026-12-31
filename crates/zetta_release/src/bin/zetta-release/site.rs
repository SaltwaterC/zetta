//! Assembling the update site: what installed copies of Zetta ask for the
//! newest release, and `latest.json` for everything else that wants to know.
//!
//! The host replaces the whole site at once, so every release has to carry the
//! other channel's manifest forward. That is done here rather than in the
//! workflow because it takes comparing versions, and because getting it wrong
//! either takes a channel away or offers it an older release.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use semver::Version;
use serde_json::{Map, Value, json};
use zetta_release::{
    BETA_CHANNEL, MANIFEST_NAME, Release, STABLE_CHANNEL, parse_release_keys, unverified_payload,
    verify_release,
};

use crate::args::SiteArgs;
use crate::commands::unix_now;

/// Unsigned, and for people and scripts: the updater never reads it.
pub(crate) const LATEST_NAME: &str = "latest.json";

/// A manifest and the release it describes.
struct Manifest {
    envelope: Vec<u8>,
    release: Release,
}

pub(crate) fn assemble(args: &SiteArgs) -> Result<()> {
    let keys = parse_release_keys(&args.public_keys).context("--public-keys")?;
    let envelope =
        fs::read(&args.manifest).with_context(|| format!("reading {}", args.manifest.display()))?;
    let release = verify_release(&envelope, &keys, unix_now()?)
        .with_context(|| format!("checking {}", args.manifest.display()))?;

    let mut latest = Map::new();
    for channel in [STABLE_CHANNEL, BETA_CHANNEL] {
        let previous = read_previous(&args.previous.join(channel).join(MANIFEST_NAME))?;
        let replaces = replaces(
            &release,
            channel,
            previous.as_ref().map(|previous| &previous.release.version),
        )?;
        let (envelope, release) = match (replaces, &previous) {
            (true, _) => (&envelope, &release),
            (false, Some(previous)) => (&previous.envelope, &previous.release),
            (false, None) => continue,
        };
        let directory = args.output.join(channel);
        fs::create_dir_all(&directory)
            .with_context(|| format!("creating {}", directory.display()))?;
        write(&directory.join(MANIFEST_NAME), envelope)?;
        latest.insert(channel.to_owned(), describe(release));
        println!("{channel}: {}", release.version);
    }
    let mut text = serde_json::to_vec_pretty(&Value::Object(latest))?;
    text.push(b'\n');
    write(&args.output.join(LATEST_NAME), &text)
}

/// Whether `release` takes over `channel`, which now offers `previous`.
///
/// The channel a release belongs to always takes it, so one that is not newer
/// is a mistake and refused. A stable release also reaches the beta channel,
/// where a newer beta may already be out; then that channel keeps it.
fn replaces(release: &Release, channel: &str, previous: Option<&Version>) -> Result<bool> {
    let newer = previous.is_none_or(|previous| release.version.cmp_precedence(previous).is_gt());
    if release.channel == channel {
        ensure!(
            newer,
            "{} is not newer than {}, which the {channel} channel already offers",
            release.version,
            previous.expect("only a previous version makes a release not newer")
        );
        return Ok(true);
    }
    Ok(release.channel == STABLE_CHANNEL && newer)
}

/// The manifest at `path`, or `None` if the channel has none yet. Its
/// signature is not checked: it is carried over unread by anything that
/// installs from it, and may be by a key that has since been retired.
fn read_previous(path: &Path) -> Result<Option<Manifest>> {
    if !path.exists() {
        return Ok(None);
    }
    let read = || -> Result<Manifest> {
        let envelope = fs::read(path)?;
        let release = serde_json::from_slice(&unverified_payload(&envelope)?)?;
        Ok(Manifest { envelope, release })
    };
    read()
        .map(Some)
        .with_context(|| format!("reading {}", path.display()))
}

fn describe(release: &Release) -> Value {
    json!({
        "version": release.version,
        "tag": release.tag,
        "published_at": release.published_at,
        "release_notes": release.release_notes,
        "packages": release
            .packages
            .iter()
            .map(|(key, package)| {
                let package = json!({
                    "url": package.url,
                    "size": package.size,
                    "sha512": package.sha512,
                });
                (key.clone(), package)
            })
            .collect::<Map<_, _>>(),
    })
}

fn write(path: &Path, contents: &[u8]) -> Result<()> {
    fs::write(path, contents).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
#[path = "../../tests/bin/site.rs"]
mod tests;
