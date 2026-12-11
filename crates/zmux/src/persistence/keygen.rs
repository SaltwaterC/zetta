//! `zmux keygen`: a post-quantum age identity, made without `age` installed.
//!
//! The file is what `age-keygen -pq` writes — comment lines, the
//! `age1pq1…` recipient among them, then the `AGE-SECRET-KEY-PQ-1…` line — so
//! either tool reads what the other made, and the recipient can be read back
//! out of the file later.
//!
//! An identity file is created, never replaced: replacing one would make every
//! record already sealed to the old key unreadable. It is private from the
//! moment it exists rather than narrowed once the key is in it — mode `0600`
//! on Unix, and on Windows a protected DACL for this account and SYSTEM only.
//! The key is never printed, because a terminal's scrollback is exactly what a
//! disk record keeps.

use super::*;

#[cfg(unix)]
#[path = "keygen/unix.rs"]
mod private_file;
#[cfg(windows)]
#[path = "keygen/windows.rs"]
mod private_file;
#[cfg(not(any(unix, windows)))]
#[path = "keygen/other.rs"]
mod private_file;

/// Room for the whole file, so writing the key into it never reallocates and
/// leaves an unerased copy behind: the recipient is under 2,000 characters
/// and the identity under 100.
const IDENTITY_FILE_CAPACITY: usize = 4096;

/// Generates an ML-KEM-768/X25519 identity, writes it to a new file at
/// `path`, and returns its recipient.
///
/// Missing parent directories are created, private to this user on Unix. An
/// existing file at `path`, a symbolic link included, is refused and left as
/// it was.
pub fn write_new_identity(path: &Path) -> Result<MlKem768X25519Recipient> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        private_file::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let identity = MlKem768X25519Identity::generate();
    let recipient = identity.to_recipient();
    let contents = identity_file(&identity, &recipient);
    let mut file = private_file::create_new(path).map_err(|error| {
        let context = if error.kind() == io::ErrorKind::AlreadyExists {
            format!(
                "{} already exists; an identity is never replaced, because records sealed to it could no longer be read",
                path.display()
            )
        } else {
            format!("creating {}", path.display())
        };
        anyhow::Error::new(error).context(context)
    })?;
    if let Err(error) = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.sync_all())
    {
        drop(file);
        // Ours, created above: a half-written identity would only be refused
        // later, far from the reason.
        let _ = fs::remove_file(path);
        return Err(anyhow::Error::new(error).context(format!("writing {}", path.display())));
    }
    Ok(recipient)
}

/// The identity file's text, in erased memory sized for all of it.
fn identity_file(
    identity: &MlKem768X25519Identity,
    recipient: &MlKem768X25519Recipient,
) -> Zeroizing<String> {
    use std::fmt::Write as _;

    let mut contents = Zeroizing::new(String::with_capacity(IDENTITY_FILE_CAPACITY));
    write!(
        contents,
        "# post-quantum (ML-KEM-768 + X25519) age identity, made by zmux keygen\n\
         # public key: {recipient}\n\
         {identity}\n"
    )
    .expect("writing to a String cannot fail");
    contents
}

#[cfg(test)]
#[path = "../tests/persistence/keygen.rs"]
mod tests;
