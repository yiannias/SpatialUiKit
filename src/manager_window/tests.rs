use super::*;
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, RawInput, Shape};

const SIZE: Vec2 = Vec2::new(900.0, 600.0);

/// A small manager window: a list of three, a side of `lines` rows.
struct Window {
    ctx: egui::Context,
    time: f64,
    saved_zoom: f32,
    state: BodyState,
    footer: Footer<'static>,
    hints: FooterHints<'static>,
    list_width: f32,
    even_margins: bool,
    lines: usize,
    /// How much wider than its room each side row is.
    too_wide: f32,
    side_rows: Vec<Rect>,
}

impl Window {
    fn new() -> Self {
        let ctx = egui::Context::default();
        // Text Size 100: the live scale is then the window's zoom alone.
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut window = Self {
            ctx,
            time: 0.0,
            saved_zoom: 1.0,
            state: BodyState::default(),
            footer: Footer::default(),
            hints: FooterHints::default(),
            list_width: LIST_WIDTH,
            even_margins: false,
            lines: 3,
            too_wide: 0.0,
            side_rows: Vec::new(),
        };
        window.frame(Vec::new());
        window.frame(Vec::new());
        window
    }

    fn frame(&mut self, events: Vec<Event>) -> (ManagerOutput, Vec<Shape>) {
        self.frame_with(events, Modifiers::NONE)
    }

    fn frame_with(
        &mut self,
        mut events: Vec<Event>,
        keys: Modifiers,
    ) -> (ManagerOutput, Vec<Shape>) {
        events.insert(0, Event::ModifiersChanged(keys));
        self.time += 0.05;
        let ctx = self.ctx.clone();
        let mut output = ManagerOutput::default();
        self.side_rows.clear();
        let out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| {
                let window = ManagerWindow::new(Id::unique("test"), self.saved_zoom)
                    .footer_hints(self.hints)
                    .list_width(self.list_width)
                    .even_margins(self.even_margins);
                output = window.footer(self.footer).show(ui, |ui, body| {
                    let column = ListColumn {
                        heading: "Dimension Styles",
                        search: None,
                        view: None,
                        button_rows: 1,
                    };
                    body.list(
                        ui,
                        column,
                        |ui| {
                            list_row(ui, "Default", "Current", true);
                            list_row(ui, "Interiors", "", false);
                        },
                        |ui| {
                            crate::row_button::row_button(ui, "New");
                        },
                    );
                    body.name(ui, "Default");
                    body.side(ui, |ui| {
                        let wide = ui.available_width() + self.too_wide;
                        for i in 0..self.lines {
                            let row = Vec2::new(wide, 30.0);
                            let (rect, _) = ui.allocate_exact_size(row, Sense::hover());
                            ui.painter().text(
                                rect.left_center(),
                                Align2::LEFT_CENTER,
                                format!("Setting {i}"),
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            self.side_rows.push(rect);
                        }
                    });
                    self.state.clone()
                });
            },
        );
        let shapes = out.shapes.iter().map(|s| s.shape.clone()).collect();
        out.drop_without_applying_deltas();
        (output, shapes)
    }

    fn click(&mut self, at: Pos2) -> ManagerOutput {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]).0
    }

    /// Clicks the button whose caption is `label`.
    fn press(&mut self, label: &str) -> ManagerOutput {
        let (_, shapes) = self.frame(Vec::new());
        let at = text(&shapes, label).expect(label).center();
        self.click(at)
    }

    /// Hovers the button captioned `label` until `hint` is drawn, and says
    /// whether it was. egui hides a tooltip after a click until the pointer
    /// moves, so the first frame moves the pointer.
    fn hinted(&mut self, label: &str, hint: &str) -> bool {
        let (_, shapes) = self.frame(Vec::new());
        let at = text(&shapes, label)
            .unwrap_or_else(|| panic!("{label}"))
            .center();
        for i in 0..60 {
            let events = if i == 0 {
                vec![Event::PointerMoved(at)]
            } else {
                Vec::new()
            };
            let (_, shapes) = self.frame(events);
            if text(&shapes, hint).is_some() {
                return true;
            }
        }
        false
    }

    fn asking(&mut self) -> bool {
        let (_, shapes) = self.frame(Vec::new());
        text(&shapes, CLOSE_QUESTION).is_some()
    }

    fn unsaved() -> Self {
        let mut window = Self::new();
        window.state = BodyState {
            ready: true,
            unsaved: true,
            ..Default::default()
        };
        window.frame(Vec::new());
        window
    }
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn text(shapes: &[Shape], want: &str) -> Option<Rect> {
    shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == want => Some(t.galley.rect.translate(t.pos.to_vec2())),
        Shape::Vec(v) => text(v, want),
        _ => None,
    })
}

/// The outlines of the frames, by width.
fn outlines(shapes: &[Shape], width: f32) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.stroke.width == width && r.fill == Color32::TRANSPARENT => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

#[test]
fn the_columns_and_the_full_width_footer_sit_at_the_sheets_measures() {
    for zoom in [1.0, 1.25] {
        let window = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(1200.0, 800.0));
        let l = layout(window, zoom);
        assert_eq!(l.footer.x_range(), window.x_range(), "line to both edges");
        assert_eq!(l.footer.bottom(), window.bottom());
        assert!(near(l.footer.height(), 56.0 * zoom));
        assert!(near(l.list.left(), window.left() + 24.0 * zoom));
        assert!(near(l.list.top(), window.top() + 42.0 * zoom));
        assert!(near(l.list.width(), 248.0 * zoom));
        assert!(near(l.side.left() - l.list.right(), 14.0 * zoom));
        assert!(near(l.side.right(), window.right() - 24.0 * zoom));
        assert!(near(l.footer.top() - l.side.bottom(), 14.0 * zoom));
        assert_eq!(l.side.bottom(), l.list.bottom());
    }
}

#[test]
fn a_small_windows_list_takes_30_percent_and_never_under_180() {
    let width = |w| layout(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 500.0)), 1.0);
    assert!(near(width(700.0).list.width(), 210.0));
    assert_eq!(width(400.0).list.width(), 180.0);
    assert!(width(200.0).side.width() >= 0.0);
}

#[test]
fn a_wider_list_is_asked_for_and_the_side_follows() {
    let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
    let wider = layout_with_list_width(window, 1.0, 320.0);
    assert!(near(wider.list.width(), 320.0), "{:?}", wider.list);
    assert!(near(wider.side.left() - wider.list.right(), GAP));
    assert!(near(wider.side.right(), window.right() - MARGIN));
    // A small window keeps the 30% share and the least width.
    let small = Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 500.0));
    assert!(near(
        layout_with_list_width(small, 1.0, 320.0).list.width(),
        210.0
    ));
    // And the default is still 248.
    assert!(near(layout(window, 1.0).list.width(), LIST_WIDTH));
}

/// A list width under the least width is the least width, not a panic: the
/// button row asks for one narrower than the list can be (2026-12-17).
#[test]
fn a_list_width_under_the_least_width_takes_the_least_width() {
    let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
    for scale in [1.0, 1.25] {
        let l = layout_with_list_width(window, scale, 100.0);
        assert!(
            near(l.list.width(), LIST_MIN_WIDTH * scale),
            "{scale}: {:?}",
            l.list
        );
        // And the side still follows it, never left of the list.
        assert!(near(l.side.left() - l.list.right(), GAP * scale), "{scale}");
    }
    // Through the window too: the drawn list frame is the least width.
    let mut w = Window::new();
    w.list_width = 100.0;
    w.frame(Vec::new());
    let (_, shapes) = w.frame(Vec::new());
    let frames = outlines(&shapes, 1.0);
    assert!(
        frames.iter().any(|r| near(r.width(), LIST_MIN_WIDTH)),
        "{frames:?}"
    );
}

#[test]
fn the_full_width_body_spans_both_columns_between_the_margin_and_the_footer() {
    for zoom in [1.0_f32, 1.25] {
        let mut room = Rect::NOTHING;
        draw(SIZE, 100, zoom, |_ui, b| {
            room = b.full_width();
        });
        let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), zoom);
        assert!(near(room.left(), l.list.left()), "{zoom}: {room:?}");
        assert!(near(room.right(), l.side.right()), "{zoom}: {room:?}");
        assert!(near(room.top(), l.list.top()), "{zoom}: {room:?}");
        assert!(near(room.bottom(), l.side.bottom()), "{zoom}: {room:?}");
        assert!(room.contains_rect(l.list) && room.contains_rect(l.side));
        assert!(room.height() > 0.0);
    }
}

/// The painted size of the first text `want`.
fn text_size(shapes: &[Shape], want: &str) -> Option<f32> {
    shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == want => {
            Some(t.galley.job.sections[0].format.font_id.size)
        }
        Shape::Vec(v) => text_size(v, want),
        _ => None,
    })
}

/// The first text shape whose text `want` accepts.
fn text_where<'a>(
    shapes: &'a [Shape],
    want: &dyn Fn(&str) -> bool,
) -> Option<&'a egui::epaint::TextShape> {
    shapes.iter().find_map(|s| match s {
        Shape::Text(t) if want(t.galley.text()) => Some(t),
        Shape::Vec(v) => text_where(v, want),
        _ => None,
    })
}

/// Every filled rectangle's rect, in paint order.
fn filled_rects(shapes: &[Shape], out: &mut Vec<Rect>) {
    for s in shapes {
        match s {
            Shape::Rect(r) if r.fill != Color32::TRANSPARENT => out.push(r.rect),
            Shape::Vec(v) => filled_rects(v, out),
            _ => {}
        }
    }
}

#[test]
fn a_list_heading_can_carry_a_trailing_word_at_the_frames_right() {
    for zoom in [1.0_f32, 1.25] {
        let shapes = draw(SIZE, 100, zoom, |ui, b| {
            let column = ListColumn {
                heading: "Line Patterns",
                search: None,
                view: None,
                button_rows: 0,
            };
            let _ = b.list_frame(ui, column);
            b.list_heading_trailing(ui, "Used by");
        });
        let list = layout(Rect::from_min_size(Pos2::ZERO, SIZE), zoom).list;
        let trailing = text(&shapes, "Used by").expect("trailing");
        assert!(
            near(trailing.right(), list.right() - 6.0 * zoom),
            "{zoom}: {trailing:?} in {list:?}"
        );
        assert!(near(trailing.center().y, HEADING_Y * zoom), "{zoom}");
        assert!(near(
            text_size(&shapes, "Used by").unwrap(),
            LIST_TEXT * zoom
        ));
        let heading = text(&shapes, "Line Patterns").expect("heading");
        assert!(near(heading.left(), list.left() + 6.0 * zoom));
        // A trailing longer than the frame is cut, never run over the heading.
        let long = "Used by every category ".repeat(20);
        let shapes = draw(SIZE, 100, zoom, |ui, b| {
            let column = ListColumn {
                heading: "Line Patterns",
                search: None,
                view: None,
                button_rows: 0,
            };
            let _ = b.list_frame(ui, column);
            b.list_heading_trailing(ui, &long);
        });
        let painted = shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text().starts_with("Used by") => Some(t),
            _ => None,
        });
        let painted = painted.expect("the long trailing is painted");
        assert!(painted.galley.elided, "{zoom}: it is cut");
        assert!(
            painted.pos.x >= list.left() + 6.0 * zoom - 0.1,
            "{zoom}: {:?}",
            painted.pos
        );
    }
}

#[test]
fn controls_can_sit_between_the_preview_and_the_side_frame() {
    let mut control = Rect::NOTHING;
    let mut preview = Rect::NOTHING;
    let mut side = Rect::NOTHING;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        side = b.parts().side;
        preview = b.preview(ui, 120.0);
        b.between_preview_and_side(ui, |ui| {
            control = ui
                .allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click())
                .0;
        });
        b.side(ui, |_| {});
    });
    assert!(near(control.top(), preview.bottom() + 10.0), "{control:?}");
    assert!(near(control.width(), side.width()), "{control:?}");
    let frames = outlines(&shapes, 1.0);
    assert!(
        frames
            .iter()
            .any(|r| near(r.top(), control.bottom() + 10.0) && near(r.left(), side.left())),
        "{frames:?}"
    );
}

#[test]
fn an_aside_with_a_preview_stacks_the_well_over_the_frame() {
    let mut room = Rect::NOTHING;
    let mut side_after = Rect::NOTHING;
    let mut side_before = Rect::NOTHING;
    let shapes = draw(Vec2::new(1200.0, 800.0), 100, 1.0, |ui, b| {
        side_before = b.parts().side;
        room = b.aside_with_preview(ui, "Preview", 480.0, 120.0);
        side_after = b.parts().side;
    });
    assert!(side_after.right() < side_before.right());
    let frames: Vec<Rect> = outlines(&shapes, 1.0)
        .into_iter()
        .filter(|r| near(r.right(), side_before.right()))
        .collect();
    assert_eq!(frames.len(), 2, "{frames:?}");
    let mut sorted = frames;
    sorted.sort_by(|a, b| a.top().total_cmp(&b.top()));
    for f in &sorted {
        assert!(near(f.width(), 480.0), "{f:?}");
    }
    assert!(near(sorted[0].height(), 120.0), "{sorted:?}");
    assert!(
        near(sorted[1].top() - sorted[0].bottom(), 10.0),
        "{sorted:?}"
    );
    assert!(near(sorted[1].bottom(), side_before.bottom()), "{sorted:?}");
    assert!(near(room.left(), sorted[1].left() + 14.0), "{room:?}");
    assert!(near(room.top(), sorted[1].top() + 14.0), "{room:?}");
    assert!(text(&shapes, "Preview").is_some());
}

#[test]
fn a_side_list_insets_its_rows_7_from_the_frame() {
    let mut room = Rect::NOTHING;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        b.side_list(ui, |ui| {
            room = ui.max_rect();
            list_row(ui, "Default", "", true);
        });
    });
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    assert!(near(room.left(), side.left() + SIDE_ROW_INSET), "{room:?}");
    assert!(near(room.top(), side.top() + SIDE_ROW_INSET), "{room:?}");
    let mut fills = Vec::new();
    filled_rects(&shapes, &mut fills);
    assert!(
        fills
            .iter()
            .any(|r| near(r.left(), side.left() + SIDE_ROW_INSET) && near(r.height(), 22.0)),
        "{fills:?}"
    );
}

#[test]
fn a_column_heading_sits_at_the_list_size_and_the_heading_line() {
    for zoom in [1.0_f32, 1.25] {
        let mut side = Rect::NOTHING;
        let shapes = draw(SIZE, 100, zoom, |ui, b| {
            side = b.parts().side;
            b.column_heading(ui, "Elements");
        });
        let heading = text(&shapes, "Elements").expect("heading");
        assert!(near(heading.center().y, HEADING_Y * zoom), "{zoom}");
        assert!(near(heading.left(), side.left() + 6.0 * zoom), "{zoom}");
        assert!(near(
            text_size(&shapes, "Elements").unwrap(),
            LIST_TEXT * zoom
        ));
        // It is not the window's name: 13.7, not 17.
        assert!(!near(
            text_size(&shapes, "Elements").unwrap(),
            NAME_TEXT * zoom
        ));
    }
}

/// What a side row shows: the search row, or a named scroll place.
#[derive(Clone, Copy)]
enum SideMode {
    Search,
    Row(&'static str),
}

/// One side in a fixed context, with the first row's top kept so a scroll can
/// be seen.
struct SideScroll {
    ctx: egui::Context,
    query: String,
    top: f32,
    mode: SideMode,
}

impl SideScroll {
    fn new() -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        Self {
            ctx,
            query: String::new(),
            top: 0.0,
            mode: SideMode::Search,
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let mode = self.mode;
        let query = &mut self.query;
        let mut top = self.top;
        let out = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                events,
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(Id::unique("side_scroll"), 1.0)
                    .footer(Footer::default())
                    .show(ui, |ui, b| {
                        let contents = |ui: &mut Ui| {
                            for i in 0..80 {
                                let row = ui.label(format!("Row {i}"));
                                if i == 0 {
                                    top = row.rect.top();
                                }
                            }
                        };
                        match mode {
                            SideMode::Search => {
                                b.side_with_search(ui, query, "Search", contents);
                            }
                            SideMode::Row(scroll_id) => {
                                b.side_with_row(
                                    ui,
                                    SideRow {
                                        search: (query, "Search"),
                                        count: crate::search::SearchCount::Hidden,
                                        right: None,
                                        view: None,
                                        scroll_id,
                                    },
                                    contents,
                                );
                            }
                        }
                        BodyState::default()
                    });
            },
        );
        crate::layout_output(out);
        self.top = top;
    }
}

/// The review's point 1: `side_with_search` must keep the scroll place it has
/// always had, "side_search". Going through the new side row must not rename
/// it, or every existing side forgets where it was. It keeps the place across
/// frames and gets it back after another side row took "side_row".
#[test]
fn a_side_with_search_keeps_its_old_scroll_place() {
    let mut rig = SideScroll::new();
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    rig.frame(vec![Event::PointerMoved(side.center())]);
    rig.frame(Vec::new());
    let before = rig.top;
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    for _ in 0..3 {
        rig.frame(vec![wheel.clone()]);
    }
    for _ in 0..20 {
        rig.frame(Vec::new());
    }
    let scrolled = rig.top;
    assert!(
        scrolled < before - 1.0,
        "the wheel scrolled the side: {before} to {scrolled}"
    );
    // The same id keeps it.
    rig.frame(Vec::new());
    assert!(near(rig.top, scrolled), "{} vs {scrolled}", rig.top);
    // A different id starts over...
    rig.mode = SideMode::Row("side_row");
    rig.frame(Vec::new());
    assert!(near(rig.top, before), "{} vs {before}", rig.top);
    // ...and the old id gives the old place back.
    rig.mode = SideMode::Row("side_search");
    rig.frame(Vec::new());
    assert!(near(rig.top, scrolled), "{} vs {scrolled}", rig.top);
}

#[test]
fn the_side_row_holds_the_search_a_control_and_a_three_view_switch() {
    let mut query = String::new();
    let mut view = crate::style_list::ViewChoice::List;
    let mut control = Rect::NOTHING;
    let mut room_top = 0.0;
    let mut side = Rect::NOTHING;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        side = b.parts().side;
        b.side_with_row(
            ui,
            SideRow {
                search: (&mut query, "Search things"),
                count: crate::search::SearchCount::Results(3),
                right: Some(&mut |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(60.0, 22.0), Sense::click());
                    control = rect;
                    ui.painter().rect_filled(rect, 0.0, Color32::RED);
                }),
                view: Some((&mut view, Id::unique("three_views"))),
                scroll_id: "side_row",
            },
            |ui| room_top = ui.max_rect().top(),
        );
    });
    assert!(near(control.height(), 22.0), "{control:?}");
    assert!(near(control.top(), side.top() + 8.0), "{control:?}");
    assert!(control.right() <= side.right() - 8.0, "{control:?}");
    let mut fills = Vec::new();
    filled_rects(&shapes, &mut fills);
    assert!(fills.contains(&control), "the caller's control is drawn");
    // The view switch takes the row's right corner, past the control.
    assert!(
        fills
            .iter()
            .any(|r| r.left() >= control.right() - 0.5 && r.right() <= side.right() - 7.9),
        "{fills:?}"
    );
    // The search takes the room left of the control.
    let hint = text(&shapes, "Search things").expect("search hint");
    assert!(hint.right() < control.left(), "{hint:?} vs {control:?}");
    // The room below starts one gap under the row.
    assert!(near(room_top, side.top() + 8.0 + 22.0 + 8.0), "{room_top}");
}

#[test]
fn a_list_row_with_chips_keeps_them_inside_the_row_before_the_trailing_word() {
    for percent in [100_u16, 150] {
        let s = f32::from(percent) / 100.0;
        let chips = [
            ListChip::new("Moved").hint("Moved by two"),
            ListChip::new("Edited"),
        ];
        let mut row = Rect::NOTHING;
        let shapes = draw(Vec2::new(420.0, 600.0), percent, 1.0, |ui, _b| {
            row = list_row_with_chips(
                ui,
                "A link name too long to fit beside its chips and its trailing word",
                &chips,
                "used",
                true,
            )
            .rect;
        });
        assert!(near(row.height(), LIST_ROW * s), "{percent}: {row:?}");
        let chip_outlines: Vec<Rect> = outlines(&shapes, 1.0)
            .into_iter()
            .filter(|r| near(r.height(), CHIP_HEIGHT * s))
            .collect();
        assert_eq!(chip_outlines.len(), 2, "{percent}: {chip_outlines:?}");
        assert!(chip_outlines[0].left() < chip_outlines[1].left());
        for chip in &chip_outlines {
            assert!(row.contains_rect(*chip), "{percent}: {chip:?} in {row:?}");
        }
        assert!(
            near(
                chip_outlines[1].left() - chip_outlines[0].right(),
                CHIP_GAP * s
            ),
            "{percent}: {chip_outlines:?}"
        );
        let trailing = text(&shapes, "used").expect("trailing");
        assert!(
            chip_outlines[1].right() <= trailing.left() - 8.0 * s + 0.5,
            "{percent}: {chip_outlines:?} over {trailing:?}"
        );
        let name = text_where(&shapes, &|t| t.starts_with("A link name")).expect("name");
        assert!(name.galley.elided, "{percent}: the name is cut");
        assert!(
            name.pos.x + name.galley.size().x <= chip_outlines[0].left() + 0.5,
            "{percent}: the name runs under the first chip"
        );
        // The picked fill is the whole row, not just the name.
        let mut fills = Vec::new();
        filled_rects(&shapes, &mut fills);
        assert!(
            fills.iter().any(|r| r.size() == row.size()),
            "{percent}: the picked fill spans the row: {fills:?}"
        );
    }
}

#[test]
fn the_name_with_a_subtitle_moves_the_name_up_and_keeps_the_subtitle_above_the_frames() {
    for zoom in [1.0_f32, 1.25] {
        let mut side = Rect::NOTHING;
        let shapes = draw(SIZE, 100, zoom, |ui, b| {
            b.name_with_subtitle(ui, "Framing", "Workspace in Plan.sds");
            side = b.parts().side;
        });
        let name = text(&shapes, "Framing").expect("name");
        let subtitle = text(&shapes, "Workspace in Plan.sds").expect("subtitle");
        assert!(
            near(name.center().y, (HEADING_Y - SUBHEADING_SHIFT) * zoom),
            "{zoom}: {name:?}"
        );
        assert!(
            near(subtitle.center().y, (HEADING_Y + SUBHEADING_SHIFT) * zoom),
            "{zoom}: {subtitle:?}"
        );
        for part in [name, subtitle] {
            assert!(
                near(part.left(), side.left() + 6.0 * zoom),
                "{zoom}: {part:?}"
            );
        }
        assert!(name.center().y < subtitle.center().y);
        assert!(
            subtitle.bottom() <= FRAME_TOP * zoom + 0.1,
            "{zoom}: {subtitle:?} meets the frame"
        );
        assert!(near(
            text_size(&shapes, "Framing").unwrap(),
            NAME_TEXT * zoom
        ));
        assert!(near(
            text_size(&shapes, "Workspace in Plan.sds").unwrap(),
            SUBHEADING_SIZE * zoom
        ));
        // The plain name keeps its own place.
        let shapes = draw(SIZE, 100, zoom, |ui, b| b.name(ui, "Framing"));
        assert!(near(
            text(&shapes, "Framing").unwrap().center().y,
            HEADING_Y * zoom
        ));
    }
}

#[test]
fn the_drawn_frames_and_footer_buttons_match_the_layout() {
    let mut w = Window::new();
    let (_, shapes) = w.frame(Vec::new());
    let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0);
    let frames = outlines(&shapes, 1.0);
    assert!(frames.contains(&l.side), "{frames:?}");
    // The list's frame stops 8 above its 22 point buttons.
    let list = Rect::from_min_max(l.list.min, l.list.max - Vec2::new(0.0, 30.0));
    assert!(frames.contains(&list), "{frames:?}");
    let buttons = outlines(&shapes, 2.0);
    assert_eq!(buttons.len(), 2, "Apply and Close");
    for b in &buttons {
        assert_eq!(b.size(), FOOTER_BUTTON);
        assert!(near(b.bottom(), SIZE.y - 12.0));
    }
    assert!(near(buttons[0].right(), SIZE.x - 24.0));
    assert!(near(buttons[0].left() - buttons[1].right(), 8.0));
    for (label, button) in [("Apply", buttons[0]), ("Close", buttons[1])] {
        let caption = text(&shapes, label).expect(label);
        assert!(near(caption.center().x, button.center().x), "{label}");
    }
}

#[test]
fn with_even_margins_off_the_frames_and_footer_keep_the_original_positions() {
    for zoom in [1.0_f32, 1.25] {
        let mut w = Window::new();
        w.saved_zoom = zoom;
        w.frame(Vec::new());
        let (_, shapes) = w.frame(Vec::new());
        let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), zoom);
        let frames = outlines(&shapes, 1.0);
        assert!(
            frames
                .iter()
                .any(|r| near(r.left(), l.list.left()) && near(r.right(), l.list.right())),
            "{zoom}: {frames:?}"
        );
        assert!(
            frames
                .iter()
                .any(|r| near(r.left(), l.side.left()) && near(r.right(), l.side.right())),
            "{zoom}: {frames:?}"
        );
        assert!(near(l.footer.height(), FOOTER_HEIGHT * zoom), "{zoom}");
        let label = text(&shapes, &zoom_text(zoom)).expect("zoom text");
        assert!(near(label.left(), MARGIN * zoom), "{zoom}: {label:?}");
        let buttons = outlines(&shapes, 2.0 * zoom);
        assert_eq!(buttons.len(), 2, "{zoom}: {buttons:?}");
        for b in &buttons {
            assert!(
                near(b.bottom(), SIZE.y - FOOTER_BUTTON_BOTTOM * zoom),
                "{zoom}: {b:?}"
            );
        }
        assert!(
            near(buttons[0].right(), SIZE.x - MARGIN * zoom),
            "{zoom}: {buttons:?}"
        );
    }
}

#[test]
fn even_margins_sets_every_edge_gap_to_14_at_any_scale() {
    for scale in [1.0_f32, 1.25] {
        let mut w = Window::new();
        w.saved_zoom = scale;
        w.even_margins = true;
        w.frame(Vec::new());
        let (_, shapes) = w.frame(Vec::new());
        let edge = GAP * scale;
        let window = Rect::from_min_size(Pos2::ZERO, SIZE);
        let l =
            layout_with_list_width_and_margin(window, scale, LIST_WIDTH, GAP, EVEN_FOOTER_HEIGHT);
        let footer_top = SIZE.y - EVEN_FOOTER_HEIGHT * scale;
        assert!(near(l.footer.top(), footer_top), "{scale}: {:?}", l.footer);
        assert!(
            near(l.footer.height(), EVEN_FOOTER_HEIGHT * scale),
            "{scale}"
        );
        assert!(near(l.list.left(), edge), "{scale}: {:?}", l.list);
        assert!(near(l.side.right(), SIZE.x - edge), "{scale}: {:?}", l.side);
        assert!(
            near(l.side.bottom(), footer_top - edge),
            "{scale}: {:?}",
            l.side
        );
        let default = layout(window, scale);
        assert!(l.side.width() > default.side.width(), "{scale}");
        assert!(
            near(
                l.side.width() - default.side.width(),
                2.0 * (MARGIN - GAP) * scale
            ),
            "{scale}: {} vs {}",
            l.side.width(),
            default.side.width()
        );
        let frames = outlines(&shapes, 1.0);
        assert!(
            frames
                .iter()
                .any(|r| near(r.left(), edge) && near(r.right(), l.list.right())),
            "{scale}: list frame {frames:?}"
        );
        let side = frames
            .iter()
            .find(|r| near(r.right(), SIZE.x - edge))
            .expect("side frame");
        assert!(near(side.left(), l.side.left()), "{scale}: {side:?}");
        assert!(
            near(side.bottom(), footer_top - edge),
            "{scale}: frames end 14 above the footer's line: {side:?}"
        );
        let label = text(&shapes, &zoom_text(scale)).expect("zoom text");
        assert!(near(label.left(), edge), "{scale}: footer text {label:?}");
        let buttons = outlines(&shapes, 2.0 * scale);
        assert_eq!(buttons.len(), 2, "{scale}: {buttons:?}");
        let last = buttons[0];
        assert!(
            near(last.right(), SIZE.x - edge),
            "{scale}: last button right {buttons:?}"
        );
        assert!(
            near(last.bottom(), SIZE.y - edge),
            "{scale}: last button above the bottom {buttons:?}"
        );
        assert!(
            near(last.top(), footer_top + edge),
            "{scale}: last button below the footer's line {buttons:?}"
        );
        assert!(
            near(last.bottom() - last.top(), FOOTER_BUTTON.y * scale),
            "{scale}: {last:?}"
        );
    }
}

#[test]
fn the_windows_own_list_width_is_the_one_it_draws() {
    let mut w = Window::new();
    w.list_width = 260.0;
    w.frame(Vec::new());
    let (_, shapes) = w.frame(Vec::new());
    let l = layout_with_list_width(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0, 260.0);
    let frames = outlines(&shapes, 1.0);
    assert!(
        frames
            .iter()
            .any(|r| near(r.width(), 260.0) && near(r.left(), l.list.left())),
        "{frames:?}"
    );
    assert!(frames.contains(&l.side), "{frames:?}");
}

/// Nothing sits beside or behind the bar, and it is there only when needed.
#[test]
fn the_sides_contents_keep_clear_of_the_scroll_bar_and_do_not_move() {
    let mut w = Window::new();
    w.frame(Vec::new());
    let short = w.side_rows[0];
    w.lines = 60;
    w.frame(Vec::new());
    w.frame(Vec::new());
    let long = w.side_rows[0];
    assert_eq!(short.x_range(), long.x_range());
    let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0);
    assert!(near(l.side.right() - long.right(), 6.5 + 7.5 + 8.0));
    assert!(near(long.left() - l.side.left(), 14.0));
}

/// The bar stays inside the frame even when the contents do not fit (found in
/// the small-window picture, 2026-12-12).
#[test]
fn contents_that_are_too_wide_never_push_the_bar_out_of_the_frame() {
    let mut w = Window::new();
    w.lines = 60;
    w.too_wide = 200.0;
    // The bar grows in over a few frames.
    for _ in 0..20 {
        w.frame(Vec::new());
    }
    let (_, shapes) = w.frame(Vec::new());
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    let bars: Vec<Rect> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if near(r.rect.width(), SCROLL_BAR) => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), 2, "the side's track and grip");
    for bar in bars {
        assert!(near(side.right() - bar.right(), SCROLL_TO_FRAME), "{bar:?}");
    }
}

/// What an `EvenSide`'s contents draw.
#[derive(Clone, Copy)]
enum EvenSideContents {
    /// One row filling the width, `height` points tall at 100% (times the zoom).
    Row,
    /// A fixed block `block` points tall at 100%, then a filler that takes what
    /// is left of the room.
    FillAndBlock(f32),
    /// One row whose height is `available_width * slope`, taller when wider.
    WidthDependent(f32),
    /// One row that takes all of `ui.available_height()`.
    AvailableHeight,
}

/// One side in a fixed context, drawn through the window's `even_margins`
/// switch, with one content rect `height` points tall at 100% (times the
/// scale). Keeps the rect the contents took, to read its margins.
struct EvenSide {
    ctx: egui::Context,
    time: f64,
    zoom: f32,
    even: bool,
    size: Vec2,
    contents: EvenSideContents,
    height: f32,
    row: Rect,
}

impl EvenSide {
    fn new(zoom: f32, even: bool) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        Self {
            ctx,
            time: 0.0,
            zoom,
            even,
            size: SIZE,
            contents: EvenSideContents::Row,
            height: 30.0,
            row: Rect::NOTHING,
        }
    }

    fn frame(&mut self) {
        self.time += 0.05;
        let (even, zoom, height, size, contents) =
            (self.even, self.zoom, self.height, self.size, self.contents);
        let mut row = Rect::NOTHING;
        let out = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(Id::unique("side_even_test"), zoom)
                    .footer(Footer::default())
                    .even_margins(even)
                    .show(ui, |ui, b| {
                        let add = |ui: &mut Ui| match contents {
                            EvenSideContents::Row => {
                                let size = Vec2::new(ui.available_width(), height * zoom);
                                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                                row = rect;
                            }
                            EvenSideContents::FillAndBlock(block) => {
                                // No gap between the block and the filler, so
                                // together they fill the room exactly.
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let width = ui.available_width();
                                let fixed = Vec2::new(width, block * zoom);
                                let (block_rect, _) = ui.allocate_exact_size(fixed, Sense::hover());
                                let rest = ui.available_height().max(0.0);
                                let mut bottom = block_rect.bottom();
                                if rest > 0.0 {
                                    let filler = Vec2::new(width, rest);
                                    let (filler_rect, _) =
                                        ui.allocate_exact_size(filler, Sense::hover());
                                    bottom = filler_rect.bottom();
                                }
                                row = Rect::from_min_max(
                                    block_rect.min,
                                    Pos2::new(block_rect.right(), bottom),
                                );
                            }
                            EvenSideContents::WidthDependent(slope) => {
                                let width = ui.available_width();
                                let size = Vec2::new(width, width * slope);
                                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                                row = rect;
                            }
                            EvenSideContents::AvailableHeight => {
                                let size = Vec2::new(ui.available_width(), ui.available_height());
                                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                                row = rect;
                            }
                        };
                        b.side(ui, add);
                        BodyState::default()
                    });
            },
        );
        out.drop_without_applying_deltas();
        self.row = row;
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame();
        }
    }
}

fn side_of(zoom: f32) -> Rect {
    layout(Rect::from_min_size(Pos2::ZERO, SIZE), zoom).side
}

fn even_side_of(zoom: f32) -> Rect {
    even_side_of_size(SIZE, zoom)
}

fn even_side_of_size(size: Vec2, zoom: f32) -> Rect {
    layout_with_list_width_and_margin(
        Rect::from_min_size(Pos2::ZERO, size),
        zoom,
        LIST_WIDTH,
        GAP,
        EVEN_FOOTER_HEIGHT,
    )
    .side
}

#[test]
fn even_margins_gives_short_side_contents_equal_14_point_margins_at_any_scale() {
    for zoom in [1.0_f32, 1.25] {
        let mut rig = EvenSide::new(zoom, true);
        rig.height = 100.0;
        rig.settle(4);
        let frame = even_side_of(zoom);
        let row = rig.row;
        assert!(
            near(row.left() - frame.left(), SIDE_INSET * zoom),
            "{zoom}: left {row:?} in {frame:?}"
        );
        assert!(
            near(frame.right() - row.right(), SIDE_INSET * zoom),
            "{zoom}: right {row:?} in {frame:?}"
        );
        assert!(
            near(row.top() - frame.top(), SIDE_INSET * zoom),
            "{zoom}: top {row:?} in {frame:?}"
        );
    }
}

#[test]
fn even_margins_gives_tall_side_contents_the_bar_room_as_before() {
    let zoom = 1.0;
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    let mut even = EvenSide::new(zoom, true);
    even.height = 2000.0;
    even.settle(5);
    let frame = even_side_of(zoom);
    assert!(
        near(even.row.left() - frame.left(), SIDE_INSET * zoom),
        "left: {:?} in {frame:?}",
        even.row
    );
    assert!(
        near(frame.right() - even.row.right(), bar_room),
        "the bar's room at the right: {:?} in {frame:?}",
        even.row
    );
    // With the switch off, the side keeps the same insets in its own frame.
    let mut plain = EvenSide::new(zoom, false);
    plain.height = 2000.0;
    plain.settle(5);
    let plain_frame = side_of(zoom);
    assert!(
        near(plain.row.left() - plain_frame.left(), SIDE_INSET * zoom),
        "off left: {:?} in {plain_frame:?}",
        plain.row
    );
    assert!(
        near(plain_frame.right() - plain.row.right(), bar_room),
        "off right: {:?} in {plain_frame:?}",
        plain.row
    );
}

#[test]
fn even_margins_side_goes_back_to_equal_margins_when_tall_contents_become_short() {
    let zoom = 1.0;
    let frame = even_side_of(zoom);
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    let mut rig = EvenSide::new(zoom, true);
    rig.height = 2000.0;
    rig.settle(5);
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "tall first: {:?}",
        rig.row
    );
    rig.height = 100.0;
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom),
        "{:?}",
        rig.row
    );
    assert!(
        near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
        "{:?}",
        rig.row
    );
}

#[test]
fn even_margins_side_takes_the_bar_away_when_contents_fit_the_room() {
    let zoom = 1.0;
    let frame = even_side_of(zoom);
    let room = frame.height() - 2.0 * SIDE_INSET * zoom;
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    // 8 points shorter than the room: it fits, with no 16 points of slack.
    let between = (room - 8.0 * zoom) / zoom;
    let mut rig = EvenSide::new(zoom, true);
    rig.height = 2000.0;
    rig.settle(5);
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "tall first: {:?}",
        rig.row
    );
    rig.height = between;
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom),
        "{:?}",
        rig.row
    );
    assert!(
        near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
        "{:?}",
        rig.row
    );
    // Starting with no bar, the same height never brings one in.
    let mut short = EvenSide::new(zoom, true);
    short.height = 100.0;
    short.settle(3);
    short.height = between;
    for _ in 0..8 {
        short.frame();
        assert!(
            near(short.row.left() - frame.left(), SIDE_INSET * zoom)
                && near(frame.right() - short.row.right(), SIDE_INSET * zoom),
            "no bar stays for a height that fits: {:?}",
            short.row
        );
    }
    // Taller than the room: the bar comes in and keeps its room.
    rig.height = (room + 8.0 * zoom) / zoom;
    rig.settle(4);
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "too tall: {:?}",
        rig.row
    );
}

#[test]
fn even_margins_side_returns_to_equal_margins_when_a_small_window_is_enlarged() {
    let zoom = 1.0;
    let frame = even_side_of(zoom);
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    let mut rig = EvenSide::new(zoom, true);
    rig.contents = EvenSideContents::FillAndBlock(200.0);
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom),
        "large left: {:?} in {frame:?}",
        rig.row
    );
    assert!(
        near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
        "large right: {:?} in {frame:?}",
        rig.row
    );
    // Shrink the screen: the fixed block no longer fits, so the bar comes in.
    let small = Vec2::new(640.0, 300.0);
    rig.size = small;
    rig.settle(4);
    let small_frame = even_side_of_size(small, zoom);
    assert!(
        near(rig.row.left() - small_frame.left(), SIDE_INSET * zoom),
        "small left: {:?} in {small_frame:?}",
        rig.row
    );
    assert!(
        near(small_frame.right() - rig.row.right(), bar_room),
        "small right: {:?} in {small_frame:?}",
        rig.row
    );
    // Enlarge it again: the contents fit exactly, and the bar goes away.
    rig.size = SIZE;
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom),
        "enlarged left: {:?} in {frame:?}",
        rig.row
    );
    assert!(
        near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
        "enlarged right: {:?} in {frame:?}",
        rig.row
    );
}

#[test]
fn even_margins_side_width_dependent_contents_flip_at_most_twice_and_stay() {
    let zoom = 1.0;
    let frame = even_side_of(zoom);
    let room_height = frame.height() - 2.0 * SIDE_INSET * zoom;
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    let no_bar_width = frame.width() - 2.0 * SIDE_INSET * zoom;
    let bar_width = frame.width() - SIDE_INSET * zoom - bar_room;
    // Halfway between: it fits in the bar's narrower room and overflows in the
    // wider room with no bar.
    let slope = room_height / ((bar_width + no_bar_width) * 0.5);
    assert!(bar_width * slope <= room_height, "premise");
    assert!(no_bar_width * slope > room_height, "premise");
    let mut rig = EvenSide::new(zoom, true);
    // Prime the bar with contents too tall to fit.
    rig.height = 2000.0;
    rig.settle(3);
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "the bar is up first: {:?}",
        rig.row
    );
    rig.contents = EvenSideContents::WidthDependent(slope);
    let mut shown = true;
    let mut flips = 0;
    let mut states = Vec::new();
    for _ in 0..10 {
        rig.frame();
        let now = near(frame.right() - rig.row.right(), bar_room);
        if now != shown {
            flips += 1;
            shown = now;
        }
        states.push(now);
    }
    assert!(flips <= 2, "the bar flips {flips} times: {states:?}");
    assert_eq!(flips, 2, "it tries once and locks: {states:?}");
    assert!(
        states[5..].windows(2).all(|pair| pair[0] == pair[1]),
        "the bar stays after locking: {states:?}"
    );
    assert!(
        states.last().copied().unwrap_or(false),
        "the bar ends up shown"
    );
}

#[test]
fn even_margins_side_fits_available_height_contents_in_a_fractional_room() {
    let zoom = 1.0;
    let size = Vec2::new(1280.0, 747.8333);
    let frame = even_side_of_size(size, zoom);
    let room = frame.height() - 2.0 * SIDE_INSET * zoom;
    assert!(
        (room - room.round()).abs() > 0.1,
        "premise: fractional room height {room}"
    );
    let mut rig = EvenSide::new(zoom, true);
    rig.size = size;
    rig.contents = EvenSideContents::AvailableHeight;
    for i in 0..6 {
        rig.frame();
        assert!(
            near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
            "frame {i}: no bar, right inset: {:?} in {frame:?}",
            rig.row
        );
    }
}

#[test]
fn even_margins_side_fits_contents_that_measure_point_two_over_the_room() {
    let zoom = 1.0;
    let frame = even_side_of(zoom);
    let room = frame.height() - 2.0 * SIDE_INSET * zoom;
    let height = (room + 0.2 * zoom) / zoom;
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    // A fresh window keeps the bar away for contents 0.2 over the room.
    let mut fresh = EvenSide::new(zoom, true);
    fresh.height = height;
    for i in 0..6 {
        fresh.frame();
        assert!(
            near(fresh.row.left() - frame.left(), SIDE_INSET * zoom)
                && near(frame.right() - fresh.row.right(), SIDE_INSET * zoom),
            "fresh frame {i}: no bar: {:?} in {frame:?}",
            fresh.row
        );
    }
    // With the bar up, 0.2 over the room still takes it away.
    let mut rig = EvenSide::new(zoom, true);
    rig.height = 2000.0;
    rig.settle(4);
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "bar first: {:?}",
        rig.row
    );
    rig.height = height;
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom)
            && near(frame.right() - rig.row.right(), SIDE_INSET * zoom),
        "the bar goes away: {:?} in {frame:?}",
        rig.row
    );
}

#[test]
fn with_even_margins_off_side_still_keeps_the_bars_room_for_short_contents() {
    let zoom = 1.0;
    let frame = side_of(zoom);
    let bar_room = (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
    let mut rig = EvenSide::new(zoom, false);
    rig.height = 100.0;
    rig.settle(4);
    assert!(
        near(rig.row.left() - frame.left(), SIDE_INSET * zoom),
        "{:?}",
        rig.row
    );
    assert!(
        near(frame.right() - rig.row.right(), bar_room),
        "{:?}",
        rig.row
    );
}

#[test]
fn a_clean_window_closes_at_once_and_apply_waits_until_ready() {
    let mut w = Window::new();
    assert!(!w.press("Apply").primary, "nothing to apply");
    let out = w.press("Close");
    assert!(out.close && !out.discard);
    let mut w = Window::unsaved();
    assert!(w.press("Apply").primary);
}

#[test]
fn closing_with_unsaved_edits_asks_and_each_answer_works() {
    let mut w = Window::unsaved();
    assert!(!w.press("Close").close);
    assert!(w.asking());
    assert!(!w.press("Apply").primary, "the window behind is blocked");
    assert!(!w.press(CLOSE_KEEP).close);
    assert!(!w.asking());
    w.press("Close");
    let out = w.press(CLOSE_DISCARD);
    assert!(out.close && out.discard);
}

#[test]
fn enter_and_esc_both_keep_the_edits() {
    for answer in [Key::Enter, Key::Escape] {
        let mut w = Window::unsaved();
        w.press("Close");
        assert!(w.asking());
        let (out, _) = w.frame(vec![key(answer, Modifiers::NONE)]);
        assert!(!out.close, "{answer:?}");
        assert!(!w.asking(), "{answer:?}");
    }
}

#[test]
fn the_windows_own_x_asks_only_when_something_is_unsaved() {
    let mut w = Window::new();
    assert!(request_close(&w.ctx));
    assert!(!w.asking());
    let mut w = Window::unsaved();
    assert!(!request_close(&w.ctx));
    assert!(w.asking());
}

/// A Cancel drops the draft on purpose, so it does not ask; the X still does.
#[test]
fn a_cancel_does_not_ask() {
    let mut w = Window::unsaved();
    w.footer = Footer {
        close: "Cancel",
        ask_on_close: false,
        ..Default::default()
    };
    let out = w.press("Cancel");
    assert!(out.close && out.discard);
}

#[test]
fn close_can_be_disabled_and_its_hint_says_why() {
    let hint = "Wait for the job to finish";
    let mut w = Window::new();
    w.hints = FooterHints {
        close: Some(hint),
        close_enabled: false,
        ..Default::default()
    };
    let (out, _) = w.frame(Vec::new());
    assert!(!out.close);
    assert!(w.hinted("Close", hint), "it says why on hover");
    let out = w.press("Close");
    assert!(!out.close, "a disabled Close takes no click");
    assert!(!w.asking(), "and asks nothing");
}

/// The Tab stops of a fresh window, in order, until they come round again.
fn tab_stops(close_enabled: bool) -> Vec<Id> {
    let mut w = Window::new();
    w.hints = FooterHints {
        close_enabled,
        ..Default::default()
    };
    w.frame(Vec::new());
    let mut stops: Vec<Id> = Vec::new();
    for _ in 0..12 {
        w.frame(vec![key(Key::Tab, Modifiers::NONE)]);
        w.frame(Vec::new());
        let focus = w.ctx.memory(|m| m.focused()).expect("a Tab stop");
        if stops.contains(&focus) {
            break;
        }
        stops.push(focus);
    }
    stops
}

/// A disabled Close is no stop for Tab, and Enter or Space at any stop that is
/// left fires nothing. With Close enabled, the same walk does fire it.
#[test]
fn a_disabled_close_takes_no_key_and_no_tab_stop() {
    let enabled = tab_stops(true);
    let disabled = tab_stops(false);
    assert_eq!(
        enabled.len(),
        disabled.len() + 1,
        "Tab skips the disabled Close: {enabled:?} then {disabled:?}"
    );

    let mut w = Window::new();
    w.hints = FooterHints {
        close_enabled: false,
        ..Default::default()
    };
    for _ in 0..12 {
        w.frame(vec![key(Key::Tab, Modifiers::NONE)]);
        for answer in [Key::Enter, Key::Space] {
            let (out, _) = w.frame(vec![key(answer, Modifiers::NONE)]);
            assert!(!out.close, "{answer:?} fired a disabled Close");
        }
    }

    // Not vacuous: on the enabled Close, Enter does close the window.
    let mut w = Window::new();
    let mut closed = false;
    for _ in 0..12 {
        w.frame(vec![key(Key::Tab, Modifiers::NONE)]);
        closed |= w.frame(vec![key(Key::Enter, Modifiers::NONE)]).0.close;
    }
    assert!(closed, "Enter on the enabled Close stops the window");
}

#[test]
fn enabled_footer_buttons_show_their_hints() {
    let hint = "What this button does";
    for label in ["Reset", "Close", "Apply"] {
        let mut w = Window::new();
        w.state.ready = true;
        w.footer.leading = Some("Reset");
        w.hints = FooterHints {
            leading: (label == "Reset").then_some(hint),
            close: (label == "Close").then_some(hint),
            primary: (label == "Apply").then_some(hint),
            ..Default::default()
        };
        w.frame(Vec::new());
        assert!(w.hinted(label, hint), "{label} shows its hint");
    }
}

#[test]
fn a_not_ready_primary_keeps_the_bodys_hint() {
    let mut w = Window::new();
    w.state.not_ready_hint = "Pick a style first".into();
    w.hints = FooterHints {
        primary: Some("Saves the style"),
        ..Default::default()
    };
    w.frame(Vec::new());
    assert!(w.hinted("Apply", "Pick a style first"));
}

#[test]
fn ctrl_plus_minus_zero_and_wheel_zoom_the_window_under_the_pointer() {
    let mut w = Window::new();
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    let plus = vec![key(Key::Plus, ctrl)];
    let (out, _) = w.frame_with(plus.clone(), ctrl);
    assert_eq!(out.zoom, None, "the pointer is elsewhere");
    w.frame(vec![Event::PointerMoved(Pos2::new(400.0, 300.0))]);
    let (out, _) = w.frame_with(plus, ctrl);
    assert_eq!(out.zoom, Some(1.1));
    assert!(
        window_zoom::claimed(&w.ctx),
        "the drawing must not zoom too"
    );
    // The save has not come back yet, and it does not snap back.
    assert_eq!(w.frame(Vec::new()).0.zoom, Some(1.1));
    w.saved_zoom = 1.1;
    let (out, shapes) = w.frame(Vec::new());
    assert_eq!(out.zoom, None);
    assert!(text(&shapes, &zoom_text(1.1)).is_some());
    let buttons = outlines(&shapes, 2.0 * 1.1);
    assert!(near(buttons[0].width(), 132.0), "{buttons:?}");
    let (out, _) = w.frame_with(vec![key(Key::Num0, ctrl)], ctrl);
    assert_eq!(out.zoom, Some(1.0));
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: ctrl,
    };
    w.saved_zoom = 1.0;
    w.frame(Vec::new());
    let mut largest = 1.0f32;
    for _ in 0..10 {
        let (out, _) = w.frame_with(vec![wheel.clone()], ctrl);
        largest = largest.max(out.zoom.unwrap_or(1.0));
    }
    assert!(largest > 1.0, "the wheel zooms");
}

#[test]
fn a_list_row_is_picked_from_the_keyboard() {
    let mut w = Window::new();
    // The first row takes the first Tab; Down moves to the next.
    w.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    let first = w.ctx.memory(|m| m.focused());
    w.frame(vec![key(Key::ArrowDown, Modifiers::NONE)]);
    w.frame(Vec::new());
    let second = w.ctx.memory(|m| m.focused());
    assert!(first.is_some() && second.is_some() && first != second);
}

/// Draws one manager window at `percent` Text Size and `zoom`, with `body`
/// (a list, then its parts), and returns the painted shapes of the last frame.
fn draw(
    size: Vec2,
    percent: u16,
    zoom: f32,
    mut body: impl FnMut(&mut Ui, &mut ManagerBody),
) -> Vec<Shape> {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
    let mut last = Vec::new();
    for _ in 0..2 {
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(Id::unique("draw_test"), zoom)
                    .footer(Footer::default())
                    .show(ui, |ui, b| {
                        body(ui, b);
                        BodyState::default()
                    });
            },
        ));
        last = out.shapes.into_iter().map(|s| s.shape).collect();
    }
    last
}

/// The standard list of Default and Interiors, with one row button.
fn plain_body(ui: &mut Ui, b: &mut ManagerBody) {
    let column = ListColumn {
        heading: "Dimension Styles",
        search: None,
        view: None,
        button_rows: 1,
    };
    b.list(
        ui,
        column,
        |ui| {
            list_row(ui, "Default", "Current", true);
        },
        |ui| {
            crate::row_button::row_button(ui, "New");
        },
    );
    b.name(ui, "Default");
}

#[test]
fn text_size_150_scales_the_measures_and_keeps_the_zoom_text() {
    let size = SIZE;
    let shapes = draw(size, 150, 1.0, plain_body);
    let window = Rect::from_min_size(Pos2::ZERO, size);
    let l = layout(window, 1.5);
    let frames = outlines(&shapes, 1.0);
    assert!(frames.iter().any(|r| near(r.top(), 63.0)), "{frames:?}");
    assert!(near(l.footer.height(), 84.0));
    let buttons = outlines(&shapes, 2.0);
    assert_eq!(buttons.len(), 2);
    for b in &buttons {
        assert!(near(b.width(), 180.0) && near(b.height(), 51.0), "{b:?}");
    }
    assert!(text(&shapes, &zoom_text(1.0)).is_some());
    let name = text(&shapes, "Default").expect("name");
    assert!(name.height() > 0.0);
}

#[test]
fn scale_is_text_size_times_zoom() {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(150));
    let mut seen = 0.0;
    let mut zoom_seen = 0.0;
    for _ in 0..2 {
        let _ = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(Id::unique("scale"), 1.2)
                    .footer(Footer::default())
                    .show(ui, |_ui, b| {
                        seen = b.scale();
                        zoom_seen = b.zoom();
                        BodyState::default()
                    });
            },
        ));
    }
    assert!(near(seen, 1.8) || (seen - 1.8).abs() < 0.01, "{seen}");
    assert!((zoom_seen - 1.2).abs() < 0.01);
}

/// The list with New, Copy and Delete (and a long fourth button when `long`),
/// drawn once in a fresh context. Returns the shapes and the buttons' rects.
fn buttons_frame(size: Vec2, percent: u16, long: bool) -> (Vec<Shape>, Vec<Rect>) {
    let mut rects: Vec<Rect> = Vec::new();
    let shapes = draw(size, percent, 1.0, |ui, b| {
        rects.clear();
        let column = ListColumn {
            heading: "Dimension Styles",
            search: None,
            view: None,
            button_rows: 1,
        };
        b.list(
            ui,
            column,
            |ui| {
                list_row(ui, "Default", "Current", true);
            },
            |ui| {
                let mut names = vec!["New", "Copy", "Delete"];
                if long {
                    names.push("Delete Every Dimension Style");
                }
                for name in names {
                    let r = crate::row_button::row_button(ui, name);
                    rects.push(r.rect);
                }
            },
        );
        b.name(ui, "Default");
    });
    (shapes, rects)
}

#[test]
fn buttons_under_the_list_never_cover_the_footer_at_150() {
    let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
    // A fourth, long button makes the row wrap at 150% (New, Copy and Delete
    // alone fit on one row in this font).
    for long in [false, true] {
        let (shapes, rects) = buttons_frame(window.size(), 150, long);
        let l = layout(window, 1.5);
        let frame = outlines(&shapes, 1.0)
            .into_iter()
            .find(|r| near(r.left(), l.list.left()) && near(r.top(), l.list.top()))
            .expect("list frame");
        assert!(rects.len() >= 3);
        for r in &rects {
            assert!(r.bottom() <= l.footer.top(), "{r:?} over the footer");
            assert!(
                r.top() >= frame.bottom() || r.bottom() <= frame.top(),
                "{r:?}"
            );
        }
        let last = rects[rects.len() - 1];
        assert!(
            near(last.bottom(), l.side.bottom()),
            "{last:?} vs {:?}",
            l.side
        );
    }
}

#[test]
fn the_list_buttons_wrap_at_150_and_go_back_to_one_row_at_100() {
    let size = Vec2::new(900.0, 700.0);
    let ctx = egui::Context::default();
    let run = |percent: u16, long: bool| -> Vec<Rect> {
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        let mut found = Vec::new();
        // Two frames: the first learns the buttons' height.
        for _ in 0..3 {
            found.clear();
            let _ = crate::layout_output(ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| {
                    ManagerWindow::new(Id::unique("back"), 1.0)
                        .footer(Footer::default())
                        .show(ui, |ui, b| {
                            let column = ListColumn {
                                heading: "Dimension Styles",
                                search: None,
                                view: None,
                                button_rows: 1,
                            };
                            b.list(
                                ui,
                                column,
                                |_| {},
                                |ui| {
                                    let mut names = vec!["New", "Copy", "Delete"];
                                    if long {
                                        names.push("Delete Every Dimension Style");
                                    }
                                    for name in names {
                                        let r = crate::row_button::row_button(ui, name);
                                        found.push(r.rect);
                                    }
                                },
                            );
                            BodyState::default()
                        });
                },
            ));
        }
        found
    };
    let wrapped = run(150, true);
    assert!(
        wrapped[0].top() < wrapped[3].top() - 1.0,
        "two rows at 150%: {wrapped:?}"
    );
    let one = run(100, false);
    let top = one[0].top();
    assert!(
        one.iter().all(|r| near(r.top(), top)),
        "one row again: {one:?}"
    );
}

#[test]
fn the_aside_cuts_the_side_and_narrows_when_the_side_would_be_under_240() {
    // 1200 wide: the side has room for the 480 aside.
    let mut room = Rect::NOTHING;
    let mut side_right = 0.0;
    let shapes = draw(Vec2::new(1200.0, 800.0), 100, 1.0, |ui, b| {
        room = b.aside(ui, "Preview", 480.0);
        side_right = b.parts().side.right();
        plain_body(ui, b);
    });
    let aside_frame = outlines(&shapes, 1.0)
        .into_iter()
        .find(|r| near(r.right(), 1176.0))
        .expect("aside frame");
    assert!(near(aside_frame.width(), 480.0), "{aside_frame:?}");
    assert!(near(room.left(), aside_frame.left() + 14.0));
    assert!(text(&shapes, "Preview").is_some());
    assert!(side_right < aside_frame.left());
    // 900 wide: the side would fall under 240, so the aside is 336 wide (590 - 14 - 240).
    let mut w = 0.0;
    draw(SIZE, 100, 1.0, |ui, b| {
        let r = b.aside(ui, "Preview", 480.0);
        w = r.width() + 28.0;
        plain_body(ui, b);
    });
    assert!(near(w, 336.0), "{w}");
}

#[test]
fn previews_share_the_side_and_the_side_starts_10_under_them() {
    let mut rooms = Vec::new();
    let mut side_top = 0.0;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        rooms = b.previews(ui, 120.0, &[("Dimension", 1.9), ("Moved text", 1.0)]);
        b.side(ui, |_| {});
        side_top = b.parts().side.top();
    });
    let _ = side_top;
    assert_eq!(rooms.len(), 2);
    let frames: Vec<Rect> = outlines(&shapes, 1.0)
        .into_iter()
        .filter(|r| near(r.height(), 120.0))
        .collect();
    assert_eq!(frames.len(), 2, "{frames:?}");
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    let first = frames
        .iter()
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    let second = frames
        .iter()
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    assert!(near(first.left(), side.left()));
    assert!(near(second.right(), side.right()));
    assert!(near(second.left() - first.right(), 14.0));
    assert!(near(first.width() / second.width(), 1.9));
    let label = text(&shapes, "Dimension").expect("label");
    assert!(near(label.left(), first.left() + 14.0));
    assert!(near(label.top(), first.top() + 8.0));
    // The side's frame starts 10 under the previews.
    let under = outlines(&shapes, 1.0)
        .into_iter()
        .any(|r| near(r.top(), 42.0 + 120.0 + 10.0));
    assert!(under);
}

#[test]
fn the_side_with_search_puts_the_field_first_and_the_contents_under_it() {
    let mut query = String::new();
    let mut top = 0.0;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        let side = b.parts().side;
        b.side_with_search(ui, &mut query, "Search", |ui| {
            top = ui.max_rect().top();
        });
        let _ = side;
    });
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    assert!(near(top, side.top() + 8.0 + 22.0 + 8.0), "{top}");
    assert!(
        outlines(&shapes, 1.0)
            .iter()
            .any(|r| near(r.top(), side.top()))
    );
}

#[test]
fn list_heading_and_list_row_with_land_at_their_sizes() {
    let mut height = 0.0;
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        let column = ListColumn {
            heading: "Themes",
            search: None,
            view: None,
            button_rows: 0,
        };
        b.list(
            ui,
            column,
            |ui| {
                list_heading(ui, "Built in");
                let r = list_row_with(ui, "Dark", "", false, 40.0, |p, lead| {
                    p.rect_filled(lead.shrink(4.0), 2.0, Color32::WHITE);
                });
                height = r.rect.height();
            },
            |_| {},
        );
    });
    assert!(near(height, 26.0), "{height}");
    assert!(text(&shapes, "Built in").is_some());
}

/// Drives `list_row_current` for two rows: "Default" (current) and "Interiors",
/// and reports the pill pressed flag and the row rects of the last frame.
struct Pills {
    ctx: egui::Context,
    time: f64,
    rows: Vec<Rect>,
    ids: Vec<Id>,
    pressed: bool,
    clicked_row: bool,
}

impl Pills {
    fn new(light: bool) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        if light {
            ctx.set_visuals(egui::Visuals::light());
        }
        let mut p = Self {
            ctx,
            time: 0.0,
            rows: Vec::new(),
            ids: Vec::new(),
            pressed: false,
            clicked_row: false,
        };
        p.frame(Vec::new());
        p.frame(Vec::new());
        p
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<Shape> {
        self.time += 0.05;
        self.pressed = false;
        self.clicked_row = false;
        let mut rows = Vec::new();
        let mut ids = Vec::new();
        let mut pressed = false;
        let mut clicked_row = false;
        let ctx = self.ctx.clone();
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(Id::unique("pills"), 1.0)
                    .footer(Footer::default())
                    .show(ui, |ui, b| {
                        let column = ListColumn {
                            heading: "Styles",
                            search: None,
                            view: None,
                            button_rows: 0,
                        };
                        b.list(
                            ui,
                            column,
                            |ui| {
                                let (r, _) = list_row_current(ui, "Default", true, true);
                                rows.push(r.rect);
                                ids.push(r.id);
                                let (r, p) = list_row_current(ui, "Interiors", false, false);
                                pressed |= p;
                                clicked_row |= r.clicked();
                                rows.push(r.rect);
                                ids.push(r.id);
                            },
                            |_| {},
                        );
                        BodyState::default()
                    });
            },
        ));
        self.rows = rows;
        self.ids = ids;
        self.pressed = pressed;
        self.clicked_row = clicked_row;
        out.shapes.into_iter().map(|s| s.shape).collect()
    }
}

fn pointer(at: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(at)]
}

#[test]
fn the_pill_shows_on_hover_and_a_click_on_it_does_not_pick_the_row() {
    let mut p = Pills::new(false);
    p.frame(Vec::new());
    let interiors = p.rows[1];
    let shapes = p.frame(pointer(interiors.center()));
    assert!(text(&shapes, "Set Current").is_some(), "pill on hover");
    let at = text(&shapes, "Set Current").unwrap().center();
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    p.frame(vec![Event::PointerMoved(at)]);
    p.frame(vec![press(true)]);
    p.frame(vec![press(false)]);
    assert!(p.pressed, "the pill reports the press");
    assert!(!p.clicked_row, "the row is not clicked");
}

#[test]
fn the_pill_shows_on_keyboard_focus_and_enter_presses_it() {
    let mut p = Pills::new(false);
    p.frame(Vec::new());
    let pill = p.ids[1].with("set_current");
    let focused = |p: &Pills, id: Id| p.ctx.memory(|m| m.has_focus(id));
    // Tab reaches the current row (no pill), then Interiors.
    p.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    assert!(focused(&p, p.ids[0]), "Tab reaches the first row");
    let shapes = p.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    assert!(focused(&p, p.ids[1]), "Tab reaches the Interiors row");
    assert!(
        text(&shapes, "Set Current").is_some(),
        "the pill shows on row focus"
    );
    // Tab from the row lands on its pill, drawn on the very frame the row gives up the focus.
    let shapes = p.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    assert!(focused(&p, pill), "Tab reaches the pill");
    assert!(
        text(&shapes, "Set Current").is_some(),
        "the focused pill shows"
    );
    // Enter presses the pill, not the row.
    p.frame(vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(p.pressed, "Enter presses the pill");
    assert!(!p.clicked_row, "and not the row");
    // A further Tab leaves the pill.
    p.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    assert!(!focused(&p, pill), "a further Tab leaves the pill");
}

/// The sheet's blue, the footer's main button's, in the built-in Light theme
/// too (it was black there, 2026-12-12).
#[test]
fn the_pill_is_the_same_blue_in_dark_and_light() {
    let blue = crate::interface_tokens::InterfaceColors::DARK.primary;
    for light in [false, true] {
        let mut p = Pills::new(light);
        let over = pointer(p.rows[1].center());
        let shapes = p.frame(over);
        let word = text(&shapes, "Set Current")
            .expect("the pill shows")
            .center();
        let painted = shapes
            .iter()
            .any(|s| matches!(s, Shape::Rect(r) if r.fill == blue && r.rect.contains(word)));
        assert!(painted, "light {light}");
    }
}

#[test]
fn a_current_row_shows_the_word_and_no_pill() {
    let mut p = Pills::new(false);
    let shapes = p.frame(pointer(p.rows[0].center()));
    assert!(text(&shapes, "Current").is_some());
    assert!(text(&shapes, "Set Current").is_none());
}

#[test]
fn an_empty_list_frame_ends_level_with_the_side() {
    let shapes = draw(SIZE, 100, 1.0, |ui, b| {
        let column = ListColumn {
            heading: "Styles",
            search: None,
            view: None,
            button_rows: 0,
        };
        let _ = b.list_frame(ui, column);
        b.side(ui, |_| {});
    });
    let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0);
    let frames = outlines(&shapes, 1.0);
    let level = frames
        .iter()
        .filter(|r| near(r.bottom(), l.side.bottom()))
        .count();
    assert!(
        level >= 2,
        "list and side both end at the bottom: {frames:?}"
    );
}

#[test]
fn both_search_fields_share_the_control_height_and_centre() {
    let frame = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(300.0, 200.0));
    let control = 30.0;
    let list = search_rect(frame, 1.5, control, 200.0);
    let side = search_rect(frame, 1.5, control, frame.right() - SEARCH_INSET * 1.5);
    assert!(near(list.height(), control) && near(side.height(), control));
    assert!(near(list.center().y, side.center().y));
}

#[test]
fn the_pill_caption_keeps_4_5_to_1_on_its_fill() {
    let dark = crate::interface_tokens::InterfaceColors::DARK;
    let light = egui::Visuals::light();
    let cases = [
        (dark.primary, dark.text_strong, dark.popup_background),
        (dark.primary, light.strong_text_color(), light.window_fill),
    ];
    for (fill, strong, window) in cases {
        let ink = pill_ink(fill, strong, window);
        let ratio = crate::os_style::contrast_ratio(ink, fill);
        assert!(ratio >= 4.5, "{ratio} for {ink:?} on {fill:?}");
    }
}

/// A list of one row with `buttons` under it, drawn in a fixed context at
/// `percent` Text Size, one frame per call (the buttons' height is learned).
struct ButtonRig {
    ctx: egui::Context,
    id: Id,
    time: f64,
    natural: bool,
}

impl ButtonRig {
    fn new(percent: u16) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        Self {
            ctx,
            id: Id::unique("button_rig"),
            time: 0.0,
            natural: false,
        }
    }

    /// One frame: the clicked index, and the shapes painted.
    fn frame(
        &mut self,
        size: Vec2,
        buttons: &[ListButton<'_>],
        events: Vec<Event>,
    ) -> (Option<usize>, Vec<Shape>) {
        self.time += 0.05;
        let mut clicked = None;
        let out = crate::layout_output(self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(self.id, 1.0)
                    .footer(Footer::default())
                    .show(ui, |ui, b| {
                        let column = ListColumn {
                            heading: "Dimension Styles",
                            search: None,
                            view: None,
                            button_rows: 1,
                        };
                        b.list(
                            ui,
                            column,
                            |_| {},
                            |ui| {
                                clicked = if self.natural {
                                    natural_buttons(ui, buttons)
                                } else {
                                    equal_buttons(ui, buttons)
                                };
                            },
                        );
                        b.name(ui, "Default");
                        BodyState::default()
                    });
            },
        ));
        (clicked, out.shapes.into_iter().map(|s| s.shape).collect())
    }

    /// Settles the layout over a few frames and returns the last shapes.
    fn settle(&mut self, size: Vec2, buttons: &[ListButton<'_>]) -> Vec<Shape> {
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = self.frame(size, buttons, Vec::new()).1;
        }
        shapes
    }

    /// Presses and releases at `at`, returning what the release reports.
    fn click(&mut self, size: Vec2, buttons: &[ListButton<'_>], at: Pos2) -> Option<usize> {
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(size, buttons, pointer(at));
        self.frame(size, buttons, vec![press(true)]);
        self.frame(size, buttons, vec![press(false)]).0
    }
}

/// The button outlines under the list's frame, in paint order.
fn button_rects(shapes: &[Shape], size: Vec2, scale: f32) -> (ManagerLayout, Vec<Rect>) {
    let window = Rect::from_min_size(Pos2::ZERO, size);
    let l = layout(window, scale);
    let frame = outlines(shapes, 1.0)
        .into_iter()
        .find(|r| near(r.left(), l.list.left()) && near(r.top(), l.list.top()))
        .expect("list frame");
    let rects = outlines(shapes, 1.0)
        .into_iter()
        .filter(|r| {
            r.top() >= frame.bottom() - 0.5
                && r.left() >= l.list.left() - 0.5
                && r.right() <= l.list.right() + 0.5
                && r.bottom() <= l.list.bottom() + 0.5
        })
        .collect();
    (l, rects)
}

#[test]
fn equal_buttons_span_the_list_width_equally_and_8_apart_at_100_and_150() {
    let labels = ["New", "Copy", "Delete"];
    let buttons: Vec<ListButton> = labels.iter().map(|l| ListButton::new(l)).collect();
    let size = Vec2::new(1400.0, 700.0);
    for percent in [100_u16, 150] {
        let scale = percent as f32 / 100.0;
        let mut rig = ButtonRig::new(percent);
        let shapes = rig.settle(size, &buttons);
        let (l, rects) = button_rects(&shapes, size, scale);
        assert_eq!(rects.len(), 3, "{percent}%: {rects:?}");
        assert!(near(rects[0].left(), l.list.left()), "{percent}%: left");
        assert!(near(rects[2].right(), l.list.right()), "{percent}%: right");
        for pair in rects.windows(2) {
            assert!(
                near(pair[0].width(), pair[1].width()),
                "{percent}%: equal widths"
            );
            assert!(
                (pair[1].left() - pair[0].right() - 8.0 * scale).abs() < 0.6,
                "{percent}%: 8 apart at {scale}"
            );
            assert!(near(pair[0].top(), pair[1].top()), "{percent}%: one row");
        }
    }
}

#[test]
fn equal_buttons_wrap_in_a_narrow_list_without_overlap_or_reaching_the_footer() {
    let labels = ["New", "Copy", "Delete Every Style"];
    let buttons: Vec<ListButton> = labels.iter().map(|l| ListButton::new(l)).collect();
    let size = Vec2::new(420.0, 700.0);
    let mut rig = ButtonRig::new(150);
    let shapes = rig.settle(size, &buttons);
    let (l, rects) = button_rects(&shapes, size, 1.5);
    assert_eq!(rects.len(), 3, "{rects:?}");
    let rows: Vec<f32> = rects.iter().map(|r| r.top()).collect();
    assert!(rows[0] < rows[rows.len() - 1] - 1.0, "they wrap: {rows:?}");
    for (i, a) in rects.iter().enumerate() {
        assert!(a.bottom() <= l.footer.top(), "{a:?} reaches the footer");
        for b in &rects[i + 1..] {
            let apart = a.right() <= b.left() + 0.5
                || b.right() <= a.left() + 0.5
                || a.bottom() <= b.top() + 0.5
                || b.bottom() <= a.top() + 0.5;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
    let top = rects.iter().map(|r| r.top()).fold(f32::MAX, f32::min);
    let gap = 8.0 * 1.5;
    let frame = outlines(&shapes, 1.0)
        .into_iter()
        .find(|r| near(r.left(), l.list.left()) && near(r.top(), l.list.top()))
        .expect("list frame");
    assert!(
        (top - gap - frame.bottom()).abs() < 0.6,
        "the frame ends 8 (times the scale) above the buttons: frame {frame:?}, top {top}"
    );
}

#[test]
fn a_disabled_equal_button_takes_no_click_and_shows_its_hint() {
    let hint = "Pick a style first";
    let buttons = [
        ListButton::new("New"),
        ListButton::new("Apply").enabled(false).hint(hint),
    ];
    let size = Vec2::new(900.0, 700.0);
    let mut rig = ButtonRig::new(100);
    let shapes = rig.settle(size, &buttons);
    let (_, rects) = button_rects(&shapes, size, 1.0);
    let at = rects[1].center();
    // One move, then idle frames: the tooltip waits out its delay. Hover
    // first, since egui hides a tooltip after a click until the pointer moves.
    let mut shown = false;
    for i in 0..60 {
        let events = if i == 0 { pointer(at) } else { Vec::new() };
        let (_, shapes) = rig.frame(size, &buttons, events);
        if text(&shapes, hint).is_some() {
            shown = true;
            break;
        }
    }
    assert!(shown, "the disabled button shows its hint on hover");
    assert_eq!(
        rig.click(size, &buttons, at),
        None,
        "disabled takes no click"
    );
}

#[test]
fn a_click_on_an_equal_button_returns_its_index() {
    let buttons = [
        ListButton::new("New"),
        ListButton::new("Copy").hint("Copy this style"),
        ListButton::new("Delete"),
    ];
    let size = Vec2::new(900.0, 700.0);
    let mut rig = ButtonRig::new(100);
    let shapes = rig.settle(size, &buttons);
    let (_, rects) = button_rects(&shapes, size, 1.0);
    assert_eq!(rig.click(size, &buttons, rects[1].center()), Some(1));
    assert_eq!(rig.click(size, &buttons, rects[2].center()), Some(2));
}

/// How many Tab presses it takes to come back to the first stop, with
/// `buttons` in a fresh rig. The footer's buttons are stops too, so compare
/// two lists rather than count from zero.
fn tab_cycle(buttons: &[ListButton<'_>]) -> usize {
    let size = Vec2::new(900.0, 700.0);
    let mut rig = ButtonRig::new(100);
    rig.settle(size, buttons);
    let mut start: Option<Id> = None;
    for n in 1..=12 {
        rig.frame(size, buttons, vec![key(Key::Tab, Modifiers::NONE)]);
        rig.frame(size, buttons, Vec::new());
        let focus = rig.ctx.memory(|m| m.focused());
        match start {
            None => start = focus,
            Some(first) if focus == Some(first) => return n,
            Some(_) => {}
        }
    }
    panic!("the focus never came back to its first stop");
}

#[test]
fn tab_reaches_each_enabled_equal_button_and_skips_a_disabled_one() {
    let two = [ListButton::new("New"), ListButton::new("Delete")];
    let with_disabled = [
        ListButton::new("New"),
        ListButton::new("Apply").enabled(false),
        ListButton::new("Delete"),
    ];
    let all = [
        ListButton::new("New"),
        ListButton::new("Apply"),
        ListButton::new("Delete"),
    ];
    let enabled_only = tab_cycle(&two);
    assert_eq!(
        tab_cycle(&with_disabled),
        enabled_only,
        "disabled is skipped"
    );
    assert_eq!(
        tab_cycle(&all),
        enabled_only + 1,
        "an enabled one is a stop"
    );
}

#[test]
fn natural_buttons_sit_at_their_own_text_widths_8_apart_in_one_row_when_they_fit() {
    let labels = ["New", "Edit", "Copy", "Delete"];
    let buttons: Vec<ListButton> = labels.iter().map(|l| ListButton::new(l)).collect();
    let size = Vec2::new(1400.0, 700.0);
    for percent in [100_u16, 150] {
        let scale = percent as f32 / 100.0;
        let mut rig = ButtonRig::new(percent);
        rig.natural = true;
        let shapes = rig.settle(size, &buttons);
        let (l, rects) = button_rects(&shapes, size, scale);
        assert_eq!(rects.len(), 4, "{percent}%: {rects:?}");
        assert!(near(rects[0].left(), l.list.left()), "{percent}%: left");
        assert!(
            (rects[0].width() - rects[3].width()).abs() > 1.0,
            "{percent}%: New and Delete differ in width"
        );
        for pair in rects.windows(2) {
            assert!(
                (pair[1].left() - pair[0].right() - 8.0 * scale).abs() < 0.6,
                "{percent}%: 8 apart"
            );
            assert!(near(pair[0].top(), pair[1].top()), "{percent}%: one row");
        }
    }
}

#[test]
fn natural_buttons_fall_back_to_equal_widths_when_one_row_does_not_fit() {
    let labels = ["New", "Edit", "Copy", "Delete"];
    let buttons: Vec<ListButton> = labels.iter().map(|l| ListButton::new(l)).collect();
    let size = Vec2::new(420.0, 700.0);
    let mut rig = ButtonRig::new(150);
    rig.natural = true;
    let shapes = rig.settle(size, &buttons);
    let (l, rects) = button_rects(&shapes, size, 1.5);
    assert_eq!(rects.len(), 4, "{rects:?}");
    let mut by_row: Vec<&Rect> = rects.iter().collect();
    by_row.sort_by(|a, b| a.top().total_cmp(&b.top()));
    assert!(
        by_row[0].top() < by_row[3].top() - 1.0,
        "they wrap: {rects:?}"
    );
    for r in &rects {
        assert!(near(r.width(), rects[0].width()), "equal widths: {rects:?}");
        assert!(r.right() <= l.list.right() + 0.5, "{r:?} past the list");
    }
}

#[test]
fn equal_buttons_try_natural_widths_in_one_row_before_two_rows() {
    // Equal widths (the widest label's) do not fit one row here, but the
    // natural widths do.
    let labels = ["New", "Dup", "Delete"];
    let buttons: Vec<ListButton> = labels.iter().map(|l| ListButton::new(l)).collect();
    let size = Vec2::new(600.0, 700.0);
    let mut rig = ButtonRig::new(100);
    let shapes = rig.settle(size, &buttons);
    let (l, rects) = button_rects(&shapes, size, 1.0);
    assert_eq!(rects.len(), 3, "{rects:?}");
    let widths: Vec<f32> = rects.iter().map(|r| r.width()).collect();
    let widest = widths.iter().copied().fold(0.0_f32, f32::max);
    assert!(
        widest * 3.0 + 16.0 > l.list.width(),
        "premise: equal widths would not fit: {widths:?} in {}",
        l.list.width()
    );
    assert!(
        rects.iter().all(|r| near(r.top(), rects[0].top())),
        "one row: {rects:?}"
    );
    assert!(widths[0] < widths[2] - 1.0, "natural widths: {widths:?}");
}
