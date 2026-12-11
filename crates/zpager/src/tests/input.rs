use super::*;
use crate::diff_document::ChangeStyles;
use std::sync::mpsc::Receiver;

/// Hands its input over a few bytes per read, splitting lines mid-way.
struct Trickle {
    input: Vec<u8>,
    position: usize,
    step: usize,
    error_at_end: bool,
}

impl Read for Trickle {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.position == self.input.len() && self.error_at_end {
            return Err(io::Error::other("simulated read failure"));
        }
        let end = (self.position + self.step.min(buffer.len())).min(self.input.len());
        let read = end - self.position;
        buffer[..read].copy_from_slice(&self.input[self.position..end]);
        self.position = end;
        Ok(read)
    }
}

fn trickle(input: &str, step: usize, error_at_end: bool) -> Receiver<Input> {
    let (sender, receiver) = mpsc::channel();
    let source = Trickle {
        input: input.as_bytes().to_vec(),
        position: 0,
        step,
        error_at_end,
    };
    read_into(
        source,
        DiffParser::with_change_styles(ChangeStyles::defaults),
        &sender,
    );
    receiver
}

fn collect(receiver: &Receiver<Input>) -> (DiffDocument, usize, Option<io::Result<()>>) {
    let mut document = DiffDocument::default();
    let mut batches = 0;
    let mut end = None;
    for message in receiver.try_iter() {
        match message {
            Input::Rows(rows) => {
                batches += 1;
                document.append(rows);
            }
            Input::End(result) => end = Some(result),
        }
    }
    (document, batches, end)
}

fn texts(document: &DiffDocument) -> Vec<String> {
    document.rows.iter().map(|row| format!("{row:?}")).collect()
}

#[test]
fn lines_split_across_reads_parse_as_the_whole_input_does() {
    let input = "diff --git a/f b/f\r\n@@ -1,2 +1,2 @@\n a\n-b\n+B\nno trailing newline";
    let (document, batches, end) = collect(&trickle(input, 3, false));
    assert!(batches > 1, "rows should arrive while input is still read");
    assert!(matches!(end, Some(Ok(()))));
    assert_eq!(
        texts(&document),
        texts(&DiffDocument::parse(input.as_bytes()))
    );
    assert_eq!(document.files.len(), 1);
    assert_eq!(document.files[0].label, "diff --git a/f b/f");
}

#[test]
fn a_read_failure_ends_the_input_with_the_error_after_what_was_read() {
    let (document, _, end) = collect(&trickle("one\ntwo", 64, true));
    assert_eq!(document.rows.len(), 2);
    assert!(matches!(end, Some(Err(_))));
}

#[test]
fn a_dropped_receiver_stops_the_reader() {
    let (sender, receiver) = mpsc::channel();
    drop(receiver);
    let source = Trickle {
        input: b"one\n".repeat(1000),
        position: 0,
        step: 4,
        error_at_end: false,
    };
    // Returns on the first failed send rather than reading to the end.
    read_into(
        source,
        DiffParser::with_change_styles(ChangeStyles::defaults),
        &sender,
    );
}
