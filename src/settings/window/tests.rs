use super::*;
use crate::nav_tree::tests::{click_text, painted_text_rects, Harness};
use crate::settings::Field;
use egui::{Event, Key, Ui};

struct Fake;
type Node = SettingsNode<String, ()>;

impl SettingsHost for Fake {
    fn browse_path(&self, _: &mut Ui, _: &str) -> Option<String> {
        None
    }
    fn page_as_tree(&self) -> bool {
        true
    }
}

impl SettingsWindowHost<String, ()> for Fake {
    fn topic_group(&self, id: &str) -> Option<&'static str> {
        (id == "general").then_some("Personal")
    }
    fn topic_icon(&self, ui: &Ui, id: &str, rect: egui::Rect, _: egui::Color32, _: bool) {
        crate::tooltips::mark_anchor(ui.ctx(), &format!("icon.{id}"), rect);
    }
    fn tree(&self, _: &Ui, _: &()) -> Vec<Node> {
        let mut rows: Vec<Node> = [
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13",
            "r14", "r15", "r16", "r17", "r18", "r19", "r20", "r21", "r22", "r23", "r24", "r25",
            "r26", "r27", "r28", "r29",
        ]
        .into_iter()
        .map(|id| Field::static_text(id, "Spacing", |_| "15".into()))
        .collect();
        rows.push(Field::static_text("last", "Final offset", |_| "12".into()));
        vec![
            Node::section(
                "general",
                "General",
                vec![
                    Node::section(
                        "names",
                        "Names",
                        vec![
                            Field::text("name", "Title", |_| "Old title".to_owned(), |text| text)
                                .commit_on_enter(),
                        ],
                    ),
                    Node::section("sizes", "Sizes", rows),
                ],
            ),
            Node::section(
                "display",
                "Display",
                vec![
                    Node::section(
                        "colors",
                        "Colors",
                        vec![Field::static_text("ink", "Ink color", |_| "Blue".into())],
                    ),
                    Node::section(
                        "more",
                        "More",
                        vec![Field::static_text("fine", "Fine detail", |_| "High".into())],
                    ),
                ],
            ),
        ]
    }

    fn level_of(&self, id: &str) -> DetailLevel {
        if id == "fine" {
            DetailLevel::Advanced
        } else {
            DetailLevel::Simple
        }
    }

    fn aliases(&self, id: &str) -> &'static [&'static str] {
        match id {
            "name" | "ink" => &["pair"],
            "last" => &["distance"],
            "fine" => &["precision"],
            _ => &[],
        }
    }
}

fn rect(out: &egui::FullOutput, text: &str) -> egui::Rect {
    painted_text_rects(out)
        .into_iter()
        .find(|(s, _)| s == text)
        .unwrap_or_else(|| panic!("missing {text}"))
        .1
}

fn visible(out: &egui::FullOutput, text: &str) -> bool {
    painted_text_rects(out).iter().any(|(s, _)| s == text)
}

#[test]
fn topic_capsule_folds_the_current_page_and_picks_the_first_matching_child() {
    let mut h = Harness::new();
    let mut scale = 0.0;
    h.frame(vec![], &mut |ui| {
        scale = crate::theme::current_text_scale(ui)
    });
    let mut show = |ui: &mut Ui| {
        show_window(ui, &Fake, &(), &mut vec![], WindowInput::default());
    };
    h.settle(3, &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(visible(&out, "Personal"));
    let icon = crate::tooltips::anchor(&h.ctx, "icon.general")
        .unwrap()
        .rect;
    let row = crate::tooltips::anchor(&h.ctx, "nav.general").unwrap().rect;
    assert!((row.height() - 30.0 * scale).abs() < 0.01);
    assert!((icon.width() - 18.0 * scale).abs() < 0.01);
    assert!(row.contains(icon.center()));
    click_text(&mut h, "General", &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(!visible(&out, "Sizes"));
    assert!(visible(&out, "Old title"));
    h.ctx.data_mut(|d| {
        d.insert_temp(
            Id::unique(SETTINGS_SEARCH_MEMORY_KEY),
            "distance".to_owned(),
        )
    });
    h.settle(5, &mut show);
    click_text(&mut h, "Display", &mut show);
    h.settle(3, &mut show);
    assert!(visible(&h.frame(vec![], &mut show), "Ink color"));
    click_text(&mut h, "General", &mut show);
    h.settle(3, &mut show);
    assert!(visible(&h.frame(vec![], &mut show), "General  >  Sizes"));
}

#[test]
fn stepping_wraps_between_topics_and_never_activates_apply() {
    let mut h = Harness::new();
    let mut show = |ui: &mut Ui| {
        let out = show_window(ui, &Fake, &(), &mut vec![], WindowInput::default());
        assert!(!out.manager.primary);
    };
    h.settle(3, &mut show);
    click_text(&mut h, "Apply", &mut show);
    click_text(&mut h, "Search settings", &mut show);
    h.frame(vec![Event::Text("pair".into())], &mut show);
    h.settle(4, &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(visible(&out, "2 matches") && visible(&out, "Old title"));
    for expected in ["Ink color", "Old title"] {
        h.key(Key::F3, &mut show);
        let out = h.frame(vec![], &mut show);
        assert!(visible(&out, expected), "{expected}");
    }
}

#[test]
fn developer_row_level_request_is_delivered_once() {
    let mut h = Harness::new();
    let mut changes = Vec::new();
    let mut show = |ui: &mut Ui| {
        let out = show_window(
            ui,
            &Fake,
            &(),
            &mut vec![],
            WindowInput {
                level: DetailLevel::Developer,
                ..Default::default()
            },
        );
        assert!(level_menu_enabled(ui.ctx()));
        changes.extend(out.row_level);
        assert_eq!(out.level, None);
    };
    h.settle(3, &mut show);
    request_row_level(&h.ctx, "fine", Some(DetailLevel::Advanced));
    h.settle(2, &mut show);
    request_row_level(&h.ctx, "fine", None);
    h.settle(2, &mut show);
    assert_eq!(
        changes,
        [
            ("fine".to_owned(), Some(DetailLevel::Advanced)),
            ("fine".to_owned(), None)
        ]
    );
}

#[test]
fn leaving_by_page_topic_search_or_external_jump_commits_once() {
    for target in ["Sizes", "Display", "Search settings", "external"] {
        let mut h = Harness::new();
        let mut edits = Vec::new();
        let mut show = |ui: &mut Ui| {
            show_window(ui, &Fake, &(), &mut edits, WindowInput::default());
        };
        h.settle(3, &mut show);
        let out = h.frame(vec![], &mut show);
        assert!(visible(&out, "General  >  Names"));
        h.click(rect(&out, "Old title").center(), &mut show);
        h.key(Key::End, &mut show);
        h.frame(vec![Event::Text("!".into())], &mut show);
        let out = h.frame(vec![], &mut show);
        assert!(visible(&out, "Old title!"));
        if target == "external" {
            request_section(&h.ctx, "sizes");
        } else {
            click_text(&mut h, target, &mut show);
            if target == "Search settings" {
                h.frame(vec![Event::Text("distance".into())], &mut show);
            }
        }
        h.settle(5, &mut show);
        let out = h.frame(vec![], &mut show);
        assert!(
            visible(
                &out,
                match target {
                    "Display" => "Ink color",
                    "Search settings" => "Final offset",
                    _ => "General  >  Sizes",
                }
            ),
            "{target}"
        );
        assert_eq!(edits, ["Old title!"], "{target}");
    }
}

#[test]
fn search_alias_scrolls_to_the_last_row_then_clear_restores_the_page() {
    let mut h = Harness::new();
    let mut show = |ui: &mut Ui| {
        show_window(ui, &Fake, &(), &mut vec![], WindowInput::default());
    };
    h.settle(3, &mut show);
    click_text(&mut h, "Search settings", &mut show);
    h.frame(vec![Event::Text("distance".into())], &mut show);
    h.settle(5, &mut show);
    let out = h.frame(vec![], &mut show);
    let row = rect(&out, "Final offset");
    assert!(
        row.top() > 40.0 && row.bottom() < rect(&out, "Apply").top(),
        "{row:?}"
    );
    assert!(visible(&out, &match_count_text(1)));
    assert_eq!(
        h.ctx
            .data(|d| d.get_temp::<SearchNav>(egui::Id::unique(SEARCH_NAV_ID)))
            .unwrap()
            .scroll_row,
        None
    );
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::unique(SETTINGS_SEARCH_MEMORY_KEY), String::new()));
    request_section(&h.ctx, "sizes");
    h.settle(4, &mut show);
    assert!(rect(&h.frame(vec![], &mut show), "General  >  Sizes").top() > 0.0);
}

#[test]
fn hidden_alias_reveals_only_until_clear_and_level_switch_reports_a_change() {
    let mut h = Harness::new();
    let mut levels = Vec::new();
    let mut show = |ui: &mut Ui| {
        let out = show_window(ui, &Fake, &(), &mut vec![], WindowInput::default());
        levels.extend(out.level);
    };
    h.ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(SETTINGS_SEARCH_MEMORY_KEY),
            "precision".to_owned(),
        )
    });
    h.settle(3, &mut show);
    click_text(&mut h, "Fine detail  (Advanced)", &mut show);
    h.settle(4, &mut show);
    assert!(visible(&h.frame(vec![], &mut show), "Display  >  More"));
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::unique(SETTINGS_SEARCH_MEMORY_KEY), String::new()));
    h.settle(3, &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(visible(&out, "Ink color"));
    assert!(!visible(&out, "Fine detail"));
    click_text(&mut h, "Advanced", &mut show);
    assert_eq!(levels, [DetailLevel::Advanced]);
}

#[test]
fn footer_returns_file_reset_apply_and_close_requests() {
    let mut h = Harness::new();
    let mut files = vec![];
    let mut clicks = vec![];
    let mut show = |ui: &mut Ui| {
        let out = show_window(
            ui,
            &Fake,
            &(),
            &mut vec![],
            WindowInput {
                dirty: true,
                ..Default::default()
            },
        );
        files.extend(out.file);
        let m = out.manager;
        if m.leading || m.primary || m.close {
            clicks.push((m.leading, m.primary, m.close));
        }
    };
    h.settle(3, &mut show);
    for label in ["Import...", "Export...", "Reset", "Apply", "Close"] {
        click_text(&mut h, label, &mut show);
    }
    assert_eq!(files, [FileRequest::Import, FileRequest::Export]);
    assert_eq!(
        clicks,
        [
            (true, false, false),
            (false, true, false),
            (false, false, true)
        ]
    );
}

#[test]
fn default_page_finds_a_nested_page_in_the_requested_folder() {
    struct Nested;
    impl SettingsHost for Nested {
        fn browse_path(&self, _: &mut Ui, _: &str) -> Option<String> {
            None
        }
    }
    impl SettingsWindowHost<String, ()> for Nested {
        fn tree(&self, _: &Ui, _: &()) -> Vec<Node> {
            vec![Node::section(
                "tools",
                "Tools",
                vec![Node::section(
                    "user.tool_options",
                    "Options",
                    vec![Node::section(
                        "commands.edit",
                        "Edit",
                        vec![Node::section(
                            "round",
                            "Round",
                            vec![Field::static_text("radius", "Corner radius", |_| {
                                "25".into()
                            })],
                        )],
                    )],
                )],
            )]
        }
        fn is_folder(&self, id: &str) -> bool {
            id == "user.tool_options"
        }
        fn place_of(&self, _: &[Node], _: &str) -> Option<Place> {
            Some(Place {
                topic: "tools",
                folder: Some("user.tool_options"),
                page: "round",
                heading: None,
            })
        }
    }
    let mut h = Harness::new();
    let mut show = |ui: &mut Ui| {
        show_window(ui, &Nested, &(), &mut vec![], WindowInput::default());
    };
    h.settle(3, &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(visible(&out, "Tools  >  Options  >  Round"));
    assert!(visible(&out, "Corner radius"));
    assert!(visible(&out, "25"));
}

#[test]
fn heading_uses_the_theme_ink_and_restores_contrast_on_dark_and_light_panels() {
    use crate::interface_tokens::{set_interface_colors, InterfaceColors};
    use egui::Color32;
    for (panel, ink) in [
        (Color32::BLACK, Color32::BLACK),
        (Color32::WHITE, Color32::WHITE),
        (Color32::BLACK, InterfaceColors::DARK.highlight),
    ] {
        let mut h = Harness::new();
        let mut colors = InterfaceColors::DARK;
        colors.text_strong = ink;
        set_interface_colors(&h.ctx, Some(colors));
        let out = h.frame(vec![], &mut |ui| {
            ui.visuals_mut().panel_fill = panel;
            ui.visuals_mut().widgets.active.fg_stroke.color = panel;
            heading(ui, "Heading");
        });
        let painted = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == "Heading" => t
                    .override_text_color
                    .or_else(|| t.galley.job.sections.first().map(|s| s.format.color)),
                _ => None,
            })
            .expect("painted heading");
        assert!(
            crate::os_style::contrast_ratio(painted, panel) >= 4.5,
            "{painted:?} on {panel:?}"
        );
        if ink != panel {
            assert_eq!(painted, ink);
        }
    }
}

#[test]
fn level_switch_track_uses_the_theme_highlight_instead_of_selection_fill() {
    use crate::interface_tokens::{set_interface_colors, InterfaceColors};
    let mut h = Harness::new();
    let colors = InterfaceColors::DARK;
    set_interface_colors(&h.ctx, Some(colors));
    let out = h.frame(vec![], &mut |ui| {
        ui.visuals_mut().selection.bg_fill = colors.switch_off_track;
        Fake.level_switch(ui, DetailLevel::Developer);
    });
    let track = out
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Rect(r) => Some(r.fill),
            _ => None,
        })
        .expect("painted track");
    assert_eq!(
        track,
        colors
            .switch_off_track
            .lerp_to_gamma(colors.highlight, 0.62)
    );
}
