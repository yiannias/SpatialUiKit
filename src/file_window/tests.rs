use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

type Browser = FileWindowState<u8, String, Vec<u8>>;

fn plans() -> PathBuf {
    std::path::absolute("plans").unwrap()
}

fn row(name: &str) -> DirectoryEntry<u8> {
    DirectoryEntry {
        name: name.into(),
        path: plans().join(name),
        is_dir: false,
        kind: 1,
        modified: None,
        size: 0,
    }
}

fn folder(name: &str) -> DirectoryEntry<u8> {
    DirectoryEntry {
        is_dir: true,
        kind: 0,
        ..row(name)
    }
}

fn file_type(suffixes: &str) -> FileType {
    FileType {
        label: suffixes.into(),
        extensions: suffixes.into(),
    }
}

fn open() -> (Browser, ListingRequest) {
    Browser::new(
        "plans".into(),
        Mode::Open,
        vec![file_type(".one;.two"), file_type(".two")],
    )
}

fn save() -> (Browser, ListingRequest) {
    Browser::new(
        "plans".into(),
        Mode::Save(EntryFilter::new(["one", "two"])),
        vec![file_type(".one"), file_type(".two")],
    )
}

fn names(rows: &[DirectoryEntry<u8>]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn visit_branches_only_when_the_folder_changes() {
    use Direction::*;
    let mut history = NavHistory::new("plans".into());
    assert!(history.navigate(Back).is_none());
    assert!(history.navigate(Up).is_none());
    history.visit("plans/a".into());
    history.visit("plans/b".into());
    assert_eq!(history.navigate(Back), Some(Path::new("plans/a")));
    history.visit("plans/a".into());
    assert_eq!(history.navigate(Forward), Some(Path::new("plans/b")));
    assert_eq!(history.navigate(Back), Some(Path::new("plans/a")));
    assert_eq!(history.navigate(Up), Some(Path::new("plans")));
    assert!(history.navigate(Forward).is_none());
    assert_eq!(history.navigate(Back), Some(Path::new("plans/a")));
    history.visit("other".into());
    assert!(history.destination(Forward).is_none());
}

#[test]
fn breadcrumb_fitting_keeps_targets_and_reserves_the_final_label() {
    let trail = pathbar_segments(Path::new("project/abc/leaf"));
    assert_eq!(trail.len(), 3);
    assert_eq!(trail[1].target.as_deref(), Some(Path::new("project/abc")));
    let fit =
        |width| collapse_segments_by_width(&trail, width, |text| text.chars().count() as f32, 1.0);
    assert_eq!(fit(16.0), trail);
    let shortened = fit(10.0);
    assert_eq!(shortened[0].target, None);
    assert_eq!(shortened[0].label, "…");
    assert_eq!(&shortened[1..], &trail[1..]);
    assert_eq!(fit(4.0), trail[2..]);
    let clipped = fit(1.0);
    assert_eq!(clipped.len(), 2);
    assert_eq!(clipped[1], trail[2]);
    assert!(pathbar_segments(Path::new("")).is_empty());
}

#[cfg(windows)]
#[test]
fn windows_roots_are_single_destinations_without_a_parent() {
    for (path, root) in [
        (r"Q:\plans", r"Q:\"),
        (r"\\server\share\plans", r"\\server\share"),
    ] {
        let parts = pathbar_segments(Path::new(path));
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].label, root);
        let mut history = NavHistory::new(path.into());
        assert_eq!(history.navigate(Direction::Up), parts[0].target.as_deref());
        assert!(history.navigate(Direction::Up).is_none());
    }
}

#[test]
fn name_order_is_natural_stable_and_independent_of_number_size() {
    let huge = format!("sheet1{}", "0".repeat(64));
    let mut rows = vec![
        row(&huge),
        row("Sheet10"),
        row("sheet02"),
        row("SHEET2"),
        folder("Z"),
        row("sheet"),
    ];
    Sort::default().apply(&mut rows);
    assert_eq!(
        names(&rows),
        ["Z", "sheet", "sheet02", "SHEET2", "Sheet10", huge.as_str()]
    );
    Sort::default().clicked(SortKey::Name).apply(&mut rows);
    assert_eq!(
        names(&rows),
        ["Z", huge.as_str(), "Sheet10", "sheet02", "SHEET2", "sheet"]
    );
}

#[test]
fn columns_reset_to_ascending_and_keep_equal_and_unknown_rows_stable() {
    let mut rows = vec![row("c"), row("b"), row("a"), folder("f")];
    rows[0].kind = 2;
    rows[1].size = 4;
    rows[0].modified = Some(UNIX_EPOCH);
    rows[2].modified = Some(UNIX_EPOCH + Duration::from_secs(1));
    let mut sort = Sort::default();
    for (key, expected) in [
        (SortKey::Size, ["f", "c", "a", "b"]),
        (SortKey::Size, ["f", "b", "c", "a"]),
        (SortKey::Kind, ["f", "b", "a", "c"]),
        (SortKey::Modified, ["f", "c", "a", "b"]),
        (SortKey::Modified, ["f", "a", "c", "b"]),
    ] {
        sort = sort.clicked(key);
        sort.apply(&mut rows);
        assert_eq!(names(&rows), expected);
    }
}

#[test]
fn byte_labels_round_only_after_crossing_each_unit_boundary() {
    for (size, label) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1 KB"),
        (1025, "2 KB"),
        (1_048_575, "1024 KB"),
        (1_048_576, "1.0 MB"),
        (1_572_864, "1.5 MB"),
    ] {
        assert_eq!(format_size(size), label);
    }
}

#[test]
fn filter_uses_the_path_and_always_includes_directories() {
    let filter = EntryFilter::new([".ONE", "two", ""]);
    let mut entry = row("test.TwO");
    entry.name = "short label".into();
    assert!(filter.accepts(&entry));
    assert!(filter.accepts(&folder("docs.pdf")));
    assert!(!filter.accepts(&row("one")));
    assert!(!filter.accepts(&row("item.one.bak")));
    assert!(EntryFilter::new([".", ""]).accepts(&row("item")));
}

#[test]
fn validation_rejects_device_names_and_reports_distinct_bad_characters_in_order() {
    use FileNameError::*;
    for name in ["", " \t "] {
        assert_eq!(validate_file_name(name), Err(Empty));
    }
    assert_eq!(
        validate_file_name("a?b?*:\u{1}/"),
        Err(IllegalCharacters("?*:\u{1}/".into()))
    );
    for name in ["a\\b", "x|y", "a<b>", "a\"b", "a\u{1f}b"] {
        assert!(matches!(
            validate_file_name(name),
            Err(IllegalCharacters(_))
        ));
    }
    for name in ["con.one", "Lpt9", "com1.txt", "NUL", "aux", "prn"] {
        assert_eq!(validate_file_name(name), Err(ReservedName(name.into())));
    }
    for name in ["com0", "lpt10", "Plan 1.2", "中"] {
        assert!(validate_file_name(name).is_ok());
    }
    assert!(validate_file_name(&"x".repeat(255)).is_ok());
    assert_eq!(validate_file_name(&"é".repeat(128)), Err(TooLong));
    for name in ["file.", "name "] {
        assert_eq!(validate_file_name(name), Err(TrailingSpaceOrDot));
    }
}

#[test]
fn normalized_target_is_the_only_path_checked_for_replacement() {
    let kind = file_type(".one;.two");
    let known = ["two", "bak"];
    for (typed, expected) in [
        ("Plan 1.2", "Plan 1.2.one"),
        ("PLAN.ONE.one.BAK", "PLAN.one"),
        ("Planone", "Plan.one"),
        ("one", "one.one"),
        ("A.TWO", "A.one"),
        ("a.extra", "a.extra.one"),
        ("図.one", "図.one"),
        (".one", ".one.one"),
    ] {
        assert_eq!(kind.apply_extension(typed, &known), expected);
    }
    let folder = Path::new("plans");
    let expected = folder.join("Plan.one");
    let result = decide_save(folder, "Plan.one.bak", &kind, &known, |path| {
        assert_eq!(path, expected);
        true
    });
    assert_eq!(result, Ok(SaveDecision::NeedsReplaceConfirmation(expected)));
    assert_eq!(
        decide_save(folder, "new", &kind, &known, |_| false),
        Ok(SaveDecision::Save(folder.join("new.one")))
    );
    assert_eq!(
        decide_save(folder, "?", &kind, &known, |_| panic!(
            "invalid name reached the host"
        )),
        Err(FileNameError::IllegalCharacters("?".into()))
    );
}

#[test]
fn open_changes_filter_but_save_changes_only_the_target() {
    let rows = vec![row("A.ONE"), row("B.two"), row("C.bak"), folder("sub")];
    let (mut browser, first) = open();
    assert!(!browser.focus_file_name);
    assert_eq!(first.folder(), plans());
    assert_eq!(first.sort(), Sort::default());
    assert!(first.filter().accepts(&rows[0]));
    assert!(browser.finish_listing(&first, Ok(rows.clone())));
    assert_eq!(names(browser.entries()), ["sub", "A.ONE", "B.two"]);
    browser.file_name = "A.ONE".into();
    assert_eq!(
        browser.target(&["one", "two"]).unwrap(),
        plans().join("A.ONE")
    );
    assert!(browser.choose_type(0).is_none());
    assert!(browser.choose_type(2).is_none());
    let second = browser.choose_type(1).unwrap();
    assert!(!second.filter().accepts(&rows[0]));
    assert!(browser.entries().is_empty());
    assert!(browser.finish_listing(&second, Ok(rows.clone())));
    assert_eq!(names(browser.entries()), ["sub", "B.two"]);

    let (mut browser, request) = save();
    assert!(browser.focus_file_name);
    assert!(browser.finish_listing(&request, Ok(rows)));
    browser.file_name = "A.ONE".into();
    assert!(browser.choose_type(1).is_none());
    assert_eq!(browser.type_index(), 1);
    assert_eq!(names(browser.entries()), ["sub", "A.ONE", "B.two"]);
    assert_eq!(
        browser.target(&["one", "two"]).unwrap(),
        plans().join("A.two")
    );
    assert!(!browser.loading());
}

#[test]
fn late_listing_after_a_round_trip_cannot_replace_current_rows_or_errors() {
    let (mut browser, first) = open();
    let other = browser.visit("other".into());
    let latest = browser.navigate(Direction::Back).unwrap();
    assert_eq!(first.folder(), latest.folder());
    assert!(!browser.finish_listing(&first, Ok(vec![row("old.one")])));
    assert!(!browser.finish_listing(&other, Err("obsolete".into())));
    assert!(browser.loading());
    assert!(browser.error.is_none());
    browser.sort_by(SortKey::Name);
    assert!(browser.finish_listing(&latest.clone(), Ok(vec![row("2.one"), row("10.one")])));
    assert!(!browser.loading());
    assert_eq!(names(browser.entries()), ["10.one", "2.one"]);
    assert!(!browser.finish_listing(&latest, Err("duplicate".into())));
    assert!(browser.error.is_none());
    let retry = browser.refresh();
    let (_, different_window) = open();
    assert!(!browser.finish_listing(&different_window, Ok(vec![])));
    assert!(browser.finish_listing(&retry, Err("unavailable".into())));
    assert_eq!(browser.error.as_deref(), Some("unavailable"));
    assert!(!browser.loading());
    browser.refresh();
    assert!(browser.error.is_none());
}

#[test]
fn search_keeps_original_row_indices_and_folder_selection_keeps_the_draft() {
    let (mut browser, request) = open();
    browser.finish_listing(
        &request,
        Ok(vec![folder("sub"), row("A.one"), row("B.two")]),
    );
    browser.search = "b.TW".into();
    let hits: Vec<_> = browser.visible().map(|(index, _)| index).collect();
    assert_eq!(hits, [2]);
    let selected = browser.select(hits[0], true, true);
    assert!(selected.preview.is_some() && selected.thumbnail.is_some());
    assert_eq!(browser.file_name, "B.two");
    let repeated = browser.select(2, true, true);
    assert!(repeated.preview.is_none() && repeated.thumbnail.is_none());
    browser.search.clear();
    assert_eq!(browser.visible().count(), 3);
    let folder = browser.select(0, true, true);
    assert!(folder.preview.is_none() && folder.thumbnail.is_none());
    assert!(!browser.preview_pending());
    assert_eq!(browser.file_name, "B.two");
    assert!(!browser.finish_preview(&selected.preview.unwrap(), Ok("late".into())));
    assert!(browser.preview().is_none());
}

#[test]
fn preview_identity_survives_reselection_and_rejects_duplicate_results() {
    let (mut browser, request) = open();
    browser.finish_listing(&request, Ok(vec![row("A.one"), row("B.one")]));
    let a = browser.select(0, true, false).preview.unwrap();
    let b = browser.select(1, true, false).preview.unwrap();
    let current = browser.select(0, true, false).preview.unwrap();
    assert_eq!(current.path(), a.path());
    assert!(!browser.finish_preview(&a, Ok("old".into())));
    assert!(!browser.finish_preview(&b, Err("late".into())));
    assert!(browser.error.is_none() && browser.preview_pending());
    assert!(browser.finish_preview(&current, Ok("current".into())));
    assert!(!browser.finish_preview(&current, Err("duplicate".into())));
    assert_eq!(browser.preview().map(String::as_str), Some("current"));
    let next = browser.select(1, true, false).preview.unwrap();
    assert!(browser.preview().is_none());
    assert!(browser.finish_preview(&next, Err("unreadable".into())));
    assert_eq!(browser.error.as_deref(), Some("unreadable"));
    assert!(!browser.preview_pending());
}

#[test]
fn thumbnail_misses_are_cached_and_failed_dispatch_can_retry() {
    let (mut browser, request) = open();
    let mut other = row("B.two");
    other.kind = 2;
    browser.finish_listing(&request, Ok(vec![folder("sub"), row("A.one"), other]));
    assert!(browser.missing_thumbnails(|_| true).is_empty());
    browser.thumbnails = true;
    let tiles = browser.missing_thumbnails(|kind| *kind == 1);
    assert_eq!(tiles.len(), 1);
    assert!(browser.select(1, false, true).thumbnail.is_none());
    assert!(browser.cancel_thumbnail(&tiles[0]));
    let retry = browser.missing_thumbnails(|kind| *kind == 1).pop().unwrap();
    assert!(!browser.finish_thumbnail(&tiles[0], Some(vec![9])));
    assert!(browser.finish_thumbnail(&retry, None));
    assert_eq!(browser.thumbnail_cache().get(retry.path()), Some(&None));
    assert!(browser.missing_thumbnails(|kind| *kind == 1).is_empty());
    let external = PathBuf::from("outside.one");
    let old = browser.request_thumbnail(external.clone()).unwrap();
    browser.refresh();
    assert!(browser.thumbnail_cache().is_empty());
    let current = browser.request_thumbnail(external.clone()).unwrap();
    assert!(!browser.finish_thumbnail(&old, Some(vec![1])));
    assert!(browser.finish_thumbnail(&current, Some(vec![2])));
    assert_eq!(browser.thumbnail_cache()[&external], Some(vec![2]));
}

#[test]
fn preview_and_image_are_independent_in_either_completion_order() {
    for first_image in [true, false] {
        let (mut browser, request) = open();
        browser.finish_listing(&request, Ok(vec![row("A.one")]));
        let work = browser.select(0, true, true);
        let preview = work.preview.unwrap();
        let image = work.thumbnail.unwrap();
        if first_image {
            assert!(browser.finish_thumbnail(&image, Some(vec![7])));
        }
        assert!(browser.finish_preview(&preview, Ok("metadata".into())));
        if !first_image {
            assert!(browser.finish_thumbnail(&image, Some(vec![7])));
        }
        assert_eq!(browser.preview().unwrap(), "metadata");
        assert_eq!(
            browser.thumbnail_cache()[browser.selected().unwrap()],
            Some(vec![7])
        );
        browser.visit("other".into());
        assert!(browser.selected().is_none() && browser.preview().is_none());
        assert!(browser.thumbnail_cache().is_empty());
    }
}

#[test]
fn activating_a_file_in_save_mode_never_submits_the_dialog() {
    let (mut browser, listing) = save();
    browser.finish_listing(&listing, Ok(vec![row("A.one"), folder("sub")]));
    assert!(browser.activate_row(1).is_none());
    assert!(matches!(
        browser.activate_row(0),
        Some(Activation::Navigate(_))
    ));
    assert_eq!(browser.history().current(), plans().join("sub"));
    let star = PathBuf::from("favorites/Draft.two");
    assert!(matches!(
        browser.activate_place(star.clone(), false),
        Some(Activation::Navigate(_))
    ));
    assert_eq!(browser.file_name, "Draft.two");
    assert_eq!(browser.history().current(), Path::new("favorites"));
    let (mut browser, listing) = open();
    assert!(
        matches!(browser.activate_place(star.clone(),false),Some(Activation::Open(path)) if path==star)
    );
    browser.finish_listing(&listing, Ok(vec![row("A.one")]));
    assert!(
        matches!(browser.activate_row(0),Some(Activation::Open(path)) if path==plans().join("A.one"))
    );
}

#[test]
fn save_ignores_a_file_place_with_no_directory() {
    let (mut state, original) = save();
    state.file_name = "Draft.one".into();
    assert!(state.activate_place("plan.sds".into(), false).is_none());
    assert_eq!(state.history().current(), original.folder());
    assert_eq!(state.file_name, "Draft.one");
    assert!(state.finish_listing(&original, Ok(vec![])));
    assert!(state.navigate(Direction::Back).is_none());
}

#[test]
fn dot_start_uses_the_current_directory_and_allows_up() {
    let (mut state, request) = Browser::new(".".into(), Mode::Open, vec![]);
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(request.folder(), cwd);
    assert_eq!(state.history().current(), cwd);
    assert_eq!(
        state.navigate(Direction::Up).unwrap().folder(),
        cwd.parent().unwrap()
    );
}

#[test]
fn standard_save_endings_survive_an_incomplete_host_list() {
    let kind = file_type(".sds");
    assert_eq!(
        kind.apply_extension("plan.sds.bak", &["sds", "dwg"]),
        "plan.sds"
    );
    for ext in "sds dwg dxf dws dwt bak sv$ pdf png jpg jpeg tif tiff bmp webp gif svg csv json pat ctb stb lin txt".split_whitespace(){
        assert_eq!(kind.apply_extension(&format!("plan.{}",ext.to_ascii_uppercase()),&[]),"plan.sds","{ext}");
    }
    assert_eq!(
        kind.apply_extension("plan.2.custom", &[".custom"]),
        "plan.2.sds"
    );
}

#[test]
fn any_policy_replaces_unknown_endings_and_keeps_dotfiles() {
    let kind = file_type(".sds");
    let name = |typed| kind.apply_extension_with(typed, SaveExtension::Any);
    assert_eq!(name("plan.v1"), "plan.sds");
    assert_eq!(name("plan"), "plan.sds");
    assert_eq!(name(".plan"), ".plan.sds");
    assert_eq!(kind.apply_extension("plan.v1", &[]), "plan.v1.sds");
}
