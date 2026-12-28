use super::*;
use crate::settings::Field;

type Node = SettingsNode<(), ()>;

fn tree() -> Vec<Node> {
    vec![
        Node::section(
            "application",
            "Application Settings",
            vec![Node::section(
                "application.gpu",
                "GPU & Rendering",
                vec![Node::group(
                    "Detail",
                    vec![Field::static_text("b", "Backend", |_: &()| String::new())],
                )],
            )],
        ),
        Node::section(
            "user",
            "User-Specific Settings",
            vec![Node::section(
                "user.themes",
                "Themes",
                vec![Field::static_text("a", "Interface Scale", |_: &()| {
                    String::new()
                })],
            )],
        ),
        Node::section("project", "Project Settings", vec![]),
    ]
}

#[test]
fn list_scale_steps_by_keys_zooms_by_wheel_and_stays_in_bounds() {
    assert_eq!(next_scale(0.8, -1, 1.0), 0.7);
    assert_eq!(next_scale(0.8, 1, 1.0), 0.9);
    assert_eq!(next_scale(0.8, 0, 1.25), 1.0);
    assert_eq!(next_scale(0.55, -3, 1.0), MIN_SCALE);
    assert_eq!(next_scale(1.4, 5, 2.0), MAX_SCALE);
    assert_eq!(next_scale(0.8, 0, 1.0), DEFAULT_SCALE);
}

/// Returning from a search picks the open topic and opens its folder.
#[test]
fn reveal_section_picks_the_row_and_opens_its_folder() {
    let ctx = egui::Context::default();
    let scope = egui::Id::unique("reveal_test_nav");
    ctx.data_mut(|data| {
        data.insert_temp(
            scope.with(COLLAPSED_ID),
            HashSet::from(["folder.overview", "other"]),
        );
    });
    reveal_section(&ctx, scope, "topic.page", "folder.overview");
    let collapsed: HashSet<&'static str> = ctx
        .data(|data| data.get_temp(scope.with(COLLAPSED_ID)))
        .expect("the collapse state is kept");
    assert_eq!(collapsed, HashSet::from(["other"]));
    let selected: Option<&'static str> = ctx
        .data(|data| data.get_temp::<Option<&'static str>>(scope.with(SELECTED_ID)))
        .flatten();
    assert_eq!(selected, Some("topic.page"));
}

/// `snap_scale_to_steps` turns a continuous wheel result into a 5% grid,
/// so 101% and its friends land on 100% and clean 5% steps.
#[test]
fn snap_scale_to_steps_lands_on_whole_percents() {
    assert_eq!(snap_scale_to_steps(1.01), 1.0);
    assert_eq!(snap_scale_to_steps(1.03), 1.05);
    assert_eq!(snap_scale_to_steps(1.0), 1.0);
    assert_eq!(snap_scale_to_steps(0.82), 0.8);
    assert_eq!(snap_scale_to_steps(0.83), 0.85);
    assert_eq!(snap_scale_to_steps(0.5), MIN_SCALE);
    assert_eq!(snap_scale_to_steps(1.5), MAX_SCALE);
}

/// One frame with Ctrl+`key` pressed and the pointer at `pointer`; the
/// region is the 0..100 square.
fn region_after_key(key: egui::Key, pointer: egui::Pos2) -> f32 {
    let ctx = egui::Context::default();
    let mut out = 0.8;
    let modifiers = egui::Modifiers::COMMAND;
    let raw = egui::RawInput {
        events: vec![
            egui::Event::ModifiersChanged(modifiers),
            egui::Event::PointerMoved(pointer),
            egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            },
        ],
        ..Default::default()
    };
    let region = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(100.0, 100.0),
    ));
    ctx.run_ui(raw, |ui| {
        out = region_scale_input(ui, 0.8, region, 1.0);
    })
    .drop_without_applying_deltas();
    out
}

/// TASK-148 for the region helper too: a lagging saved scale must not make
/// the region snap back after a wheel notch.
#[test]
fn region_zoom_holds_its_value_while_the_saved_scale_lags() {
    let ctx = egui::Context::default();
    let region = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(100.0, 100.0),
    ));
    let run = |saved: f32, zoom: Option<f32>| {
        let mut events = vec![egui::Event::PointerMoved(egui::pos2(50.0, 50.0))];
        if let Some(z) = zoom {
            events.push(egui::Event::Zoom(z));
        }
        let raw = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = 0.0;
        ctx.run_ui(raw, |ui| {
            out = region_scale_input(ui, saved, region, 1.0);
        })
        .drop_without_applying_deltas();
        out
    };
    let _ = run(1.0, None);
    assert!((run(1.0, Some(1.1)) - 1.1).abs() < 1e-6);
    assert!((run(1.0, None) - 1.1).abs() < 1e-6, "snapped back");
    assert!((run(1.1, None) - 1.1).abs() < 1e-6);
}

#[test]
fn ctrl_keys_scale_the_region_under_the_pointer_only() {
    let inside = egui::pos2(50.0, 50.0);
    let outside = egui::pos2(300.0, 300.0);
    assert_eq!(region_after_key(egui::Key::Minus, inside), 0.7);
    assert_eq!(region_after_key(egui::Key::Equals, inside), 0.9);
    assert_eq!(region_after_key(egui::Key::Num0, inside), 1.0);
    assert_eq!(region_after_key(egui::Key::Minus, outside), 0.8);
}

/// The no-pointer half: a focused nav row (today's `was_focused` rule)
/// keeps Ctrl+Minus for the list, and the zoom claim stands for the
/// whole-interface hotkeys while the pointer is over the list.
#[test]
fn a_focused_nav_row_scales_without_a_pointer_and_claims_zoom_input() {
    use std::cell::Cell;
    let mut harness = Harness::new();
    let current = Cell::new(0.0);
    let changed = Cell::new(None);
    let mut show = |ui: &mut egui::Ui| {
        let out = render_nav(ui, &tree(), "", DEFAULT_SCALE);
        current.set(out.current_scale);
        changed.set(out.scale);
    };
    harness.settle(2, &mut show);
    harness.key(egui::Key::Tab, &mut show);
    assert!(
        harness.ctx.memory(|m| m.focused()).is_some(),
        "Tab must land focus on a nav row for this test"
    );
    harness.frame_with(
        vec![egui::Event::Key {
            key: egui::Key::Minus,
            physical_key: Some(egui::Key::Minus),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        egui::Modifiers::COMMAND,
        &mut show,
    );
    assert_eq!(current.get(), 0.7, "focused row: Ctrl+- steps the list");
    assert_eq!(changed.get(), Some(0.7));

    // The claim half: pointer over the list, Ctrl+wheel must be claimed
    // as region zoom input so whole-interface hotkeys stand down.
    let mut harness = Harness::new();
    let current = Cell::new(0.0);
    let mut show = |ui: &mut egui::Ui| {
        let out = render_nav(ui, &tree(), "", DEFAULT_SCALE);
        current.set(out.current_scale);
    };
    harness.settle(2, &mut show);
    harness.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(50.0, 50.0)),
            egui::Event::Zoom(1.25),
        ],
        &mut show,
    );
    assert_eq!(current.get(), 1.0, "0.8 at 125% wheel is 1.0");
    assert!(
        zoom_input_claimed(&harness.ctx),
        "the list must claim zoom input while the pointer is over it"
    );
}

/// The pinned-caption readers see the region handler's own store: the
/// list keeps one copy of its latest scale, under the key made from its
/// scope, so `scale` (unscoped) and `scoped_scale` (scoped) both read
/// the value the handler just wrote.
#[test]
fn scale_readers_see_the_region_handlers_own_store() {
    let mut harness = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        render_nav(ui, &tree(), "", DEFAULT_SCALE);
    };
    harness.settle(2, &mut show);
    assert_eq!(scale(&harness.ctx), DEFAULT_SCALE);
    harness.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(50.0, 50.0)),
            egui::Event::Zoom(1.25),
        ],
        &mut show,
    );
    assert_eq!(scale(&harness.ctx), 1.0, "0.8 at 125% wheel is 1.0");

    let scope = egui::Id::unique("scale_readers_test_scope");
    let mut harness = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        render_nav_scoped(ui, &tree(), "", DEFAULT_SCALE, scope);
    };
    harness.settle(2, &mut show);
    assert_eq!(scoped_scale(&harness.ctx, scope), DEFAULT_SCALE);
    harness.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(50.0, 50.0)),
            egui::Event::Zoom(1.25),
        ],
        &mut show,
    );
    assert_eq!(scoped_scale(&harness.ctx, scope), 1.0);
    assert_eq!(
        scale(&harness.ctx),
        DEFAULT_SCALE,
        "the scoped store must not leak into the unscoped reader"
    );
}

#[test]
fn changed_settings_are_dotted_at_the_end_of_their_navigation_rows() {
    let tree = vec![Node::section(
        "application",
        "Application",
        vec![Node::section(
            "application.input",
            "Input",
            vec![
                Field::static_text("changed", "Pick Box", |_: &()| String::new())
                    .with_changed_row(|_| true, |_| ()),
            ],
        )],
    )];
    let nav = search::build_nav(&tree, "", &[], Some(&()));
    assert!(nav[0].has_changes);
    assert!(nav[0].children[0].has_changes);

    let ctx = egui::Context::default();
    let mut render = |ui: &mut egui::Ui| {
        render_nav_inner(ui, &tree, "".into(), DEFAULT_SCALE, None, Some(&()));
    };
    let output = crate::layout_output(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320.0, 300.0),
            )),
            ..Default::default()
        },
        &mut render,
    ));
    let label = painted_text_rects(&output)
        .into_iter()
        .find(|(text, _)| text == "Input")
        .map(|(_, rect)| rect)
        .expect("the changed page row is painted");
    let mut dots = Vec::new();
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::Pos2>) {
        match shape {
            egui::Shape::Circle(circle) => out.push(circle.center),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    output
        .shapes
        .iter()
        .for_each(|clipped| walk(&clipped.shape, &mut dots));
    assert!(
        dots.iter()
            .any(|dot| { (dot.y - label.center().y).abs() < 8.0 && dot.x > label.right() }),
        "changed page mark is at the row end: {dots:?}, label {label:?}"
    );
}

#[test]
fn navigation_uses_the_settings_page_collapse_state() {
    let ctx = egui::Context::default();
    let collapsed: HashSet<&'static str> = ["application"].into();
    ctx.memory_mut(|memory| {
        memory
            .data
            .insert_temp(egui::Id::unique(COLLAPSED_ID), collapsed);
    });
    let mut render = |ui: &mut egui::Ui| {
        render_nav(ui, &tree(), "", DEFAULT_SCALE);
    };
    let output = crate::layout_output(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 400.0),
            )),
            ..Default::default()
        },
        &mut render,
    ));
    let mut labels = Vec::new();
    for clipped in output.shapes {
        if let egui::Shape::Text(text) = clipped.shape {
            labels.push(text.galley.text().to_string());
        }
    }
    assert!(labels.iter().any(|label| label == "Application Settings"));
    assert!(labels.iter().any(|label| label == "User-Specific Settings"));
    assert!(labels.iter().any(|label| label == "Themes"));
    assert!(!labels.iter().any(|label| label == "GPU & Rendering"));
}
/// The picked row is plain gray, radius 5, with no underline (the one
/// look's settled answer).
#[test]
fn the_picked_row_is_plain_gray_with_no_underline() {
    let mut harness = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        // At 100% so the sheet's 5 corner is exact.
        render_nav(ui, &tree(), "", 1.0);
    };
    harness.settle(2, &mut show);
    click_text(&mut harness, "Application Settings", &mut show);
    let output = harness.frame(Vec::new(), &mut show);
    let label = painted_text_rects(&output)
        .into_iter()
        .find(|(text, _)| text == "Application Settings")
        .map(|(_, rect)| rect)
        .expect("the picked row is painted");

    fn walk(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => out.push(shape.clone()),
        }
    }
    let mut shapes = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut shapes);
    }
    let gray_fill = shapes.iter().any(|shape| match shape {
        egui::Shape::Rect(rect) => {
            rect.fill.a() > 0 && rect.corner_radius.nw == 5 && rect.rect.contains(label.center())
        }
        _ => false,
    });
    assert!(gray_fill, "the picked row has no gray fill of radius 5");
    let underline = shapes.iter().any(|shape| match shape {
        egui::Shape::LineSegment { points, .. } => {
            (points[0].y - label.bottom()).abs() < 2.0
                && points[0].x >= label.left() - 1.0
                && points[1].x <= label.right() + 1.0
        }
        _ => false,
    });
    assert!(!underline, "the picked row is still underlined");
}

#[test]
fn a_section_match_count_is_drawn_as_an_outlined_badge() {
    let ctx = egui::Context::default();
    let accent = ctx.style_of(egui::Theme::Dark).visuals.selection.bg_fill;
    let output = crate::layout_output(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 120.0),
            )),
            ..Default::default()
        },
        |ui| {
            render_nav(ui, &tree(), "backend", DEFAULT_SCALE);
        },
    ));

    fn has_outline(shape: &egui::Shape, accent: egui::Color32) -> bool {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_outline(shape, accent)),
            egui::Shape::Rect(rect) => rect.stroke.width == 1.0 && rect.stroke.color == accent,
            _ => false,
        }
    }
    assert!(
        output
            .shapes
            .iter()
            .any(|clipped| has_outline(&clipped.shape, accent)),
        "the section hit count must have an outline, not just an accent color"
    );
}
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
pub(crate) struct Harness {
    pub ctx: egui::Context,
    frame: u32,
    screen_size: Vec2,
}

impl Harness {
    pub fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        Self {
            ctx,
            frame: 0,
            screen_size: Vec2::new(900.0, 700.0),
        }
    }

    /// One frame with `events`, running `ui_fn` in the root ui.
    pub fn frame(
        &mut self,
        events: Vec<Event>,
        ui_fn: &mut dyn FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        self.frame_with(events, Modifiers::NONE, ui_fn)
    }

    /// One frame with `events` while `modifiers` are held.
    pub fn frame_with(
        &mut self,
        events: Vec<Event>,
        modifiers: Modifiers,
        ui_fn: &mut dyn FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        self.frame += 1;
        crate::layout_output(
            self.ctx.run_ui(
                RawInput {
                    time: Some(self.frame as f64 / 60.0),
                    events: std::iter::once(egui::Event::ModifiersChanged(modifiers))
                        .chain(events)
                        .collect(),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen_size)),
                    ..Default::default()
                },
                ui_fn,
            ),
        )
    }
    /// Frames with no input, so layout and popups settle.
    pub fn settle(&mut self, n: u32, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        for _ in 0..n {
            self.frame(Vec::new(), ui_fn);
        }
    }

    /// Move, press, release at `pos` over separate frames, then settle.
    pub fn click(&mut self, pos: Pos2, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        self.frame(vec![Event::PointerMoved(pos)], ui_fn);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                ui_fn,
            );
        }
        self.settle(2, ui_fn);
    }
    pub fn key(&mut self, key: Key, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ui_fn,
            );
        }
        self.settle(2, ui_fn);
    }
}
/// Clicks the leftmost painted text equal to `label`: a list row or a button
/// caption, found by what the user reads rather than by layout constants.
pub(crate) fn click_text(h: &mut Harness, label: &str, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
    let out = h.frame(Vec::new(), ui_fn);
    let at = painted_text_rects(&out)
        .into_iter()
        .filter(|(text, _)| text == label)
        .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("{label:?} is not painted"));
    h.click(at, ui_fn);
}

pub(crate) fn painted_text_rects(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn host_folders_toggle_without_selecting_and_leave_room_for_arrows() {
    let mut h = Harness::new();
    let nav = search::build_nav(&tree(), "", &[], None);
    let mut selected = None;
    let mut show = |ui: &mut egui::Ui| {
        ui.spacing_mut().indent = 10.0;
        selected = render_sections(ui, "", 1.0, None, |ui, m, cx| {
            m.section_behavior = |id| RowBehavior {
                selectable: id != "application",
                branch_arm_indent: id == "application",
            };
            draw_roots(ui, &nav, m, cx);
        })
        .selected;
    };
    h.settle(2, &mut show);
    let left = |key| crate::tooltips::anchor(&h.ctx, key).unwrap().rect.left();
    assert!(left("nav.application.gpu") > left("nav.user.themes"));
    click_text(&mut h, "Themes", &mut show);
    click_text(&mut h, "Application Settings", &mut show);
    let out = h.frame(vec![], &mut show);
    assert!(!painted_text_rects(&out)
        .iter()
        .any(|(s, _)| s == "GPU & Rendering"));
    assert_eq!(selected, Some("user.themes"));
}

#[test]
fn custom_tree_reports_visible_rows_parent_focus_and_menu_key() {
    struct Group(u64, &'static str, Vec<Group>);
    impl TreeItem for Group {
        type Key = u64;
        fn key(&self) -> u64 {
            self.0
        }
        fn label(&self) -> &str {
            self.1
        }
        fn children(&self) -> &[Self] {
            &self.2
        }
        fn shows_count(&self) -> bool {
            self.0 == 1
        }
        fn count(&self) -> usize {
            17
        }
    }
    let root = Group(1, "Group", vec![Group(2, "Child", vec![])]);
    let mut h = Harness::new();
    let mut collapsed = HashSet::new();
    let (mut selected, mut chosen, mut goto) = (None, None, None);
    let mut rows = Vec::new();
    let mut menu_row = None;
    let parent_focused = std::cell::Cell::new(false);
    let child_id = std::cell::Cell::new(None);
    let mut show = |ui: &mut egui::Ui| {
        rows.clear();
        let mut menu = |ui: &mut egui::Ui, label: &str, key: &u64| {
            menu_row = Some((*key, label.to_owned()));
            ui.label("Save");
        };
        let mut cx = TreeCtx {
            collapsed: &mut collapsed,
            selected: &mut selected,
            chosen: &mut chosen,
            searching: false,
            search_query: None,
            focus_row: goto.take(),
            goto: &mut goto,
            scroll_to: None,
            depth_cap: 1,
            report_shortfall: false,
            context_menu: Some(&mut menu),
            rows: Some(&mut rows),
        };
        let metrics = Metrics::new(ui, 1.0);
        draw_node(ui, &root, 0, None, &metrics, &mut cx);
        parent_focused.set(rows[0].focused);
        child_id.set(rows.iter().find(|row| row.key == 2).map(|row| row.id));
    };
    h.settle(2, &mut show);
    let texts = painted_text_rects(&h.frame(vec![], &mut show));
    assert!(texts.iter().any(|(s, _)| s == "17"));
    assert!(texts.iter().any(|(s, _)| s == "2"));
    let pos = texts.iter().find(|(s, _)| s == "Child").unwrap().1.center();
    h.frame(vec![Event::PointerMoved(pos)], &mut show);
    for pressed in [true, false] {
        h.frame(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            &mut show,
        );
    }
    h.key(Key::Escape, &mut show);
    h.click(pos, &mut show);
    // The symbol navigator grants keyboard focus through the reported row ID.
    h.ctx
        .memory_mut(|m| m.request_focus(child_id.get().unwrap()));
    h.settle(1, &mut show);
    h.key(Key::ArrowLeft, &mut show);
    assert!(parent_focused.get());
    h.key(Key::ArrowLeft, &mut show);
    assert_eq!(menu_row, Some((2, "Child".into())));
    assert_eq!((selected, chosen), (Some(2), Some(2)));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, 1);
    assert!(!rows[0].selected);
}

#[test]
fn a_field_claim_blocks_shortcuts_but_allows_wheel_zoom() {
    let mut h = Harness::new();
    let mut result = 0.0;
    let modifiers = Modifiers::COMMAND;
    h.frame_with(
        vec![
            Event::PointerMoved(Pos2::new(50.0, 50.0)),
            Event::Key {
                key: Key::Minus,
                physical_key: Some(Key::Minus),
                pressed: true,
                repeat: false,
                modifiers,
            },
            Event::Zoom(1.25),
        ],
        modifiers,
        &mut |ui| {
            let id = egui::Id::unique(("sdb_field_keys_focus", ui.ctx().viewport_id()));
            ui.data_mut(|d| d.insert_temp(id, true));
            result = region_scale_input(ui, 0.8, Some(ui.clip_rect()), 1.0);
            assert!(ui.input(|i| i.key_pressed(Key::Minus)));
        },
    );
    assert_eq!(result, 1.0);
}

#[test]
fn counted_choices_return_the_host_key_only_on_activation() {
    let mut h = Harness::new();
    let mut picks = Vec::new();
    let mut show = |ui: &mut egui::Ui| {
        let choices = [ChoiceRow {
            key: "tools",
            label: "Tools",
            count: 23,
            hint: Some("Choose tools"),
        }];
        if let Some(key) = render_choice_rows(ui, egui::Id::unique("choices"), &choices, "") {
            picks.push(key);
        }
    };
    h.settle(2, &mut show);
    assert!(painted_text_rects(&h.frame(vec![], &mut show))
        .iter()
        .any(|(s, _)| s == "23"));
    click_text(&mut h, "Tools", &mut show);
    assert_eq!(picks, ["tools"]);
}

#[test]
fn clipped_rows_report_the_worst_shortfall_once() {
    let mut h = Harness::new();
    h.frame(vec![], &mut |ui| {
        ui.set_width(65.0);
        render_nav(ui, &tree(), "", 1.0);
    });
    let worst = take_label_shortfall(&h.ctx);
    assert!(worst > 0.0);
    assert_eq!(take_label_shortfall(&h.ctx), 0.0);
    note_label_shortfall(&h.ctx, worst);
    note_label_shortfall(&h.ctx, worst / 2.0);
    assert_eq!(take_label_shortfall(&h.ctx), worst);
}

#[test]
fn all_nav_entry_points_expand_a_folded_alias_hit_without_changing_the_fold() {
    for mode in 0..3 {
        let mut h = Harness::new();
        let scope = egui::Id::unique(("list", mode));
        let key = if mode == 0 {
            egui::Id::unique(COLLAPSED_ID)
        } else {
            scope.with(COLLAPSED_ID)
        };
        h.ctx
            .data_mut(|d| d.insert_temp(key, HashSet::from(["application"])));
        let names = ["mouse buttons", "pickbox", "gestures"];
        let aliases = |id: &str| if id == "b" { &names[..] } else { &[] };
        let out = h.frame(vec![], &mut |ui| {
            let query = NavQuery::new(names[mode]).with_aliases(&aliases);
            let tree = tree();
            match mode {
                0 => render_nav(ui, &tree, query, 1.0),
                1 => render_nav_scoped(ui, &tree, query, 1.0, scope),
                _ => render_nav_scoped_with_changes(ui, &tree, query, 1.0, scope, &()),
            };
        });
        let text = painted_text_rects(&out);
        assert!(text.iter().any(|(s, _)| s == "GPU & Rendering"), "{mode}");
        assert_eq!(text.iter().filter(|(s, _)| s == "1").count(), 2);
        assert!(h
            .ctx
            .data(|d| d.get_temp::<HashSet<&'static str>>(key))
            .unwrap()
            .contains("application"));
    }
}

#[test]
fn original_folder_clicks_and_indents_and_borrowed_rules_work_in_direct_lists() {
    for id in [
        "user.tool_options",
        "user.drawing_guides",
        "commands.edit",
        "user.group.commands",
        "user.group.drawing_aids",
        "other",
    ] {
        let mut h = Harness::new();
        let nodes = [Node::section(
            id,
            "Branch",
            vec![Node::section("child", "Child", vec![])],
        )];
        let mut chosen = None;
        let mut show = |ui: &mut egui::Ui| {
            ui.spacing_mut().indent = 8.0;
            let out = render_nav(ui, &nodes, "", 1.0);
            chosen = out.chosen.or(chosen);
        };
        h.settle(2, &mut show);
        let root = crate::tooltips::anchor(&h.ctx, &format!("nav.{id}"))
            .unwrap()
            .rect;
        let child = crate::tooltips::anchor(&h.ctx, "nav.child").unwrap().rect;
        assert_eq!(child.left() - root.left() > 8.0, id != "other", "{id}");
        click_text(&mut h, "Branch", &mut show);
        let out = h.frame(vec![], &mut show);
        let selectable = id.starts_with("user.group.") || id == "other";
        assert_eq!(chosen, selectable.then_some(id));
        assert_eq!(
            painted_text_rects(&out).iter().any(|(s, _)| s == "Child"),
            selectable
        );
    }
    let mut h = Harness::new();
    let folder = String::from("application");
    let rule = |id: &str| RowBehavior {
        selectable: id != folder,
        branch_arm_indent: id == folder,
    };
    let mut show = |ui: &mut egui::Ui| {
        let q = NavQuery::new("").with_section_behavior(&rule);
        assert!(
            render_nav_scoped(ui, &tree(), q, 1.0, egui::Id::unique("custom"))
                .chosen
                .is_none()
        );
    };
    h.settle(2, &mut show);
    click_text(&mut h, "Application Settings", &mut show);
    assert!(!painted_text_rects(&h.frame(vec![], &mut show))
        .iter()
        .any(|(s, _)| s == "GPU & Rendering"));
}

#[test]
fn a_host_can_claim_the_focus_loss_pass_without_writing_private_memory() {
    for key in [Key::Minus, Key::Plus, Key::Num0] {
        let mut h = Harness::new();
        let modifiers = Modifiers::COMMAND;
        let event = Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        for (claim_now, blocked) in [(true, true), (false, true), (false, false)] {
            h.frame_with(
                vec![Event::PointerMoved(Pos2::new(30.0, 30.0)), event.clone()],
                modifiers,
                &mut |ui| {
                    if claim_now {
                        claim_field_input(ui.ctx());
                    }
                    let scale = region_scale_input(ui, 0.8, Some(ui.clip_rect()), 1.0);
                    assert_eq!(scale == 0.8, blocked, "{key:?}");
                    assert_eq!(ui.input(|i| i.key_pressed(key)), blocked);
                },
            );
        }
    }
}

#[test]
fn a_late_field_claim_blocks_only_keyboard_events_through_the_next_pass() {
    let mut h = Harness::new();
    h.frame(
        vec![Event::PointerMoved(Pos2::new(30.0, 30.0))],
        &mut |ui| {
            region_scale_input(ui, 0.8, Some(ui.clip_rect()), 1.0);
            claim_field_input(ui.ctx());
            assert!(!field_claimed(ui.ctx()), "a pointer event is not a key");
        },
    );
    let modifiers = Modifiers::COMMAND;
    let key = Event::Key {
        key: Key::Minus,
        physical_key: Some(Key::Minus),
        pressed: true,
        repeat: false,
        modifiers,
    };
    for blocked in [true, false] {
        h.frame_with(vec![key.clone()], modifiers, &mut |ui| {
            let result = region_scale_input(ui, 0.8, Some(ui.clip_rect()), 1.0);
            assert_eq!(result, if blocked { 0.8 } else { 0.7 });
            assert_eq!(ui.input(|i| i.key_pressed(Key::Minus)), blocked);
        });
    }
}
