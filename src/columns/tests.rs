use super::*;
use egui::{Pos2, RawInput};

fn cols() -> Columns {
    Columns::new(&[
        Column::Units(1.5),
        Column::Units(14.0),
        Column::Units(9.0),
        Column::Fill,
    ])
}

/// Each row's cell left edges, header first, at `zoom`; plus each row's
/// whole rectangle.
fn lay_out(zoom: f32, names: &[&str]) -> (Vec<Vec<f32>>, Vec<Rect>) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    ctx.set_zoom_factor(zoom);
    let mut lefts = Vec::new();
    let mut rows = Vec::new();
    for _ in 0..2 {
        lefts.clear();
        rows.clear();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                let c = cols();
                let mut header = Vec::new();
                let r = c.row(ui, |row| {
                    for t in ["", "Name", "Source", "Use"] {
                        header.push(row.cell(|ui| ui.label(t)).response.rect.left());
                    }
                });
                lefts.push(header);
                rows.push(r.rect);
                for name in names {
                    let mut cells = Vec::new();
                    let r = c.row(ui, |row| {
                        let mut on = false;
                        cells.push(row.cell(|ui| ui.checkbox(&mut on, "")).response.rect.left());
                        cells.push(row.cell(|ui| ui.label(*name)).response.rect.left());
                        cells.push(row.cell(|ui| ui.label("Library")).response.rect.left());
                        cells.push(
                            row.cell(|ui| {
                                ui.label("Used by 3");
                                ui.button("Replace with…")
                            })
                            .response
                            .rect
                            .left(),
                        );
                    });
                    lefts.push(cells);
                    rows.push(r.rect);
                }
            },
        );
        out.textures_delta.clear();
    }
    (lefts, rows)
}

#[test]
fn the_header_and_every_row_share_column_edges_at_every_zoom() {
    let names = [
        "A",
        "Wall – Interior Partition, Gypsum on Metal Studs, Fire Rated 1 Hour",
        "Door",
    ];
    for zoom in [1.0, 1.5, 0.8] {
        let (lefts, _) = lay_out(zoom, &names);
        let header = &lefts[0];
        assert_eq!(header.len(), 4);
        for row in &lefts[1..] {
            assert_eq!(row, header, "zoom {zoom}: a row's columns match the header");
        }
        assert!(header.windows(2).all(|w| w[1] > w[0]), "{header:?}");
    }
}

#[test]
fn a_long_name_does_not_push_the_next_column() {
    let (short, _) = lay_out(1.0, &["A"]);
    let (long, _) = lay_out(
        1.0,
        &["Wall – Interior Partition, Gypsum on Metal Studs, Fire Rated 1 Hour"],
    );
    assert_eq!(short[1], long[1]);
}

#[test]
fn rows_stack_without_overlapping() {
    let (_, rows) = lay_out(1.0, &["A", "B", "C"]);
    for w in rows.windows(2) {
        assert!(w[1].top() >= w[0].bottom() - 0.01, "{rows:?}");
    }
}

/// F10: a focused dropdown filling a middle cell paints its focus
/// ring outside the control's own rect (control.expand(1.0) plus the
/// stroke), so the cell clip must not cut the ring at the column
/// edges. The ring shape is found by the theme's selection stroke;
/// its painted band (rect expanded by half the stroke) must lie
/// inside the clip it was painted with. Long label text in the same
/// layout must still end at the cell's edge (layout truncation).
#[test]
fn a_focused_dropdowns_ring_is_not_cut_by_its_cell() {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let focus_stroke = egui::Visuals::default().selection.stroke;
    let cols = Columns::new(&[Column::Units(6.0), Column::Units(18.0), Column::Units(6.0)]);
    let captured_id = std::cell::Cell::new(egui::Id::NULL);
    let control_rect = std::cell::Cell::new(Rect::NOTHING);
    let cell3_rect = std::cell::Cell::new(Rect::NOTHING);
    let draw = |ui: &mut egui::Ui,
                id: &std::cell::Cell<egui::Id>,
                rect: &std::cell::Cell<Rect>,
                cell3: &std::cell::Cell<Rect>| {
        ui.add_space(10.0);
        cols.row(ui, |row| {
            row.cell(|ui| {
                ui.label("Your mouse");
            });
            row.cell(|ui| {
                let out = crate::dropdown::Dropdown::new("ring_test")
                    .options(["Unrecognized mouse, 5 buttons", "Other"])
                    .selected(Some(0))
                    .show(ui);
                id.set(out.response.id);
                rect.set(out.response.rect);
            });
            let third = row.cell(|ui| {
                ui.label("picked manually, and a trailing tail that must still be cut");
            });
            cell3.set(third.response.rect);
        });
    };
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 200.0))),
            ..Default::default()
        },
        |ui| draw(ui, &captured_id, &control_rect, &cell3_rect),
    );
    out.textures_delta.clear();
    ctx.memory_mut(|m| m.request_focus(captured_id.get()));
    let mut out = ctx.run_ui(
        RawInput {
            time: Some(0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 200.0))),
            ..Default::default()
        },
        |ui| draw(ui, &captured_id, &control_rect, &cell3_rect),
    );
    out.textures_delta.clear();
    let mut ring: Option<(Rect, Rect)> = None;
    let mut long_text_right: Option<f32> = None;
    fn walk(
        clip: Rect,
        shape: &egui::Shape,
        focus: egui::Stroke,
        ring: &mut Option<(Rect, Rect)>,
        long_text_right: &mut Option<f32>,
    ) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for s in shapes {
                    walk(clip, s, focus, ring, long_text_right);
                }
            }
            egui::Shape::Rect(r) if r.stroke == focus => {
                *ring = Some((r.rect, clip));
            }
            egui::Shape::Text(t) if t.galley.text().contains("trailing tail") => {
                let right = t.galley.rect.right() + t.pos.x;
                *long_text_right = Some(right);
            }
            _ => {}
        }
    }
    for clipped in &out.shapes {
        walk(
            clipped.clip_rect,
            &clipped.shape,
            focus_stroke,
            &mut ring,
            &mut long_text_right,
        );
    }
    let (ring_rect, clip) = ring.expect("the focused dropdown's ring is painted");
    let control = control_rect.get();
    assert!(
        clip.contains_rect(ring_rect.expand(0.5)),
        "focus ring {ring_rect:?} (puffed by half its stroke) must lie inside its clip {clip:?}; control {control:?}"
    );
    if let Some(right) = long_text_right {
        assert!(
            right <= cell3_rect.get().right() + 0.5,
            "long text still ends at its own cell's edge (right edge {right} vs cell right {})",
            cell3_rect.get().right()
        );
    }
}

#[test]
fn fixed_widths_follow_the_text_height_and_fill_takes_the_rest() {
    let ctx = egui::Context::default();
    let mut got = (Vec::new(), 0.0, 0.0);
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(600.0);
        let unit = ui.text_style_height(&egui::TextStyle::Body);
        got = (cols().gap(1.0).widths(ui), unit, ui.available_width());
    });
    out.textures_delta.clear();
    let (w, unit, avail) = got;
    assert_eq!(w[0], 1.5 * unit);
    assert_eq!(w[1], 14.0 * unit);
    assert_eq!(w[2], 9.0 * unit);
    let total: f32 = w.iter().sum::<f32>() + 3.0 * unit;
    assert!(
        (total - avail).abs() < 0.01,
        "fill takes the rest: {w:?} {avail}"
    );
}

const ROW_H: f32 = 20.0;

fn screen() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
        ..Default::default()
    }
}

/// Runs `rows` (10 000 rows of `ROW_H`) inside a 300 px scroll area, optionally
/// scrolled to `offset`. Returns the indices drawn, the returned range, and the
/// scroll content's height, from the last of two frames.
fn run_virtual(count: usize, offset: Option<f32>) -> (Vec<usize>, std::ops::Range<usize>, f32) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let mut drawn = Vec::new();
    let mut range = 0..0;
    let mut content = 0.0;
    for t in 1..3 {
        drawn.clear();
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(t as f64),
                ..screen()
            },
            |ui| {
                let mut area = egui::ScrollArea::vertical()
                    .id_salt("virtual_rows_test")
                    .max_height(300.0)
                    .auto_shrink([false, false]);
                if let Some(o) = offset {
                    area = area.vertical_scroll_offset(o);
                }
                let scrolled = area.show(ui, |ui| {
                    range = cols().rows(ui, "rows", count, ROW_H, |i, row| {
                        drawn.push(i);
                        row.cell(|ui| ui.label(format!("row {i}")));
                        row.cell(|ui| ui.label("x"));
                    });
                });
                content = scrolled.content_size.y;
            },
        );
        out.textures_delta.clear();
    }
    (drawn, range, content)
}

#[test]
fn rows_draws_only_the_visible_rows_and_sizes_the_content() {
    let (drawn, range, content) = run_virtual(10_000, None);
    assert!(drawn.len() < 40, "only visible rows: drew {}", drawn.len());
    assert_eq!(range.start, 0, "first frame starts at row 0: {range:?}");
    let gap = egui::Style::default().spacing.item_spacing.y;
    let want = 10_000.0 * ROW_H + 9_999.0 * gap;
    assert!(
        (content - want).abs() < 1.0,
        "content height {content} vs {want}"
    );
}

#[test]
fn rows_draws_the_rows_at_a_scrolled_offset() {
    let gap = egui::Style::default().spacing.item_spacing.y;
    let pitch = ROW_H + gap;
    let (drawn, range, _) = run_virtual(10_000, Some(5000.0));
    let at = (5000.0 / pitch) as usize;
    assert!(range.contains(&at), "row {at} in {range:?}");
    assert!(range.start + 3 >= at, "no row far below {at}: {range:?}");
    assert!(drawn.len() < 40, "drew {}", drawn.len());
}

#[test]
fn a_virtual_row_lines_up_with_the_header() {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut out = ctx.run_ui(screen(), |ui| {
        header.clear();
        body.clear();
        let c = cols();
        c.row(ui, |row| {
            for t in ["", "Name", "Source", "Use"] {
                header.push(row.cell(|ui| ui.label(t)).response.rect.left());
            }
        });
        c.rows(ui, "align", 3, ROW_H, |i, row| {
            if i == 0 {
                for t in ["", "Name", "Source", "Use"] {
                    body.push(row.cell(|ui| ui.label(t)).response.rect.left());
                }
            } else {
                row.cell(|ui| ui.label("other"));
            }
        });
    });
    out.textures_delta.clear();
    assert_eq!(header.len(), 4);
    assert_eq!(body, header);
}

/// One row of two cells, drawn with `row` (`frame` None) or with
/// `row_framed`. Returns the row's response rect, its flattened shapes, and
/// the weak text and selection colours of the theme.
fn one_row(frame: Option<RowFrame>) -> (Rect, Vec<Shape>, egui::Color32, egui::Color32) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let mut rect = Rect::NOTHING;
    let mut colours = (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT);
    let out = crate::layout_output(ctx.run_ui(screen(), |ui| {
        colours = (
            ui.visuals().weak_text_color(),
            ui.visuals().selection.stroke.color,
        );
        let c = cols();
        let cells = |row: &mut Row<'_>| {
            row.cell(|ui| ui.label("A"));
            row.cell(|ui| ui.label("Name"));
        };
        let r = match frame {
            None => c.row(ui, cells),
            Some(f) => c.row_framed(ui, f, cells),
        };
        rect = r.rect;
    }));
    (rect, flatten(out.shapes.into_iter().map(|c| c.shape)), colours.0, colours.1)
}

fn flatten(shapes: impl IntoIterator<Item = Shape>) -> Vec<Shape> {
    let mut flat = Vec::new();
    for s in shapes {
        match s {
            Shape::Vec(v) => flat.extend(flatten(v)),
            other => flat.push(other),
        }
    }
    flat
}

#[test]
fn row_framed_none_paints_what_row_paints() {
    let (plain_rect, plain, _, _) = one_row(None);
    let (rect, framed, _, _) = one_row(Some(RowFrame::None));
    assert_eq!(rect, plain_rect);
    assert_eq!(framed.len(), plain.len());
}

#[test]
fn row_framed_dotted_and_dashed_paint_a_frame_round_the_row() {
    let (rect, none, _, _) = one_row(Some(RowFrame::None));
    let near = rect.expand(2.0);
    let (_, dotted, weak, _) = one_row(Some(RowFrame::Dotted));
    assert!(dotted.len() > none.len(), "dotted adds shapes");
    assert!(
        dotted.iter().any(|s| matches!(s, Shape::Circle(c) if near.contains(c.center))),
        "dots round the row"
    );
    let (_, dashed, weak2, _) = one_row(Some(RowFrame::Dashed));
    assert_eq!(weak, weak2);
    assert!(dashed.len() > none.len(), "dashed adds shapes");
    assert!(
        dashed.iter().any(|s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == weak)),
        "dashes in the weak text colour"
    );
}

#[test]
fn row_framed_accent_paints_one_selection_stroke_round_the_row() {
    let (rect, _, _, selection) = one_row(Some(RowFrame::Accent));
    let (_, shapes, _, _) = one_row(Some(RowFrame::Accent));
    let strokes: Vec<&Shape> = shapes
        .iter()
        .filter(|s| matches!(s, Shape::Rect(r) if r.stroke.color == selection && r.stroke.width == 1.0))
        .collect();
    assert_eq!(strokes.len(), 1, "one accent frame: {strokes:?}");
    let Shape::Rect(r) = strokes[0] else { unreachable!() };
    assert!(rect.expand(2.0).contains_rect(r.rect), "{:?} vs {rect:?}", r.rect);
}

// ---- Column resize handle (`Columns::resize_handle`) ----

use egui::{pos2, vec2, CursorIcon, Event, PointerButton};

/// The column the resize tests drag: column 1, the 14-unit "Name" column.
const RESIZED: usize = 1;

/// A header drawn the way an app draws one, with the handle after it. Column
/// 1's width is fed back from each result, as the app saves and reuses it.
struct Table {
    ctx: egui::Context,
    time: f64,
    units: f32,
    column: usize,
    /// The header row's rectangle, from the last frame.
    header: Rect,
    /// The x of the gap centre after the column, from the last frame.
    edge: f32,
    /// One body-text height, from the last frame.
    unit: f32,
    /// The theme's hovered line colour, from the last frame.
    line: egui::Color32,
    cursor: CursorIcon,
    shapes: Vec<Shape>,
}

impl Table {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        Self {
            ctx,
            time: 0.0,
            units: 14.0,
            column: RESIZED,
            header: Rect::NOTHING,
            edge: f32::NAN,
            unit: f32::NAN,
            line: egui::Color32::TRANSPARENT,
            cursor: CursorIcon::Default,
            shapes: Vec::new(),
        }
    }

    /// One frame with `events`; `min` is the least width in points.
    fn frame(&mut self, events: Vec<Event>, min: f32) -> Option<ColumnResize> {
        self.time += 0.016;
        let (units, column) = (self.units, self.column);
        let mut result = None;
        let (mut header, mut edge, mut unit, mut line) = (
            Rect::NOTHING,
            f32::NAN,
            f32::NAN,
            egui::Color32::TRANSPARENT,
        );
        let out = self.ctx.run_ui(
            RawInput {
                time: Some(self.time),
                events,
                ..screen()
            },
            |ui| {
                let cols = Columns::new(&[
                    Column::Units(1.5),
                    Column::Units(units),
                    Column::Units(9.0),
                    Column::Fill,
                ]);
                header = cols
                    .row(ui, |row| {
                        for t in ["", "Name", "Source", "Use"] {
                            row.cell(|ui| ui.label(t));
                        }
                    })
                    .rect;
                unit = ui.text_style_height(&egui::TextStyle::Body);
                line = ui.visuals().widgets.hovered.fg_stroke.color;
                let w = cols.widths(ui);
                if let Some(&w_col) = w.get(column) {
                    let gap = GAP_UNITS * unit;
                    let before: f32 = w[..column].iter().sum::<f32>() + gap * column as f32;
                    edge = header.left() + before + w_col + gap / 2.0;
                }
                result = cols.resize_handle(ui, "table", header, column, min);
            },
        );
        self.cursor = out.platform_output.cursor_icon;
        self.shapes = flatten(out.shapes.iter().map(|c| c.shape.clone()));
        out.drop_without_applying_deltas();
        self.header = header;
        self.edge = edge;
        self.unit = unit;
        self.line = line;
        if let Some(r) = result {
            self.units = r.units;
        }
        result
    }

    /// Two frames with the pointer at `at`, so hover settles.
    fn hover(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)], 20.0);
        self.frame(vec![Event::PointerMoved(at)], 20.0);
    }

    /// Press at `from`, move to `to` in four steps, release, then one idle
    /// frame. Returns every frame's result in order.
    fn drag(&mut self, from: Pos2, to: Pos2, min: f32) -> Vec<Option<ColumnResize>> {
        self.hover(from);
        let mut seen = vec![self.frame(vec![press(from, true)], min)];
        for i in 1..=4 {
            let p = from + (to - from) * (i as f32 / 4.0);
            seen.push(self.frame(vec![Event::PointerMoved(p)], min));
        }
        seen.push(self.frame(vec![press(to, false)], min));
        seen.push(self.frame(Vec::new(), min));
        seen
    }
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn the_handle_is_six_points_wide_in_the_gap_after_its_column() {
    let mut t = Table::new();
    t.frame(Vec::new(), 20.0);
    let edge = t.edge;
    let y = t.header.center().y;
    for (dx, want) in [(0.0, true), (2.9, true), (-2.9, true), (3.5, false), (-3.5, false)] {
        t.hover(pos2(edge + dx, y));
        assert_eq!(
            t.cursor == CursorIcon::ResizeHorizontal,
            want,
            "pointer {dx} points from the gap centre"
        );
    }
}

#[test]
fn a_drag_adds_the_pointer_travel_to_the_press_width_without_compounding() {
    let mut t = Table::new();
    t.frame(Vec::new(), 20.0);
    let start = 14.0 * t.unit;
    let from = pos2(t.edge, t.header.center().y);
    // The pointer travels 40 points, then holds there for several frames
    // while the app feeds each width back. Every held frame must stay at
    // start + 40, not grow by 40 again.
    t.hover(from);
    t.frame(vec![press(from, true)], 20.0);
    t.frame(vec![Event::PointerMoved(from + vec2(40.0, 0.0))], 20.0);
    let mut held = Vec::new();
    for _ in 0..4 {
        held.push(t.frame(vec![Event::PointerMoved(from + vec2(40.0, 0.0))], 20.0));
    }
    let during: Vec<ColumnResize> = held.into_iter().flatten().collect();
    assert_eq!(during.len(), 4, "a result on each held drag frame");
    for r in during {
        assert!(
            (r.points - (start + 40.0)).abs() < 0.01,
            "{r:?} vs start {start} + 40"
        );
        assert!((r.units - r.points / t.unit).abs() < 1e-3, "{r:?}");
        assert_eq!(r.column, RESIZED);
        assert!(!r.done);
    }
    t.frame(vec![press(from + vec2(40.0, 0.0), false)], 20.0);
}

#[test]
fn a_drag_narrower_than_the_minimum_stops_at_the_minimum() {
    let mut t = Table::new();
    t.frame(Vec::new(), 20.0);
    let from = pos2(t.edge, t.header.center().y);
    let seen = t.drag(from, from - vec2(500.0, 0.0), 30.0);
    let got: Vec<f32> = seen.iter().flatten().map(|r| r.points).collect();
    assert!(!got.is_empty(), "{seen:?}");
    assert!(got.iter().all(|p| *p >= 30.0 - 0.01), "never below the minimum: {got:?}");
    assert!(
        (got.last().unwrap() - 30.0).abs() < 0.01,
        "the release stops at the minimum: {got:?}"
    );
}

#[test]
fn done_is_true_on_the_release_frame_and_only_there() {
    let mut t = Table::new();
    t.frame(Vec::new(), 20.0);
    let from = pos2(t.edge, t.header.center().y);
    let seen = t.drag(from, from + vec2(40.0, 0.0), 20.0);
    let dones: Vec<usize> = seen
        .iter()
        .enumerate()
        .filter(|(_, r)| matches!(r, Some(r) if r.done))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(dones.len(), 1, "exactly one done frame: {seen:?}");
    let release = dones[0];
    assert!(seen[..release].iter().flatten().all(|r| !r.done), "{seen:?}");
    assert!(seen[release + 1..].iter().all(Option::is_none), "{seen:?}");
}

#[test]
fn nothing_is_painted_or_returned_unless_the_handle_is_hovered_or_dragged() {
    let mut t = Table::new();
    t.frame(Vec::new(), 20.0);
    let far = pos2(850.0, 500.0);
    t.hover(far);
    let line_drawn = |t: &Table| {
        t.shapes
            .iter()
            .any(|s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == t.line))
    };
    assert!(!line_drawn(&t), "no line away from the handle");
    assert_eq!(t.frame(vec![Event::PointerMoved(far)], 20.0), None);
    let at = pos2(t.edge, t.header.center().y);
    t.hover(at);
    assert!(line_drawn(&t), "a line while the handle is hovered");
}

#[test]
fn an_out_of_range_column_returns_none() {
    let mut t = Table::new();
    t.column = 9;
    assert_eq!(t.frame(Vec::new(), 20.0), None);
    let seen = t.drag(pos2(100.0, 20.0), pos2(140.0, 20.0), 20.0);
    assert!(seen.iter().all(Option::is_none), "{seen:?}");
}
