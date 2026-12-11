//! Text as Git colours it: the SGR styling a line arrives with, kept as runs
//! beside the plain text the parser reads, and the sanitising, wrapping,
//! truncation and painting that carry those runs to the screen.
//!
//! Git colours everything it pages — `grep` matches, `--decorate` refs,
//! `--graph` lanes, `--color-words` changes, moved lines — and for some of
//! those the colour is the only place the information is. The parser reads the
//! plain text; what is drawn keeps the runs.

use anyhow::Result;
use crossterm::queue;
use crossterm::style::{
    Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use std::io::Write;
use std::ops::Range;
use unicode_width::UnicodeWidthChar as _;

const DARK: [Color; 8] = [
    Color::Black,
    Color::DarkRed,
    Color::DarkGreen,
    Color::DarkYellow,
    Color::DarkBlue,
    Color::DarkMagenta,
    Color::DarkCyan,
    Color::Grey,
];
const BRIGHT: [Color; 8] = [
    Color::DarkGrey,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::White,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub(crate) foreground: Option<Color>,
    pub(crate) background: Option<Color>,
    pub(crate) bold: bool,
    pub(crate) dim: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) reverse: bool,
    pub(crate) crossed_out: bool,
}

impl Style {
    pub(crate) fn foreground(color: Color) -> Self {
        Self {
            foreground: Some(color),
            ..Self::default()
        }
    }

    pub(crate) fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// The style a run of SGR sequences leaves behind, such as the escape
    /// `git config --get-color` prints.
    pub(crate) fn from_sgr_sequence(sequence: &str) -> Self {
        StyledText::from_ansi(&format!("{sequence} ")).style_at(0)
    }

    /// Applies one SGR parameter list: the text between `ESC [` and `m`.
    fn apply_sgr(&mut self, parameters: &str) {
        let mut values = parameters
            .split([';', ':'])
            .map(|value| value.parse::<u16>().unwrap_or(0));
        while let Some(value) = values.next() {
            match value {
                0 => *self = Self::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = true,
                7 => self.reverse = true,
                9 => self.crossed_out = true,
                22 => {
                    self.bold = false;
                    self.dim = false;
                }
                23 => self.italic = false,
                24 => self.underline = false,
                27 => self.reverse = false,
                29 => self.crossed_out = false,
                30..=37 => self.foreground = Some(DARK[usize::from(value - 30)]),
                38 => self.foreground = extended_color(&mut values).or(self.foreground),
                39 => self.foreground = None,
                40..=47 => self.background = Some(DARK[usize::from(value - 40)]),
                48 => self.background = extended_color(&mut values).or(self.background),
                49 => self.background = None,
                90..=97 => self.foreground = Some(BRIGHT[usize::from(value - 90)]),
                100..=107 => self.background = Some(BRIGHT[usize::from(value - 100)]),
                _ => {}
            }
        }
    }
}

/// The colour after a `38` or `48`: `5;N` from the 256-colour palette, or
/// `2;R;G;B`.
fn extended_color(values: &mut impl Iterator<Item = u16>) -> Option<Color> {
    let mut component = || values.next().and_then(|value| u8::try_from(value).ok());
    match component()? {
        5 => component().map(Color::AnsiValue),
        2 => Some(Color::Rgb {
            r: component()?,
            g: component()?,
            b: component()?,
        }),
        _ => None,
    }
}

/// Emits `style` over whatever the terminal had; callers reset first.
pub(crate) fn apply_style(output: &mut impl Write, style: Style) -> Result<()> {
    if let Some(color) = style.foreground {
        queue!(output, SetForegroundColor(color))?;
    }
    if let Some(color) = style.background {
        queue!(output, SetBackgroundColor(color))?;
    }
    for (enabled, attribute) in [
        (style.bold, Attribute::Bold),
        (style.dim, Attribute::Dim),
        (style.italic, Attribute::Italic),
        (style.underline, Attribute::Underlined),
        (style.reverse, Attribute::Reverse),
        (style.crossed_out, Attribute::CrossedOut),
    ] {
        if enabled {
            queue!(output, SetAttribute(attribute))?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StyledText {
    pub(crate) text: String,
    /// Where each style starts, as a byte offset into `text`, in order. Text
    /// before the first run, and all of it when there are none, is unstyled.
    pub(crate) runs: Vec<(usize, Style)>,
}

impl StyledText {
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            runs: Vec::new(),
        }
    }

    /// Splits a line into its visible text and the SGR styling over it. Every
    /// other escape sequence — cursor movement, OSC hyperlinks — is dropped.
    pub(crate) fn from_ansi(line: &str) -> Self {
        #[derive(Clone, Copy)]
        enum State {
            Text,
            Escape,
            Csi,
            Osc,
            OscEscape,
        }

        if !line.contains('\u{1b}') {
            return Self::plain(line);
        }
        let mut state = State::Text;
        let mut styled = Self::plain(String::with_capacity(line.len()));
        let mut style = Style::default();
        let mut parameters = String::new();
        for character in line.chars() {
            state = match state {
                State::Text if character == '\u{1b}' => State::Escape,
                State::Text => {
                    styled.text.push(character);
                    State::Text
                }
                State::Escape if character == '[' => {
                    parameters.clear();
                    State::Csi
                }
                State::Escape if character == ']' => State::Osc,
                State::Escape => State::Text,
                State::Csi if ('@'..='~').contains(&character) => {
                    if character == 'm' {
                        style.apply_sgr(&parameters);
                        styled.start_run(style);
                    }
                    State::Text
                }
                State::Csi => {
                    parameters.push(character);
                    State::Csi
                }
                State::Osc if character == '\u{7}' => State::Text,
                State::Osc if character == '\u{1b}' => State::OscEscape,
                State::Osc => State::Osc,
                State::OscEscape if character == '\\' => State::Text,
                State::OscEscape if character == '\u{1b}' => State::OscEscape,
                State::OscEscape => State::Osc,
            };
        }
        if styled.runs.iter().all(|(_, style)| style.is_plain()) {
            styled.runs.clear();
        } else if styled
            .runs
            .last()
            .is_some_and(|(offset, _)| *offset == styled.text.len())
        {
            // A reset at the end of the line styles nothing.
            styled.runs.pop();
        }
        styled
    }

    /// Records that `style` applies from the end of the text so far.
    pub(crate) fn start_run(&mut self, style: Style) {
        let offset = self.text.len();
        if let Some(last) = self.runs.last_mut()
            && last.0 == offset
        {
            last.1 = style;
            if self.runs.len() >= 2 && self.runs[self.runs.len() - 2].1 == style {
                self.runs.pop();
            }
            return;
        }
        let current = self.runs.last().map_or_else(Style::default, |run| run.1);
        if current != style {
            self.runs.push((offset, style));
        }
    }

    pub(crate) fn style_at(&self, offset: usize) -> Style {
        let index = self.runs.partition_point(|(start, _)| *start <= offset);
        index
            .checked_sub(1)
            .map_or_else(Style::default, |index| self.runs[index].1)
    }

    /// Tabs become four spaces and other control characters a visible
    /// `\u{..}`, with the runs moved to match.
    pub(crate) fn sanitized(&self) -> Self {
        if !self.text.chars().any(char::is_control) {
            return self.clone();
        }
        let mut sanitized = Self::plain(String::with_capacity(self.text.len()));
        let mut next_run = 0;
        for (offset, character) in self.text.char_indices() {
            while let Some(&(start, style)) = self.runs.get(next_run)
                && start <= offset
            {
                sanitized.runs.push((sanitized.text.len(), style));
                next_run += 1;
            }
            push_visible(&mut sanitized.text, character);
        }
        sanitized
    }

    fn slice(&self, range: Range<usize>) -> Self {
        let mut runs = Vec::new();
        let initial = self.style_at(range.start);
        if !initial.is_plain() {
            runs.push((0, initial));
        }
        runs.extend(
            self.runs
                .iter()
                .filter(|(start, _)| *start > range.start && *start < range.end)
                .map(|&(start, style)| (start - range.start, style)),
        );
        Self {
            text: self.text[range].to_owned(),
            runs,
        }
    }

    /// Wraps to `width` columns, breaking at whitespace where a line has any.
    pub(crate) fn wrap(&self, width: usize) -> Vec<Self> {
        let text = self.sanitized();
        let characters = text.text.char_indices().collect::<Vec<_>>();
        if characters.is_empty() {
            return vec![Self::default()];
        }
        let byte = |index: usize| characters.get(index).map_or(text.text.len(), |c| c.0);

        let width = width.max(1);
        let mut wrapped = Vec::new();
        let mut start = 0;
        while start < characters.len() {
            let mut end = start;
            let mut columns = 0;
            while end < characters.len() {
                let character_width = characters[end].1.width().unwrap_or(0);
                if end > start && columns + character_width > width {
                    break;
                }
                columns += character_width;
                end += 1;
                if columns >= width {
                    break;
                }
            }
            end = end.max(start + 1);
            if end == characters.len() {
                wrapped.push(text.slice(byte(start)..byte(end)));
                break;
            }

            let break_at = (start..end)
                .rev()
                .find(|index| *index > start && characters[*index].1.is_whitespace());
            if let Some(break_at) = break_at {
                wrapped.push(text.slice(byte(start)..byte(break_at)));
                start = break_at;
                while start < characters.len() && characters[start].1.is_whitespace() {
                    start += 1;
                }
            } else {
                wrapped.push(text.slice(byte(start)..byte(end)));
                start = end;
            }
        }
        wrapped
    }

    /// The longest sanitized prefix that fits in `width` columns.
    pub(crate) fn truncate(&self, width: u16) -> Self {
        let text = self.sanitized();
        let end = fitting_prefix(&text.text, usize::from(width));
        text.slice(0..end)
    }
}

/// Paints `text` in its own styles. `highlight` is the selected row's
/// background, laid under every run; unstyled text on it is drawn white.
pub(crate) fn paint(
    output: &mut impl Write,
    text: &StyledText,
    highlight: Option<Color>,
) -> Result<()> {
    let mut start = 0;
    let mut style = Style::default();
    for &(offset, next) in &text.runs {
        paint_segment(output, &text.text[start..offset], style, highlight)?;
        start = offset;
        style = next;
    }
    paint_segment(output, &text.text[start..], style, highlight)
}

fn paint_segment(
    output: &mut impl Write,
    segment: &str,
    style: Style,
    highlight: Option<Color>,
) -> Result<()> {
    if segment.is_empty() {
        return Ok(());
    }
    queue!(output, SetAttribute(Attribute::Reset))?;
    apply_style(output, style)?;
    if let Some(background) = highlight {
        queue!(output, SetBackgroundColor(background))?;
        if style.foreground.is_none() {
            queue!(output, SetForegroundColor(Color::White))?;
        }
    }
    queue!(output, Print(segment))?;
    Ok(())
}

fn push_visible(text: &mut String, character: char) {
    if character == '\t' {
        text.push_str("    ");
    } else if character.is_control() {
        text.push_str(&format!("\\u{{{:x}}}", u32::from(character)));
    } else {
        text.push(character);
    }
}

pub(crate) fn sanitize_text(text: &str) -> String {
    let mut visible = String::with_capacity(text.len());
    for character in text.chars() {
        push_visible(&mut visible, character);
    }
    visible
}

/// Byte length of the longest prefix of `text` that fits in `width` columns.
fn fitting_prefix(text: &str, width: usize) -> usize {
    let mut columns = 0;
    for (offset, character) in text.char_indices() {
        let character_width = character.width().unwrap_or(0);
        if columns + character_width > width {
            return offset;
        }
        columns += character_width;
    }
    text.len()
}

pub(crate) fn wrap_text(text: &str, width: usize) -> Vec<String> {
    StyledText::plain(text)
        .wrap(width)
        .into_iter()
        .map(|line| line.text)
        .collect()
}

pub(crate) fn truncate(text: &str, width: u16) -> String {
    let text = sanitize_text(text);
    let end = fitting_prefix(&text, usize::from(width));
    text[..end].to_owned()
}

#[cfg(test)]
#[path = "tests/text.rs"]
mod tests;
