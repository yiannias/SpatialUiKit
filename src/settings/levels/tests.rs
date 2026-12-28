use super::*;
use crate::settings::Field;
type Node = SettingsNode<(), ()>;

fn level_of(key: &str) -> DetailLevel {
    match key {
        "settings.gpu_driver" | "settings.gpu_backend" => DetailLevel::Developer,
        "settings.open_recovery_folder" => DetailLevel::Advanced,
        _ => DetailLevel::Simple,
    }
}
fn tree() -> Vec<Node> {
    vec![Node::section(
        "application",
        "Application",
        vec![
            Node::section(
                "application.gpu",
                "GPU",
                vec![
                    Field::static_text("settings.gpu_driver", "Driver", |_: &()| String::new()),
                    Field::static_text("settings.gpu_backend", "Backend", |_: &()| String::new()),
                ],
            ),
            Node::section(
                "user.themes",
                "Themes",
                vec![
                    Field::static_text("settings.theme", "Theme", |_: &()| String::new()),
                    Field::static_text(
                        "settings.open_recovery_folder",
                        "Startup File",
                        |_: &()| String::new(),
                    ),
                ],
            ),
        ],
    )]
}

fn ids(nodes: &[Node], out: &mut Vec<&'static str>) {
    for n in nodes {
        match n {
            SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
                ids(children, out)
            }
            SettingsNode::Field(f) => out.push(f.id),
            SettingsNode::Custom { label, .. } => out.push(label),
        }
    }
}

fn visible_ids(level: DetailLevel) -> Vec<&'static str> {
    let state = SettingsLevelState {
        level,
        ..Default::default()
    };
    let mut out = Vec::new();
    ids(
        &filter_tree(tree(), &|k| state.shows(k, level_of)),
        &mut out,
    );
    out
}

#[test]
fn level_tones_run_light_to_dark_in_both_themes() {
    let mint = egui::Color32::from_rgb(0x6d, 0xe3, 0xa5);
    for dark in [true, false] {
        let lum = |l| {
            let c = level_tone(l, dark, mint);
            0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b())
        };
        let [s, a, d] = DetailLevel::ALL.map(lum);
        assert!(s > a && a > d, "dark={dark}: {s} {a} {d}");
    }
}

/// TASK-778: in a light theme a setting's name is the theme's own text
/// colour at every level, never the mint tint (which read as pale).
#[test]
fn setting_names_are_theme_text_in_light_and_level_tinted_in_dark() {
    let mint = egui::Color32::from_rgb(0x6d, 0xe3, 0xa5);
    let light_text = egui::Color32::from_rgb(0x0F, 0x10, 0x13);
    let dark_text = egui::Color32::from_rgb(0xF0, 0xF0, 0xF2);
    for l in DetailLevel::ALL {
        assert_eq!(name_tone(l, false, mint, light_text), light_text, "{l:?}");
        assert_eq!(
            name_tone(l, true, mint, dark_text),
            level_tone(l, true, mint),
            "{l:?}"
        );
    }
}

#[test]
fn levels_are_cumulative() {
    assert_eq!(visible_ids(DetailLevel::Simple), ["settings.theme"]);
    assert_eq!(
        visible_ids(DetailLevel::Advanced),
        ["settings.theme", "settings.open_recovery_folder"]
    );
    assert_eq!(visible_ids(DetailLevel::Developer).len(), 4);
}

#[test]
fn emptied_sections_disappear() {
    let state = SettingsLevelState {
        level: DetailLevel::Simple,
        ..Default::default()
    };
    let filtered = filter_tree(tree(), &|k| state.shows(k, level_of));
    let mut sections = Vec::new();
    fn walk(n: &[Node], out: &mut Vec<&'static str>) {
        for x in n {
            if let SettingsNode::Section { id, children, .. } = x {
                out.push(id);
                walk(children, out);
            }
        }
    }
    walk(&filtered, &mut sections);
    assert_eq!(sections, ["application", "user.themes"]);
}

#[test]
fn search_finds_matches_hidden_by_the_level_and_names_their_level() {
    let found = hidden_matches(&tree(), "driver", DetailLevel::Simple, &level_of, &|_| &[]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].key, "settings.gpu_driver");
    assert_eq!(found[0].level, DetailLevel::Developer);
    assert_eq!(found[0].section, "application.gpu");
    assert!(hidden_matches(
        &tree(),
        "driver",
        DetailLevel::Developer,
        &level_of,
        &|_| &[]
    )
    .is_empty());
    assert!(hidden_matches(&tree(), "  ", DetailLevel::Simple, &level_of, &|_| &[]).is_empty());
}

#[test]
fn revealing_a_match_does_not_move_the_level_and_clears_with_the_search() {
    let mut state = SettingsLevelState {
        level: DetailLevel::Simple,
        ..Default::default()
    };
    assert!(!state.shows("settings.gpu_driver", level_of));
    state.reveal("settings.gpu_driver");
    assert!(state.shows("settings.gpu_driver", level_of));
    assert_eq!(state.level, DetailLevel::Simple);
    assert!(!state.shows("settings.gpu_backend", level_of));
    state.search_cleared();
    assert!(!state.shows("settings.gpu_driver", level_of));
}

#[test]
fn changing_the_level_drops_temporary_reveals() {
    let mut state = SettingsLevelState {
        level: DetailLevel::Simple,
        ..Default::default()
    };
    state.reveal("settings.gpu_driver");
    state.set_level(DetailLevel::Advanced);
    assert!(state.revealed.is_empty());
}

#[test]
fn hidden_aliases_keep_the_nearest_section_and_ignore_hover_only_matches() {
    let make_tree = || {
        vec![Node::section(
            "outer",
            "Outer",
            vec![Node::section(
                "inner",
                "Inner",
                vec![Node::group(
                    "Display",
                    vec![
                        Node::custom("Extra", |_, _, _| {}),
                        Field::static_text("flag", "Switch", |_: &()| String::new())
                            .hover("Alternate"),
                    ],
                )],
            )],
        )]
    };
    let level_of = |_: &str| DetailLevel::Advanced;
    let aliases = |key: &str| -> &[&str] {
        if key == "Extra" {
            &["alternate"]
        } else {
            &[]
        }
    };
    let mut state = SettingsLevelState::default();
    assert!(filter_tree(make_tree(), &|key| state.shows(key, level_of)).is_empty());
    let hidden = hidden_matches(
        &make_tree(),
        " ALTERNATE ",
        state.level,
        &level_of,
        &aliases,
    );
    assert_eq!(
        hidden,
        [HiddenMatch {
            key: "Extra",
            label: "Extra",
            level: DetailLevel::Advanced,
            section: "inner"
        }]
    );
    state.reveal(hidden[0].key);
    state.reveal(hidden[0].key);
    state.set_level(DetailLevel::Simple);
    assert_eq!(state.revealed, ["Extra"]);
    let mut keys = Vec::new();
    ids(
        &filter_tree(make_tree(), &|key| state.shows(key, level_of)),
        &mut keys,
    );
    assert_eq!(keys, ["Extra"]);
}

#[test]
fn levels_keep_their_saved_names_and_order() {
    assert_eq!(DetailLevel::default(), DetailLevel::Simple);
    for (i, label) in ["Simple", "Advanced", "Developer"].into_iter().enumerate() {
        let level = DetailLevel::from_index(i);
        assert_eq!(level.index(), i);
        assert_eq!(level.label(), label);
        assert_eq!(serde_json::to_value(level).unwrap(), label);
    }
    assert_eq!(DetailLevel::from_index(usize::MAX), DetailLevel::Developer);
}

#[test]
fn hidden_alias_enters_the_visible_search_cycle_only_while_revealed() {
    use crate::settings::search::{find_matches, step_match};
    fn aliases(key: &str) -> &'static [&'static str] {
        match key {
            "settings.gpu_driver" | "settings.theme" => &["display"],
            _ => &[],
        }
    }
    let mut state = SettingsLevelState::default();
    let visible = |state: &SettingsLevelState| {
        let filtered = filter_tree(tree(), &|key| state.shows(key, level_of));
        find_matches(&filtered, "display", &aliases)
    };
    let hits = visible(&state);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "settings.theme");
    let hidden = hidden_matches(&tree(), "display", state.level, &level_of, &aliases);
    assert_eq!(hidden.len(), 1);
    state.reveal(hidden[0].key);
    let revealed = visible(&state);
    assert_eq!(revealed.len(), 2);
    assert_eq!(revealed[0].key, "settings.gpu_driver");
    assert_eq!(
        revealed[step_match(Some(0), revealed.len(), true).unwrap()],
        hits[0]
    );
    state.search_cleared();
    assert_eq!(visible(&state), hits);
}

#[test]
fn mixed_case_host_aliases_match_visible_and_hidden_rows() {
    let aliases = |key: &str| -> &'static [&'static str] {
        if key == "settings.gpu_driver" {
            &["Mouse Buttons"]
        } else {
            &[]
        }
    };
    let nodes = tree();
    let hits = crate::settings::search::find_matches(&nodes, " mOuSe ", &aliases);
    let hidden = hidden_matches(&nodes, " mOuSe ", DetailLevel::Simple, &level_of, &aliases);
    assert_eq!(hits.len(), 1);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hits[0].key, "settings.gpu_driver");
    assert_eq!(hidden[0].key, hits[0].key);
}
