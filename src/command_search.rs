//! Pure command-search mechanics: the row data, query state, ranking and
//! activation policy for a "find and run any command" palette.
//!
//! Provenance: moved from the host application's `panels/find_commands.rs` into
//! this permissively licensed kit by the same original author, with no
//! third-party code. The host still owns its command registry, effective key and
//! alias overrides, legacy name vocabulary, availability rules, execution
//! dispatch, and the floating window shell. Keeping those host-specific pieces
//! outside this module lets any host drive the same palette with its own
//! command ids and its own action type.
//!
//! Matching is ASCII-only and stable: equal-ranked rows keep registry order.

/// One runnable row, built by the host from its authoritative command registry
/// plus the user's effective bindings, so the palette never duplicates them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandEntry {
    /// The id the host dispatches (a registry id or a host-specific synthetic id).
    pub id: String,
    /// User-facing name.
    pub name: String,
    /// Category label (what the row's "where" reads).
    pub category: String,
    /// One concise line on what it does.
    pub purpose: String,
    /// The effective shortcut for the row, when one is bound.
    pub shortcut: Option<String>,
    /// Effective typed aliases (user overrides applied), for matching and display.
    pub aliases: Vec<String>,
    /// Extra words a renamed command is still known by. Matched in search,
    /// never shown as something to type.
    pub keywords: Vec<String>,
    /// False when the row cannot run right now; `unavailable_reason` says why.
    pub available: bool,
    /// Why the row cannot run right now, shown as a hover hint when unavailable.
    pub unavailable_reason: Option<String>,
}

/// The palette's query and highlight state, kept by the host between frames.
#[derive(Clone, Debug, Default)]
pub struct CommandSearchState {
    /// Whether the palette is currently shown.
    pub open: bool,
    /// What the user has typed into the search field.
    pub query: String,
    /// Selected row index into the current search results.
    pub selected: usize,
    /// Command ids of recently run commands, most recent first, capped at 8.
    pub recents: Vec<String>,
    /// Set on open so the search field takes focus once on the next render.
    pub focus_pending: bool,
}

impl CommandSearchState {
    /// Opens with an empty query and the first row selected, asking for focus.
    /// Recents survive so the empty state still offers them.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus_pending = true;
    }

    /// Records a run so the empty state offers it again. Most recent first,
    /// one entry per command, capped at 8.
    pub fn note_run(&mut self, id: &str) {
        self.recents.retain(|existing| existing != id);
        self.recents.insert(0, id.to_string());
        self.recents.truncate(8);
    }
}

/// What activating a row does. A pure decision so click, Enter and every
/// future activation path agree: an unavailable row can only explain itself,
/// never run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowActivation {
    /// Run the command through the host's ordinary dispatch.
    Run,
    /// Select the row so its reason is shown; nothing executes.
    Explain,
}

/// Decides what activating `entry` does.
pub fn activation(entry: &CommandEntry) -> RowActivation {
    if entry.available {
        RowActivation::Run
    } else {
        RowActivation::Explain
    }
}

/// Plain requests emitted by the palette body. The host maps these onto its own
/// action type, so this kit never depends on a host action enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Run the command with this host id.
    Run(String),
    /// Close the palette.
    Close,
    /// Open the host's full commands and shortcuts list.
    OpenCommandsAndShortcuts,
}

/// Height of the compact headerless palette for its current result count.
/// Eight rows at most; the empty state is deliberately taller than one row
/// because it shows a message.
pub fn window_height(result_count: usize) -> f32 {
    let rows = if result_count == 0 {
        82.0
    } else {
        result_count.min(8) as f32 * 34.0
    };
    // The body sits inside its own card frame (10 pt on each side).
    32.0 + 22.0 + 24.0 + rows + 30.0 + 20.0 + 20.0
}

/// Ranks entries for `query` using ASCII trim and lowercase: exact
/// name/id/alias/keyword, then prefix, then contains, then purpose/category;
/// ties keep registry order. An empty query lists the recents first, then the
/// remaining commands in registry order (the approved short recent list).
pub fn search<'a>(
    entries: &'a [CommandEntry],
    query: &str,
    recents: &[String],
) -> Vec<&'a CommandEntry> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        let mut out: Vec<&CommandEntry> = Vec::new();
        for id in recents {
            if let Some(entry) = entries.iter().find(|entry| &entry.id == id) {
                out.push(entry);
            }
        }
        for entry in entries {
            if !out.iter().any(|seen| seen.id == entry.id) {
                out.push(entry);
            }
        }
        return out;
    }
    let mut scored: Vec<(u8, usize, &CommandEntry)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let name = entry.name.to_ascii_lowercase();
        let aliases: Vec<String> = entry
            .aliases
            .iter()
            .map(|alias| alias.to_ascii_lowercase())
            .collect();
        let id = entry.id.to_ascii_lowercase();
        let keywords: Vec<String> = entry
            .keywords
            .iter()
            .map(|keyword| keyword.to_ascii_lowercase())
            .collect();
        let score = if name == query
            || id == query
            || aliases.iter().any(|alias| *alias == query)
            || keywords.iter().any(|keyword| *keyword == query)
        {
            0
        } else if name.starts_with(&query)
            || id.starts_with(&query)
            || aliases.iter().any(|alias| alias.starts_with(&query))
            || keywords.iter().any(|keyword| keyword.starts_with(&query))
        {
            1
        } else if name.contains(&query)
            || id.contains(&query)
            || aliases.iter().any(|alias| alias.contains(&query))
            || keywords.iter().any(|keyword| keyword.contains(&query))
        {
            2
        } else if entry.purpose.to_ascii_lowercase().contains(&query)
            || entry.category.to_ascii_lowercase().contains(&query)
        {
            3
        } else {
            continue;
        };
        scored.push((score, index, entry));
    }
    scored.sort_by_key(|(score, index, _)| (*score, *index));
    scored.into_iter().map(|(_, _, entry)| entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        id: &str,
        name: &str,
        category: &str,
        purpose: &str,
        aliases: &[&str],
    ) -> CommandEntry {
        CommandEntry {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            purpose: purpose.into(),
            shortcut: None,
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            keywords: Vec::new(),
            available: true,
            unavailable_reason: None,
        }
    }

    fn registry() -> Vec<CommandEntry> {
        vec![
            entry("line", "Line", "Draw", "Draw straight segments", &["l"]),
            entry("copy", "Copy", "Modify", "Copy objects", &["cp"]),
            entry(
                "clipboard.copy",
                "Copy",
                "Edit",
                "Copy to the clipboard",
                &[],
            ),
            entry(
                "zoom_extents",
                "Zoom Extents",
                "View",
                "Fit the drawing",
                &["ze"],
            ),
            entry("circle", "Circle", "Draw", "Draw circles", &["c"]),
        ]
    }

    fn with_keywords(id: &str, name: &str, keywords: &[&str]) -> CommandEntry {
        let mut entry = entry(id, name, "Misc", "", &[]);
        entry.keywords = keywords.iter().map(|word| (*word).to_string()).collect();
        entry
    }

    fn ids(entries: &[CommandEntry], query: &str, recents: &[String]) -> Vec<String> {
        search(entries, query, recents)
            .into_iter()
            .map(|entry| entry.id.clone())
            .collect()
    }

    #[test]
    fn search_orders_exact_prefix_contains_then_purpose_and_category_with_registry_ties() {
        let entries = vec![
            entry("p0", "Replace Plan", "Misc", "", &[]),
            entry("p1", "Planner", "Misc", "", &[]),
            entry("plan", "Zed", "Misc", "", &[]),
            entry("p3", "Other", "Misc", "make a plan", &[]),
            entry("p4", "Plan", "Misc", "", &[]),
            entry("p5", "Other Two", "Plan Tools", "", &[]),
        ];

        assert_eq!(
            ids(&entries, "plan", &[]),
            ["plan", "p4", "p1", "p0", "p3", "p5"]
        );
        assert_eq!(
            ids(&entries, "  PLAN  ", &[]),
            ["plan", "p4", "p1", "p0", "p3", "p5"]
        );
    }

    #[test]
    fn search_ranks_alias_keyword_and_id_matches_like_names() {
        let entries = vec![
            entry("a0", "N0", "Misc", "", &["qqq"]),
            entry("a1", "N1", "Misc", "", &["xxqq"]),
            with_keywords("a2", "N2", &["qq"]),
            entry("a3", "N3", "Misc", "", &["QQ"]),
            entry("qq_id", "N4", "Misc", "", &[]),
            entry("xqq_id", "N5", "Misc", "", &[]),
        ];

        assert_eq!(
            ids(&entries, "qq", &[]),
            ["a2", "a3", "a0", "qq_id", "a1", "xqq_id"]
        );
    }

    #[test]
    fn ranking_ties_keep_registry_order_at_every_tier() {
        let entries = vec![
            entry("purpose_first", "Zebra", "Misc", "find a line", &[]),
            entry("contains_first", "Outline", "Misc", "", &[]),
            entry("prefix_first", "Line Weight", "Misc", "", &[]),
            entry("exact_alias", "Nothing", "Misc", "", &["LINE"]),
            entry("prefix_alias", "Other", "Misc", "", &["lines"]),
            entry("contains_keyword", "Another", "Misc", "", &[]),
            entry("exact_name", "Line", "Misc", "", &[]),
            entry("category_last", "Last", "Line Tools", "", &[]),
        ];
        let mut with_keyword = entries.clone();
        with_keyword[5].keywords = vec!["inline".into()];

        // Exact name and exact alias, then prefixes, then contains, then
        // purpose/category; within each tier the earlier registry row wins.
        assert_eq!(
            ids(&with_keyword, "line", &[]),
            [
                "exact_alias",
                "exact_name",
                "prefix_first",
                "prefix_alias",
                "contains_first",
                "contains_keyword",
                "purpose_first",
                "category_last"
            ]
        );
        // Duplicate names stay distinct and follow registry order.
        let duplicates = vec![
            entry("d0", "Copy", "One", "", &[]),
            entry("d1", "Copy", "Two", "", &[]),
            entry("d2", "Copy", "Three", "", &[]),
        ];
        assert_eq!(ids(&duplicates, "copy", &[]), ["d0", "d1", "d2"]);
    }

    #[test]
    fn empty_query_keeps_recent_order_skips_unknown_and_appends_remaining_registry() {
        let entries = registry();
        let recents = vec![
            "missing".to_string(),
            "circle".to_string(),
            "circle".to_string(),
            "line".to_string(),
        ];
        // `note_run` keeps recents unique; search itself repeats any duplicate
        // id it is handed and drops ids not present in the rows.
        assert_eq!(
            ids(&entries, "", &recents),
            [
                "circle",
                "circle",
                "line",
                "copy",
                "clipboard.copy",
                "zoom_extents"
            ]
        );
    }

    #[test]
    fn empty_query_lists_recents_first_without_duplicates() {
        let entries = registry();
        let recents = vec!["circle".to_string(), "line".to_string()];
        let results = search(&entries, "", &recents);
        assert_eq!(
            results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()[..2],
            ["circle", "line"]
        );
        assert_eq!(results.len(), entries.len());
    }

    #[test]
    fn exact_name_and_alias_match_first_then_prefix_then_contains() {
        let entries = registry();
        assert_eq!(ids(&entries, "line", &[])[0], "line");
        assert_eq!(ids(&entries, "ZE", &[])[0], "zoom_extents");
        // "cop" prefixes both Copy rows; registry order keeps Modify first.
        let prefix = ids(&entries, "cop", &[]);
        assert!(prefix.len() >= 2);
        assert_eq!(prefix[0], "copy");
        // Description/category matches rank last.
        assert_eq!(
            ids(&entries, "clipboard", &[]).last().unwrap(),
            "clipboard.copy"
        );
        assert_eq!(ids(&entries, "zoom_ext", &[])[0], "zoom_extents");
    }

    #[test]
    fn old_names_still_find_renamed_commands() {
        let mut fill = entry("fill_pattern", "Fill", "Create", "", &["H"]);
        fill.keywords = vec!["hatch".into()];
        let entries = vec![fill, entry("line", "Line", "Draw", "", &["L"])];

        let results = search(&entries, "hatch", &[]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "fill_pattern");
    }

    #[test]
    fn category_and_command_id_are_searchable() {
        let entries = registry();
        assert_eq!(ids(&entries, "zoom_ext", &[])[0], "zoom_extents");
        assert_eq!(ids(&entries, "modify", &[])[0], "copy");
    }

    #[test]
    fn no_match_is_empty_and_duplicate_names_stay_distinguishable() {
        let entries = registry();
        assert!(search(&entries, "definitely not a command", &[]).is_empty());
        let copies = search(&entries, "copy", &[]);
        assert_eq!(copies.len(), 2);
        assert_ne!(copies[0].category, copies[1].category);
    }

    #[test]
    fn unavailable_entries_are_kept_with_their_reason() {
        let mut entries = registry();
        entries[0].available = false;
        entries[0].unavailable_reason = Some("Finish the current command first".into());
        let results = search(&entries, "line", &[]);
        assert_eq!(results.len(), 1);
        assert!(!results[0].available);
        assert_eq!(
            results[0].unavailable_reason.as_deref(),
            Some("Finish the current command first")
        );
    }

    #[test]
    fn open_clears_query_selection_and_requests_focus_without_dropping_recents() {
        let mut state = CommandSearchState {
            open: false,
            query: "old".into(),
            selected: 4,
            recents: vec!["line".into()],
            focus_pending: false,
        };

        state.open();

        assert!(state.open);
        assert_eq!(state.query, "");
        assert_eq!(state.selected, 0);
        assert!(state.focus_pending);
        assert_eq!(state.recents, ["line"]);
    }

    #[test]
    fn note_run_moves_to_front_dedupes_and_caps_at_eight() {
        let mut state = CommandSearchState::default();
        for id in ["a", "b", "a", "c"] {
            state.note_run(id);
        }
        assert_eq!(state.recents, ["c", "a", "b"]);
        for index in 0..20 {
            state.note_run(&format!("id{index}"));
        }
        assert_eq!(state.recents.len(), 8);
        assert_eq!(state.recents[0], "id19");
    }

    #[test]
    fn recents_cap_survives_repeats_empty_and_non_ascii_ids() {
        let mut state = CommandSearchState::default();
        state.note_run("");
        state.note_run("日本語");
        state.note_run("");
        assert_eq!(state.recents, ["", "日本語"]);

        for index in 0..100 {
            state.note_run(&format!("cmd{index}"));
        }
        assert_eq!(state.recents.len(), 8);
        assert_eq!(
            state.recents,
            ["cmd99", "cmd98", "cmd97", "cmd96", "cmd95", "cmd94", "cmd93", "cmd92"]
        );
        // A repeat of an older id moves it to the front without growing the cap.
        state.note_run("cmd10");
        assert_eq!(state.recents[0], "cmd10");
        assert_eq!(state.recents.len(), 8);
        assert_eq!(state.recents.iter().filter(|id| *id == "cmd10").count(), 1);
    }

    #[test]
    fn activation_runs_available_rows_and_only_explains_unavailable_ones() {
        let mut unavailable = entry("entity.lock", "Lock", "Modify", "Lock objects", &[]);
        unavailable.available = false;
        unavailable.unavailable_reason = Some("Finish or cancel the current command first".into());
        assert_eq!(
            activation(&entry("line", "Line", "Draw", "", &[])),
            RowActivation::Run
        );
        assert_eq!(activation(&unavailable), RowActivation::Explain);
    }

    #[test]
    fn window_height_is_exact_and_caps_at_eight_rows() {
        // 32 + 22 + 24 + 30 + 20 + 20 of chrome, plus 82 for the empty state or
        // 34 per result row (at most eight).
        assert_eq!(window_height(0), 230.0);
        assert_eq!(window_height(1), 182.0);
        assert_eq!(window_height(2), 216.0);
        assert_eq!(window_height(7), 386.0);
        assert_eq!(window_height(8), 420.0);
        assert_eq!(window_height(9), 420.0);
        assert_eq!(window_height(usize::MAX), 420.0);
        // The empty state is deliberately taller than one row (it shows a
        // message); from one row on the palette only grows.
        let heights: Vec<f32> = (1..12).map(window_height).collect();
        assert!(
            heights.windows(2).all(|w| w[0] <= w[1]),
            "a longer result list must never shrink the palette: {heights:?}"
        );
    }

    #[test]
    fn search_treats_blank_queries_like_empty_and_ignores_hostile_text() {
        let entries = vec![
            entry("line", "Line", "Draw", "Draw segments", &["l"]),
            entry("zoom_extents", "Zoom Extents", "View", "Fit", &["ze"]),
        ];
        let recents = vec!["zoom_extents".to_owned()];
        // A query of nothing but spaces is the empty query: recents first.
        assert_eq!(
            ids(&entries, "   \t\n ", &recents),
            ids(&entries, "", &recents)
        );
        assert_eq!(ids(&entries, "  ", &recents), ["zoom_extents", "line"]);
        // Surrounding space and ASCII case never hide a match.
        assert_eq!(ids(&entries, "  ZE ", &recents)[0], "zoom_extents");
        // Non-ASCII, combining marks and a very long query simply match
        // nothing (folding is ASCII-only by design).
        assert!(ids(&entries, "日本語", &recents).is_empty());
        assert!(ids(&entries, "e\u{301}", &recents).is_empty());
        assert!(ids(&entries, &"a".repeat(100_000), &recents).is_empty());
    }

    #[test]
    fn search_survives_empty_entries_duplicate_ids_and_huge_strings() {
        assert!(search(&[], "line", &[]).is_empty());
        assert!(search(&[], "", &["line".to_owned()]).is_empty());

        let long = "x".repeat(20_000);
        let entries = vec![
            entry("", "", "", "", &[]),
            entry("dup", "Line", "", "", &[]),
            entry("dup", "Line", "", "", &[]),
            entry("long", &long, &long, &long, &[&long]),
            entry("non_ascii", "日本語", "図面", "線を描く", &["ライン"]),
        ];
        let recents = vec!["dup".to_owned(), "dup".to_owned(), "missing".to_owned()];
        let empty = ids(&entries, "", &recents);
        // Each recent id finds the first matching row, unknown ids are skipped,
        // and rows whose id is already present are not appended again.
        assert_eq!(&empty[..3], ["dup", "dup", ""]);
        assert_eq!(empty.len(), entries.len());

        assert_eq!(ids(&entries, "line", &[]), ["dup", "dup"]);
        assert_eq!(ids(&entries, &long, &[]), ["long"]);
        assert!(ids(&entries, "LINE", &[]).len() == 2, "ASCII case folds");
        assert_eq!(
            ids(&entries, "ライン", &[]),
            ["non_ascii"],
            "non-ASCII aliases match exactly"
        );
        assert!(
            ids(&entries, "ラインx", &[]).is_empty(),
            "no non-ASCII folding"
        );
    }
}
