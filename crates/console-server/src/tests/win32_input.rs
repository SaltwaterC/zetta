use super::*;

fn asked(output: &[u8]) -> Option<bool> {
    ModeScanner::default().scan(output)
}

#[test]
fn requests_are_found_alone_in_lists_and_after_bulk_output() {
    assert_eq!(asked(b"\x1b[?9001h"), Some(true));
    assert_eq!(asked(b"\x1b[?9001l"), Some(false));
    assert_eq!(asked(b"\x1b[?1004;9001h"), Some(true));
    assert_eq!(asked(b"\x1b[?9001;1004h"), Some(true));
    assert_eq!(asked(b"\x1b[?9001h text \x1b[?9001l"), Some(false));
    let mut bulk = b"what? ".repeat(1000);
    bulk.extend_from_slice(b"\x1b[?9001h");
    assert_eq!(asked(&bulk), Some(true));
}

#[test]
fn other_modes_queries_and_plain_text_are_not_requests() {
    for output in [
        &b"\x1b[?2004h"[..],
        b"\x1b[?90010h",
        b"\x1b[9001h",
        b"?9001h",
        b"\x1b[?9001$p",
        b"\x1b[?9001;1$y",
        b"",
    ] {
        assert_eq!(asked(output), None, "{output:?}");
    }
}

#[test]
fn a_request_split_anywhere_across_writes_is_found_once() {
    let output = b"x\x1b[?1004;9001hy";
    for split in 0..=output.len() {
        let mut scanner = ModeScanner::default();
        let (first, second) = output.split_at(split);
        let found = [scanner.scan(first), scanner.scan(second)];
        assert_eq!(
            found.iter().flatten().collect::<Vec<_>>(),
            [&true],
            "split at {split}"
        );
    }
    // Writes long enough to be prefiltered, split inside the request.
    let mut bulk = b"\x1b[?25l drawing".repeat(100);
    let start = bulk.len();
    bulk.extend_from_slice(b"\x1b[?9001h");
    let end = bulk.len();
    bulk.extend(b"\x1b[?25h more".repeat(100));
    for split in start - 1..=end + 1 {
        let mut scanner = ModeScanner::default();
        let (first, second) = bulk.split_at(split);
        let found = [scanner.scan(first), scanner.scan(second)];
        assert_eq!(
            found.iter().flatten().collect::<Vec<_>>(),
            [&true],
            "bulk split at {split}"
        );
    }
    let mut scanner = ModeScanner::default();
    let found: Vec<bool> = output
        .iter()
        .filter_map(|byte| scanner.scan(&[*byte]))
        .collect();
    assert_eq!(found, [true]);
}

#[test]
fn a_request_ends_with_the_client_that_made_it() {
    let mut request = Win32InputRequest::default();
    assert_eq!(request.observe(b"\x1b[?9001h", 7), Some(true));
    assert!(!request.disconnected(8));
    assert!(request.standing());
    assert!(request.disconnected(7));
    assert!(!request.standing());
    request.observe(b"\x1b[?9001h", 7);
    assert_eq!(request.observe(b"\x1b[?9001l", 8), Some(false));
    assert!(!request.standing());
}

#[test]
fn mode_digits_are_found_at_every_offset() {
    for length in [0, 3, 4, 1023, 1027, 1028, 3000] {
        let blank = vec![b'x'; length];
        assert!(!has_mode_digits(&blank));
        for at in 0..(length + 1).saturating_sub(4) {
            let mut bytes = blank.clone();
            bytes[at..at + 4].copy_from_slice(b"9001");
            assert!(has_mode_digits(&bytes), "at {at} of {length}");
        }
    }
}
