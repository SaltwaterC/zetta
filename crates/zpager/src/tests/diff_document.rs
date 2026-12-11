use super::*;

const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const RESET: &str = "\x1b[m";

fn parse(input: &str) -> DiffDocument {
    DiffDocument::parse(input.as_bytes())
}

/// Each row as one comparable line: `F <kind> <text>` or `S <old> | <new>`.
fn describe(document: &DiffDocument) -> Vec<String> {
    let side = |line: &Option<SideBySideLine>| {
        line.as_ref().map_or_else(String::new, |line| {
            format!("{:?} {} {}", line.kind, line.number, line.text)
        })
    };
    document
        .rows
        .iter()
        .map(|row| match row {
            DiffRow::Full(line) => format!("F {:?} {}", line.kind, line.text.text),
            DiffRow::Sides { old, new } => format!("S {} | {}", side(old), side(new)),
        })
        .collect()
}

fn full_kinds(document: &DiffDocument) -> Vec<LineKind> {
    document
        .rows
        .iter()
        .filter_map(|row| match row {
            DiffRow::Full(line) => Some(line.kind),
            DiffRow::Sides { .. } => None,
        })
        .collect()
}

#[test]
fn a_unified_diff_pairs_its_changes_side_by_side() {
    let document = parse(
        "diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
    );
    assert_eq!(
        describe(&document),
        [
            "F File diff --git a/f b/f",
            "F Metadata index 1..2 100644",
            "F Metadata --- a/f",
            "F Metadata +++ b/f",
            "F Hunk @@ -1,3 +1,3 @@",
            "S Context 1 a | Context 1 a",
            "S Removed 2 b | Added 2 B",
            "S Context 3 c | Context 3 c",
        ]
    );
    assert!(document.has_side_rows());
    assert_eq!(document.files.len(), 1);
    assert_eq!(document.files[0].label, "diff --git a/f b/f");
}

#[test]
fn blame_is_plain_text_that_keeps_gits_colours() {
    let document = parse(&format!(
        "{GREEN}7721f86b{RESET} (SaltwaterC 2026-09-30 22:22:29 +0100 1) use std;\n\
         d19d9bc3 (SaltwaterC 2026-11-26 20:50:10 +0000 2) -minus looking line\n"
    ));
    assert!(!document.has_side_rows());
    assert!(document.files.is_empty());
    assert_eq!(full_kinds(&document), [LineKind::Context; 2]);
    let DiffRow::Full(line) = &document.rows[0] else {
        panic!("blame line should be a full row");
    };
    assert_eq!(line.text.style_at(0), Style::foreground(Color::DarkGreen));
    assert_eq!(line.text.style_at(8), Style::default());
}

#[test]
fn plus_and_minus_outside_a_hunk_are_not_changes() {
    // `git range-diff`, and the signature `git format-patch` ends a mail with.
    let document = parse(
        "1:  f4b463a < -:  ------- Fix macOS race\n\
         -:  ------- > 2:  d19d9bc Implement review results\n\
         +plus\n\
         -- \n\
         2.43.0\n",
    );
    assert_eq!(full_kinds(&document), [LineKind::Context; 5]);
}

#[test]
fn prose_starting_with_diff_is_not_a_file_header() {
    let document = parse("diff the two trees before merging\n");
    assert!(document.files.is_empty());
    assert_eq!(full_kinds(&document), [LineKind::Context]);
}

#[test]
fn a_non_git_dash_line_is_a_file_header_only_before_a_plus_line() {
    let document = parse("--- just a rule\ntext\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-a\n+b\n");
    assert_eq!(document.files.len(), 1);
    assert_eq!(document.files[0].label, "--- a/f");
    assert_eq!(document.files[0].row, 2);
    let kinds = full_kinds(&document);
    assert_eq!(kinds[0], LineKind::Metadata);
    assert_eq!(kinds[2], LineKind::File);

    let document = parse("--- trailing rule\n");
    assert!(document.files.is_empty());
    assert_eq!(document.rows.len(), 1);
}

#[test]
fn a_plain_word_diff_is_drawn_full_width_with_its_markers_coloured() {
    let document = parse(
        "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -78,3 +78,4 @@ eight\n\
         \x20 `Background` implement.\n\
         {+- `crates/zetta_release` holds+}\n\
         keep [-old-]{+new+} words\n",
    );
    assert!(!document.has_side_rows(), "{:#?}", describe(&document));
    assert_eq!(
        describe(&document)[4..],
        [
            "F Context   `Background` implement.",
            "F Context {+- `crates/zetta_release` holds+}",
            "F Context keep [-old-]{+new+} words",
        ]
    );
    let DiffRow::Full(line) = &document.rows[6] else {
        panic!("word diff line should be full width");
    };
    let old = line.text.text.find("[-").unwrap();
    let new = line.text.text.find("{+").unwrap();
    assert_eq!(line.text.style_at(0), Style::default());
    assert_eq!(line.text.style_at(old), Style::foreground(Color::DarkRed));
    assert_eq!(line.text.style_at(new), Style::foreground(Color::DarkGreen));
    assert_eq!(
        line.text.style_at(line.text.text.len() - 1),
        Style::default()
    );
}

#[test]
fn a_word_diff_whose_lines_all_start_with_a_space_is_still_a_word_diff() {
    // Indented code: every line looks like unified context, and the counts
    // even run out — but a unified hunk always holds a change.
    let document =
        parse("diff --git a/f b/f\n@@ -1,2 +1,2 @@\n    let [-a-]{+b+} = 1;\n    done\n");
    assert!(!document.has_side_rows());
    assert_eq!(full_kinds(&document)[2..], [LineKind::Context; 2]);
}

#[test]
fn color_words_keeps_the_colour_that_is_the_only_change_marker() {
    let document = parse(&format!(
        "diff --git a/f b/f\n@@ -1 +1 @@\nkeep {RED}old{RESET}{GREEN}new{RESET} words\n"
    ));
    assert!(!document.has_side_rows());
    let DiffRow::Full(line) = &document.rows[2] else {
        panic!("colour-words line should be full width");
    };
    assert_eq!(line.text.text, "keep oldnew words");
    assert_eq!(line.text.style_at(5), Style::foreground(Color::DarkRed));
    assert_eq!(line.text.style_at(8), Style::foreground(Color::DarkGreen));
    assert_eq!(line.text.style_at(11), Style::default());
}

#[test]
fn a_porcelain_word_diff_is_given_away_by_its_newline_markers() {
    let document = parse("diff --git a/f b/f\n@@ -1,2 +1,2 @@\n keep\n-old\n+new\n~\n done\n~\n");
    assert!(!document.has_side_rows());
    assert_eq!(full_kinds(&document)[2..], [LineKind::Context; 6]);
}

#[test]
fn a_unified_hunk_cut_short_by_the_next_header_stays_unified() {
    let document = parse("diff --git a/f b/f\n@@ -1,5 +1,5 @@\n a\n-b\n+B\n@@ -9 +9 @@\n-x\n+y\n");
    assert_eq!(
        describe(&document),
        [
            "F File diff --git a/f b/f",
            "F Hunk @@ -1,5 +1,5 @@",
            "S Context 1 a | Context 1 a",
            "S Removed 2 b | Added 2 B",
            "F Hunk @@ -9 +9 @@",
            "S Removed 9 x | Added 9 y",
        ]
    );
}

#[test]
fn no_newline_markers_and_blank_context_stay_inside_a_unified_hunk() {
    let document =
        parse("diff --git a/f b/f\n@@ -1,3 +1,3 @@\n a\n\n-b\n\\ No newline at end of file\n+b\n");
    assert_eq!(
        describe(&document)[2..],
        [
            "S Context 1 a | Context 1 a",
            "S Context 2  | Context 2 ",
            "S Removed 3 b | ",
            "F Metadata \\ No newline at end of file",
            "S  | Added 3 b",
        ]
    );
}

#[test]
fn a_merge_commits_combined_diff_is_classified_by_every_parent_column() {
    // `git show --cc` of a merge, captured from a scratch repository.
    let document = parse(
        "diff --cc f\nindex d68dd40,7bf6886..90c1967\n--- a/f\n+++ b/f\n\
         @@@ -1,4 -1,3 +1,4 @@@\n  a\n- b\n+ B-side\n  c\n +d\n+ after the hunk\n",
    );
    assert!(!document.has_side_rows());
    assert_eq!(document.files.len(), 1);
    assert_eq!(
        full_kinds(&document)[4..],
        [
            LineKind::Hunk,
            LineKind::Context,
            LineKind::Removed,
            LineKind::Added,
            LineKind::Context,
            LineKind::Added,
            // The counts ran out on ` +d`: this is outside the hunk.
            LineKind::Context,
        ]
    );
}

#[test]
fn a_merge_conflicts_combined_diff_counts_its_markers_into_the_result() {
    // `git diff` mid-conflict, captured from a scratch repository.
    let document = parse(
        "diff --cc f\nindex da0ce5a,7bf6886..0000000\n--- a/f\n+++ b/f\n\
         @@@ -1,3 -1,3 +1,7 @@@\n  a\n++<<<<<<< HEAD\n +B-other\n++=======\n\
         + B-side\n++>>>>>>> side\n  c\n+ after the hunk\n",
    );
    assert_eq!(
        full_kinds(&document)[5..],
        [
            LineKind::Context,
            LineKind::Added,
            LineKind::Added,
            LineKind::Added,
            LineKind::Added,
            LineKind::Added,
            LineKind::Context,
            LineKind::Context,
        ]
    );
}

#[test]
fn a_diff_inside_graph_lanes_is_read_past_the_lanes() {
    let document = parse(
        "* commit 2f95cbe\n| Author: A\n| \n| diff --git a/f b/f\n| --- a/f\n| +++ b/f\n\
         | @@ -1,2 +1,2 @@\n|  a\n| -b\n| +B\n* commit d19d9bc\n",
    );
    assert_eq!(
        describe(&document),
        [
            "F Context * commit 2f95cbe",
            "F Context | Author: A",
            "F Context | ",
            "F File | diff --git a/f b/f",
            "F Metadata | --- a/f",
            "F Metadata | +++ b/f",
            "F Hunk | @@ -1,2 +1,2 @@",
            "S Context 1 a | Context 1 a",
            "S Removed 2 b | Added 2 B",
            "F Context * commit d19d9bc",
        ]
    );
    assert_eq!(document.files[0].label, "diff --git a/f b/f");
}

#[test]
fn a_line_drawn_in_a_moved_colour_keeps_it() {
    let moved = "\x1b[1;36m";
    let document = parse(&format!(
        "diff --git a/f b/f\n@@ -1,2 +1,2 @@\n{RED}-a{RESET}\n{RED}-b{RESET}\n\
         {GREEN}+a{RESET}\n{moved}+b{RESET}\n"
    ));
    let moved_style = |row: &DiffRow| match row {
        DiffRow::Sides { new, .. } => new.as_ref().and_then(|line| line.moved),
        DiffRow::Full(_) => None,
    };
    assert_eq!(moved_style(&document.rows[2]), None);
    assert_eq!(
        moved_style(&document.rows[3]),
        Some(Style {
            foreground: Some(Color::DarkCyan),
            bold: true,
            ..Style::default()
        })
    );
    let DiffRow::Sides { old: Some(old), .. } = &document.rows[2] else {
        panic!("change should pair");
    };
    assert_eq!(
        old.moved, None,
        "Git's ordinary removed colour is not a move"
    );
}

#[test]
fn streaming_one_line_at_a_time_builds_the_same_document() {
    let input = "* commit 1\n| diff --git a/f b/f\n| @@ -1,2 +1,2 @@\n|  a\n| -b\n| +B\n\
                 diff --cc g\n@@@ -1,1 -1,1 +1,2 @@@\n  a\n++b\n\
                 --- x\n+++ y\n@@ -1 +1 @@\n-p\n+q\n";
    let mut parser = DiffParser::with_change_styles(ChangeStyles::defaults);
    let mut streamed = DiffDocument::default();
    for line in input.lines() {
        parser.push_line(line);
        streamed.append(parser.take());
    }
    parser.finish();
    streamed.append(parser.take());

    let whole = parse(input);
    assert_eq!(describe(&streamed), describe(&whole));
    let rows = |document: &DiffDocument| {
        document
            .files
            .iter()
            .map(|file| (file.row, file.label.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&streamed), rows(&whole));
    assert_eq!(streamed.has_side_rows(), whole.has_side_rows());
    assert_eq!(
        streamed.stacked_number_width(),
        whole.stacked_number_width()
    );
}
