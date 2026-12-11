//! The pager's screen: the full-screen, read-only view with its keyboard
//! navigation, and the inline print for input that fits on one screen.
//!
//! Git expects its pager to behave like `less -F` and get out of the way when
//! the output is short — `git branch`, `git stash list`, a one-line diff — so
//! the view waits until the input either ends or outgrows the screen. Short
//! input is printed into the scrollback laid out exactly as the full-screen
//! view would lay it out, and zpager exits without taking over the terminal.
//!
//! Rows are drawn positioned by column only (`MoveToColumn`), which is what
//! lets one set of row painters serve both the full-screen frame, which places
//! each row on its line first, and the inline print, which runs on from
//! wherever the cursor is.

use crate::diff_document::{DiffDocument, FileStart, LineKind, set_line_style};
use crate::input::Input;
use crate::layout::{
    LayoutGeometry, LayoutMode, LineNumber, Pane, ViewCell, ViewRow, line_number_width, wrap_row,
};
use crate::text::{Style, StyledText, apply_style, paint, truncate};
use anyhow::{Context as _, Result};
use crossterm::cursor::{Hide, MoveTo, MoveToColumn, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::style::{
    Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use crossterm::terminal::{
    self, BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use crossterm::{execute, queue};
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;
use unicode_width::UnicodeWidthStr as _;

const READ_ERROR: &str = "failed to read diff from standard input";
/// How often the view looks for new rows while Git is still writing.
const READING_POLL: Duration = Duration::from_millis(16);
const IDLE_POLL: Duration = Duration::from_millis(250);
/// Batches taken between two looks at the keyboard, so a fast producer
/// cannot starve key handling.
const BATCHES_PER_TURN: usize = 32;
const SELECTED_BACKGROUND: Color = Color::DarkGrey;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewOptions {
    pub(crate) color: bool,
    pub(crate) columns: usize,
    pub(crate) width: Option<usize>,
}

pub(crate) fn run(input: Receiver<Input>, options: ViewOptions) -> Result<()> {
    let mut state = ViewState::new(options);
    if !state.outgrows_one_screen(&input, terminal_size)? {
        let (width, _) = terminal_size();
        return state.print_inline(&mut io::stdout().lock(), width);
    }

    let _terminal = TerminalGuard::enter()?;
    loop {
        let (width, height) = terminal::size().context("failed to read terminal size")?;
        state.draw(&mut io::stdout().lock(), width, height)?;
        let timeout = if state.reading {
            READING_POLL
        } else {
            IDLE_POLL
        };
        if event::poll(timeout).context("failed to read terminal input")?
            && let Event::Key(key) = event::read().context("failed to read terminal input")?
            && !state.handle_key(key)?
        {
            break;
        }
        state.receive(&input)?;
    }
    Ok(())
}

fn terminal_size() -> (u16, u16) {
    let (width, height) = terminal::size().unwrap_or((80, 24));
    (width.max(1), height.max(1))
}

fn line_background(kind: LineKind, selected: bool) -> Option<Color> {
    // Keep the original diff colors on ordinary rows; use explicit RGB shades
    // for the cursor row so its cue remains visible across terminal palettes.
    match (kind, selected) {
        (LineKind::Added, true) => Some(Color::Rgb { r: 0, g: 48, b: 0 }),
        (LineKind::Added, false) => Some(Color::DarkGreen),
        (LineKind::Removed, true) => Some(Color::Rgb { r: 64, g: 0, b: 0 }),
        (LineKind::Removed, false) => Some(Color::DarkRed),
        (_, true) => Some(SELECTED_BACKGROUND),
        (_, false) => None,
    }
}

/// What a drawn frame showed; the same view is not drawn twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrawnView {
    width: u16,
    height: u16,
    scroll: usize,
    cursor: usize,
    rows: usize,
    reading: bool,
}

struct ViewState {
    document: DiffDocument,
    options: ViewOptions,
    /// Whether more input may still arrive.
    reading: bool,
    scroll: usize,
    cursor: usize,
    geometry: Option<LayoutGeometry>,
    rows: Vec<ViewRow>,
    files: Vec<FileStart>,
    /// Document rows and file starts already laid out into `rows`/`files`.
    laid_out: usize,
    files_laid_out: usize,
    // Polling still checks the terminal size, but idle input must emit no paint.
    drawn_view: Option<DrawnView>,
}

impl ViewState {
    fn new(options: ViewOptions) -> Self {
        Self {
            document: DiffDocument::default(),
            options,
            reading: true,
            scroll: 0,
            cursor: 0,
            geometry: None,
            rows: Vec::new(),
            files: Vec::new(),
            laid_out: 0,
            files_laid_out: 0,
            drawn_view: None,
        }
    }

    /// Like `less -F`: reads until the input either ends or no longer fits
    /// above the shell prompt, and says which.
    fn outgrows_one_screen(
        &mut self,
        input: &Receiver<Input>,
        size: impl Fn() -> (u16, u16),
    ) -> Result<bool> {
        loop {
            match input.recv() {
                Ok(Input::Rows(rows)) => {
                    self.document.append(rows);
                    let (width, height) = size();
                    if self.layout_row_count(width) >= usize::from(height) {
                        return Ok(true);
                    }
                }
                Ok(Input::End(result)) => {
                    self.reading = false;
                    result.context(READ_ERROR)?;
                    return Ok(false);
                }
                Err(_) => {
                    self.reading = false;
                    return Ok(false);
                }
            }
        }
    }

    /// Takes the rows that have arrived since the last turn.
    fn receive(&mut self, input: &Receiver<Input>) -> Result<()> {
        for _ in 0..BATCHES_PER_TURN {
            if !self.reading {
                break;
            }
            match input.try_recv() {
                Ok(Input::Rows(rows)) => self.document.append(rows),
                Ok(Input::End(result)) => {
                    self.reading = false;
                    result.context(READ_ERROR)?;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.reading = false,
            }
        }
        Ok(())
    }

    fn layout_row_count(&mut self, width: u16) -> usize {
        self.ensure_layout(width);
        self.rows.len()
    }

    /// Prints every row into the scrollback, as the full-screen view would
    /// lay it out but with no title, headers or status around it.
    fn print_inline(&mut self, output: &mut impl Write, width: u16) -> Result<()> {
        let geometry = self.ensure_layout(width);
        let mut text = Vec::new();
        for row in &self.rows {
            queue!(text, MoveToColumn(0))?;
            self.draw_row(&mut text, row, geometry, false)?;
            queue!(text, Print("\n"))?;
        }
        output.write_all(&text).context("failed to print diff")?;
        output.flush().context("failed to print diff")?;
        Ok(())
    }

    fn draw(&mut self, output: &mut impl Write, width: u16, height: u16) -> Result<()> {
        let geometry = self.ensure_layout(width);
        let viewport_rows = self.viewport_rows(height);
        self.keep_cursor_visible(viewport_rows);
        let view = DrawnView {
            width,
            height,
            scroll: self.scroll,
            cursor: self.cursor,
            rows: self.rows.len(),
            reading: self.reading,
        };
        if self.drawn_view == Some(view) {
            return Ok(());
        }

        // Stdout's lock does not buffer writes. Assemble the entire frame before
        // publishing it, and synchronize presentation across SSH/PTY read splits
        // so the screen clear cannot appear without its replacement content.
        let mut frame = Vec::new();
        queue!(
            frame,
            BeginSynchronizedUpdate,
            Hide,
            MoveTo(0, 0),
            Clear(ClearType::All)
        )?;
        self.draw_title(&mut frame, geometry)?;
        if self.column_headers() {
            self.draw_column_headers(&mut frame, geometry)?;
        }
        self.draw_viewport(&mut frame, geometry, viewport_rows)?;
        self.draw_status(&mut frame, width, height)?;
        queue!(frame, EndSynchronizedUpdate)?;
        output
            .write_all(&frame)
            .context("failed to draw terminal view")?;
        output.flush().context("failed to draw terminal view")?;
        self.drawn_view = Some(view);
        Ok(())
    }

    /// Plain text has no OLD/NEW columns; its header row goes back to content.
    fn column_headers(&self) -> bool {
        self.document.has_side_rows()
    }

    /// The first screen row of the scrolling body: below the title, and below
    /// the column headers when the document has columns.
    fn body_top(&self) -> u16 {
        if self.column_headers() { 2 } else { 1 }
    }

    /// Rows left for the body once the title, any column headers and the
    /// status line are drawn.
    fn viewport_rows(&self, height: u16) -> usize {
        usize::from(height.saturating_sub(self.body_top() + 1))
    }

    /// Lays out the rows that have arrived since the last call, or all of
    /// them again when the geometry has changed.
    fn ensure_layout(&mut self, width: u16) -> LayoutGeometry {
        let geometry = LayoutGeometry::new(
            width,
            self.options.columns,
            self.options.width,
            self.document.stacked_number_width(),
            self.options.color,
        );
        if self.geometry != Some(geometry) {
            self.geometry = Some(geometry);
            self.rows.clear();
            self.files.clear();
            self.laid_out = 0;
            self.files_laid_out = 0;
        }

        while let Some(row) = self.document.rows.get(self.laid_out) {
            if let Some(file) = self
                .document
                .files
                .get(self.files_laid_out)
                .filter(|file| file.row == self.laid_out)
            {
                self.files.push(FileStart {
                    row: self.rows.len(),
                    label: file.label.clone(),
                });
                self.files_laid_out += 1;
            }
            self.rows.extend(wrap_row(row, geometry));
            self.laid_out += 1;
        }
        geometry
    }

    fn keep_cursor_visible(&mut self, viewport_rows: usize) {
        if self.rows.is_empty() || viewport_rows == 0 {
            self.cursor = 0;
            self.scroll = 0;
            return;
        }

        self.cursor = self.cursor.min(self.rows.len() - 1);
        self.scroll = self.scroll.min(max_scroll(self.rows.len(), viewport_rows));
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + viewport_rows {
            self.scroll = self.cursor + 1 - viewport_rows;
        }
    }

    fn draw_title(&self, output: &mut impl Write, geometry: LayoutGeometry) -> Result<()> {
        let title = self.current_file().map_or_else(
            || match self.files.len() {
                0 => "zpager".to_owned(),
                count => format!("zpager · {count} files"),
            },
            |(index, file)| {
                format!(
                    "zpager · file {}/{} · {}",
                    index + 1,
                    self.files.len(),
                    file.label
                )
            },
        );
        if self.options.color {
            queue!(
                output,
                SetForegroundColor(Color::Cyan),
                SetAttribute(Attribute::Bold)
            )?;
        }
        queue!(
            output,
            MoveTo(geometry.content_x, 0),
            Print(truncate(&title, geometry.content_width))
        )?;
        if self.options.color {
            queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        }
        Ok(())
    }

    fn draw_column_headers(&self, output: &mut impl Write, geometry: LayoutGeometry) -> Result<()> {
        if self.options.color {
            queue!(
                output,
                SetForegroundColor(Color::DarkGrey),
                SetAttribute(Attribute::Bold)
            )?;
        }
        queue!(output, MoveTo(0, 1), Clear(ClearType::CurrentLine))?;
        match geometry.mode {
            LayoutMode::SideBySide => queue!(
                output,
                MoveTo(geometry.old_x, 1),
                Print("OLD"),
                MoveTo(geometry.divider_x, 1),
                Print("│"),
                MoveTo(geometry.new_x, 1),
                Print("NEW")
            )?,
            LayoutMode::Stacked => {
                let title = if self.options.color {
                    "STACKED"
                } else {
                    "STACKED · OLD / NEW"
                };
                queue!(output, MoveTo(geometry.content_x, 1), Print(title))?;
            }
        }
        if self.options.color {
            queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        }
        Ok(())
    }

    fn draw_viewport(
        &self,
        output: &mut impl Write,
        geometry: LayoutGeometry,
        viewport_rows: usize,
    ) -> Result<()> {
        for viewport_row in 0..viewport_rows {
            let row_index = self.scroll + viewport_row;
            let y = u16::try_from(viewport_row + usize::from(self.body_top())).unwrap_or(u16::MAX);
            queue!(output, MoveTo(0, y), Clear(ClearType::CurrentLine))?;
            if let Some(row) = self.rows.get(row_index) {
                self.draw_row(output, row, geometry, row_index == self.cursor)?;
            }
        }
        Ok(())
    }

    /// Draws one row on the cursor's line, positioning by column alone.
    fn draw_row(
        &self,
        output: &mut impl Write,
        row: &ViewRow,
        geometry: LayoutGeometry,
        selected: bool,
    ) -> Result<()> {
        match row {
            ViewRow::Full { text, kind } => {
                self.draw_full_line(output, text, *kind, geometry, selected)
            }
            ViewRow::Sides { old, new } => {
                let old_side = (geometry.old_x, geometry.old_width);
                self.draw_side(output, old_side, old.as_ref(), selected)?;
                let new_side = (geometry.new_x, geometry.new_width);
                self.draw_side(output, new_side, new.as_ref(), selected)?;
                self.draw_divider(output, geometry.divider_x, selected)
            }
            ViewRow::Stacked { pane, cell } => {
                self.draw_stacked_cell(output, geometry, *pane, cell, selected)
            }
        }
    }

    fn draw_divider(&self, output: &mut impl Write, x: u16, selected: bool) -> Result<()> {
        if self.options.color && selected {
            queue!(
                output,
                SetForegroundColor(Color::White),
                SetBackgroundColor(SELECTED_BACKGROUND)
            )?;
        } else if self.options.color {
            queue!(output, SetForegroundColor(Color::DarkGrey))?;
        } else if selected {
            queue!(output, SetAttribute(Attribute::Reverse))?;
        }
        queue!(
            output,
            MoveToColumn(x),
            Print("│"),
            ResetColor,
            SetAttribute(Attribute::Reset)
        )?;
        Ok(())
    }

    /// A full-width line: Git's own colours for text, zpager's for the parts
    /// of a diff's structure.
    fn draw_full_line(
        &self,
        output: &mut impl Write,
        text: &StyledText,
        kind: LineKind,
        geometry: LayoutGeometry,
        selected: bool,
    ) -> Result<()> {
        let text = text.truncate(geometry.content_width);
        queue!(output, MoveToColumn(geometry.content_x))?;
        if !self.options.color {
            if selected {
                queue!(output, SetAttribute(Attribute::Reverse))?;
            }
            queue!(output, Print(&text.text))?;
        } else if kind == LineKind::Context {
            paint(output, &text, selected.then_some(SELECTED_BACKGROUND))?;
            if selected {
                queue!(
                    output,
                    SetAttribute(Attribute::Reset),
                    ResetColor,
                    SetBackgroundColor(SELECTED_BACKGROUND)
                )?;
            }
        } else {
            set_line_style(output, kind)?;
            if selected {
                queue!(
                    output,
                    SetForegroundColor(Color::White),
                    SetBackgroundColor(SELECTED_BACKGROUND),
                    SetAttribute(Attribute::Bold)
                )?;
            }
            queue!(output, Print(&text.text))?;
        }
        if selected {
            let padding = usize::from(geometry.content_width).saturating_sub(text.text.width());
            queue!(output, Print(" ".repeat(padding)))?;
        }
        queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        Ok(())
    }

    /// Styles a side or stacked cell, and says whether it has a background
    /// the padding has to carry to the cell's edge. Without one, nothing is
    /// padded: the frame has cleared the line, and the scrollback should not
    /// collect trailing spaces.
    fn begin_cell(
        &self,
        output: &mut impl Write,
        kind: LineKind,
        moved: Option<Style>,
        selected: bool,
    ) -> Result<bool> {
        if !self.options.color {
            if selected {
                queue!(output, SetAttribute(Attribute::Reverse))?;
            }
            return Ok(selected);
        }
        if let Some(style) = moved {
            apply_style(output, style)?;
            if selected {
                queue!(output, SetBackgroundColor(SELECTED_BACKGROUND))?;
            }
            return Ok(selected || style.background.is_some());
        }
        let Some(background) = line_background(kind, selected) else {
            return Ok(false);
        };
        queue!(
            output,
            SetForegroundColor(Color::White),
            SetBackgroundColor(background),
            SetAttribute(Attribute::Bold)
        )?;
        Ok(true)
    }

    fn draw_side(
        &self,
        output: &mut impl Write,
        (x, width): (u16, u16),
        cell: Option<&ViewCell>,
        selected: bool,
    ) -> Result<()> {
        if width == 0 {
            return Ok(());
        }
        let Some(cell) = cell else {
            if selected {
                if self.options.color {
                    queue!(
                        output,
                        SetForegroundColor(Color::White),
                        SetBackgroundColor(SELECTED_BACKGROUND)
                    )?;
                } else {
                    queue!(output, SetAttribute(Attribute::Reverse))?;
                }
                queue!(
                    output,
                    MoveToColumn(x),
                    Print(" ".repeat(usize::from(width))),
                    ResetColor,
                    SetAttribute(Attribute::Reset)
                )?;
            }
            return Ok(());
        };
        queue!(output, MoveToColumn(x))?;
        let background = self.begin_cell(output, cell.kind, cell.moved, selected)?;

        let number_width = line_number_width(usize::from(width));
        let text_width = usize::from(width).saturating_sub(number_width + 1);
        let number = cell.number.as_ref().map_or_else(
            || " ".repeat(number_width),
            |number| format!("{:>number_width$}", number.text()),
        );
        let text_width = u16::try_from(text_width).unwrap_or(u16::MAX);
        let content = format!("{number} {}", truncate(&cell.text, text_width));
        let content = truncate(&content, width);
        queue!(output, Print(&content))?;
        if background {
            let padding = usize::from(width).saturating_sub(content.width());
            queue!(output, Print(" ".repeat(padding)))?;
        }
        queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        Ok(())
    }

    fn draw_stacked_cell(
        &self,
        output: &mut impl Write,
        geometry: LayoutGeometry,
        pane: Pane,
        cell: &ViewCell,
        selected: bool,
    ) -> Result<()> {
        queue!(output, MoveToColumn(geometry.content_x))?;
        let background = self.begin_cell(output, cell.kind, cell.moved, selected)?;

        let label = if geometry.stacked_label_width == 0 {
            String::new()
        } else {
            format!("{:<4}", pane.label())
        };
        let text_width = u16::try_from(geometry.stacked_text_width).unwrap_or(u16::MAX);
        let text = truncate(&cell.text, text_width);
        let number = cell.number.as_ref();
        let number_width = u16::try_from(geometry.stacked_number_width).unwrap_or(u16::MAX);
        let number_text = number.map_or_else(String::new, LineNumber::text);
        let number_text = truncate(&number_text, number_width);
        queue!(output, Print(&label))?;
        let used = if self.options.color
            && let Some(number @ LineNumber::OldNew { old, new }) = number
            && number.display_width() <= geometry.stacked_number_width
        {
            let number_padding = geometry
                .stacked_number_width
                .saturating_sub(number_text.width());
            queue!(
                output,
                Print(" ".repeat(number_padding)),
                SetForegroundColor(Color::Red),
                Print(old),
                SetForegroundColor(Color::DarkGrey),
                Print("/"),
                SetForegroundColor(Color::Green),
                Print(new),
            )?;
            if selected {
                queue!(output, SetForegroundColor(Color::White))?;
            } else {
                queue!(output, ResetColor)?;
            }
            queue!(output, Print(" "), Print(&text))?;
            geometry.stacked_label_width + geometry.stacked_number_width + 1 + text.width()
        } else {
            let content = format!(
                "{number_text:>width$} {text}",
                width = geometry.stacked_number_width
            );
            let content = truncate(&content, geometry.content_width);
            queue!(output, Print(&content))?;
            label.width() + content.width()
        };
        if background {
            let padding = usize::from(geometry.content_width).saturating_sub(used);
            queue!(output, Print(" ".repeat(padding)))?;
        }
        queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        Ok(())
    }

    fn draw_status(&self, output: &mut impl Write, width: u16, height: u16) -> Result<()> {
        if height == 0 {
            return Ok(());
        }
        let view_rows = self.viewport_rows(height);
        let end = (self.scroll + view_rows).min(self.rows.len());
        // `+` while Git is still writing: the count is not final yet.
        let more = if self.reading { "+" } else { "" };
        let rows = format!(
            "rows {}-{} of {}{more}",
            self.scroll.saturating_add(1),
            end,
            self.rows.len()
        );
        // Text with no file headers has nothing for n/p to step between.
        let status = if self.files.is_empty() {
            format!(" {rows} · ↑/↓ j/k move  q quit ")
        } else {
            let file_status = self.current_file().map_or_else(
                || "no file".to_owned(),
                |(index, file)| format!("{}/{} {}", index + 1, self.files.len(), file.label),
            );
            format!(" {file_status} · {rows} · ↑/↓ j/k move  n/p file  q quit ")
        };
        if self.options.color {
            queue!(
                output,
                SetForegroundColor(Color::White),
                SetAttribute(Attribute::Bold)
            )?;
        }
        queue!(
            output,
            MoveTo(0, height - 1),
            Clear(ClearType::CurrentLine),
            Print(truncate(&status, width))
        )?;
        if self.options.color {
            queue!(output, ResetColor, SetAttribute(Attribute::Reset))?;
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> Result<bool> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Ok(false);
        }
        let page = terminal::size().map_or(1, |(_, height)| self.viewport_rows(height).max(1));
        let last_row = self.rows.len().saturating_sub(1);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(false),
            KeyCode::Up | KeyCode::Char('k') => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.cursor = self.cursor.saturating_add(1).min(last_row);
            }
            KeyCode::PageUp => {
                self.cursor = self.cursor.saturating_sub(page);
                self.scroll = self.scroll.saturating_sub(page);
            }
            KeyCode::PageDown | KeyCode::Char(' ') => {
                self.cursor = self.cursor.saturating_add(page).min(last_row);
                self.scroll = self.scroll.saturating_add(page);
            }
            KeyCode::Home | KeyCode::Char('g') => self.cursor = 0,
            KeyCode::End | KeyCode::Char('G') => self.cursor = last_row,
            KeyCode::Char('n') => self.next_file(),
            KeyCode::Char('p') => self.previous_file(),
            _ => {}
        }
        let viewport_rows = terminal::size().map_or(0, |(_, height)| self.viewport_rows(height));
        self.keep_cursor_visible(viewport_rows);
        Ok(true)
    }

    fn next_file(&mut self) {
        if let Some(next) = self.files.iter().find(|file| file.row > self.cursor) {
            self.cursor = next.row;
        }
    }

    fn previous_file(&mut self) {
        let Some((index, current)) = self.current_file() else {
            return;
        };
        if self.cursor > current.row {
            self.cursor = current.row;
        } else if let Some(previous) = index.checked_sub(1).and_then(|index| self.files.get(index))
        {
            self.cursor = previous.row;
        }
    }

    fn current_file(&self) -> Option<(usize, &FileStart)> {
        let index = self
            .files
            .partition_point(|file| file.row <= self.cursor)
            .checked_sub(1)?;
        self.files.get(index).map(|file| (index, file))
    }
}

fn max_scroll(row_count: usize, viewport_rows: usize) -> usize {
    row_count.saturating_sub(viewport_rows)
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode().context("failed to enable raw terminal mode")?;
        if let Err(error) = execute!(io::stdout(), EnterAlternateScreen, Hide) {
            let _ = terminal::disable_raw_mode();
            return Err(error).context("failed to enter alternate terminal screen");
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            EndSynchronizedUpdate,
            ResetColor,
            SetAttribute(Attribute::Reset),
            Show,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
