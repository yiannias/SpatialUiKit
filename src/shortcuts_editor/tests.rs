use super::*;

const COMMANDS: &[CommandRow<'_>] = &[
    CommandRow {
        id: "view.zoom",
        name: "Zoom Extents",
        category: "Navigate",
        cli_syntax: Some("ZOOM ALL"),
        cli_hint: "Fit to window",
    },
    CommandRow {
        id: "file.open",
        name: "Open Document",
        category: "File",
        cli_syntax: None,
        cli_hint: "",
    },
    CommandRow {
        id: "camera.pan",
        name: "Pan",
        category: "Navigate",
        cli_syntax: None,
        cli_hint: "",
    },
    CommandRow {
        id: "file.save",
        name: "Save Document",
        category: "File",
        cli_syntax: None,
        cli_hint: "",
    },
];

struct TestHost;

impl ShortcutsHost for TestHost {
    fn categories(&self) -> &[&str] {
        &["Navigate", "File"]
    }

    fn commands(&self) -> &[CommandRow<'_>] {
        COMMANDS
    }

    fn effective_keys(&self, id: &str) -> Vec<KeyCombo> {
        match id {
            "view.zoom" | "file.open" => vec![KeyCombo::new(true, false, false, "K")],
            _ => vec![],
        }
    }

    fn default_keys(&self, id: &str) -> Vec<KeyCombo> {
        match id {
            "view.zoom" => vec![KeyCombo::new(true, false, false, "Z")],
            _ => self.effective_keys(id),
        }
    }

    fn effective_aliases(&self, id: &str) -> Vec<String> {
        match id {
            "view.zoom" => vec!["ZE".into(), "PAN".into()],
            "file.open" => vec!["ZE".into()],
            "camera.pan" => vec!["PAN".into()],
            _ => vec![],
        }
    }

    fn default_aliases(&self, id: &str) -> Vec<String> {
        match id {
            "camera.pan" => vec![],
            _ => self.effective_aliases(id),
        }
    }

    fn key_conflict(&self, key: &KeyCombo, id: &str) -> Option<&str> {
        if key.keycode != "K" {
            return None;
        }
        match id {
            "view.zoom" => Some("file.open"),
            "file.open" => Some("view.zoom"),
            _ => None,
        }
    }

    fn alias_conflict(&self, alias: &str, id: &str) -> Option<&str> {
        match (alias, id) {
            ("ZE", "view.zoom") => Some("file.open"),
            ("ZE", "file.open") => Some("view.zoom"),
            ("PAN", "view.zoom") => Some("camera.pan"),
            ("PAN", "camera.pan") => Some("view.zoom"),
            _ => None,
        }
    }

    fn display_key(&self, _: &str, key: &KeyCombo) -> String {
        format!("Primary+{}", key.keycode)
    }
}

#[test]
fn search_matches_metadata_and_effective_bindings() {
    let zoom = &COMMANDS[0];
    for query in [
        "  extents  ",
        "VIEW.ZOOM",
        "navigate",
        "Primary+K",
        "ze",
        "zoom all",
        "   ",
    ] {
        assert!(merged_matches_search(&TestHost, zoom, query), "{query:?}");
    }
    for query in ["Primary+Z", "Fit to window", "open"] {
        assert!(!merged_matches_search(&TestHost, zoom, query), "{query:?}");
    }
}

#[test]
fn category_filter_uses_host_order_and_explicit_selection() {
    let mut state = ShortcutsEditorState::default();
    assert_eq!(command_group_heading(&TestHost, &state), "Navigate");
    assert_eq!(
        shown_commands(&TestHost, &state),
        [&COMMANDS[0], &COMMANDS[2]]
    );

    state.category_filter = "File".into();
    assert_eq!(command_group_heading(&TestHost, &state), "File");
    assert_eq!(
        shown_commands(&TestHost, &state),
        [&COMMANDS[1], &COMMANDS[3]]
    );
    state.set_search_query("Pan");
    assert!(shown_commands(&TestHost, &state).is_empty());
}

#[test]
fn changed_and_conflicts_filter_across_categories_and_respect_search() {
    let mut state = ShortcutsEditorState {
        list_filter: CommandListFilter::Changed,
        ..Default::default()
    };
    assert_eq!(picked_category(&TestHost, &state), None);
    assert_eq!(command_group_heading(&TestHost, &state), "Changed");
    assert_eq!(
        shown_commands(&TestHost, &state),
        [&COMMANDS[0], &COMMANDS[2]]
    );
    state.set_search_query("extents");
    assert_eq!(shown_commands(&TestHost, &state), [&COMMANDS[0]]);

    state.list_filter = CommandListFilter::Conflicts;
    assert_eq!(command_group_heading(&TestHost, &state), "Conflicts");
    state.set_search_query("");
    assert_eq!(
        shown_commands(&TestHost, &state),
        [&COMMANDS[0], &COMMANDS[1], &COMMANDS[2]]
    );
    state.set_search_query("ze");
    assert_eq!(
        shown_commands(&TestHost, &state),
        [&COMMANDS[0], &COMMANDS[1]]
    );
}

#[test]
fn conflict_pairs_are_canonical_sorted_and_unique() {
    let pairs: Vec<_> = command_conflict_pairs(&TestHost, "").into_iter().collect();
    assert_eq!(
        pairs,
        [
            ("camera.pan".into(), "view.zoom".into()),
            ("file.open".into(), "view.zoom".into()),
        ]
    );
    assert_eq!(
        command_conflict_pairs(&TestHost, "open"),
        [("file.open".into(), "view.zoom".into())].into()
    );
    assert!(command_conflict_pairs(&TestHost, "missing").is_empty());
}

#[test]
fn alias_edits_trim_and_uppercase_and_only_replace_inline_triggers() {
    let command = &COMMANDS[0];
    let aliases = ["ZE".into(), "zoomall".into(), "é中ß".into(), "é中ßa".into()];
    assert_eq!(
        alias_edit_action(command, AliasColumn::Inline, "  newalias  ", &aliases),
        Some(ShortcutsEvent::SetAliases(
            command.id.into(),
            vec!["zoomall".into(), "é中ßa".into(), "NEWALIAS".into()],
        ))
    );
    assert_eq!(
        alias_edit_action(command, AliasColumn::Cli, "  ß  ", &aliases),
        Some(ShortcutsEvent::SetAliases(
            command.id.into(),
            [aliases.as_slice(), &["SS".into()]].concat(),
        ))
    );
    assert_eq!(
        alias_edit_action(command, AliasColumn::Inline, " \t ", &aliases),
        None
    );
}
