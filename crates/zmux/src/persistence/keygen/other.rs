//! A new identity file where neither Unix modes nor Windows ACLs are
//! available: created exclusively, with whatever access the platform gives.

use std::{fs, io, path::Path};

pub(super) fn create_dir_all(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

pub(super) fn create_new(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}
