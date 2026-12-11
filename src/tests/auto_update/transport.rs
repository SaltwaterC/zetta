use super::*;
use futures::{executor::block_on, future::BoxFuture};
use gpui::http_client::{
    Url,
    http::{HeaderValue, Request, Response},
};
use std::sync::Mutex;

/// Answers every request with one canned response and records the URLs asked
/// for.
struct FakeHttp {
    status: u16,
    body: Vec<u8>,
    content_length: Option<u64>,
    requested: Mutex<Vec<String>>,
}

impl FakeHttp {
    fn ok(body: &[u8]) -> Self {
        Self {
            status: 200,
            body: body.to_vec(),
            content_length: Some(body.len() as u64),
            requested: Mutex::default(),
        }
    }
}

impl HttpClient for FakeHttp {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        self.requested
            .lock()
            .unwrap()
            .push(request.uri().to_string());
        let mut response = Response::builder().status(self.status);
        if let Some(length) = self.content_length {
            response = response.header(CONTENT_LENGTH, length);
        }
        let response = response.body(AsyncBody::from(self.body.clone()));
        Box::pin(async move { Ok(response?) })
    }
}

fn package_for(body: &[u8]) -> Package {
    let sha256 = Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Package {
        url: "https://example.com/zetta.tar.gz".to_owned(),
        size: body.len() as u64,
        sha256,
        layout: 1,
    }
}

fn download_to_temp(http: &FakeHttp, package: &Package) -> (tempfile::TempDir, Result<()>) {
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("package");
    let mut seen = Vec::new();
    let result = block_on(download(http, package, &destination, |received| {
        seen.push(received);
    }));
    if result.is_ok() {
        assert_eq!(seen.last().copied(), Some(package.size));
    }
    (directory, result)
}

#[test]
fn a_package_matching_its_size_and_hash_is_written() {
    let body = b"package bytes".repeat(10_000);
    let http = FakeHttp::ok(&body);
    let (directory, result) = download_to_temp(&http, &package_for(&body));
    result.unwrap();
    assert_eq!(fs_read(&directory.path().join("package")), body);
}

#[test]
fn a_package_with_another_hash_is_refused() {
    let body = b"package bytes".to_vec();
    let mut package = package_for(&body);
    package.sha256 = "00".repeat(32);
    let (_directory, result) = download_to_temp(&FakeHttp::ok(&body), &package);
    assert!(format!("{:#}", result.unwrap_err()).contains("SHA-256"));
}

#[test]
fn a_package_longer_than_signed_is_cut_off() {
    let body = b"package bytes".to_vec();
    let mut package = package_for(&body);
    package.size -= 1;
    let mut http = FakeHttp::ok(&body);
    // A server that does not declare the length is still stopped by the count.
    http.content_length = None;
    let (_directory, result) = download_to_temp(&http, &package);
    assert!(format!("{:#}", result.unwrap_err()).contains("larger"));
}

#[test]
fn a_truncated_package_is_refused() {
    let body = b"package bytes".to_vec();
    let mut package = package_for(&body);
    package.size += 1;
    let mut http = FakeHttp::ok(&body);
    http.content_length = None;
    let (_directory, result) = download_to_temp(&http, &package);
    assert!(format!("{:#}", result.unwrap_err()).contains("ended after"));
}

#[test]
fn a_declared_length_other_than_signed_is_refused_before_reading() {
    let body = b"package bytes".to_vec();
    let mut http = FakeHttp::ok(&body);
    http.content_length = Some(1 << 40);
    let (_directory, result) = download_to_temp(&http, &package_for(&body));
    assert!(format!("{:#}", result.unwrap_err()).contains("not the"));
}

#[test]
fn an_error_status_is_reported() {
    let mut http = FakeHttp::ok(b"Not Found");
    http.status = 404;
    let error = block_on(fetch(&http, "https://example.com/m.json", 1024)).unwrap_err();
    assert!(format!("{error:#}").contains("404"), "{error:#}");
}

#[test]
fn an_oversized_manifest_is_refused() {
    let http = FakeHttp::ok(&[b'x'; 2048]);
    assert!(block_on(fetch(&http, "https://example.com/m.json", 1024)).is_err());
    assert_eq!(
        block_on(fetch(&http, "https://example.com/m.json", 2048))
            .unwrap()
            .len(),
        2048
    );
}

#[test]
fn plain_http_off_this_machine_is_never_requested() {
    let http = FakeHttp::ok(b"{}");
    assert!(block_on(fetch(&http, "http://example.com/m.json", 1024)).is_err());
    assert!(http.requested.lock().unwrap().is_empty());
}

fn fs_read(path: &std::path::Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}
