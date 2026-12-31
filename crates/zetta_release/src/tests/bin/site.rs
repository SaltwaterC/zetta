use super::*;
use tempfile::TempDir;
use zetta_release::SigningKey;

struct Site {
    directory: TempDir,
    key: SigningKey,
    public_keys: String,
}

impl Site {
    fn new() -> Self {
        let key = SigningKey::generate().unwrap();
        let spare = SigningKey::generate().unwrap();
        let public_keys = format!(
            "{},{}",
            key.public_key("release-1").unwrap().to_spec(),
            spare.public_key("release-2").unwrap().to_spec()
        );
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir(directory.path().join("live")).unwrap();
        Self {
            directory,
            key,
            public_keys,
        }
    }

    /// Releases `version`: assembles the site from what is live, then makes
    /// the result live, as publishing does.
    fn release(&self, version: &str) -> Result<()> {
        let version = Version::parse(version).unwrap();
        let now = unix_now().unwrap();
        let payload = json!({
            "schema": 1,
            "channel": zetta_release::channel_for(&version),
            "sequence": now,
            "version": version,
            "tag": format!("v{version}"),
            "published_at": now,
            "expires_at": now + 1000,
            "packages": {
                "x86_64-unknown-linux-gnu": {
                    "url": "https://example.com/zetta.tar.gz",
                    "size": 1,
                    "sha512": "0".repeat(128),
                    "layout": 1,
                }
            }
        });
        let manifest = self.directory.path().join("new.json");
        let envelope = self
            .key
            .sign("release-1", &serde_json::to_vec(&payload).unwrap())
            .unwrap();
        fs::write(&manifest, envelope).unwrap();
        let live = self.directory.path().join("live");
        let next = self.directory.path().join("next");
        assemble(&SiteArgs {
            public_keys: self.public_keys.clone(),
            manifest,
            previous: live.clone(),
            output: next.clone(),
        })?;
        fs::remove_dir_all(&live).unwrap();
        fs::rename(next, live).unwrap();
        Ok(())
    }

    fn offers(&self, channel: &str) -> Option<String> {
        let live = self.directory.path().join("live");
        let manifest = read_previous(&live.join(channel).join(MANIFEST_NAME)).unwrap();
        let version = manifest.map(|manifest| manifest.release.version.to_string());
        let latest: Value =
            serde_json::from_slice(&fs::read(live.join(LATEST_NAME)).unwrap()).unwrap();
        assert_eq!(
            latest[channel]["version"].as_str(),
            version.as_deref(),
            "latest.json agrees with the {channel} manifest"
        );
        version
    }
}

#[test]
fn a_beta_leaves_the_stable_channel_as_it_was() {
    let site = Site::new();
    site.release("0.1.0-beta0").unwrap();
    assert_eq!(site.offers("stable"), None);
    assert_eq!(site.offers("beta").unwrap(), "0.1.0-beta0");
    site.release("0.1.0-beta1").unwrap();
    assert_eq!(site.offers("beta").unwrap(), "0.1.0-beta1");
    site.release("0.1.0").unwrap();
    site.release("0.2.0-beta0").unwrap();
    assert_eq!(site.offers("stable").unwrap(), "0.1.0");
    assert_eq!(site.offers("beta").unwrap(), "0.2.0-beta0");
}

#[test]
fn a_stable_release_reaches_the_beta_channel_unless_a_newer_beta_is_there() {
    let site = Site::new();
    site.release("0.1.0-beta1").unwrap();
    site.release("0.1.0").unwrap();
    assert_eq!(site.offers("beta").unwrap(), "0.1.0");
    site.release("0.2.0-beta0").unwrap();
    site.release("0.1.1").unwrap();
    assert_eq!(site.offers("stable").unwrap(), "0.1.1");
    assert_eq!(site.offers("beta").unwrap(), "0.2.0-beta0");
}

#[test]
fn a_release_that_is_not_newer_is_refused() {
    let site = Site::new();
    site.release("0.1.0-beta1").unwrap();
    for version in ["0.1.0-beta0", "0.1.0-beta1"] {
        let error = site.release(version).unwrap_err();
        assert!(error.to_string().contains("not newer"), "{error}");
    }
    assert_eq!(site.offers("beta").unwrap(), "0.1.0-beta1");
}

#[test]
fn a_damaged_previous_manifest_stops_the_release_rather_than_dropping_a_channel() {
    let site = Site::new();
    let stable = site.directory.path().join("live/stable");
    fs::create_dir(&stable).unwrap();
    fs::write(stable.join(MANIFEST_NAME), "<html>").unwrap();
    assert!(site.release("0.1.0-beta0").is_err());
}
