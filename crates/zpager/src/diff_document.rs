//! The rows zpager shows, parsed one line at a time from whatever Git pages.
//!
//! Git sends its pager far more than unified diffs: `blame`, `log`, `grep`,
//! `branch`, word diffs, combined diffs of merges, diffs inside `--graph` lanes.
//! A line that pairs an old side with a new one becomes a [`DiffRow::Sides`];
//! everything else is a [`DiffRow::Full`] line, drawn in Git's own colours
//! unless it is part of a diff's structure. [`DiffParser`] holds back no more
//! than the hunk it is in, so rows reach the screen while Git is still writing.

use crate::hunk::{Emit, Hunk, Step};
use crate::text::{Style, StyledText};
use anyhow::Result;
use crossterm::queue;
use crossterm::style::{Attribute, Color, SetAttribute, SetForegroundColor};
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    File,
    Hunk,
    Added,
    Removed,
    Metadata,
    Context,
}

#[derive(Clone, Debug)]
pub(crate) struct DiffLine {
    /// Only a `Context` line keeps the source's styling; zpager draws the
    /// structural kinds in its own.
    pub(crate) text: StyledText,
    pub(crate) kind: LineKind,
}

#[derive(Clone, Debug)]
pub(crate) struct SideBySideLine {
    pub(crate) number: usize,
    pub(crate) text: String,
    pub(crate) kind: LineKind,
    /// Git's style for a line `--color-moved` marked as moved, which is drawn
    /// in place of zpager's added/removed colours so the move stays visible.
    pub(crate) moved: Option<Style>,
}

#[derive(Clone, Debug)]
pub(crate) enum DiffRow {
    Full(DiffLine),
    Sides {
        old: Option<SideBySideLine>,
        new: Option<SideBySideLine>,
    },
}

impl DiffRow {
    /// Columns the stacked layout needs for this row's line number: one
    /// number, or `old/new` for a context line whose numbers differ.
    fn stacked_number_width(&self) -> Option<usize> {
        let Self::Sides { old, new } = self else {
            return None;
        };
        Some(match (old, new) {
            (Some(old), Some(new))
                if old.kind == LineKind::Context
                    && new.kind == LineKind::Context
                    && old.text == new.text =>
            {
                if old.number == new.number {
                    digits(old.number)
                } else {
                    digits(old.number) + digits(new.number) + 1
                }
            }
            (Some(old), Some(new)) => digits(old.number).max(digits(new.number)),
            (Some(line), None) | (None, Some(line)) => digits(line.number),
            (None, None) => return None,
        })
    }
}

fn digits(number: usize) -> usize {
    number
        .checked_ilog10()
        .map_or(1, |digits| digits as usize + 1)
}

#[derive(Clone, Debug)]
pub(crate) struct FileStart {
    pub(crate) row: usize,
    pub(crate) label: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DiffDocument {
    pub(crate) rows: Vec<DiffRow>,
    pub(crate) files: Vec<FileStart>,
    side_rows: bool,
    number_width: usize,
}

impl DiffDocument {
    #[cfg(test)]
    pub(crate) fn parse(input: &[u8]) -> Self {
        let mut parser = DiffParser::with_change_styles(ChangeStyles::defaults);
        for line in String::from_utf8_lossy(input).split_terminator('\n') {
            parser.push_line(line);
        }
        parser.finish();
        parser.take()
    }

    /// Whether any row pairs an old line with a new one, which is what the
    /// OLD/NEW column headers label. Text that is not a patch — `git blame`,
    /// `git log` without `-p` — has none, so it has no columns to head.
    pub(crate) fn has_side_rows(&self) -> bool {
        self.side_rows
    }

    pub(crate) fn stacked_number_width(&self) -> usize {
        self.number_width.max(1)
    }

    /// Appends rows parsed after these, whose file starts count from zero.
    pub(crate) fn append(&mut self, batch: Self) {
        let offset = self.rows.len();
        self.files
            .extend(batch.files.into_iter().map(|file| FileStart {
                row: file.row + offset,
                label: file.label,
            }));
        self.rows.extend(batch.rows);
        self.side_rows |= batch.side_rows;
        self.number_width = self.number_width.max(batch.number_width);
    }

    pub(crate) fn push_row(&mut self, row: DiffRow) {
        if let Some(width) = row.stacked_number_width() {
            self.side_rows = true;
            self.number_width = self.number_width.max(width);
        }
        self.rows.push(row);
    }

    pub(crate) fn push_full(&mut self, line: SourceLine, kind: LineKind) {
        let mut text = line.styled;
        if kind != LineKind::Context {
            text.runs.clear();
        }
        self.push_row(DiffRow::Full(DiffLine { text, kind }));
    }
}

/// One input line: its text and styling whole, and how much of it is a
/// `git log --graph` lane prefix the parser reads past.
#[derive(Clone, Debug)]
pub(crate) struct SourceLine {
    pub(crate) styled: StyledText,
    pub(crate) prefix: usize,
}

impl SourceLine {
    /// The line as a diff reads it: without any graph lanes in front.
    pub(crate) fn body(&self) -> &str {
        &self.styled.text[self.prefix..]
    }
}

/// The styles Git paints an ordinary removed and added line with. A changed
/// line in any other style is one `--color-moved` marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChangeStyles {
    pub(crate) old: Style,
    pub(crate) new: Style,
}

impl ChangeStyles {
    /// Git's own defaults, `color.diff.old = red` and `color.diff.new = green`.
    pub(crate) fn defaults() -> Self {
        Self {
            old: Style::foreground(Color::DarkRed),
            new: Style::foreground(Color::DarkGreen),
        }
    }

    /// What `git config` says those colours are where zpager runs, so a
    /// configured colour is not mistaken for a move. Git is asked only once a
    /// coloured change line arrives, and its defaults stand in if it cannot
    /// answer.
    fn from_git() -> Self {
        let defaults = Self::defaults();
        Self {
            old: git_color("color.diff.old", "red").unwrap_or(defaults.old),
            new: git_color("color.diff.new", "green").unwrap_or(defaults.new),
        }
    }
}

fn git_color(key: &str, default: &str) -> Option<Style> {
    let output = Command::new("git")
        .args(["config", "--get-color", key, default])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| Style::from_sgr_sequence(&String::from_utf8_lossy(&output.stdout)))
}

/// [`ChangeStyles`], resolved the first time a moved line could be told apart.
pub(crate) struct ChangeStyleCache {
    styles: Option<ChangeStyles>,
    resolve: fn() -> ChangeStyles,
}

impl ChangeStyleCache {
    /// Git's style for a changed line it drew as moved, or `None` for an
    /// ordinary change (or an uncoloured one).
    pub(crate) fn moved(&mut self, line: &SourceLine, kind: LineKind) -> Option<Style> {
        if line.styled.runs.is_empty() {
            return None;
        }
        let style = line.styled.style_at(line.prefix);
        if style.is_plain() {
            return None;
        }
        let styles = *self.styles.get_or_insert_with(self.resolve);
        let ordinary = if kind == LineKind::Removed {
            styles.old
        } else {
            styles.new
        };
        (style != ordinary).then_some(style)
    }
}

pub(crate) struct DiffParser {
    output: DiffDocument,
    git_format: bool,
    /// Bytes of `git log --graph` lanes in front of the current commit's diff.
    graph_prefix: usize,
    /// A non-Git `--- ` line, which is a file header only if `+++ ` follows.
    held_file_header: Option<SourceLine>,
    hunk: Option<Hunk>,
    change_styles: ChangeStyleCache,
}

impl DiffParser {
    pub(crate) fn new() -> Self {
        Self::with_change_styles(ChangeStyles::from_git)
    }

    pub(crate) fn with_change_styles(resolve: fn() -> ChangeStyles) -> Self {
        Self {
            output: DiffDocument::default(),
            git_format: false,
            graph_prefix: 0,
            held_file_header: None,
            hunk: None,
            change_styles: ChangeStyleCache {
                styles: None,
                resolve,
            },
        }
    }

    /// Takes the rows parsed since the last call.
    pub(crate) fn take(&mut self) -> DiffDocument {
        std::mem::take(&mut self.output)
    }

    pub(crate) fn push_line(&mut self, line: &str) {
        let styled = StyledText::from_ansi(line.strip_suffix('\r').unwrap_or(line));
        if let Some(prefix) = graph_diff_prefix(&styled.text) {
            self.graph_prefix = prefix;
        }
        let prefix = graph_prefix_of(&styled.text, self.graph_prefix);
        self.process(SourceLine { styled, prefix });
    }

    /// Flushes whatever the end of the input leaves held back.
    pub(crate) fn finish(&mut self) {
        if let Some(held) = self.held_file_header.take() {
            self.push_outside_hunk(held);
        }
        if let Some(hunk) = self.hunk.take() {
            hunk.finish(&mut self.emit());
        }
    }

    fn emit(&mut self) -> Emit<'_> {
        Emit {
            document: &mut self.output,
            change_styles: &mut self.change_styles,
            git_format: self.git_format,
        }
    }

    fn process(&mut self, line: SourceLine) {
        if let Some(held) = self.held_file_header.take() {
            if line.body().starts_with("+++ ") {
                self.push_file_header(held);
            } else {
                self.push_outside_hunk(held);
            }
        }
        let Some(mut hunk) = self.hunk.take() else {
            return self.start_line(line);
        };
        match hunk.push(line, &mut self.emit()) {
            Step::Consumed => self.hunk = Some(hunk),
            Step::Complete => {}
            Step::Rejected(line) => {
                hunk.finish(&mut self.emit());
                self.start_line(line);
            }
        }
    }

    /// A line outside any hunk: a file header, the start of a hunk, or text.
    fn start_line(&mut self, line: SourceLine) {
        let body = line.body();
        if is_diff_header(body) {
            self.git_format = true;
            self.push_file_header(line);
        } else if !self.git_format && body.starts_with("--- ") {
            self.held_file_header = Some(line);
        } else if body.starts_with("@@") {
            self.hunk = Some(Hunk::start(body));
            self.output.push_full(line, LineKind::Hunk);
        } else {
            self.push_outside_hunk(line);
        }
    }

    fn push_file_header(&mut self, line: SourceLine) {
        self.output.files.push(FileStart {
            row: self.output.rows.len(),
            label: line.body().to_owned(),
        });
        self.output.push_full(line, LineKind::File);
    }

    fn push_outside_hunk(&mut self, line: SourceLine) {
        let kind = classify_outside_hunk(line.body());
        self.output.push_full(line, kind);
    }
}

/// `diff --git`, `diff --cc`, `diff --combined`, or GNU `diff -ru`: `diff `
/// followed by an option, which plain prose starting with "diff " is not.
pub(crate) fn is_diff_header(text: &str) -> bool {
    text.strip_prefix("diff ")
        .is_some_and(|rest| rest.starts_with('-'))
}

/// Starts a hunk, or ends one; the parser checks it before a hunk's own rules.
pub(crate) fn ends_hunk(text: &str) -> bool {
    is_diff_header(text) || text.starts_with("@@")
}

const GRAPH_CHARACTERS: [char; 7] = ['|', '/', '\\', '*', '_', '.', ' '];

/// The byte length of the `git log --graph` lanes in front of a diff header,
/// such as the `| ` of `| diff --git a/f b/f`.
fn graph_diff_prefix(text: &str) -> Option<usize> {
    let lanes = text.len() - text.trim_start_matches(GRAPH_CHARACTERS).len();
    let prefix = &text[..lanes];
    (lanes > 0
        && prefix.ends_with(' ')
        && prefix.contains(['|', '*', '/', '\\'])
        && is_diff_header(&text[lanes..]))
    .then_some(lanes)
}

/// How much of `text` is graph lanes, given the commit's lane width: the
/// whole width when that much of the line is lanes, all of a shorter line
/// that is nothing but lanes, and none of anything else.
fn graph_prefix_of(text: &str, lanes: usize) -> usize {
    if lanes == 0 {
        return 0;
    }
    let candidate = text.get(..lanes).unwrap_or(text);
    if candidate
        .chars()
        .all(|character| GRAPH_CHARACTERS.contains(&character))
    {
        candidate.len()
    } else {
        0
    }
}

/// A line outside any hunk. A leading `+` or `-` there is not a change:
/// `range-diff`'s `-:  -------`, a mail signature's `-- `.
fn classify_outside_hunk(text: &str) -> LineKind {
    const METADATA: [&str; 11] = [
        "--- ",
        "+++ ",
        "index ",
        "new file mode ",
        "deleted file mode ",
        "similarity index ",
        "rename from ",
        "rename to ",
        "old mode ",
        "new mode ",
        "\\ No newline",
    ];
    if METADATA.iter().any(|prefix| text.starts_with(prefix)) {
        LineKind::Metadata
    } else {
        LineKind::Context
    }
}

/// A line inside a hunk whose header could not be read, where `+` and `-`
/// still mark changes.
pub(crate) fn classify_unparsed_hunk_line(text: &str) -> LineKind {
    if text.starts_with('+') && !text.starts_with("+++") {
        LineKind::Added
    } else if text.starts_with('-') && !text.starts_with("---") {
        LineKind::Removed
    } else {
        classify_outside_hunk(text)
    }
}

pub(crate) fn set_line_style(output: &mut impl Write, kind: LineKind) -> Result<()> {
    match kind {
        LineKind::File => queue!(
            output,
            SetForegroundColor(Color::Cyan),
            SetAttribute(Attribute::Bold)
        )?,
        LineKind::Hunk => queue!(
            output,
            SetForegroundColor(Color::Magenta),
            SetAttribute(Attribute::Bold)
        )?,
        LineKind::Added => queue!(output, SetForegroundColor(Color::Green))?,
        LineKind::Removed => queue!(output, SetForegroundColor(Color::Red))?,
        LineKind::Metadata => queue!(output, SetForegroundColor(Color::DarkGrey))?,
        LineKind::Context => {}
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/diff_document.rs"]
mod tests;
