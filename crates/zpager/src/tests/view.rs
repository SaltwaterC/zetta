use super::*;
use crate::diff_document::{ChangeStyles, DiffParser};
use std::sync::mpsc::{self, Sender};

#[derive(Default)]
struct RecordingOutput {
    writes: Vec<Vec<u8>>,
    flushes: usize,
    fail_flush: bool,
}

impl Write for RecordingOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes.push(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        if self.fail_flush {
            Err(io::Error::other("simulated output failure"))
        } else {
            Ok(())
        }
    }
}

fn options(color: bool) -> ViewOptions {
    // Let ViewOptions alone control colour even when the test runner sets NO_COLOR.
    crossterm::style::force_color_output(true);
    ViewOptions {
        color,
        columns: 20,
        width: None,
    }
}

fn diff_input(lines: usize) -> String {
    // Git never writes a hunk without a change; one that has none is read as
    // a word diff.
    let mut input =
        format!("diff --git a/file b/file\n@@ -1,{lines} +1,{lines} @@\n-old 0\n+line 0\n");
    for index in 1..lines {
        input.push_str(&format!(" line {index}\n"));
    }
    input
}

fn state(color: bool) -> ViewState {
    state_for(&diff_input(40), color)
}

/// A view of the whole of `input`, read to its end.
fn state_for(input: &str, color: bool) -> ViewState {
    let mut state = ViewState::new(options(color));
    state.document = DiffDocument::parse(input.as_bytes());
    state.reading = false;
    state
}

fn assert_synchronized_frame(frame: &[u8]) {
    let text = std::str::from_utf8(frame).unwrap();
    assert!(text.starts_with("\x1b[?2026h"));
    assert!(text.ends_with("\x1b[?2026l"));
    assert_eq!(text.matches("\x1b[?2026h").count(), 1);
    assert_eq!(text.matches("\x1b[?2026l").count(), 1);
    assert!(text.contains("\x1b[2J"));
    assert!(text.contains("zpager"));
    assert!(text.contains("line 0"));
    assert!(
        text.contains("\x1b[24;1H"),
        "frame must include the status row"
    );
}

#[test]
fn complete_repaints_are_buffered_and_synchronized_in_both_layouts() {
    for color in [false, true] {
        for width in [40, 120] {
            let mut state = state(color);
            let mut output = RecordingOutput::default();
            state.draw(&mut output, width, 24).unwrap();
            assert_eq!(output.writes.len(), 1, "frame must be assembled first");
            assert_eq!(output.flushes, 1);
            assert_synchronized_frame(&output.writes[0]);
        }
    }
}

#[test]
fn idle_polls_and_navigation_at_the_boundary_emit_no_output() {
    let mut state = state(true);
    let mut output = RecordingOutput::default();
    state.draw(&mut output, 120, 24).unwrap();
    for _ in 0..8 {
        // This is also the result of Up/Home while already on the first row.
        state.cursor = state.cursor.saturating_sub(1);
        state.draw(&mut output, 120, 24).unwrap();
    }
    assert_eq!(output.writes.len(), 1);
    assert_eq!(output.flushes, 1);
}

#[test]
fn cursor_scroll_and_each_resize_dimension_trigger_a_repaint() {
    let mut state = state(true);
    let mut output = RecordingOutput::default();
    state.draw(&mut output, 120, 24).unwrap();
    state.cursor = 1;
    state.draw(&mut output, 120, 24).unwrap();
    assert_eq!(output.writes.len(), 2);
    assert_ne!(output.writes[0], output.writes[1]);

    state.cursor = 30;
    state.draw(&mut output, 120, 24).unwrap();
    assert!(state.scroll > 0);
    assert_eq!(output.writes.len(), 3);
    // Scrolling up while keeping the same cursor visible changes only scroll.
    state.scroll -= 1;
    state.draw(&mut output, 120, 25).unwrap();
    let scroll = state.scroll;
    state.scroll += 1;
    state.draw(&mut output, 120, 25).unwrap();
    assert_eq!(state.scroll, scroll + 1);
    assert_eq!(output.writes.len(), 5);

    state.draw(&mut output, 40, 25).unwrap();
    assert_eq!(output.writes.len(), 6);
    assert_eq!(state.geometry.unwrap().mode, LayoutMode::Stacked);
    state.draw(&mut output, 40, 10).unwrap();
    assert_eq!(output.writes.len(), 7);
    state.draw(&mut output, 40, 10).unwrap();
    assert_eq!(output.writes.len(), 7);
}

#[test]
fn failed_output_does_not_mark_the_view_as_drawn() {
    let mut state = state(true);
    let mut output = RecordingOutput {
        fail_flush: true,
        ..RecordingOutput::default()
    };
    assert!(state.draw(&mut output, 120, 24).is_err());
    assert!(state.drawn_view.is_none());
    output.fail_flush = false;
    state.draw(&mut output, 120, 24).unwrap();
    assert_eq!(output.writes.len(), 2);
    assert_eq!(output.writes[0], output.writes[1]);
    state.draw(&mut output, 120, 24).unwrap();
    assert_eq!(output.writes.len(), 2);
}

fn blame_input() -> String {
    (1..=40)
        .map(|line| {
            format!("7721f86b (SaltwaterC 2026-09-30 22:22:29 +0100 {line:>3}) line {line}\n")
        })
        .collect()
}

fn frame_text(state: &mut ViewState, width: u16, height: u16) -> String {
    let mut output = RecordingOutput::default();
    state.draw(&mut output, width, height).unwrap();
    String::from_utf8(output.writes.concat()).unwrap()
}

#[test]
fn text_that_is_not_a_patch_has_no_column_headers_or_file_navigation() {
    for color in [false, true] {
        // 120 columns lays out side by side, 40 stacks.
        for width in [40, 120] {
            let mut state = state_for(&blame_input(), color);
            let frame = frame_text(&mut state, width, 24);
            for absent in ["OLD", "NEW", "STACKED", "│", "files", "no file", "n/p file"] {
                assert!(
                    !frame.contains(absent),
                    "{absent:?} drawn for plain text (color {color}, width {width})"
                );
            }
            // The header row is given back: the first line sits right under
            // the title, and the body spans every row but those two.
            assert!(frame.contains("\x1b[2;1H\x1b[2K"));
            assert!(frame.contains("rows 1-22 of "));
        }
    }
}

#[test]
fn a_patch_keeps_its_column_headers_and_file_navigation() {
    for (width, header) in [(40, "STACKED"), (120, "NEW")] {
        let mut state = state(true);
        let frame = frame_text(&mut state, width, 24);
        assert!(
            frame.contains(header),
            "{header:?} missing at width {width}"
        );
        assert!(frame.contains("zpager · file 1/1"));
        // 40 columns truncates the status line inside the file label.
        if width == 120 {
            assert!(frame.contains("rows 1-21 of"));
            assert!(frame.contains("n/p file"));
        }
    }
}

#[test]
fn paging_plain_text_moves_by_the_taller_body() {
    let mut state = state_for(&blame_input(), false);
    state
        .draw(&mut RecordingOutput::default(), 120, 24)
        .unwrap();
    assert_eq!(state.viewport_rows(24), 22);
    state.cursor = 22;
    state.keep_cursor_visible(state.viewport_rows(24));
    assert_eq!(state.scroll, 1);
}

/// Sends `input` as the reader thread would: one batch per line, then the end.
fn send_lines(sender: &Sender<Input>, input: &str) {
    let mut parser = DiffParser::with_change_styles(ChangeStyles::defaults);
    for line in input.lines() {
        parser.push_line(line);
        sender.send(Input::Rows(parser.take())).unwrap();
    }
    parser.finish();
    sender.send(Input::Rows(parser.take())).unwrap();
}

#[test]
fn output_that_fits_above_the_prompt_is_printed_inline() {
    let (sender, receiver) = mpsc::channel();
    send_lines(&sender, "* main\n  testing\n");
    sender.send(Input::End(Ok(()))).unwrap();

    let mut state = ViewState::new(options(true));
    assert!(!state.outgrows_one_screen(&receiver, || (80, 24)).unwrap());
    let mut output = Vec::new();
    state.print_inline(&mut output, 80).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("* main"));
    assert!(output.contains("  testing"));
    assert!(!output.contains("\x1b[?1049h"), "no alternate screen");
    assert!(!output.contains("zpager"), "no title or status");
    assert!(
        !output.contains("main   "),
        "no padding into the scrollback"
    );
    assert_eq!(output.matches('\n').count(), 2);
}

#[test]
fn a_short_diff_is_printed_inline_side_by_side() {
    let (sender, receiver) = mpsc::channel();
    send_lines(&sender, "diff --git a/f b/f\n@@ -1 +1 @@\n-old\n+new\n");
    sender.send(Input::End(Ok(()))).unwrap();

    let mut state = ViewState::new(options(false));
    assert!(!state.outgrows_one_screen(&receiver, || (120, 24)).unwrap());
    let mut output = Vec::new();
    state.print_inline(&mut output, 120).unwrap();
    let output = String::from_utf8(output).unwrap();
    let changed = output.lines().nth(2).unwrap();
    assert!(changed.contains("1 old"), "{changed:?}");
    assert!(changed.contains("│"), "{changed:?}");
    assert!(changed.contains("1 new"), "{changed:?}");
}

#[test]
fn output_longer_than_the_screen_takes_it_over_without_waiting_for_the_end() {
    let (sender, receiver) = mpsc::channel();
    send_lines(&sender, &blame_input());
    // No end is sent: Git is still writing.
    let mut state = ViewState::new(options(true));
    assert!(state.outgrows_one_screen(&receiver, || (120, 24)).unwrap());
    assert!(state.reading);
    assert!(state.rows.len() >= 24);
    assert!(
        state.rows.len() < 40,
        "should not have read past one screen"
    );
}

#[test]
fn a_read_error_before_the_screen_is_reported() {
    let (sender, receiver) = mpsc::channel();
    sender
        .send(Input::End(Err(io::Error::other("broken pipe"))))
        .unwrap();
    let mut state = ViewState::new(options(true));
    let error = state
        .outgrows_one_screen(&receiver, || (80, 24))
        .unwrap_err();
    assert!(format!("{error:#}").contains("broken pipe"));
}

#[test]
fn rows_streamed_in_lay_out_as_if_they_had_all_been_there() {
    let input = format!("{}{}", diff_input(30), blame_input());
    for width in [40, 120] {
        let (sender, receiver) = mpsc::channel();
        let mut streamed = ViewState::new(options(true));
        let mut output = RecordingOutput::default();
        send_lines(&sender, &input);
        sender.send(Input::End(Ok(()))).unwrap();
        // One batch per line and at most 32 taken per turn: drawing between
        // turns lays each group of rows out on its own.
        let mut turns = 0;
        while streamed.reading {
            streamed.receive(&receiver).unwrap();
            streamed.draw(&mut output, width, 24).unwrap();
            turns += 1;
        }
        assert!(turns > 2);

        let mut whole = state_for(&input, true);
        whole
            .draw(&mut RecordingOutput::default(), width, 24)
            .unwrap();
        assert_eq!(
            format!("{:?}", streamed.rows),
            format!("{:?}", whole.rows),
            "width {width}"
        );
        assert_eq!(streamed.files.len(), whole.files.len());
    }
}

#[test]
fn the_status_marks_a_row_count_that_is_still_growing() {
    let (sender, receiver) = mpsc::channel();
    send_lines(&sender, &blame_input());
    let mut state = ViewState::new(options(false));
    state.receive(&receiver).unwrap();
    state.receive(&receiver).unwrap();
    let frame = frame_text(&mut state, 120, 24);
    assert!(frame.contains("rows 1-22 of 40+ "), "{frame}");

    sender.send(Input::End(Ok(()))).unwrap();
    state.receive(&receiver).unwrap();
    assert!(!state.reading);
    let frame = frame_text(&mut state, 120, 24);
    assert!(frame.contains("rows 1-22 of 40 "), "{frame}");
}

#[test]
fn column_headers_appear_once_the_first_diff_arrives() {
    let (sender, receiver) = mpsc::channel();
    let mut state = ViewState::new(options(true));
    send_lines(&sender, "commit 2f95cbe\n\n    Subject\n");
    state.receive(&receiver).unwrap();
    assert!(!frame_text(&mut state, 120, 24).contains("NEW"));
    send_lines(&sender, "diff --git a/f b/f\n@@ -1 +1 @@\n-a\n+b\n");
    state.receive(&receiver).unwrap();
    assert!(frame_text(&mut state, 120, 24).contains("NEW"));
}

#[test]
fn plain_text_is_drawn_in_gits_colours_and_without_any_under_no_color() {
    // The first row is the selected one; the second is drawn as Git drew it.
    let input = "first\n\x1b[33m2f95cbe\x1b[m \x1b[1;31mfn main\x1b[m\n";
    let mut colored = state_for(input, true);
    let frame = frame_text(&mut colored, 120, 24);
    assert!(frame.contains("\x1b[38;5;3m2f95cbe"), "{frame:?}");
    assert!(frame.contains("\x1b[38;5;1m\x1b[1mfn main"), "{frame:?}");

    let mut plain = state_for(input, false);
    let frame = frame_text(&mut plain, 120, 24);
    assert!(frame.contains("2f95cbe fn main"), "{frame:?}");
    assert!(!frame.contains("38;5;3m"), "{frame:?}");
}

#[test]
fn a_moved_line_is_drawn_in_gits_moved_colour_not_as_an_ordinary_change() {
    let input = "diff --git a/f b/f\n@@ -1 +1 @@\n\x1b[1;35m-a\x1b[m\n\x1b[1;36m+a\x1b[m\n";
    let mut state = state_for(input, true);
    // Put the cursor elsewhere so the moved row is drawn unselected.
    state.cursor = 0;
    let frame = frame_text(&mut state, 120, 24);
    let dark_green_background = "\x1b[48;5;2m";
    let dark_red_background = "\x1b[48;5;1m";
    assert!(!frame.contains(dark_green_background), "{frame:?}");
    assert!(!frame.contains(dark_red_background), "{frame:?}");
    assert!(frame.contains("\x1b[38;5;6m\x1b[1m"), "{frame:?}");
    assert!(frame.contains("\x1b[38;5;5m\x1b[1m"), "{frame:?}");
}
