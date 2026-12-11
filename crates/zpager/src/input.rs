//! Reads standard input on a thread of its own, parsing as it goes, so the
//! first screen of a long `git log -p` is up while Git is still writing it.
//!
//! The view receives parsed rows in batches, one per read, and lays out only
//! what is new. Quitting drops the receiver; the next send fails and the
//! thread stops, and the closed pipe stops Git.

use crate::diff_document::{DiffDocument, DiffParser};
use anyhow::{Context as _, Result};
use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const READ_SIZE: usize = 64 * 1024;

pub(crate) enum Input {
    Rows(DiffDocument),
    /// The input has ended, or could not be read.
    End(io::Result<()>),
}

pub(crate) fn spawn(source: impl Read + Send + 'static) -> Result<Receiver<Input>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("zpager-input".to_owned())
        .spawn(move || read_into(source, DiffParser::new(), &sender))
        .context("failed to start reading standard input")?;
    Ok(receiver)
}

pub(crate) fn read_into(mut source: impl Read, mut parser: DiffParser, sender: &Sender<Input>) {
    let mut buffer = vec![0; READ_SIZE];
    let mut partial = Vec::new();
    let result = loop {
        let read = match source.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => break Err(error),
        };
        let mut chunk = &buffer[..read];
        while let Some(newline) = chunk.iter().position(|byte| *byte == b'\n') {
            partial.extend_from_slice(&chunk[..newline]);
            parser.push_line(&String::from_utf8_lossy(&partial));
            partial.clear();
            chunk = &chunk[newline + 1..];
        }
        partial.extend_from_slice(chunk);
        let batch = parser.take();
        if !batch.rows.is_empty() && sender.send(Input::Rows(batch)).is_err() {
            return;
        }
    };
    if !partial.is_empty() {
        parser.push_line(&String::from_utf8_lossy(&partial));
    }
    parser.finish();
    let _ = sender.send(Input::Rows(parser.take()));
    let _ = sender.send(Input::End(result));
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
