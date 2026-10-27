//! Terminal Favorites picker. Core owns ranking, identity, and store I/O.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use helm_api::{FolderSearchArgs, FolderSearchSource, PaneSide, Query, QueryResult};
use helm_core::Chord;
use helm_vfs::{ListOptions, ProviderKind, VPath, VfsProvider};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::str::FromStr;

use super::{pane_snapshot, query_list_window, App, FeedOutcome, WindowRequest};

fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

fn render(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
    let frame = terminal.draw(|frame| app.draw(frame)).expect("draw");
    let buffer = &frame.buffer;
    let mut screen = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            screen.push_str(buffer[(x, y)].symbol());
        }
        screen.push('\n');
    }
    screen
}

fn settle(app: &App) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let complete = app.shell.with_workspace(|ws, _, _| {
            [PaneSide::Left, PaneSide::Right].into_iter().all(|side| {
                ws.column(side)
                    .tabs()
                    .iter()
                    .all(|tab| tab.file().map_or(true, |file| file.session().is_complete()))
            })
        });
        if complete {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "listings must settle before a favorites assertion"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn open_at(root: &Path) -> crate::test_support::IsolatedApp {
    let app = crate::test_support::open_isolated_app(root);
    settle(&app);
    app
}

struct PaneFacts {
    path: String,
    tab: helm_api::TabId,
    cursor_name: Option<String>,
    selected: Vec<String>,
}

fn pane_facts(app: &App, side: PaneSide) -> PaneFacts {
    settle(app);
    let snapshot = app.workspace_snapshot().expect("workspace");
    let pane = pane_snapshot(&snapshot, side);
    let tab = pane
        .tabs
        .iter()
        .find(|tab| tab.tab == pane.active_tab)
        .expect("active tab");
    let window = app
        .shell
        .with_workspace(|ws, reg, km| {
            query_list_window(
                ws,
                reg,
                km,
                pane.active_tab,
                &WindowRequest { offset: 0, len: 64 },
            )
        })
        .expect("list window");
    PaneFacts {
        path: tab
            .path
            .as_ref()
            .map(|path| path.as_str().to_string())
            .unwrap_or_default(),
        tab: pane.active_tab,
        cursor_name: window
            .cursor_index
            .and_then(|index| window.rows.get(index as usize).map(|row| row.name.clone())),
        selected: window
            .rows
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.name.clone())
            .collect(),
    }
}

fn move_to(app: &mut App, name: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        settle(app);
        let snapshot = app.workspace_snapshot().expect("workspace");
        let pane = pane_snapshot(&snapshot, snapshot.active_side);
        let window = app
            .shell
            .with_workspace(|ws, reg, km| {
                query_list_window(
                    ws,
                    reg,
                    km,
                    pane.active_tab,
                    &WindowRequest { offset: 0, len: 64 },
                )
            })
            .expect("list window");
        if let Some(index) = window.rows.iter().position(|row| row.name == name) {
            app.execute_command("cursor.to", serde_json::json!({ "index": index }))
                .expect("cursor");
            return;
        }
        assert!(Instant::now() < deadline, "row {name} did not appear");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn enter(app: &mut App, name: &str) {
    move_to(app, name);
    app.execute_command("nav.enter", serde_json::Value::Null)
        .expect("enter");
    settle(app);
}

fn add_favorite(app: &mut App, name: &str, folder: &Path, quick_key: Option<u8>) {
    let canonical = std::fs::canonicalize(folder).expect("canonical favorite folder");
    let path = VPath::from_os_path(&canonical).expect("favorite vpath");
    let args = helm_api::HotlistAddArgs::Fields(Box::new(helm_api::HotlistAddFields {
        record: Some(helm_api::FavoriteRecord {
            id: String::new(),
            name: name.to_string(),
            target: helm_core::favorite_local_target(&path),
            group_id: None,
            alias: None,
            quick_key,
        }),
        ..Default::default()
    }));
    app.execute_command(
        "hotlist.add",
        serde_json::to_value(args).expect("favorite args"),
    )
    .expect("hotlist.add");
}

fn type_text(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.handle_key(press(KeyCode::Char(ch), KeyModifiers::NONE));
    }
}

fn open_picker(app: &mut App) -> FeedOutcome {
    let outcome = app.handle_chord(Chord::from_str("Ctrl+D").expect("chord"));
    assert!(
        !matches!(&outcome, FeedOutcome::Failed { message } if message.contains("order 9")),
        "Ctrl+D must open the shared favorites picker, got {outcome:?}"
    );
    assert!(
        format!("{:?}", app.mode()).contains("Favorites"),
        "picker mode, got {:?}",
        app.mode()
    );
    outcome
}

fn core_row_ids(app: &App, args: FolderSearchArgs) -> Vec<String> {
    app.shell.with_workspace(|ws, reg, km| {
        match helm_core::handle_query(Some(ws), reg, km, Query::FolderSearch { query: args })
            .expect("folder search")
        {
            QueryResult::FolderSearch(window) => {
                window.rows.into_iter().map(|row| row.id).collect()
            }
            other => panic!("expected FolderSearch, got {other:?}"),
        }
    })
}

fn wait_until(mut probe: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !probe() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for favorites work"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn favorites_6_6_ctrl_d_opens_search_and_keeps_the_workspace() {
    let root = tempfile::tempdir().expect("root");
    std::fs::write(root.path().join("alpha.txt"), b"a").unwrap();
    let mut app = open_at(root.path());
    app.handle_resize(100, 24);
    let before = app.workspace_snapshot().expect("before");
    open_picker(&mut app);
    assert_eq!(app.workspace_snapshot().expect("after"), before);
    let screen = render(&mut app, 100, 24);
    assert!(
        screen.contains("Search:"),
        "search-first picker must show the query field: {screen}"
    );
    assert!(
        screen.contains("Ctrl+O") && screen.contains("Ctrl+N") && screen.contains("Ctrl+E"),
        "terminal-safe pane actions must be visible when desktop modifiers are not: {screen}"
    );
    assert!(
        screen.contains("Ctrl+1"),
        "terminal-safe quick keys must be visible: {screen}"
    );
}

#[test]
fn favorites_6_6_other_pane_keeps_source_folder_focus_and_selection() {
    let root = tempfile::tempdir().expect("root");
    let source = root.path().join("source-dir");
    let dest = root.path().join("dest-dir");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&dest).unwrap();
    std::fs::write(source.join("keep-selected.txt"), b"keep").unwrap();
    std::fs::write(dest.join("dest-only.txt"), b"dest").unwrap();
    let mut app = open_at(root.path());
    app.handle_resize(100, 24);
    enter(&mut app, "source-dir");
    move_to(&mut app, "keep-selected.txt");
    app.execute_command(
        "select.pattern",
        serde_json::json!({"pattern": "keep-selected.txt"}),
    )
    .expect("select");
    let source_before = pane_facts(&app, PaneSide::Left);
    let active = app.workspace_snapshot().expect("active").active_side;
    add_favorite(&mut app, "Dest Folder", &dest, None);
    open_picker(&mut app);
    type_text(&mut app, "Dest");
    app.handle_key(press(KeyCode::Char('o'), KeyModifiers::CONTROL));
    wait_until(|| pane_facts(&app, PaneSide::Right).path.contains("dest-dir"));
    settle(&app);
    let right = pane_facts(&app, PaneSide::Right);
    let left = pane_facts(&app, PaneSide::Left);
    assert!(
        right
            .cursor_name
            .as_deref()
            .map(|name| name == "dest-only.txt")
            .unwrap_or(false)
            || right_names_contain(&app, "dest-only.txt"),
        "other pane must list the captured destination, got path {} cursor {:?}",
        right.path,
        right.cursor_name
    );
    assert!(right.path.contains("dest-dir"), "right path {}", right.path);
    assert_eq!(left.path, source_before.path);
    assert_eq!(left.tab, source_before.tab);
    assert_eq!(left.cursor_name, source_before.cursor_name);
    assert_eq!(left.selected, source_before.selected);
    assert_eq!(app.workspace_snapshot().expect("focus").active_side, active);
    assert!(
        left.selected.iter().any(|name| name == "keep-selected.txt"),
        "source selection lost: {:?}",
        left.selected
    );
}

fn right_names_contain(app: &App, name: &str) -> bool {
    let facts = pane_facts(app, PaneSide::Right);
    let snapshot = app.workspace_snapshot().expect("workspace");
    let pane = pane_snapshot(&snapshot, PaneSide::Right);
    let window = app
        .shell
        .with_workspace(|ws, reg, km| {
            query_list_window(
                ws,
                reg,
                km,
                pane.active_tab,
                &WindowRequest { offset: 0, len: 64 },
            )
        })
        .expect("right window");
    let _ = facts;
    window.rows.iter().any(|row| row.name == name)
}

#[test]
fn favorites_6_6_resize_keeps_duplicate_label_and_bounds_the_query() {
    let root = tempfile::tempdir().expect("root");
    let side_a = root.path().join("marker-a-path");
    let side_b = root.path().join("marker-b-path");
    std::fs::create_dir(&side_a).unwrap();
    std::fs::create_dir(&side_b).unwrap();
    std::fs::write(side_a.join("from-a.txt"), b"a").unwrap();
    std::fs::write(side_b.join("from-b.txt"), b"b").unwrap();
    let mut app = open_at(root.path());
    add_favorite(&mut app, "QQ-label", &side_a, None);
    add_favorite(&mut app, "QQ-label", &side_b, None);
    app.handle_resize(90, 12);
    open_picker(&mut app);
    type_text(&mut app, "QQ");
    app.handle_key(press(KeyCode::Down, KeyModifiers::NONE));
    let before_resize = render(&mut app, 90, 12);
    assert!(
        before_resize.contains("marker-b-path"),
        "full target of the second duplicate must be inspectable: {before_resize}"
    );
    assert!(
        before_resize.contains("Search: QQ"),
        "query must stay visible: {before_resize}"
    );
    app.handle_resize(90, 18);
    let after_resize = render(&mut app, 90, 18);
    assert!(
        after_resize.contains("Search: QQ") && after_resize.contains("marker-b-path"),
        "resize must keep the query and the selected full target: {after_resize}"
    );
    let small = requested_len_from_screen(&before_resize);
    let large = requested_len_from_screen(&after_resize);
    assert_eq!(
        large.saturating_sub(small),
        u32::from(18u16 - 12u16),
        "query length must follow the viewport delta, small {small} large {large}"
    );
    assert!(
        large < 50,
        "a 18-row terminal must not request the default 50-row page, got {large}"
    );
    app.handle_key(press(KeyCode::Enter, KeyModifiers::NONE));
    wait_until(|| {
        pane_facts(&app, PaneSide::Left)
            .path
            .contains("marker-b-path")
    });
    assert!(
        right_or_left_has(&app, PaneSide::Left, "from-b.txt"),
        "opening after resize must reach the selected duplicate, not the other label"
    );
}

fn requested_len_from_screen(screen: &str) -> u32 {
    let line = screen
        .lines()
        .find_map(|line| line.trim().strip_prefix("Rows:"))
        .expect("picker must report the bounded query length it requested");
    line.trim().parse().expect("row length")
}

fn right_or_left_has(app: &App, side: PaneSide, name: &str) -> bool {
    let snapshot = app.workspace_snapshot().expect("workspace");
    let pane = pane_snapshot(&snapshot, side);
    let window = app
        .shell
        .with_workspace(|ws, reg, km| {
            query_list_window(
                ws,
                reg,
                km,
                pane.active_tab,
                &WindowRequest { offset: 0, len: 64 },
            )
        })
        .expect("window");
    window.rows.iter().any(|row| row.name == name)
}

#[test]
fn favorites_6_6_quick_key_opens_off_page_favorite() {
    let root = tempfile::tempdir().expect("root");
    let mut folders = Vec::new();
    for index in 0..4 {
        let folder = root.path().join(format!("fill-{index}"));
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join(format!("fill-file-{index}.txt")), b"f").unwrap();
        folders.push(folder);
    }
    let slot = root.path().join("slot-dir");
    std::fs::create_dir(&slot).unwrap();
    std::fs::write(slot.join("slot-only.txt"), b"slot").unwrap();
    let mut app = open_at(root.path());
    for (index, folder) in folders.iter().enumerate() {
        add_favorite(&mut app, &format!("Fill{index}"), folder, None);
    }
    add_favorite(&mut app, "SlotTarget", &slot, Some(1));
    app.handle_resize(80, 8);
    open_picker(&mut app);
    let screen = render(&mut app, 80, 8);
    assert!(
        !screen.contains("SlotTarget"),
        "the quick-key favorite must sit outside this viewport: {screen}"
    );
    app.handle_key(press(KeyCode::Char('1'), KeyModifiers::CONTROL));
    wait_until(|| pane_facts(&app, PaneSide::Left).path.contains("slot-dir"));
    assert!(
        right_or_left_has(&app, PaneSide::Left, "slot-only.txt"),
        "Ctrl+1 must open the saved quick-key target, not the visible row"
    );
}

#[test]
fn favorites_6_6_warm_search_does_not_call_the_target_provider() {
    let root = tempfile::tempdir().expect("root");
    let dest = root.path().join("warm-dest");
    std::fs::create_dir(&dest).unwrap();
    std::fs::write(dest.join("warm-file.txt"), b"w").unwrap();
    let mut app = open_at(root.path());
    add_favorite(&mut app, "WarmPlace", &dest, None);
    let counter = mount_counter(&mut app, &dest);
    app.handle_resize(80, 16);
    open_picker(&mut app);
    type_text(&mut app, "Warm");
    let _ = render(&mut app, 80, 16);
    assert_eq!(
        counter.lists.load(Ordering::SeqCst),
        0,
        "warm search must not list the favorite target"
    );
    assert_eq!(
        counter.metadata.load(Ordering::SeqCst),
        0,
        "warm search must not stat the favorite target"
    );
    app.handle_key(press(KeyCode::Enter, KeyModifiers::NONE));
    wait_until(|| {
        counter.lists.load(Ordering::SeqCst) + counter.metadata.load(Ordering::SeqCst) > 0
    });
    let expected_path = VPath::from_os_path(&std::fs::canonicalize(&dest).expect("favorite path"))
        .expect("logical favorite path")
        .display();
    wait_until(|| {
        pane_facts(&app, PaneSide::Left).path == expected_path
            && right_or_left_has(&app, PaneSide::Left, "warm-file.txt")
    });
    assert!(
        right_or_left_has(&app, PaneSide::Left, "warm-file.txt"),
        "opening the same favorite must still reach its folder"
    );
}

struct CallCounter {
    inner: Arc<dyn VfsProvider + Send + Sync>,
    base: VPath,
    lists: AtomicUsize,
    metadata: AtomicUsize,
}

fn mount_counter(app: &mut App, folder: &Path) -> Arc<CallCounter> {
    let canonical = std::fs::canonicalize(folder).expect("canonical");
    let root = VPath::from_os_path(&canonical).expect("vpath");
    let (inner, base) = app
        .shell
        .with_workspace(|ws, _, _| ws.mounted_provider().resolve(&root).expect("provider"));
    let counter = Arc::new(CallCounter {
        inner,
        base,
        lists: AtomicUsize::new(0),
        metadata: AtomicUsize::new(0),
    });
    app.shell
        .with_workspace_mut(|ws, _| ws.mounted_provider().mount(root, counter.clone()));
    counter
}

impl CallCounter {
    fn absolute(&self, relative: &VPath) -> VPath {
        let mut path = self.base.clone();
        for segment in relative.segments() {
            path.push(segment.clone());
        }
        path
    }
}

impl VfsProvider for CallCounter {
    fn capabilities(&self) -> helm_vfs::Capabilities {
        self.inner.capabilities()
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::Local
    }

    fn list(&self, path: &VPath, opts: ListOptions) -> helm_vfs::Result<helm_vfs::ListingStream> {
        self.lists.fetch_add(1, Ordering::SeqCst);
        self.inner.list(&self.absolute(path), opts)
    }

    fn metadata(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::Metadata> {
        self.metadata.fetch_add(1, Ordering::SeqCst);
        self.inner.metadata(&self.absolute(path))
    }

    fn read(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::ReadHandle> {
        self.inner.read(&self.absolute(path))
    }

    fn watch(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::WatchStream> {
        self.inner.watch(&self.absolute(path))
    }

    fn to_os_path(&self, path: &VPath) -> helm_vfs::Result<PathBuf> {
        self.inner.to_os_path(&self.absolute(path))
    }

    fn project_os_path(&self, path: &VPath) -> helm_vfs::Result<PathBuf> {
        self.inner.project_os_path(&self.absolute(path))
    }
}

#[test]
fn favorites_6_6_source_filters_follow_saved_order_not_a_terminal_sort() {
    let root = tempfile::tempdir().expect("root");
    let zeta = root.path().join("zeta-dir");
    let alpha = root.path().join("alpha-dir");
    let recent = root.path().join("recent-only");
    std::fs::create_dir(&zeta).unwrap();
    std::fs::create_dir(&alpha).unwrap();
    std::fs::create_dir(&recent).unwrap();
    std::fs::write(zeta.join("zeta.txt"), b"z").unwrap();
    std::fs::write(alpha.join("alpha.txt"), b"a").unwrap();
    std::fs::write(recent.join("recent.txt"), b"r").unwrap();
    let mut app = open_at(root.path());
    add_favorite(&mut app, "zeta-label", &zeta, None);
    add_favorite(&mut app, "alpha-label", &alpha, None);
    enter(&mut app, "recent-only");
    app.execute_command("nav.parent", serde_json::Value::Null)
        .expect("parent");
    settle(&app);
    app.handle_resize(100, 24);
    open_picker(&mut app);
    let all = render(&mut app, 100, 24);
    let zeta_at = all.find("zeta-label").expect("saved zeta row");
    let alpha_at = all.find("alpha-label").expect("saved alpha row");
    assert!(zeta_at < alpha_at, "empty All must keep saved order: {all}");
    app.handle_key(press(KeyCode::F(2), KeyModifiers::NONE));
    let favorites = render(&mut app, 100, 24);
    assert!(
        favorites.contains("Source: Favorites") && !favorites.contains("recent-only"),
        "favorites filter must drop the recent-only folder: {favorites}"
    );
    let zeta_at = favorites.find("zeta-label").expect("zeta");
    let alpha_at = favorites.find("alpha-label").expect("alpha");
    assert!(
        zeta_at < alpha_at,
        "favorites filter must not re-sort: {favorites}"
    );
    app.handle_key(press(KeyCode::F(2), KeyModifiers::NONE));
    let recent_screen = render(&mut app, 100, 24);
    assert!(
        recent_screen.contains("Source: Recent") && recent_screen.contains("recent-only"),
        "recent filter must show the visited folder: {recent_screen}"
    );
    let picker_ids = row_ids_from_screen(&recent_screen);
    let core_ids = core_row_ids(
        &app,
        FolderSearchArgs {
            text: String::new(),
            source: FolderSearchSource::Recent,
            offset: 0,
            len: requested_len_from_screen(&recent_screen),
            expected_revision: None,
            mode: helm_api::FolderSearchMode::Browse,
            generation: 0,
        },
    );
    assert_eq!(
        picker_ids, core_ids,
        "terminal must display core's recent order"
    );
}

fn row_ids_from_screen(screen: &str) -> Vec<String> {
    screen
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Id:"))
        .filter_map(|id| id.split_whitespace().next().map(str::to_string))
        .collect()
}

#[test]
fn favorites_6_6_completion_stays_local_and_does_not_navigate() {
    let root = tempfile::tempdir().expect("root");
    let parent = root.path().join("comp");
    std::fs::create_dir(&parent).unwrap();
    std::fs::create_dir(parent.join("unique-child")).unwrap();
    let mut app = open_at(root.path());
    app.handle_resize(100, 24);
    let before = pane_facts(&app, PaneSide::Left);
    open_picker(&mut app);
    let mut explicit = parent.display().to_string().replace('/', "\\");
    if !explicit.ends_with('\\') {
        explicit.push('\\');
    }
    type_text(&mut app, &explicit);
    app.handle_key(press(KeyCode::Char('i'), KeyModifiers::CONTROL));
    let mut last = String::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !last.contains("unique-child") {
        last = render(&mut app, 100, 24);
        assert!(
            Instant::now() < deadline,
            "local completion did not return unique-child: {last}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let after = pane_facts(&app, PaneSide::Left);
    assert_eq!(after.path, before.path);
    assert_eq!(after.tab, before.tab);
    assert_eq!(after.cursor_name, before.cursor_name);
}

#[test]
fn favorites_6_6_palette_discovers_the_picker() {
    let root = tempfile::tempdir().expect("root");
    let mut app = open_at(root.path());
    app.handle_resize(100, 30);
    app.handle_chord(Chord::from_str("Ctrl+P").expect("palette"));
    assert!(
        format!("{:?}", app.mode()).contains("Palette"),
        "palette should open first"
    );
    type_text(&mut app, "hotlist.go");
    for _ in 0..40 {
        if app
            .palette
            .as_ref()
            .and_then(|palette| palette.selected_id())
            == Some("hotlist.go")
        {
            break;
        }
        app.handle_key(press(KeyCode::Down, KeyModifiers::NONE));
    }
    assert_eq!(
        app.palette
            .as_ref()
            .and_then(|palette| palette.selected_id()),
        Some("hotlist.go"),
        "command discovery must be able to select hotlist.go"
    );
    let before = app.workspace_snapshot().expect("before");
    app.handle_key(press(KeyCode::Enter, KeyModifiers::NONE));
    assert!(
        format!("{:?}", app.mode()).contains("Favorites"),
        "palette execution of hotlist.go must open the picker, got {:?}",
        app.mode()
    );
    assert_eq!(app.workspace_snapshot().expect("after"), before);
}

#[test]
fn favorites_6_6_new_tab_and_existing_tab_use_captured_identity() {
    let root = tempfile::tempdir().expect("root");
    let dest = root.path().join("new-tab-dir");
    let other = root.path().join("open-tab-dir");
    std::fs::create_dir(&dest).unwrap();
    std::fs::create_dir(&other).unwrap();
    std::fs::write(dest.join("new-tab-file.txt"), b"n").unwrap();
    std::fs::write(other.join("open-tab-file.txt"), b"o").unwrap();
    let mut app = open_at(root.path());
    app.handle_resize(100, 24);
    enter(&mut app, "open-tab-dir");
    app.execute_command("tab.new", serde_json::Value::Null)
        .expect("tab");
    settle(&app);
    app.execute_command("nav.parent", serde_json::Value::Null)
        .expect("back to root on the new tab");
    settle(&app);
    let source = pane_facts(&app, PaneSide::Left);
    add_favorite(&mut app, "NewTabDest", &dest, None);
    open_picker(&mut app);
    type_text(&mut app, "NewTab");
    app.handle_key(press(KeyCode::Char('n'), KeyModifiers::CONTROL));
    wait_until(|| {
        let snapshot = app.workspace_snapshot().expect("tabs");
        snapshot.left.tabs.len() > 2
            && pane_facts(&app, PaneSide::Left)
                .path
                .contains("new-tab-dir")
    });
    let snapshot = app.workspace_snapshot().expect("after new tab");
    let kept = snapshot
        .left
        .tabs
        .iter()
        .find(|tab| tab.tab == source.tab)
        .expect("source tab remains");
    assert_eq!(
        kept.path.as_ref().map(|path| path.as_str()),
        Some(source.path.as_str())
    );
    app.handle_chord(Chord::from_str("Ctrl+D").expect("picker"));
    type_text(&mut app, "open-tab-dir");
    for _ in 0..3 {
        app.handle_key(press(KeyCode::F(2), KeyModifiers::NONE));
    }
    app.handle_key(press(KeyCode::Char('e'), KeyModifiers::CONTROL));
    wait_until(|| {
        pane_facts(&app, PaneSide::Left)
            .path
            .contains("open-tab-dir")
    });
    assert!(
        right_or_left_has(&app, PaneSide::Left, "open-tab-file.txt"),
        "existing-tab action must switch to the captured tab"
    );
}
