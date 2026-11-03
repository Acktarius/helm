//! pane-parent-entry 3.5: the terminal pane renders the parent entry core
//! emits at view index 0 — `↑ ..`, no mark, empty Ext/Size/Modified — reached
//! by the cursor, activated as `nav.parent`, and kept out of marks and totals.
//! Core owns the row and every exclusion; these tests drive commands and read
//! the rendered cells.

use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

use super::App;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 30;

fn render(app: &mut App) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).expect("terminal");
    terminal
        .draw(|frame| app.draw(frame))
        .expect("draw")
        .buffer
        .clone()
}

/// The left pane's text lines (the left half of the screen).
fn left_lines(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width / 2)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

fn parent_line(buffer: &Buffer) -> Option<String> {
    left_lines(buffer)
        .into_iter()
        .find(|line| line.contains("↑ .."))
}

fn run(app: &mut App, id: &str) {
    app.execute_command(id, serde_json::Value::Null)
        .unwrap_or_else(|error| panic!("{id}: {error:?}"));
}

fn fixture(files: u32) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for i in 0..files {
        std::fs::write(dir.path().join(format!("file-{i:02}.txt")), b"xyz").expect("write");
    }
    dir
}

fn open(root: &Path) -> crate::test_support::IsolatedApp {
    crate::test_support::open_isolated_app(root)
}

#[test]
fn the_parent_entry_is_drawn_first_with_empty_cells_and_no_mark() {
    let dir = fixture(3);
    let mut app = open(dir.path());
    run(&mut app, "cursor.first");
    let buffer = render(&mut app);
    let lines = left_lines(&buffer);
    let parent_at = lines
        .iter()
        .position(|line| line.contains("↑ .."))
        .expect("a non-root pane draws the parent entry");
    let first_file_at = lines
        .iter()
        .position(|line| line.contains("file-00"))
        .expect("content rows follow");
    assert!(
        parent_at < first_file_at,
        "the parent entry leads the listing: {lines:#?}"
    );
    let parent = &lines[parent_at];
    assert!(
        parent.starts_with('>'),
        "the cursor rests on the parent entry: {parent:?}"
    );
    assert!(
        !parent.contains('*'),
        "the parent entry never shows a mark: {parent:?}"
    );
    assert!(
        !parent.contains("<DIR>"),
        "Size stays empty, not <DIR>: {parent:?}"
    );
    assert!(
        !parent.contains("../"),
        "no directory slash on the parent entry: {parent:?}"
    );
    let after_name = parent.split("↑ ..").nth(1).unwrap_or_default();
    assert!(
        after_name.trim().is_empty(),
        "Ext, Size and Modified are empty: {parent:?}"
    );
}

#[test]
fn up_from_the_first_file_reaches_the_parent_and_enter_goes_up() {
    let dir = fixture(2);
    let child = dir.path().join("nested");
    std::fs::create_dir(&child).expect("mkdir");
    std::fs::write(child.join("inner.txt"), b"x").expect("write");
    let mut app = open(&child);
    run(&mut app, "cursor.last");
    run(&mut app, "cursor.up");
    let buffer = render(&mut app);
    let parent = parent_line(&buffer).expect("parent entry drawn");
    assert!(
        parent.starts_with('>'),
        "Up from the first file lands on the parent: {parent:?}"
    );

    run(&mut app, "file.activate");
    let buffer = render(&mut app);
    let screen = left_lines(&buffer).join("\n");
    assert!(
        screen.contains("file-00") && screen.contains("nested"),
        "Enter on the parent entry shows the parent folder: {screen}"
    );
}

#[test]
fn marking_everything_leaves_the_parent_unmarked_and_out_of_the_totals() {
    let dir = fixture(4);
    let mut app = open(dir.path());
    run(&mut app, "select.all");
    let buffer = render(&mut app);
    let parent = parent_line(&buffer).expect("parent entry drawn");
    assert!(
        !parent.contains('*'),
        "select-all never marks the parent: {parent:?}"
    );
    let screen = left_lines(&buffer).join("\n");
    let marked = left_lines(&buffer)
        .iter()
        .filter(|line| line.contains("file-") && line.chars().nth(1) == Some('*'))
        .count();
    assert_eq!(marked, 4, "every content file is marked: {screen}");
    assert!(
        screen.contains("4 selected") || screen.contains("4 items"),
        "the footer counts content only: {screen}"
    );
    assert!(
        !screen.contains("5 selected") && !screen.contains("5 items"),
        "{screen}"
    );
}

#[test]
fn end_shows_the_last_file_when_the_parent_entry_lengthens_the_view() {
    let files = 60;
    let dir = fixture(files);
    let mut app = open(dir.path());
    run(&mut app, "cursor.last");
    let buffer = render(&mut app);
    let screen = left_lines(&buffer).join("\n");
    let last = format!("file-{:02}", files - 1);
    let last_line = left_lines(&buffer)
        .into_iter()
        .find(|line| line.contains(&last))
        .unwrap_or_else(|| panic!("the last file is on screen after End: {screen}"));
    assert!(
        last_line.starts_with('>'),
        "the cursor is on the last file: {last_line:?}"
    );
}
