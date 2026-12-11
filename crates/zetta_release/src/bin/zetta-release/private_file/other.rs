//! Creates the private key file, never over an existing file. Outside Unix it
//! takes the access its directory gives new files, so make the key in a
//! directory only its owner can read.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

pub(crate) fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}
