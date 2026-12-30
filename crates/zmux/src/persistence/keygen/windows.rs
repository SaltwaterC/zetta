//! A new identity file on Windows, created with a protected DACL granting
//! this account and SYSTEM only.
//!
//! `std` cannot pass security attributes to `CreateFileW`, and a file it
//! creates inherits its directory's entries — private under `%USERPROFILE%`,
//! but not wherever `--output` happens to point. Missing directories inherit
//! as usual: they hold nothing secret until this file is in them.

use std::{fs, io, os::windows::io::FromRawHandle as _, path::Path};

use windows::{
    Win32::Foundation::WIN32_ERROR,
    Win32::Storage::FileSystem::{
        CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_NONE,
    },
    core::HSTRING,
};

use crate::private_fs::{UserOnlySecurity, UserOnlySecurityTarget};

pub(super) fn create_dir_all(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

/// `CREATE_NEW` refuses an existing name, a symbolic link included.
pub(super) fn create_new(path: &Path) -> io::Result<fs::File> {
    let security = UserOnlySecurity::new(UserOnlySecurityTarget::Object)?;
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: `name` is a null-terminated wide string and `security`'s
    // descriptor outlives the call; the handle returned is owned by nothing
    // else, and is handed to the `File` below.
    let handle = unsafe {
        CreateFileW(
            &name,
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            Some(std::ptr::from_ref(security.attributes())),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|error| {
        // std classifies the Win32 code, not its HRESULT wrapper.
        WIN32_ERROR::from_error(&error).map_or_else(
            || io::Error::from(error),
            |code| io::Error::from_raw_os_error(code.0 as i32),
        )
    })?;
    // SAFETY: `handle` was just opened and is owned by nothing else.
    Ok(unsafe { fs::File::from_raw_handle(handle.0) })
}
