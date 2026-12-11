//! Screen geometry and the wrapping of document rows into screen rows.
//!
//! A document row lays out on its own — nothing about one row's wrapping
//! depends on another — so rows that arrive while the input is still streaming
//! are laid out and appended without touching those before them. Only a new
//! [`LayoutGeometry`] starts again from the top.

use crate::diff_document::{DiffLine, DiffRow, LineKind, SideBySideLine};
use crate::text::{Style, StyledText, wrap_text};

#[derive(Clone, Debug)]
pub(crate) struct ViewCell {
    pub(crate) number: Option<LineNumber>,
    pub(crate) text: String,
    pub(crate) kind: LineKind,
    pub(crate) moved: Option<Style>,
}

#[derive(Clone, Debug)]
pub(crate) enum LineNumber {
    Single(usize),
    OldNew { old: usize, new: usize },
}

impl LineNumber {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Single(number) => number.to_string(),
            Self::OldNew { old, new } => format!("{old}/{new}"),
        }
    }

    pub(crate) fn display_width(&self) -> usize {
        match self {
            Self::Single(number) => number.to_string().len(),
            Self::OldNew { old, new } => old.to_string().len() + new.to_string().len() + 1,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ViewRow {
    Full {
        text: StyledText,
        kind: LineKind,
    },
    Sides {
        old: Option<ViewCell>,
        new: Option<ViewCell>,
    },
    Stacked {
        pane: Pane,
        cell: ViewCell,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pane {
    Old,
    New,
    Shared,
}

impl Pane {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Old => "OLD",
            Self::New => "NEW",
            Self::Shared => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutMode {
    SideBySide,
    Stacked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LayoutGeometry {
    pub(crate) content_x: u16,
    pub(crate) content_width: u16,
    pub(crate) mode: LayoutMode,
    pub(crate) old_x: u16,
    pub(crate) old_width: u16,
    pub(crate) divider_x: u16,
    pub(crate) new_x: u16,
    pub(crate) new_width: u16,
    pub(crate) side_text_width: usize,
    pub(crate) stacked_text_width: usize,
    pub(crate) stacked_number_width: usize,
    pub(crate) stacked_label_width: usize,
}

impl LayoutGeometry {
    pub(crate) fn new(
        width: u16,
        columns: usize,
        max_width: Option<usize>,
        number_width: usize,
        color: bool,
    ) -> Self {
        let width_usize = usize::from(width);
        let maximum_side_width = width_usize.saturating_sub(1) / 2;
        if columns > maximum_side_width {
            let content_width = width_usize.min(max_width.unwrap_or(width_usize));
            let content_x = (width_usize.saturating_sub(content_width)) / 2;
            let stacked_label_width = if color { 0 } else { 4 };
            let stacked_number_width =
                number_width.min(content_width.saturating_sub(stacked_label_width + 2));
            return Self {
                content_x: u16::try_from(content_x).unwrap_or(u16::MAX),
                content_width: u16::try_from(content_width).unwrap_or(u16::MAX),
                mode: LayoutMode::Stacked,
                old_x: 0,
                old_width: 0,
                divider_x: 0,
                new_x: 0,
                new_width: 0,
                side_text_width: 0,
                stacked_text_width: content_width
                    .saturating_sub(stacked_label_width + stacked_number_width + 1)
                    .max(1),
                stacked_number_width,
                stacked_label_width,
            };
        }

        let panel_width = u16::try_from(maximum_side_width.min(max_width.unwrap_or(usize::MAX)))
            .unwrap_or(u16::MAX);
        let content_width = panel_width.saturating_mul(2).saturating_add(1);
        let margin = width.saturating_sub(content_width) / 2;
        let old_x = margin;
        let divider_x = old_x.saturating_add(panel_width);
        let new_x = divider_x.saturating_add(1);
        let number_width = line_number_width(usize::from(panel_width));
        Self {
            content_x: margin,
            content_width,
            mode: LayoutMode::SideBySide,
            old_x,
            old_width: panel_width,
            divider_x,
            new_x,
            new_width: panel_width,
            side_text_width: usize::from(panel_width)
                .saturating_sub(number_width + 1)
                .max(1),
            stacked_text_width: 1,
            stacked_number_width: 0,
            stacked_label_width: 0,
        }
    }
}

pub(crate) fn wrap_row(row: &DiffRow, geometry: LayoutGeometry) -> Vec<ViewRow> {
    match row {
        DiffRow::Full(DiffLine { text, kind }) => text
            .wrap(usize::from(geometry.content_width))
            .into_iter()
            .map(|text| ViewRow::Full { text, kind: *kind })
            .collect(),
        DiffRow::Sides { old, new } => match geometry.mode {
            LayoutMode::SideBySide => {
                let old = old
                    .as_ref()
                    .map(|line| wrap_side_line(line, geometry.side_text_width))
                    .unwrap_or_default();
                let new = new
                    .as_ref()
                    .map(|line| wrap_side_line(line, geometry.side_text_width))
                    .unwrap_or_default();
                let height = old.len().max(new.len());
                (0..height)
                    .map(|index| ViewRow::Sides {
                        old: old.get(index).cloned(),
                        new: new.get(index).cloned(),
                    })
                    .collect()
            }
            LayoutMode::Stacked => wrap_stacked_sides(old.as_ref(), new.as_ref(), geometry),
        },
    }
}

fn wrap_stacked_sides(
    old: Option<&SideBySideLine>,
    new: Option<&SideBySideLine>,
    geometry: LayoutGeometry,
) -> Vec<ViewRow> {
    if let (Some(old), Some(new)) = (old, new)
        && old.kind == LineKind::Context
        && new.kind == LineKind::Context
        && old.text == new.text
    {
        return wrap_stacked_context(old, new, geometry.stacked_text_width);
    }
    let mut rows = Vec::new();
    if let Some(old) = old {
        rows.extend(wrap_stacked_line(
            old,
            Pane::Old,
            geometry.stacked_text_width,
        ));
    }
    if let Some(new) = new {
        rows.extend(wrap_stacked_line(
            new,
            Pane::New,
            geometry.stacked_text_width,
        ));
    }
    rows
}

fn wrap_cells(line: &SideBySideLine, number: LineNumber, width: usize) -> Vec<ViewCell> {
    wrap_text(&line.text, width)
        .into_iter()
        .enumerate()
        .map(|(index, text)| ViewCell {
            number: (index == 0).then(|| number.clone()),
            text,
            kind: line.kind,
            moved: line.moved,
        })
        .collect()
}

fn wrap_side_line(line: &SideBySideLine, width: usize) -> Vec<ViewCell> {
    wrap_cells(line, LineNumber::Single(line.number), width)
}

fn wrap_stacked_line(line: &SideBySideLine, pane: Pane, width: usize) -> Vec<ViewRow> {
    wrap_cells(line, LineNumber::Single(line.number), width)
        .into_iter()
        .map(|cell| ViewRow::Stacked { pane, cell })
        .collect()
}

fn wrap_stacked_context(old: &SideBySideLine, new: &SideBySideLine, width: usize) -> Vec<ViewRow> {
    let number = if old.number == new.number {
        LineNumber::Single(old.number)
    } else {
        LineNumber::OldNew {
            old: old.number,
            new: new.number,
        }
    };
    wrap_cells(old, number, width)
        .into_iter()
        .map(|cell| ViewRow::Stacked {
            pane: Pane::Shared,
            cell,
        })
        .collect()
}

pub(crate) fn line_number_width(panel_width: usize) -> usize {
    panel_width.saturating_sub(2).min(5)
}
