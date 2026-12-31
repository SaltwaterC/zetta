//! Parsing `zetta-release`'s command line, and the help text for each command.

use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use semver::Version;
use zetta_cli_help::{format_help_table, set_once};

/// What the command line asks for.
#[derive(Debug)]
pub(crate) enum Command {
    /// Print this and exit successfully.
    Help(String),
    Keygen(KeygenArgs),
    // Boxed: it is most of the enum's size, and the other variants are small.
    Sign(Box<SignArgs>),
    Verify(VerifyArgs),
    Site(SiteArgs),
}

#[derive(Debug)]
pub(crate) struct KeygenArgs {
    pub(crate) key_id: String,
    pub(crate) out: PathBuf,
}

#[derive(Debug)]
pub(crate) struct SignArgs {
    pub(crate) key: PathBuf,
    pub(crate) public_keys: String,
    pub(crate) version: Version,
    pub(crate) tag: String,
    pub(crate) commit: Option<String>,
    pub(crate) base_url: String,
    pub(crate) release_notes: Option<String>,
    pub(crate) sequence: Option<u64>,
    pub(crate) expires_days: u64,
    pub(crate) output: PathBuf,
    pub(crate) packages: Vec<PathBuf>,
}

#[derive(Debug)]
pub(crate) struct VerifyArgs {
    pub(crate) public_keys: String,
    pub(crate) manifest: PathBuf,
}

#[derive(Debug)]
pub(crate) struct SiteArgs {
    pub(crate) public_keys: String,
    pub(crate) manifest: PathBuf,
    pub(crate) previous: PathBuf,
    pub(crate) output: PathBuf,
}

/// How long a manifest is accepted after it is signed, unless `--expires-days`
/// says otherwise.
pub(crate) const DEFAULT_EXPIRES_DAYS: u64 = 180;

/// One command-line word, split into what it is.
enum Word {
    /// `--name`, `-n`, or `--name=VALUE` with the value attached.
    Option {
        name: String,
        attached: Option<String>,
    },
    Positional(String),
}

/// The words after the command name.
struct Words {
    rest: std::vec::IntoIter<String>,
    /// After `--`, every word is positional.
    positional_only: bool,
}

impl Words {
    fn next(&mut self) -> Option<Word> {
        let word = self.rest.next()?;
        if self.positional_only || word == "-" || !word.starts_with('-') {
            return Some(Word::Positional(word));
        }
        if word == "--" {
            self.positional_only = true;
            return self.next();
        }
        Some(match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => Word::Option {
                name: name.to_owned(),
                attached: Some(value.to_owned()),
            },
            _ => Word::Option {
                name: word,
                attached: None,
            },
        })
    }

    /// The value of option `name`: attached, or the next word.
    fn value(&mut self, name: &str, attached: Option<String>) -> Result<String> {
        match attached {
            Some(value) => Ok(value),
            None => self
                .rest
                .next()
                .with_context(|| format!("{name} requires a value")),
        }
    }
}

/// Parses the arguments after the program name.
pub(crate) fn parse(arguments: Vec<String>) -> Result<Command> {
    let mut arguments = arguments.into_iter();
    let Some(command) = arguments.next() else {
        return Ok(Command::Help(usage()));
    };
    let words = Words {
        rest: arguments,
        positional_only: false,
    };
    match command.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help(usage())),
        "keygen" => parse_keygen(words),
        "sign" => parse_sign(words),
        "verify" => parse_verify(words),
        "site" => parse_site(words),
        other => bail!("unknown command {other:?}; run zetta-release --help"),
    }
}

fn parse_keygen(mut words: Words) -> Result<Command> {
    let (mut key_id, mut out) = (None, None);
    while let Some(word) = words.next() {
        let (name, attached) = match word {
            Word::Option { name, attached } => (name, attached),
            Word::Positional(word) => bail!("keygen takes no argument {word:?}"),
        };
        match name.as_str() {
            "--help" | "-h" => return Ok(Command::Help(keygen_help())),
            "--key-id" | "-i" => set_once(&mut key_id, "--key-id", || {
                words.value("--key-id", attached)
            })?,
            "--out" | "-o" => set_once(&mut out, "--out", || {
                words.value("--out", attached).map(PathBuf::from)
            })?,
            other => bail!("keygen has no option {other}; run zetta-release keygen --help"),
        }
    }
    Ok(Command::Keygen(KeygenArgs {
        key_id: key_id.context("keygen requires --key-id")?,
        out: out.context("keygen requires --out")?,
    }))
}

/// `sign`'s options as they are read, before the required ones are checked.
#[derive(Default)]
struct SignOptions {
    key: Option<PathBuf>,
    public_keys: Option<String>,
    version: Option<Version>,
    tag: Option<String>,
    commit: Option<String>,
    base_url: Option<String>,
    release_notes: Option<String>,
    sequence: Option<u64>,
    expires_days: Option<u64>,
    output: Option<PathBuf>,
}

fn parse_sign(mut words: Words) -> Result<Command> {
    let mut options = SignOptions::default();
    let mut packages = Vec::new();
    while let Some(word) = words.next() {
        match word {
            Word::Positional(package) => packages.push(PathBuf::from(package)),
            Word::Option { name, .. } if matches!(name.as_str(), "--help" | "-h") => {
                return Ok(Command::Help(sign_help()));
            }
            Word::Option { name, attached } => {
                read_sign_option(&mut options, &mut words, &name, attached)?;
            }
        }
    }
    anyhow::ensure!(!packages.is_empty(), "sign requires at least one PACKAGE");
    Ok(Command::Sign(Box::new(SignArgs {
        key: options.key.context("sign requires --key")?,
        public_keys: options.public_keys.context("sign requires --public-keys")?,
        version: options.version.context("sign requires --version")?,
        tag: options.tag.context("sign requires --tag")?,
        commit: options.commit,
        base_url: options.base_url.context("sign requires --base-url")?,
        release_notes: options.release_notes,
        sequence: options.sequence,
        expires_days: options.expires_days.unwrap_or(DEFAULT_EXPIRES_DAYS),
        output: options.output.context("sign requires --output")?,
        packages,
    })))
}

fn read_sign_option(
    options: &mut SignOptions,
    words: &mut Words,
    name: &str,
    attached: Option<String>,
) -> Result<()> {
    let mut text = |option: &str| words.value(option, attached.clone());
    match name {
        "--key" | "-k" => set_once(&mut options.key, "--key", || {
            text("--key").map(PathBuf::from)
        }),
        "--public-keys" | "-p" => set_once(&mut options.public_keys, "--public-keys", || {
            text("--public-keys")
        }),
        "--version" | "-v" => set_once(&mut options.version, "--version", || {
            let value = text("--version")?;
            Version::parse(&value).with_context(|| format!("--version {value:?} is not a version"))
        }),
        "--tag" | "-t" => set_once(&mut options.tag, "--tag", || text("--tag")),
        "--commit" | "-c" => set_once(&mut options.commit, "--commit", || text("--commit")),
        "--base-url" | "-b" => set_once(&mut options.base_url, "--base-url", || text("--base-url")),
        "--release-notes" | "-r" => set_once(&mut options.release_notes, "--release-notes", || {
            text("--release-notes")
        }),
        "--sequence" | "-s" => set_once(&mut options.sequence, "--sequence", || {
            parse_number(&text("--sequence")?, "--sequence")
        }),
        "--expires-days" | "-e" => set_once(&mut options.expires_days, "--expires-days", || {
            parse_number(&text("--expires-days")?, "--expires-days")
        }),
        "--output" | "-o" => set_once(&mut options.output, "--output", || {
            text("--output").map(PathBuf::from)
        }),
        other => bail!("sign has no option {other}; run zetta-release sign --help"),
    }
}

fn parse_verify(mut words: Words) -> Result<Command> {
    let (mut public_keys, mut manifest) = (None, None);
    while let Some(word) = words.next() {
        match word {
            Word::Positional(path) => {
                set_once(&mut manifest, "MANIFEST", || Ok(PathBuf::from(path)))?;
            }
            Word::Option { name, attached } => match name.as_str() {
                "--help" | "-h" => return Ok(Command::Help(verify_help())),
                "--public-keys" | "-p" => set_once(&mut public_keys, "--public-keys", || {
                    words.value("--public-keys", attached)
                })?,
                other => bail!("verify has no option {other}; run zetta-release verify --help"),
            },
        }
    }
    Ok(Command::Verify(VerifyArgs {
        public_keys: public_keys.context("verify requires --public-keys")?,
        manifest: manifest.context("verify requires a MANIFEST")?,
    }))
}

fn parse_site(mut words: Words) -> Result<Command> {
    let (mut public_keys, mut previous, mut output, mut manifest) = (None, None, None, None);
    while let Some(word) = words.next() {
        match word {
            Word::Positional(path) => {
                set_once(&mut manifest, "MANIFEST", || Ok(PathBuf::from(path)))?;
            }
            Word::Option { name, attached } => match name.as_str() {
                "--help" | "-h" => return Ok(Command::Help(site_help())),
                "--public-keys" | "-p" => set_once(&mut public_keys, "--public-keys", || {
                    words.value("--public-keys", attached)
                })?,
                "--previous" | "-P" => set_once(&mut previous, "--previous", || {
                    words.value("--previous", attached).map(PathBuf::from)
                })?,
                "--output" | "-o" => set_once(&mut output, "--output", || {
                    words.value("--output", attached).map(PathBuf::from)
                })?,
                other => bail!("site has no option {other}; run zetta-release site --help"),
            },
        }
    }
    Ok(Command::Site(SiteArgs {
        public_keys: public_keys.context("site requires --public-keys")?,
        manifest: manifest.context("site requires a MANIFEST")?,
        previous: previous.context("site requires --previous")?,
        output: output.context("site requires --output")?,
    }))
}

fn parse_number(value: &str, option: &str) -> Result<u64> {
    value
        .parse()
        .with_context(|| format!("{option} {value:?} is not a whole number"))
}

pub(crate) fn usage() -> String {
    format!(
        "zetta-release: signs and checks zetta-update.json, the manifest `zetta update` reads.\n\
         \n\
         Each manifest carries an Ed25519 and an ML-DSA-87 signature, and both must verify.\n\
         \n\
         Usage: zetta-release COMMAND [OPTIONS]\n\
         \n\
         Commands:\n{}\n\
         \n\
         Run zetta-release COMMAND --help for a command's options.\n",
        format_help_table([
            (
                "keygen",
                "Create a release signing key and print its trusted-key entry"
            ),
            (
                "sign",
                "Write the signed manifest describing a release's packages"
            ),
            (
                "verify",
                "Check a signed manifest the way `zetta update` does"
            ),
            (
                "site",
                "Assemble the update site's files around a new manifest"
            ),
            ("help", "Print this help"),
        ])
    )
}

fn keygen_help() -> String {
    format!(
        "Usage: zetta-release keygen --key-id ID --out FILE\n\
         \n\
         Writes a new signing key, an Ed25519 and an ML-DSA-87 key used together,\n\
         to FILE (which must not exist; readable by its owner alone on Unix), and\n\
         prints its entry of ZETTA_RELEASE_PUBLIC_KEYS: ID=ed25519+ml-dsa-87:BASE64.\n\
         \n\
         Options:\n{}\n",
        format_help_table([
            (
                "-i, --key-id ID",
                "The name builds will know the key by: letters, digits, '.', '_', '-'"
            ),
            ("-o, --out FILE", "Where to write the private key"),
            ("-h, --help", "Print this help"),
        ])
    )
}

fn sign_help() -> String {
    format!(
        "Usage: zetta-release sign --key FILE --public-keys LIST --version VERSION --tag TAG\n\
         \x20                         --base-url URL --output FILE [OPTIONS] PACKAGE...\n\
         \n\
         Writes the envelope describing PACKAGE..., each named\n\
         zetta-VERSION-TARGET followed by .tar.gz, .deb, -setup.exe or .dmg, and\n\
         downloadable at URL/NAME, signed by the key\n\
         in FILE. That key must be one of LIST, so a key no build trusts signs nothing.\n\
         The result is checked the way `zetta update` will check it before it is kept.\n\
         \n\
         Options:\n{}\n",
        format_help_table([
            ("-k, --key FILE", "The private key keygen wrote"),
            (
                "-p, --public-keys LIST",
                "ZETTA_RELEASE_PUBLIC_KEYS as the release builds were given it"
            ),
            (
                "-v, --version VERSION",
                "The release version, as in Cargo.toml"
            ),
            ("-t, --tag TAG", "The release's Git tag"),
            ("-c, --commit SHA", "The commit the release was built from"),
            (
                "-b, --base-url URL",
                "Where the packages are published; HTTPS, or HTTP to loopback"
            ),
            ("-r, --release-notes URL", "The release notes"),
            (
                "-s, --sequence N",
                "Release sequence; default: now, in Unix seconds"
            ),
            (
                "-e, --expires-days DAYS",
                "Days until clients stop accepting the manifest; default: 180",
            ),
            (
                "-o, --output FILE",
                "Where to write the envelope, zetta-update.json"
            ),
            ("-h, --help", "Print this help"),
        ])
    )
}

fn verify_help() -> String {
    format!(
        "Usage: zetta-release verify --public-keys LIST MANIFEST\n\
         \n\
         Checks MANIFEST's signatures and payload with the code `zetta update` uses,\n\
         and prints the payload.\n\
         \n\
         Options:\n{}\n",
        format_help_table([
            (
                "-p, --public-keys LIST",
                "ZETTA_RELEASE_PUBLIC_KEYS as the release builds were given it"
            ),
            ("-h, --help", "Print this help"),
        ])
    )
}

fn site_help() -> String {
    format!(
        "Usage: zetta-release site --public-keys LIST --previous DIR --output DIR MANIFEST\n\
         \n\
         Writes the update site as it should be once MANIFEST is released: each\n\
         channel's CHANNEL/zetta-update.json, and latest.json describing them. The\n\
         channels MANIFEST does not replace keep the manifest they have in --previous.\n\
         A prerelease replaces the beta channel's manifest. Any other release replaces\n\
         the stable channel's, and the beta channel's unless that is a newer version.\n\
         \n\
         MANIFEST is checked the way `zetta update` will check it, and refused if it is\n\
         not newer than the release it would replace.\n\
         \n\
         Options:\n{}\n",
        format_help_table([
            (
                "-p, --public-keys LIST",
                "ZETTA_RELEASE_PUBLIC_KEYS as the release builds were given it"
            ),
            (
                "-P, --previous DIR",
                "The site's files now; empty before the first release"
            ),
            ("-o, --output DIR", "Where to write the new files"),
            ("-h, --help", "Print this help"),
        ])
    )
}

#[cfg(test)]
#[path = "../../tests/bin/args.rs"]
mod tests;
