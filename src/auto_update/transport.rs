//! Fetching the manifest and streaming a package to disk.
//!
//! Both are bounded: the manifest by a fixed ceiling, the package by the exact
//! size the signed manifest gives, so a hostile or broken server cannot fill
//! the disk or memory before the hash would have caught it.

use std::{
    fs::File,
    io::{self, Write as _},
    path::Path,
    time::Duration,
};

use anyhow::{Context as _, Result, bail, ensure};
use futures::AsyncReadExt as _;
use gpui::http_client::{AsyncBody, HttpClient, http::header::CONTENT_LENGTH};
use reqwest_client::ReqwestClient;
use sha2::{Digest as _, Sha256};

use super::manifest::{Package, check_download_url};

/// Far beyond a manifest for every target; anything larger is not one.
pub(super) const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
/// A body that stalls this long is abandoned rather than waited on forever.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const CHUNK_BYTES: usize = 64 * 1024;

pub(super) fn client() -> Result<ReqwestClient> {
    ReqwestClient::proxy_user_agent_and_read_timeout(
        None,
        concat!("Zetta/", env!("CARGO_PKG_VERSION")),
        Some(READ_TIMEOUT),
    )
    .context("initializing the HTTP client")
}

/// Drives a request to completion on the HTTP client's Tokio runtime. A
/// response body read with a timeout arms a Tokio timer on every read, so it
/// panics when polled from any other executor.
pub(super) fn run<F: Future>(request: F) -> F::Output {
    reqwest_client::runtime().block_on(request)
}

/// GETs `url`, following redirects, and returns at most `limit` bytes of it.
pub(super) async fn fetch(http: &dyn HttpClient, url: &str, limit: u64) -> Result<Vec<u8>> {
    let mut body = open(http, url, None).await?;
    let mut bytes = Vec::new();
    (&mut body).take(limit + 1).read_to_end(&mut bytes).await?;
    ensure!(
        bytes.len() as u64 <= limit,
        "{url} is larger than {limit} bytes"
    );
    Ok(bytes)
}

/// Streams `package` into `destination`, checking its size and SHA-256 as it
/// arrives. `progress` is told the bytes received so far.
pub(super) async fn download(
    http: &dyn HttpClient,
    package: &Package,
    destination: &Path,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let mut body = open(http, &package.url, Some(package.size)).await?;
    let mut file =
        File::create(destination).with_context(|| format!("creating {}", destination.display()))?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut chunk = vec![0; CHUNK_BYTES];
    loop {
        let count = body
            .read(&mut chunk)
            .await
            .with_context(|| format!("downloading {}", package.url))?;
        if count == 0 {
            break;
        }
        received += count as u64;
        if received > package.size {
            bail!(
                "{} is larger than the {} bytes the manifest gives",
                package.url,
                package.size
            );
        }
        hasher.update(&chunk[..count]);
        file.write_all(&chunk[..count])
            .with_context(|| format!("writing {}", destination.display()))?;
        progress(received);
    }
    ensure!(
        received == package.size,
        "{} ended after {received} of {} bytes",
        package.url,
        package.size
    );
    let digest = hasher.finalize();
    let actual = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    ensure!(
        actual.eq_ignore_ascii_case(&package.sha256),
        "{}'s SHA-256 is {actual}, not the {} the manifest gives",
        package.url,
        package.sha256
    );
    file.sync_all()
        .with_context(|| format!("flushing {}", destination.display()))?;
    Ok(())
}

/// Starts a GET and checks the response before its body is read: the status,
/// and that a declared length cannot exceed `expected` bytes.
async fn open(http: &dyn HttpClient, url: &str, expected: Option<u64>) -> Result<AsyncBody> {
    check_download_url(url)?;
    let response = http
        .get(url, AsyncBody::empty(), true)
        .await
        .with_context(|| format!("requesting {url}"))?;
    let status = response.status();
    ensure!(status.is_success(), "{url} answered {status}");
    let declared = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    if let (Some(declared), Some(expected)) = (declared, expected) {
        ensure!(
            declared == expected,
            "{url} is {declared} bytes, not the {expected} the manifest gives"
        );
    }
    Ok(response.into_body())
}

/// A one-line progress meter, redrawn in place on a terminal and silent
/// otherwise.
pub(super) struct ProgressLine {
    total: u64,
    shown_percent: Option<u64>,
    terminal: bool,
}

impl ProgressLine {
    pub(super) fn new(total: u64) -> Self {
        Self {
            total,
            shown_percent: None,
            terminal: io::IsTerminal::is_terminal(&io::stderr()),
        }
    }

    pub(super) fn update(&mut self, received: u64) {
        if !self.terminal || self.total == 0 {
            return;
        }
        let percent = received.saturating_mul(100) / self.total;
        if self.shown_percent == Some(percent) {
            return;
        }
        self.shown_percent = Some(percent);
        eprint!(
            "\r  {percent:>3}%  {:.1} of {:.1} MiB",
            mebibytes(received),
            mebibytes(self.total)
        );
    }

    pub(super) fn finish(&self) {
        if self.terminal && self.shown_percent.is_some() {
            eprintln!();
        }
    }
}

fn mebibytes(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

#[cfg(test)]
#[path = "../tests/auto_update/transport.rs"]
mod tests;
