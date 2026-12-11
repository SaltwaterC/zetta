//! The lines after an `@@` header, and which of Git's hunk formats they are.
//!
//! Nothing in Git's output says which format a hunk is in, so the body
//! decides:
//!
//! - **Unified**: every line starts with ` `, `-`, `+` or `\`, and the header's
//!   line counts run out exactly. These pair into side-by-side rows.
//! - **Word diff** (`--word-diff`, `--color-words`): lines carry no prefix, so
//!   one that cannot be a unified line gives it away — and so does a hunk that
//!   "completes" with no change in it, which a unified hunk never does. The
//!   change is inline (`[-old-]{+new+}`) or only in Git's colours, so these are
//!   drawn full width as Git coloured them.
//! - **Combined** (`diff --cc`, merges and merge conflicts): one prefix column
//!   per parent under an `@@@` header. Drawn full width, coloured by whether
//!   the line is in the merge result.
//!
//! A unified hunk is held until it is told apart from a word diff that merely
//! starts like one; nothing else is held.

use crate::diff_document::{
    ChangeStyleCache, DiffDocument, DiffRow, LineKind, SideBySideLine, SourceLine,
    classify_unparsed_hunk_line, ends_hunk,
};
use crate::text::Style;
use crossterm::style::Color;

/// Where a hunk's rows go.
pub(crate) struct Emit<'a> {
    pub(crate) document: &'a mut DiffDocument,
    pub(crate) change_styles: &'a mut ChangeStyleCache,
    pub(crate) git_format: bool,
}

pub(crate) enum Step {
    /// The line belongs to the hunk, which continues.
    Consumed,
    /// The line was the hunk's last.
    Complete,
    /// The line is not part of the hunk, which has ended before it.
    Rejected(SourceLine),
}

pub(crate) enum Hunk {
    Unified(UnifiedHunk),
    Combined(CombinedHunk),
    WordDiff,
    /// A header zpager cannot read: lines run to the next header.
    Unparsed,
}

impl Hunk {
    pub(crate) fn start(header: &str) -> Self {
        let markers = header.bytes().take_while(|byte| *byte == b'@').count();
        let hunk = if markers == 2 {
            parse_unified_ranges(header).map(Self::Unified)
        } else {
            parse_combined_ranges(header, markers).map(Self::Combined)
        };
        hunk.unwrap_or(Self::Unparsed)
    }

    pub(crate) fn push(&mut self, line: SourceLine, emit: &mut Emit<'_>) -> Step {
        if ends_hunk(line.body()) {
            return Step::Rejected(line);
        }
        match self {
            Self::Unified(hunk) => {
                let body = line.body();
                if hunk.complete() {
                    // Held one line past its counts: a porcelain word diff's
                    // counts can run out on the token before its `~` line,
                    // and a `\ No newline` marker still belongs to the hunk.
                    if body.starts_with('\\') {
                        hunk.lines.push(line);
                        return Step::Consumed;
                    }
                    if body != "~" {
                        return Step::Rejected(line);
                    }
                } else if hunk.accepts(body) {
                    hunk.lines.push(line);
                    return Step::Consumed;
                }
                // A line no unified hunk has: this was a word diff all along.
                self.become_word_diff(line, emit);
                Step::Consumed
            }
            Self::Combined(hunk) => hunk.push(line, emit),
            Self::WordDiff => {
                emit.document.push_row(word_diff_row(line));
                Step::Consumed
            }
            Self::Unparsed => {
                if !emit.git_format && line.body().starts_with("--- ") {
                    return Step::Rejected(line);
                }
                let kind = classify_unparsed_hunk_line(line.body());
                emit.document.push_full(line, kind);
                Step::Consumed
            }
        }
    }

    fn become_word_diff(&mut self, line: SourceLine, emit: &mut Emit<'_>) {
        if let Self::Unified(hunk) = std::mem::replace(self, Self::WordDiff) {
            hunk.emit_word_diff(emit);
        }
        emit.document.push_row(word_diff_row(line));
    }

    /// Emits what is held when the hunk ends early: at the next header, or at
    /// the end of the input.
    pub(crate) fn finish(self, emit: &mut Emit<'_>) {
        if let Self::Unified(hunk) = self {
            hunk.finish(emit);
        }
    }
}

pub(crate) struct UnifiedHunk {
    old_start: usize,
    old_remaining: usize,
    new_start: usize,
    new_remaining: usize,
    lines: Vec<SourceLine>,
    changes: bool,
}

impl UnifiedHunk {
    /// Counts `text` against the header if it can be a unified line here.
    fn accepts(&mut self, text: &str) -> bool {
        match text.as_bytes().first() {
            // An empty line is a blank context line with its space trimmed,
            // as `diff.suppressBlankEmpty` writes it.
            None | Some(b' ') if self.old_remaining > 0 && self.new_remaining > 0 => {
                self.old_remaining -= 1;
                self.new_remaining -= 1;
            }
            Some(b'-') if self.old_remaining > 0 => {
                self.old_remaining -= 1;
                self.changes = true;
            }
            Some(b'+') if self.new_remaining > 0 => {
                self.new_remaining -= 1;
                self.changes = true;
            }
            Some(b'\\') => {}
            _ => return false,
        }
        true
    }

    fn complete(&self) -> bool {
        self.old_remaining == 0 && self.new_remaining == 0
    }

    /// A hunk with no change in it is a word diff whose every line happened
    /// to start with a space; one cut short is still unified.
    fn finish(self, emit: &mut Emit<'_>) {
        if self.changes {
            self.emit_unified(emit);
        } else {
            self.emit_word_diff(emit);
        }
    }

    fn emit_word_diff(self, emit: &mut Emit<'_>) {
        for line in self.lines {
            emit.document.push_row(word_diff_row(line));
        }
    }

    fn emit_unified(self, emit: &mut Emit<'_>) {
        let mut old_number = self.old_start;
        let mut new_number = self.new_start;
        let mut removed = Vec::new();
        let mut added = Vec::new();
        for line in self.lines {
            match line.body().as_bytes().first() {
                Some(b'-') => {
                    removed.push(side_line(&line, old_number, LineKind::Removed, emit));
                    old_number += 1;
                }
                Some(b'+') => {
                    added.push(side_line(&line, new_number, LineKind::Added, emit));
                    new_number += 1;
                }
                first => {
                    pair_changes(&mut removed, &mut added, emit.document);
                    if first == Some(&b'\\') {
                        emit.document.push_full(line, LineKind::Metadata);
                        continue;
                    }
                    let text = line.body().get(1..).unwrap_or_default().to_owned();
                    let context = |number| SideBySideLine {
                        number,
                        text: text.clone(),
                        kind: LineKind::Context,
                        moved: None,
                    };
                    emit.document.push_row(DiffRow::Sides {
                        old: Some(context(old_number)),
                        new: Some(context(new_number)),
                    });
                    old_number += 1;
                    new_number += 1;
                }
            }
        }
        pair_changes(&mut removed, &mut added, emit.document);
    }
}

fn side_line(
    line: &SourceLine,
    number: usize,
    kind: LineKind,
    emit: &mut Emit<'_>,
) -> SideBySideLine {
    SideBySideLine {
        number,
        text: line.body()[1..].to_owned(),
        kind,
        moved: emit.change_styles.moved(line, kind),
    }
}

/// Pairs a run of removed lines with the added lines that replaced them.
fn pair_changes(
    removed: &mut Vec<SideBySideLine>,
    added: &mut Vec<SideBySideLine>,
    document: &mut DiffDocument,
) {
    let rows = removed.len().max(added.len());
    let mut removed = removed.drain(..);
    let mut added = added.drain(..);
    for _ in 0..rows {
        document.push_row(DiffRow::Sides {
            old: removed.next(),
            new: added.next(),
        });
    }
}

pub(crate) struct CombinedHunk {
    /// Lines still to come from each parent, then from the merge result.
    remaining: Vec<usize>,
}

impl CombinedHunk {
    fn parents(&self) -> usize {
        self.remaining.len() - 1
    }

    fn push(&mut self, line: SourceLine, emit: &mut Emit<'_>) -> Step {
        if line.body().starts_with('\\') {
            emit.document.push_full(line, LineKind::Metadata);
            return Step::Consumed;
        }
        let parents = self.parents();
        let Some(columns) = line.body().as_bytes().get(..parents) else {
            return Step::Rejected(line);
        };
        if !columns.iter().all(|column| b" +-".contains(column)) {
            return Step::Rejected(line);
        }

        // A line removed from the result counts only against the parents
        // that had it (`-`); any other line is in the result, and counts
        // against each parent that also had it (` `).
        let removed = columns.contains(&b'-');
        let in_parent = if removed { b'-' } else { b' ' };
        for (remaining, column) in self.remaining.iter_mut().zip(columns) {
            if *column == in_parent {
                *remaining = remaining.saturating_sub(1);
            }
        }
        if !removed {
            self.remaining[parents] = self.remaining[parents].saturating_sub(1);
        }

        let kind = if removed {
            LineKind::Removed
        } else if columns.contains(&b'+') {
            LineKind::Added
        } else {
            LineKind::Context
        };
        emit.document.push_full(line, kind);
        if self.remaining.iter().all(|remaining| *remaining == 0) {
            Step::Complete
        } else {
            Step::Consumed
        }
    }
}

/// A word-diff line, full width in Git's colours. Uncoloured input — `git
/// diff --word-diff | zpager` — gets its `[-…-]` and `{+…+}` coloured here.
fn word_diff_row(line: SourceLine) -> DiffRow {
    let mut text = line.styled;
    if text.runs.is_empty() {
        text.runs = word_diff_marker_runs(&text.text);
    }
    DiffRow::Full(crate::diff_document::DiffLine {
        text,
        kind: LineKind::Context,
    })
}

fn word_diff_marker_runs(text: &str) -> Vec<(usize, Style)> {
    let mut runs = Vec::new();
    let mut from = 0;
    loop {
        let removed = text[from..].find("[-").map(|offset| from + offset);
        let added = text[from..].find("{+").map(|offset| from + offset);
        let (start, close, color) = match (removed, added) {
            (Some(removed), Some(added)) if added < removed => (added, "+}", Color::DarkGreen),
            (Some(removed), _) => (removed, "-]", Color::DarkRed),
            (None, Some(added)) => (added, "+}", Color::DarkGreen),
            (None, None) => break,
        };
        let Some(end) = text[start + 2..]
            .find(close)
            .map(|offset| start + 2 + offset + 2)
        else {
            break;
        };
        runs.push((start, Style::foreground(color)));
        runs.push((end, Style::default()));
        from = end;
    }
    runs
}

fn parse_unified_ranges(header: &str) -> Option<UnifiedHunk> {
    let ranges = header.strip_prefix("@@")?.split_once("@@")?.0;
    let mut ranges = ranges.split_whitespace();
    let (old_start, old_remaining) = parse_range(ranges.next()?, '-')?;
    let (new_start, new_remaining) = parse_range(ranges.next()?, '+')?;
    Some(UnifiedHunk {
        old_start,
        old_remaining,
        new_start,
        new_remaining,
        lines: Vec::new(),
        changes: false,
    })
}

/// `@@@ -a,b -c,d +e,f @@@`: one `@` more than there are parents, a `-`
/// range per parent, then the result's `+` range.
fn parse_combined_ranges(header: &str, markers: usize) -> Option<CombinedHunk> {
    if markers < 3 {
        return None;
    }
    let fence = "@".repeat(markers);
    let ranges = header[markers..].split_once(fence.as_str())?.0;
    let ranges = ranges.split_whitespace().collect::<Vec<_>>();
    let (result, parents) = ranges.split_last()?;
    if parents.len() != markers - 1 {
        return None;
    }
    let mut remaining = parents
        .iter()
        .map(|range| parse_range(range, '-').map(|(_, count)| count))
        .collect::<Option<Vec<_>>>()?;
    remaining.push(parse_range(result, '+')?.1);
    Some(CombinedHunk { remaining })
}

fn parse_range(range: &str, prefix: char) -> Option<(usize, usize)> {
    let range = range.strip_prefix(prefix)?;
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}
