use super::*;

fn bold(color: Color) -> Style {
    Style {
        foreground: Some(color),
        bold: true,
        ..Style::default()
    }
}

#[test]
fn sgr_styling_becomes_runs_over_the_plain_text() {
    let text = StyledText::from_ansi("\x1b[1;31mfn main\x1b[m() {");
    assert_eq!(text.text, "fn main() {");
    assert_eq!(
        text.runs,
        [(0, bold(Color::DarkRed)), (7, Style::default())]
    );
}

#[test]
fn every_sgr_colour_form_is_read() {
    let style = |sequence: &str| Style::from_sgr_sequence(sequence);
    assert_eq!(style("\x1b[92m").foreground, Some(Color::Green));
    assert_eq!(
        style("\x1b[38;5;208m").foreground,
        Some(Color::AnsiValue(208))
    );
    assert_eq!(
        style("\x1b[48;2;1;2;3m").background,
        Some(Color::Rgb { r: 1, g: 2, b: 3 })
    );
    assert_eq!(style("\x1b[38:5:9m").foreground, Some(Color::AnsiValue(9)));
    assert_eq!(style("\x1b[1;2;22m"), Style::default());
    assert_eq!(style("\x1b[31;39m"), Style::default());
    assert!(style("\x1b[7m").reverse);
}

#[test]
fn other_escape_sequences_are_dropped_and_unstyled_lines_carry_no_runs() {
    let text = StyledText::from_ansi(
        "\x1b]8;;https://example.invalid\x1b\\link\x1b]8;;\x1b\\ \x1b[Kend\x1b[m",
    );
    assert_eq!(text.text, "link end");
    assert!(text.runs.is_empty());
    assert_eq!(StyledText::from_ansi("plain"), StyledText::plain("plain"));
}

#[test]
fn a_style_change_at_the_same_offset_replaces_the_previous_one() {
    let text = StyledText::from_ansi("\x1b[33m\x1b[m\x1b[32mgreen\x1b[m");
    assert_eq!(text.runs, [(0, Style::foreground(Color::DarkGreen))]);
}

#[test]
fn wrapping_carries_each_segments_style_into_it() {
    let text = StyledText::from_ansi("\x1b[32mgreen words\x1b[m plain tail");
    let wrapped = text.wrap(6);
    assert_eq!(
        wrapped
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        ["green", "words", "plain", "tail"]
    );
    let green = Style::foreground(Color::DarkGreen);
    assert_eq!(wrapped[0].runs, [(0, green)]);
    assert_eq!(wrapped[1].runs, [(0, green)]);
    assert!(wrapped[2].runs.is_empty());
    assert!(wrapped[3].runs.is_empty());
}

#[test]
fn sanitising_moves_runs_past_expanded_tabs() {
    let text = StyledText::from_ansi("\t\x1b[31mred\x1b[m");
    let sanitized = text.sanitized();
    assert_eq!(sanitized.text, "    red");
    assert_eq!(sanitized.style_at(4), Style::foreground(Color::DarkRed));
    assert_eq!(sanitized.style_at(3), Style::default());
}

#[test]
fn truncation_keeps_styles_and_stops_at_the_column_limit() {
    let text = StyledText::from_ansi("ab\x1b[31mcdef\x1b[m");
    let truncated = text.truncate(4);
    assert_eq!(truncated.text, "abcd");
    assert_eq!(truncated.runs, [(2, Style::foreground(Color::DarkRed))]);
    assert_eq!(truncate("界界界", 5), "界界");
}

#[test]
fn painting_resets_between_runs_and_lays_the_highlight_under_each() {
    // Check the actual SGR bytes even when the runner sets NO_COLOR.
    crossterm::style::force_color_output(true);
    let text = StyledText::from_ansi("a\x1b[31mb\x1b[mc");
    let mut output = Vec::new();
    paint(&mut output, &text, Some(Color::DarkGrey)).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(output.matches("\x1b[0m").count(), 3, "{output:?}");
    assert_eq!(output.matches("\x1b[48;5;8m").count(), 3, "{output:?}");
    assert!(output.contains("\x1b[38;5;1m\x1b[48;5;8mb"), "{output:?}");
}
