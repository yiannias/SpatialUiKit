use super::*;
use crate::manager_window::{
    layout, list_row, BodyState, Footer, ListColumn, ManagerBody, ManagerWindow, LIST_WIDTH,
};
use crate::manager_window::{SCROLL_BAR, SCROLL_TO_CONTENTS, SCROLL_TO_FRAME};
use crate::sketch::StyleListMode;
use crate::style_list::{ListEvent, ListOutput, ListRow, StyleList};
use egui::epaint::TextShape;
use egui::{Event, Key, Modifiers, PointerButton, RawInput, Shape};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const KEY: &str = "in-window-test";
/// The list room's inset from the frame's left edge, at 100%.
const ROW_INSET: f32 = 7.0;
const WINDOW: Vec2 = Vec2::new(900.0, 600.0);

#[test]
fn inline_tiles_use_three_columns_and_take_only_their_content_height() {
    let ctx = egui::Context::default();
    for (tile_height, scale, expected_width, expected_height, columns) in [
        (Some(52.0), 1.0, 92.0, 52.0, 3),
        (Some(52.0), 1.25, 90.0, 65.0, 3),
        (None, 1.0, 80.0, 80.0, 2),
    ] {
        let mut pictures = Vec::new();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painted = RefCell::new(Vec::new());
            ui.allocate_ui_with_layout(
                Vec2::new(300.0, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(300.0);
                    let top = ui.next_widget_position().y;
                    let rows = ["A", "B", "C", "D"]
                        .into_iter()
                        .map(|name| {
                            let painted = &painted;
                            ListRow::style(name)
                                .with_thumbnail(move |_, rect| painted.borrow_mut().push(rect))
                        })
                        .collect();
                    let result = StyleList::new(KEY, &|_, _| Ok(())).show_inline(
                        ui,
                        scale,
                        rows,
                        None,
                        &mut StyleListMode::Thumbnails,
                        tile_height,
                    );
                    assert_eq!(result.shown, Some((0, 3)));
                    let bottom = ui.next_widget_position().y;
                    assert!(bottom > top + 2.0 * expected_height && bottom < top + 300.0);
                },
            );
            pictures = painted.into_inner();
        });
        out.drop_without_applying_deltas();
        assert_eq!(pictures.len(), 4);
        for picture in &pictures {
            assert!((picture.width() - expected_width).abs() < 0.01);
            assert!((picture.height() - expected_height).abs() < 0.01);
        }
        assert_eq!(pictures[columns - 1].center().y, pictures[0].center().y);
        assert!(pictures[columns].top() > pictures[0].bottom());
    }
}

#[test]
fn wide_inline_cards_wrap_left_aligned_text_and_fill_the_pick() {
    let ctx = egui::Context::default();
    let name = "Alpha beta gamma delta echo foxtrot golf hotel india juliet kilo lima";
    let picture = Cell::new(Rect::NOTHING);
    let mut left = 0.0;
    let mut fill = Color32::TRANSPARENT;
    let mut ink = Color32::TRANSPARENT;
    let out = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(234.0);
        left = ui.next_widget_position().x;
        fill = crate::list_rows::picked_fill(ui);
        ink = ui.visuals().text_color();
        let rows = vec![ListRow::style(name).with_thumbnail(|_, rect| picture.set(rect))];
        StyleList::new(KEY, &|_, _| Ok(())).show_inline(
            ui,
            1.0,
            rows,
            Some(0),
            &mut StyleListMode::Thumbnails,
            Some(52.0),
        );
    }));
    let picture = picture.get();
    let shapes: Vec<_> = out
        .shapes
        .into_iter()
        .map(|clipped| clipped.shape)
        .collect();
    let caption = text_shapes(&shapes)
        .into_iter()
        .find(|text| text.galley.text() == name)
        .unwrap();
    assert_eq!(caption.pos.x, picture.left());
    assert!(caption.pos.y > picture.bottom());
    assert_eq!(caption.galley.rows.len(), 3);
    assert!(caption.galley.elided);
    assert_eq!(caption.galley.job.sections[0].format.color, ink);
    let first: String = caption.galley.rows[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.chr)
        .collect();
    assert_eq!(first.trim_end(), "Alpha beta");
    assert!(shapes.iter().any(|shape| matches!(
        shape, Shape::Rect(rect) if rect.fill == fill && rect.rect.left() == left
            && rect.rect.contains_rect(picture) && rect.rect.contains(caption.pos)
    )));
    assert!(!shapes.iter().any(|shape| matches!(
        shape, Shape::Rect(rect) if rect.rect == picture && rect.stroke.width > 1.0
    )));
}

#[test]
fn wide_inline_cards_drop_to_two_columns_in_a_narrow_list() {
    let ctx = egui::Context::default();
    let pictures = RefCell::new(Vec::new());
    let out = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(164.0);
        let rows = [
            "Running bond brick",
            "Stacked bond brick",
            "Flemish bond brick",
        ]
        .into_iter()
        .map(|name| ListRow::style(name).with_thumbnail(|_, rect| pictures.borrow_mut().push(rect)))
        .collect();
        StyleList::new(KEY, &|_, _| Ok(())).show_inline(
            ui,
            1.0,
            rows,
            None,
            &mut StyleListMode::Thumbnails,
            Some(52.0),
        );
    }));
    let pictures = pictures.into_inner();
    assert_eq!(pictures.len(), 3);
    assert_eq!(pictures[0].width(), 74.0);
    assert_eq!(pictures[0].top(), pictures[1].top());
    assert!(pictures[2].top() > pictures[0].bottom());
    let shapes: Vec<_> = out
        .shapes
        .into_iter()
        .map(|clipped| clipped.shape)
        .collect();
    let captions = text_shapes(&shapes);
    assert_eq!(captions.len(), 3);
    assert!(captions.iter().any(|text| text.galley.rows.len() > 1));
    for text in captions {
        let line: String = text.galley.rows[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.chr)
            .collect();
        assert!(text
            .galley
            .text()
            .strip_prefix(line.trim_end())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')));
    }
}

#[test]
fn inline_keys_reveal_rows_in_the_callers_scroll_area() {
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let mut selected = None;
    let mut frame = |events| {
        time += 0.1;
        let mut list = ListOutput::default();
        let mut first = Pos2::ZERO;
        let out = ctx.run_ui(
            RawInput {
                events,
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        ui.label("Before the list");
                        first = ui.next_widget_position() + Vec2::new(10.0, 10.0);
                        let rows = (0..60)
                            .map(|index| {
                                ListRow::style(if index == 59 { "Zebra" } else { "A row" })
                            })
                            .collect();
                        list = StyleList::new(KEY, &|_, _| Ok(())).show_inline(
                            ui,
                            1.0,
                            rows,
                            selected,
                            &mut StyleListMode::List,
                            None,
                        );
                        ui.label("After the list");
                    });
            },
        );
        out.drop_without_applying_deltas();
        selected = list.selected().or(selected);
        (list, first)
    };
    let (list, at) = frame(vec![]);
    assert!(list.shown.unwrap().1 < 59);
    frame(pointer(at));
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    let key = |key| {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    };
    assert_eq!(frame(key(Key::ArrowDown)).0.selected(), Some(1));
    assert_eq!(frame(vec![Event::Text("z".into())]).0.selected(), Some(59));
    for _ in 0..20 {
        frame(vec![]);
    }
    assert_eq!(frame(vec![]).0.shown.unwrap().1, 59);
    assert_eq!(frame(key(Key::Home)).0.selected(), Some(0));
    for _ in 0..20 {
        frame(vec![]);
    }
    assert_eq!(frame(vec![]).0.shown.unwrap().0, 0);
}

#[test]
fn inline_list_keeps_rename_validation_and_the_row_menu() {
    let mut rig = Rig::new(100);
    let ctx = rig.ctx.clone();
    let mut frame = |input| {
        rig.frame_with(1.0, input, |ui, body| {
            let scale = body.scale();
            let mut output = None;
            body.list(
                ui,
                ListColumn {
                    heading: "",
                    search: None,
                    view: None,
                    button_rows: 0,
                },
                |ui| {
                    let rows = vec![ListRow::style("Editable").unsaved(true)];
                    output = Some(
                        StyleList::new(KEY, &|_, name| {
                            if name == "Taken" {
                                Err("Name already used".into())
                            } else {
                                Ok(())
                            }
                        })
                        .duplicate()
                        .show_inline(
                            ui,
                            scale,
                            rows,
                            Some(0),
                            &mut StyleListMode::List,
                            None,
                        ),
                    );
                },
                |_| {},
            );
            output
        })
    };
    let first = frame(vec![]);
    let at = text_shapes(&first.shapes)
        .into_iter()
        .find(|text| text.galley.text() == "Editable")
        .unwrap()
        .visual_bounding_rect()
        .center();
    frame(pointer(at));
    let key = |key| {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    };
    frame(key(Key::F2));
    assert!(crate::style_list::rename_is_open(&ctx, KEY));
    frame(vec![]);
    frame(vec![Event::Text("Taken".into())]);
    frame(key(Key::Enter));
    let refused = frame(vec![]);
    assert!(text_shapes(&refused.shapes)
        .into_iter()
        .any(|text| text.galley.text() == "Name already used"));
    frame(key(Key::Escape));
    frame(vec![]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert!(crate::style_list::menu_is_open(&ctx, KEY));
    let menu = frame(vec![]);
    let duplicate = text_shapes(&menu.shapes)
        .into_iter()
        .find(|text| text.galley.text() == "Duplicate")
        .unwrap()
        .visual_bounding_rect()
        .center();
    frame(pointer(duplicate));
    let mut events = Vec::new();
    for pressed in [true, false] {
        events.extend(
            frame(vec![Event::PointerButton {
                pos: duplicate,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }])
            .events(),
        );
    }
    assert!(events.contains(&ListEvent::Duplicate("Editable".into())));
}

/// A headless manager window. Each call runs one frame.
struct Rig {
    ctx: egui::Context,
    time: f64,
    id: egui::Id,
    size: Vec2,
    percent: f32,
    /// The list column's widest width (248 unless a test asks for more).
    list_width: f32,
}

/// The state of the one list in the rig.
#[derive(Default)]
struct Lists {
    names: Vec<String>,
    selected: Option<usize>,
    view: Option<StyleListMode>,
    wide: bool,
    /// The "Set Current" option: `None` is off, `Some(None)` is on with no
    /// current style, `Some(Some(name))` is on with that one current.
    current: Option<Option<String>>,
    /// Sample rects the thumbnail painter was asked to fill.
    samples: Rc<RefCell<Vec<Rect>>>,
    /// The row that carries unapplied changes, if any.
    unsaved: Option<String>,
}

/// What one frame produced.
struct Frame {
    list: Option<ListOutput>,
    shapes: Vec<Shape>,
}

impl Frame {
    fn events(&self) -> Vec<ListEvent> {
        self.list
            .as_ref()
            .map_or_else(Vec::new, |o| o.events.clone())
    }
}

impl Rig {
    fn new(percent: u16) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        ctx.set_pixels_per_point(1.0);
        Self {
            ctx,
            time: 0.0,
            id: egui::Id::unique("in_window_rig"),
            size: WINDOW,
            percent: f32::from(percent) / 100.0,
            list_width: LIST_WIDTH,
        }
    }

    /// Runs one frame of a window at `zoom`, with `body` drawing its contents.
    fn frame_with(
        &mut self,
        zoom: f32,
        events: Vec<Event>,
        mut body: impl FnMut(&mut Ui, &mut ManagerBody) -> Option<ListOutput>,
    ) -> Frame {
        self.time += 0.05;
        let (id, size) = (self.id, self.size);
        let list_width = self.list_width;
        let mut list = None;
        let output = crate::layout_output(self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| {
                ManagerWindow::new(id, zoom)
                    .footer(Footer::default())
                    .list_width(list_width)
                    .show(ui, |ui, b| {
                        list = body(ui, b);
                        BodyState::default()
                    });
            },
        ));
        Frame {
            list,
            shapes: output.shapes.into_iter().map(|s| s.shape).collect(),
        }
    }

    /// One frame of the style list in the window's list column.
    fn list(&mut self, zoom: f32, lists: &mut Lists, events: Vec<Event>) -> Frame {
        let Lists {
            names,
            selected,
            view,
            wide,
            current,
            samples,
            unsaved,
        } = lists;
        let samples = Rc::clone(samples);
        let (wide, selected) = (*wide, *selected);
        let unsaved = unsaved.clone();
        self.frame_with(zoom, events, move |ui, b| {
            let validate = |_: &str, _: &str| -> Result<(), String> { Ok(()) };
            let mut list = StyleList::new(KEY, &validate).duplicate();
            if wide {
                list = list.wide_samples();
            }
            if let Some(name) = current.as_ref() {
                list = list.current_style(name.as_deref());
            }
            let rows: Vec<ListRow<'_>> = names
                .iter()
                .map(|n| {
                    let samples = Rc::clone(&samples);
                    ListRow::style(n.as_str())
                        .unsaved(unsaved.as_deref() == Some(n.as_str()))
                        .with_thumbnail(move |_, area| {
                            samples.borrow_mut().push(area);
                        })
                })
                .collect();
            let column = ListColumn {
                heading: "Dimension Styles",
                search: None,
                view: view.as_mut(),
                button_rows: 0,
            };
            Some(b.style_list(ui, column, list, rows, selected, |_| {}))
        })
    }

    /// The room `list_frame` leaves in the list column at `zoom`, with the
    /// switch drawn as the style list draws it.
    fn room(&mut self, zoom: f32) -> Rect {
        let room = Rc::new(Cell::new(Rect::ZERO));
        let slot = Rc::clone(&room);
        self.frame_with(zoom, Vec::new(), move |ui, b| {
            let mut mode = StyleListMode::List;
            let column = ListColumn {
                heading: "Dimension Styles",
                search: None,
                view: Some(&mut mode),
                button_rows: 0,
            };
            slot.set(b.list_frame(ui, column));
            None
        });
        room.get()
    }
}

/// Lists with two named rows, the switch in List mode.
fn two_rows() -> Lists {
    Lists {
        names: vec!["Default".to_owned(), "Interiors".to_owned()],
        view: Some(StyleListMode::List),
        ..Default::default()
    }
}

fn pointer(at: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(at)]
}

/// Clicks at `at` (twice for a double-click) and returns every event it made.
fn click(
    rig: &mut Rig,
    zoom: f32,
    lists: &mut Lists,
    at: Pos2,
    button: PointerButton,
    presses: usize,
) -> Vec<ListEvent> {
    let mut events = Vec::new();
    events.extend(rig.list(zoom, lists, pointer(at)).events());
    for _ in 0..presses {
        for pressed in [true, false] {
            let frame = rig.list(
                zoom,
                lists,
                vec![Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
            events.extend(frame.events());
        }
    }
    events.extend(rig.list(zoom, lists, Vec::new()).events());
    events
}

fn key(rig: &mut Rig, zoom: f32, lists: &mut Lists, k: Key) -> Vec<ListEvent> {
    rig.list(
        zoom,
        lists,
        vec![Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    )
    .events()
}

fn text_shapes(shapes: &[Shape]) -> Vec<&TextShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// The filled rects, not counting the window's own panel.
fn filled(shapes: &[Shape], window: Rect) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.fill != Color32::TRANSPARENT && r.rect != window => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// The unfilled rects with a line: outlines of frames, tiles and buttons.
fn outlines(shapes: &[Shape]) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.fill == Color32::TRANSPARENT && !r.stroke.is_empty() => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

/// The position and font size of the first text painted as `text`.
fn name_text(shapes: &[Shape], text: &str) -> Option<(Pos2, f32)> {
    text_shapes(shapes)
        .into_iter()
        .find(|t| t.galley.text() == text)
        .map(|t| (t.pos, t.galley.job.sections[0].format.font_id.size))
}

/// A plain `ManagerBody::list` with the two rows of `two_rows`, to measure
/// the style list against.
fn plain_list(rig: &mut Rig, zoom: f32) -> Frame {
    rig.frame_with(zoom, Vec::new(), |ui, b| {
        let column = ListColumn {
            heading: "Dimension Styles",
            search: None,
            view: None,
            button_rows: 0,
        };
        b.list(
            ui,
            column,
            |ui| {
                list_row(ui, "Default", "", true);
                list_row(ui, "Interiors", "", false);
            },
            |_| {},
        );
        None
    })
}

#[test]
fn the_name_and_row_match_a_plain_list_row_at_100_and_150() {
    for (percent, zoom) in [(100, 1.0), (150, 1.0), (100, 1.25), (150, 1.25)] {
        let scale = f32::from(percent) / 100.0 * zoom;
        let window = Rect::from_min_size(Pos2::ZERO, WINDOW);

        let mut rig = Rig::new(percent);
        let mut lists = Lists {
            names: vec!["Default".to_owned(), "Interiors".to_owned()],
            selected: Some(0),
            ..Default::default()
        };
        rig.list(zoom, &mut lists, Vec::new());
        let styled = rig.list(zoom, &mut lists, Vec::new());

        let mut plain_rig = Rig::new(percent);
        plain_list(&mut plain_rig, zoom);
        let plain = plain_list(&mut plain_rig, zoom);

        let styled_row = filled(&styled.shapes, window)[0];
        let plain_row = filled(&plain.shapes, window)[0];
        assert_eq!(styled_row, plain_row, "picked row at {percent}%/{zoom}");
        assert!((styled_row.height() - LIST_ROW * scale).abs() < 0.01);

        let (pos_styled, size_styled) =
            name_text(&styled.shapes, "Default").expect("styled name painted");
        let (pos_plain, size_plain) = name_text(&plain.shapes, "Default").expect("plain name");
        assert_eq!(pos_styled, pos_plain, "name position at {percent}%/{zoom}");
        assert!(
            (size_styled - size_plain).abs() < 0.001,
            "name size at {percent}%/{zoom}"
        );
        assert!((size_styled - LIST_TEXT * scale).abs() < 0.01);
    }
}

#[test]
fn the_list_has_one_frame_and_its_first_row_sits_at_the_room_top() {
    let zoom = 1.0;
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    lists.selected = Some(0);
    let frame = rig.list(zoom, &mut lists, Vec::new());
    let window = Rect::from_min_size(Pos2::ZERO, WINDOW);
    let list = layout(window, 1.0).list;
    let count = outlines(&frame.shapes)
        .iter()
        .filter(|r| **r == list)
        .count();
    assert_eq!(count, 1, "one list frame outline");
    let room = rig.room(zoom);
    // The switch's chip is in the header above the room, so only rows count here.
    let rows: Vec<Rect> = filled(&frame.shapes, window)
        .into_iter()
        .filter(|r| room.contains_rect(*r))
        .collect();
    assert_eq!(rows[0].top(), room.top());
}

#[test]
fn double_click_and_f2_open_the_rename_at_the_name_size() {
    for zoom in [1.0, 1.25] {
        let mut rig = Rig::new(150);
        let mut lists = two_rows();
        let room = rig.room(zoom);
        let at = Pos2::new(room.left() + 20.0, room.top() + 5.0);
        click(&mut rig, zoom, &mut lists, at, PointerButton::Primary, 2);
        assert!(crate::style_list::rename_is_open(&rig.ctx, KEY));
        let frame = rig.list(zoom, &mut lists, Vec::new());
        let (_, painted) = name_text(&frame.shapes, "Default").expect("field text");
        let expected = LIST_TEXT * 1.5 * zoom;
        assert!(
            (painted - expected).abs() < 0.01,
            "field text {painted}, want {expected}"
        );

        // Escape cancels the rename.
        key(&mut rig, zoom, &mut lists, Key::Escape);
        rig.list(zoom, &mut lists, Vec::new());
        assert!(!crate::style_list::rename_is_open(&rig.ctx, KEY));

        // F2 on the selected row opens it again.
        lists.selected = Some(0);
        rig.list(zoom, &mut lists, pointer(at));
        key(&mut rig, zoom, &mut lists, Key::F2);
        rig.list(zoom, &mut lists, Vec::new());
        assert!(crate::style_list::rename_is_open(&rig.ctx, KEY));
    }
}

#[test]
fn enter_reports_the_rename_and_the_menu_and_view_switch_report_their_events() {
    // A rename typed over the name, committed with Enter.
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    let room = rig.room(1.0);
    let at = Pos2::new(room.left() + 20.0, room.top() + 5.0);
    click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 2);
    rig.list(1.0, &mut lists, vec![Event::Text("Renamed".to_owned())]);
    let events = key(&mut rig, 1.0, &mut lists, Key::Enter);
    assert!(
        events.contains(&ListEvent::RenameRequested(
            "Default".to_owned(),
            "Renamed".to_owned()
        )),
        "Enter reports the rename: {events:?}"
    );

    // Right-click opens the row's menu.
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    let room = rig.room(1.0);
    let at = Pos2::new(room.left() + 20.0, room.top() + 5.0);
    click(&mut rig, 1.0, &mut lists, at, PointerButton::Secondary, 1);
    assert!(crate::style_list::menu_is_open(&rig.ctx, KEY));

    // The List / Thumbnails switch in the header, at its right segment.
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    let room = rig.room(1.0);
    let list = layout(Rect::from_min_size(Pos2::ZERO, WINDOW), 1.0).list;
    let switch_at = Pos2::new(list.right() - 14.0, room.top() - 17.0);
    let events = click(
        &mut rig,
        1.0,
        &mut lists,
        switch_at,
        PointerButton::Primary,
        1,
    );
    assert_eq!(
        events.last(),
        Some(&ListEvent::ViewModeChanged(StyleListMode::Thumbnails))
    );
}

#[test]
fn wide_samples_are_32_tall_and_their_samples_sit_inside_the_row() {
    let mut rig = Rig::new(100);
    let mut lists = Lists {
        names: vec!["Dashed".to_owned(), "Dotted".to_owned()],
        selected: Some(0),
        view: Some(StyleListMode::List),
        wide: true,
        ..Default::default()
    };
    let room = rig.room(1.0);
    let frame = rig.list(1.0, &mut lists, Vec::new());
    let window = Rect::from_min_size(Pos2::ZERO, WINDOW);
    let rows: Vec<Rect> = filled(&frame.shapes, window)
        .into_iter()
        .filter(|r| room.contains_rect(*r))
        .collect();
    assert!((rows[0].height() - 32.0).abs() < 0.01);
    let samples = lists.samples.borrow();
    assert!(!samples.is_empty());
    for sample in samples.iter() {
        assert!(
            room.contains_rect(*sample),
            "sample {sample:?} outside the room"
        );
        assert!(
            (sample.height() - 24.0).abs() < 0.01,
            "sample is 24 tall inside 32"
        );
    }
    assert!(samples.len() >= 2, "both rows drew a sample");
}

/// One row with a wide sample at `list_width`: its row rect, its sample rect,
/// and the name as painted.
fn name_and_sample(list_width: f32, name: &str) -> (Rect, Rect, String) {
    let mut rig = Rig::new(100);
    // Wide enough that the list's 30% share is over any width asked for.
    rig.size = Vec2::new(1200.0, 600.0);
    rig.list_width = list_width;
    let mut lists = Lists {
        names: vec![name.to_owned()],
        view: Some(StyleListMode::List),
        wide: true,
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let room = rig.room(1.0);
    let at = Pos2::new(room.left() + 40.0, room.top() + 16.0);
    let frame = hovering(&mut rig, 1.0, &mut lists, at);
    let window = Rect::from_min_size(Pos2::ZERO, rig.size);
    let row = filled(&frame.shapes, window)
        .into_iter()
        .find(|r| r.contains(at) && r.height() < 40.0)
        .expect("the pointed row");
    let sample = *lists
        .samples
        .borrow()
        .last()
        .expect("the sample was asked for");
    let shown = text_shapes(&frame.shapes)
        .into_iter()
        .find(|t| t.galley.text().starts_with("Medium"))
        .expect("the name")
        .galley
        .text()
        .to_owned();
    (row, sample, shown)
}

/// The sample starts at 52% of the row, so a wider list gives the name and
/// the sample the extra width in the same share: the name stops being cut.
#[test]
fn a_wider_list_shares_the_extra_width_between_name_and_sample_at_52_percent() {
    let name = "Medium Dashed Line Pattern";
    let (narrow_row, narrow_sample, narrow_name) = name_and_sample(LIST_WIDTH, name);
    let (wide_row, wide_sample, wide_name) = name_and_sample(320.0, name);
    assert!(
        wide_row.width() > narrow_row.width(),
        "{wide_row:?} vs {narrow_row:?}"
    );
    let share = |row: Rect, sample: Rect| (sample.left() - row.left()) / row.width();
    for (row, sample) in [(narrow_row, narrow_sample), (wide_row, wide_sample)] {
        assert!(
            (share(row, sample) - 0.52).abs() < 0.01,
            "{}",
            share(row, sample)
        );
    }
    assert_ne!(narrow_name, name, "cut at 248");
    assert!(
        wide_name.len() > narrow_name.len(),
        "{wide_name:?} vs {narrow_name:?}"
    );
}

#[test]
fn light_theme_lists_paint_no_dark_fill_in_either_mode() {
    let window = Rect::from_min_size(Pos2::ZERO, WINDOW);
    let list = layout(window, 1.0).list;
    for thumbnails in [false, true] {
        let mut rig = Rig::new(100);
        rig.ctx.set_visuals(egui::Visuals::light());
        let mut lists = two_rows();
        lists.selected = Some(0);
        lists.view = Some(if thumbnails {
            StyleListMode::Thumbnails
        } else {
            StyleListMode::List
        });
        rig.list(1.0, &mut lists, Vec::new());
        let frame = rig.list(1.0, &mut lists, Vec::new());
        for shape in &frame.shapes {
            let Shape::Rect(r) = shape else { continue };
            if r.fill == Color32::TRANSPARENT || !list.contains_rect(r.rect) {
                continue;
            }
            let fill = r.fill;
            let mean = (f32::from(fill.r()) + f32::from(fill.g()) + f32::from(fill.b())) / 3.0;
            assert!(
                mean >= 128.0,
                "dark fill {fill:?} in thumbnails={thumbnails}"
            );
        }
    }
}

#[test]
fn tiles_stay_inside_the_list_from_180_to_248_wide_and_at_150_percent() {
    for (percent, zoom) in [(100, 1.0), (150, 1.0), (100, 1.25)] {
        for list_width in [180.0_f32, 200.0, 220.0, 248.0] {
            let mut rig = Rig::new(percent);
            // The list is 30% of the window, so this window gives that width at 100%.
            rig.size = Vec2::new(list_width / 0.3, 600.0);
            let mut lists = Lists {
                names: vec![
                    "Default".to_owned(),
                    "Interiors".to_owned(),
                    "Bold".to_owned(),
                ],
                view: Some(StyleListMode::Thumbnails),
                ..Default::default()
            };
            let room = rig.room(zoom);
            let frame = rig.list(zoom, &mut lists, Vec::new());
            let scale = rig.percent * zoom;
            let window = Rect::from_min_size(Pos2::ZERO, rig.size);
            let list = layout(window, scale).list;
            let tiles: Vec<Rect> = outlines(&frame.shapes)
                .into_iter()
                .filter(|r| {
                    (r.width() - r.height()).abs() < 0.01 && r.width() <= TILE_SQUARE * scale + 0.01
                })
                // Below the switch: its own glyph squares are in the header.
                .filter(|r| r.top() >= room.top() - 0.01)
                .collect();
            assert!(!tiles.is_empty(), "tiles painted at {list_width}");
            // Across the room: from its left inset to the scroll bar's room. Rows
            // scroll up and down, so only the width is fixed here.
            let left = list.left() + ROW_INSET * scale;
            let right = list.right() - (SCROLL_TO_FRAME + SCROLL_BAR + SCROLL_TO_CONTENTS) * scale;
            for tile in tiles {
                assert!(
                    tile.left() >= left - 0.01 && tile.right() <= right + 0.01,
                    "tile {tile:?} outside {left}..{right} at {list_width}"
                );
            }
        }
    }
}

/// Renaming swaps the name for one box, with the text where the name was.
#[test]
fn a_rename_shows_one_box_and_its_text_stays_where_the_name_was() {
    for percent in [100, 150] {
        let mut rig = Rig::new(percent);
        let mut lists = two_rows();
        let room = rig.room(1.0);
        let at = Pos2::new(room.left() + 20.0, room.top() + 5.0);
        let before = rig.list(1.0, &mut lists, Vec::new());
        let (name, _) = name_text(&before.shapes, "Default").expect("the name");
        let resting = outlines(&before.shapes).len();
        click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 2);
        rig.list(1.0, &mut lists, Vec::new());
        let open = rig.list(1.0, &mut lists, Vec::new());
        let (field, _) = name_text(&open.shapes, "Default").expect("the field's text");
        assert!(
            (field - name).length() <= 1.0,
            "{percent}%: the text moved from {name:?} to {field:?}"
        );
        assert_eq!(outlines(&open.shapes).len(), resting + 1, "{percent}%");
    }
}

/// A list with the "Set Current" option on and "Default" current.
fn current_rows() -> Lists {
    Lists {
        current: Some(Some("Default".to_owned())),
        ..two_rows()
    }
}

/// The shapes of a frame with the pointer over `at`, after one settling frame
/// (the pill is drawn from the frame after the pointer arrives).
fn hovering(rig: &mut Rig, zoom: f32, lists: &mut Lists, at: Pos2) -> Frame {
    rig.list(zoom, lists, pointer(at));
    rig.list(zoom, lists, pointer(at))
}

/// The row rects of a list at `zoom`, found by hovering each row in turn.
fn row_rects(rig: &mut Rig, zoom: f32, lists: &mut Lists) -> Vec<Rect> {
    let room = rig.room(zoom);
    let window = Rect::from_min_size(Pos2::ZERO, WINDOW);
    let scale = rig.percent * zoom;
    (0..lists.names.len())
        .map(|i| {
            let y = room.top() + (i as f32 + 0.5) * LIST_ROW * scale;
            let at = Pos2::new(room.left() + 40.0 * scale, y);
            let frame = hovering(rig, zoom, lists, at);
            filled(&frame.shapes, window)
                .into_iter()
                .find(|r| r.contains(at) && r.height() < 40.0 * scale)
                .expect("the hovered row is filled")
        })
        .collect()
}

#[test]
fn rows_touch_at_every_size_and_the_pitch_is_the_scaled_row() {
    for (percent, zoom) in [(100, 1.0), (100, 1.25), (150, 1.0)] {
        let scale = f32::from(percent) / 100.0 * zoom;
        let mut rig = Rig::new(percent);
        let mut lists = two_rows();
        rig.list(zoom, &mut lists, Vec::new());
        let rows = row_rects(&mut rig, zoom, &mut lists);
        assert!(
            (rows[1].top() - rows[0].bottom()).abs() < 0.01,
            "rows touch at {percent}%/{zoom}: {rows:?}"
        );
        assert!(
            (rows[1].top() - rows[0].top() - LIST_ROW * scale).abs() < 0.01,
            "pitch at {percent}%/{zoom}: {rows:?}"
        );
    }
}

#[test]
fn a_plain_manager_list_has_touching_rows_too() {
    let mut rig = Rig::new(100);
    plain_list(&mut rig, 1.0);
    let window = Rect::from_min_size(Pos2::ZERO, WINDOW);
    // No switch row here, so the list's room starts higher than `room` says.
    let list = layout(window, 1.0).list;
    let second = Pos2::new(list.left() + 40.0, list.top() + 40.0);
    let draw = |rig: &mut Rig| {
        rig.frame_with(1.0, pointer(second), |ui, b| {
            let column = ListColumn {
                heading: "Dimension Styles",
                search: None,
                view: None,
                button_rows: 0,
            };
            b.list(
                ui,
                column,
                |ui| {
                    list_row(ui, "Default", "", true);
                    list_row(ui, "Interiors", "", false);
                },
                |_| {},
            );
            None
        })
    };
    draw(&mut rig);
    let frame = draw(&mut rig);
    let rows: Vec<Rect> = filled(&frame.shapes, window)
        .into_iter()
        .filter(|r| list.contains_rect(*r) && r.height() < 30.0)
        .collect();
    assert!((rows[1].top() - rows[0].bottom()).abs() < 0.01, "{rows:?}");
}

#[test]
fn the_current_row_says_current_and_a_pointed_row_shows_the_pill() {
    let mut rig = Rig::new(100);
    let mut lists = current_rows();
    rig.list(1.0, &mut lists, Vec::new());
    let frame = rig.list(1.0, &mut lists, Vec::new());
    assert!(
        name_text(&frame.shapes, "Current").is_some(),
        "Current word"
    );
    assert!(
        name_text(&frame.shapes, "Set Current").is_none(),
        "no pill idle"
    );
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[1].center());
    assert!(
        name_text(&frame.shapes, "Set Current").is_some(),
        "pill on hover"
    );
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[0].center());
    assert!(
        name_text(&frame.shapes, "Set Current").is_none(),
        "none on the current row"
    );
}

#[test]
fn a_list_without_the_option_draws_no_current_word_or_pill() {
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    rig.list(1.0, &mut lists, Vec::new());
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[1].center());
    assert!(name_text(&frame.shapes, "Current").is_none());
    assert!(name_text(&frame.shapes, "Set Current").is_none());
}

/// Where the pill of row `row` is, found from its caption.
fn pill_centre(rig: &mut Rig, lists: &mut Lists, row: usize) -> Pos2 {
    let rows = row_rects(rig, 1.0, lists);
    let frame = hovering(rig, 1.0, lists, rows[row].center());
    let (pos, _) = name_text(&frame.shapes, "Set Current").expect("pill shown");
    let width = text_shapes(&frame.shapes)
        .into_iter()
        .find(|t| t.galley.text() == "Set Current")
        .expect("caption")
        .galley
        .size()
        .x;
    Pos2::new(pos.x + width / 2.0, rows[row].center().y)
}

#[test]
fn a_click_on_the_pill_sets_current_and_neither_selects_nor_renames() {
    let mut rig = Rig::new(100);
    let mut lists = current_rows();
    lists.selected = Some(0);
    rig.list(1.0, &mut lists, Vec::new());
    let at = pill_centre(&mut rig, &mut lists, 1);
    let events = click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 1);
    assert_eq!(events, vec![ListEvent::SetCurrent("Interiors".to_owned())]);
    // A double click on the pill is two sets, never a rename.
    let events = click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 2);
    assert!(
        events.iter().all(|e| matches!(e, ListEvent::SetCurrent(_))),
        "{events:?}"
    );
    assert!(!crate::style_list::rename_is_open(&rig.ctx, KEY));
}

#[test]
fn a_click_on_the_rest_of_the_row_selects_without_setting_current() {
    let mut rig = Rig::new(100);
    let mut lists = current_rows();
    rig.list(1.0, &mut lists, Vec::new());
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let at = Pos2::new(rows[1].left() + 20.0, rows[1].center().y);
    let events = click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 1);
    assert_eq!(events, vec![ListEvent::Select(1)]);
}

#[test]
fn a_long_name_is_cut_before_the_pill_and_the_hint_has_it_whole() {
    let long = "A Very Long Dimension Style Name That Cannot Fit";
    let mut rig = Rig::new(100);
    let mut lists = Lists {
        names: vec!["Default".to_owned(), long.to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Default".to_owned())),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[1].center());
    let pill = text_shapes(&frame.shapes)
        .into_iter()
        .find(|t| t.galley.text() == "Set Current")
        .expect("pill");
    let pill_left = pill.pos.x - 10.0;
    let name = text_shapes(&frame.shapes)
        .into_iter()
        .find(|t| t.galley.text().starts_with("A Very") || t.galley.text().contains('\u{2026}'))
        .expect("the cut name");
    assert_ne!(name.galley.text(), long, "the name is cut");
    assert!(
        name.pos.x + name.galley.size().x <= pill_left,
        "ends before the pill"
    );
}

#[test]
fn the_context_menu_offers_set_current_and_it_reports() {
    let mut rig = Rig::new(100);
    let mut lists = current_rows();
    rig.list(1.0, &mut lists, Vec::new());
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let at = Pos2::new(rows[1].left() + 20.0, rows[1].center().y);
    click(&mut rig, 1.0, &mut lists, at, PointerButton::Secondary, 1);
    assert!(crate::style_list::menu_is_open(&rig.ctx, KEY));
    let frame = rig.list(1.0, &mut lists, Vec::new());
    let (item, _) = name_text(&frame.shapes, "Set Current").expect("menu item");
    let events = click(
        &mut rig,
        1.0,
        &mut lists,
        item + Vec2::new(10.0, 6.0),
        PointerButton::Primary,
        1,
    );
    assert!(
        events.contains(&ListEvent::SetCurrent("Interiors".to_owned())),
        "{events:?}"
    );
}

#[test]
fn thumbnails_mark_the_current_tile_and_a_pointed_tile_sets_it() {
    let mut rig = Rig::new(100);
    let mut lists = current_rows();
    lists.view = Some(StyleListMode::Thumbnails);
    rig.list(1.0, &mut lists, Vec::new());
    let idle = rig.list(1.0, &mut lists, Vec::new());
    assert!(
        name_text(&idle.shapes, "Current").is_some(),
        "the current tile says so"
    );
    assert!(name_text(&idle.shapes, "Set Current").is_none());
    // The second tile is the second cell: find it by its name.
    let (name, _) = name_text(&idle.shapes, "Interiors").expect("tile name");
    let tile = Pos2::new(name.x + 10.0, name.y - 40.0);
    let shown = hovering(&mut rig, 1.0, &mut lists, tile);
    let (pos, _) = name_text(&shown.shapes, "Set Current").expect("pill on the pointed tile");
    let at = Pos2::new(pos.x + 20.0, pos.y + 6.0);
    let events = click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 1);
    assert_eq!(events, vec![ListEvent::SetCurrent("Interiors".to_owned())]);
}

// ---------------------------------------------------------------------------
// Keys: Up, Down, Home, End (and Left, Right in Thumbnails) move the picked
// row while the list has the keyboard.
// ---------------------------------------------------------------------------

fn many_rows(count: usize) -> Lists {
    Lists {
        names: (0..count).map(|i| format!("Style {i:02}")).collect(),
        view: Some(StyleListMode::List),
        ..Default::default()
    }
}

/// A key press and the frame after it, with the host following the picks.
fn press(rig: &mut Rig, lists: &mut Lists, k: Key) -> Vec<ListEvent> {
    let mut events = key(rig, 1.0, lists, k);
    events.extend(rig.list(1.0, lists, Vec::new()).events());
    for event in &events {
        if let ListEvent::Select(i) = event {
            lists.selected = Some(*i);
        }
    }
    events
}

/// Clicks the first row so the list has the keyboard; the host follows.
fn take_the_keyboard(rig: &mut Rig, lists: &mut Lists) {
    let room = rig.room(1.0);
    let at = Pos2::new(room.left() + 40.0, room.top() + 5.0);
    let events = click(rig, 1.0, lists, at, PointerButton::Primary, 1);
    assert_eq!(events, vec![ListEvent::Select(0)]);
    lists.selected = Some(0);
}

#[test]
fn down_up_home_and_end_move_the_pick_and_stop_at_the_ends() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    take_the_keyboard(&mut rig, &mut lists);
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowDown),
        vec![ListEvent::Select(1)]
    );
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowDown),
        vec![ListEvent::Select(2)]
    );
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowUp),
        vec![ListEvent::Select(1)]
    );
    assert_eq!(
        press(&mut rig, &mut lists, Key::End),
        vec![ListEvent::Select(4)]
    );
    assert!(press(&mut rig, &mut lists, Key::ArrowDown).is_empty());
    assert!(press(&mut rig, &mut lists, Key::End).is_empty());
    assert_eq!(
        press(&mut rig, &mut lists, Key::Home),
        vec![ListEvent::Select(0)]
    );
    assert!(press(&mut rig, &mut lists, Key::ArrowUp).is_empty());
}

#[test]
fn left_and_right_move_only_in_thumbnails() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    take_the_keyboard(&mut rig, &mut lists);
    assert!(press(&mut rig, &mut lists, Key::ArrowRight).is_empty());
    lists.view = Some(StyleListMode::Thumbnails);
    rig.list(1.0, &mut lists, Vec::new());
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowRight),
        vec![ListEvent::Select(1)]
    );
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowLeft),
        vec![ListEvent::Select(0)]
    );
    assert_eq!(
        press(&mut rig, &mut lists, Key::ArrowDown),
        vec![ListEvent::Select(1)]
    );
}

#[test]
fn a_list_nobody_pressed_in_ignores_the_keys() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    lists.selected = Some(2);
    rig.list(1.0, &mut lists, Vec::new());
    for k in [Key::ArrowDown, Key::ArrowUp, Key::Home, Key::End] {
        assert!(press(&mut rig, &mut lists, k).is_empty(), "{k:?}");
    }
}

#[test]
fn a_press_outside_the_list_takes_the_keyboard_away() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    take_the_keyboard(&mut rig, &mut lists);
    let outside = Pos2::new(WINDOW.x - 20.0, WINDOW.y / 2.0);
    click(
        &mut rig,
        1.0,
        &mut lists,
        outside,
        PointerButton::Primary,
        1,
    );
    assert!(press(&mut rig, &mut lists, Key::ArrowDown).is_empty());
}

#[test]
fn enter_on_a_list_with_the_keyboard_starts_nothing() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    take_the_keyboard(&mut rig, &mut lists);
    assert!(press(&mut rig, &mut lists, Key::Enter).is_empty());
    assert!(!crate::style_list::rename_is_open(&rig.ctx, KEY));
}

#[test]
fn the_rename_box_keeps_its_keys() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(5);
    let room = rig.room(1.0);
    let at = Pos2::new(room.left() + 40.0, room.top() + 5.0);
    click(&mut rig, 1.0, &mut lists, at, PointerButton::Primary, 2);
    assert!(crate::style_list::rename_is_open(&rig.ctx, KEY));
    lists.selected = Some(0);
    for _ in 0..4 {
        rig.list(1.0, &mut lists, Vec::new());
    }
    for k in [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::Home,
        Key::End,
        Key::ArrowLeft,
        Key::ArrowRight,
    ] {
        let events = press(&mut rig, &mut lists, k);
        assert!(
            !events.iter().any(|e| matches!(e, ListEvent::Select(_))),
            "{k:?} moved the pick under the rename box: {events:?}"
        );
        assert!(
            crate::style_list::rename_is_open(&rig.ctx, KEY),
            "{k:?} closed the rename"
        );
    }
}

/// The rows shown once the scroll has come to rest.
fn settled(rig: &mut Rig, lists: &mut Lists) -> Option<(usize, usize)> {
    let mut shown = None;
    for _ in 0..40 {
        shown = rig.list(1.0, lists, Vec::new()).list.unwrap().shown;
    }
    shown
}

#[test]
fn the_list_scrolls_to_the_pick() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(60);
    take_the_keyboard(&mut rig, &mut lists);
    assert_eq!(
        press(&mut rig, &mut lists, Key::End),
        vec![ListEvent::Select(59)]
    );
    let shown = settled(&mut rig, &mut lists);
    assert_eq!(shown.map(|(_, last)| last), Some(59), "{shown:?}");
    press(&mut rig, &mut lists, Key::Home);
    let shown = settled(&mut rig, &mut lists);
    assert_eq!(shown.map(|(first, _)| first), Some(0), "{shown:?}");
    // Stepping down one row at a time keeps the pick on screen.
    for _ in 0..40 {
        press(&mut rig, &mut lists, Key::ArrowDown);
    }
    let (first, last) = settled(&mut rig, &mut lists).expect("rows shown");
    assert!((first..=last).contains(&40), "40 not in {first}..={last}");
}

#[test]
fn a_wheel_scroll_is_not_pulled_back_to_the_pick() {
    let mut rig = Rig::new(100);
    let mut lists = many_rows(60);
    take_the_keyboard(&mut rig, &mut lists);
    press(&mut rig, &mut lists, Key::ArrowDown);
    let room = rig.room(1.0);
    rig.list(1.0, &mut lists, pointer(room.center()));
    rig.list(
        1.0,
        &mut lists,
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -600.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        }],
    );
    let (first, _) = settled(&mut rig, &mut lists).expect("rows shown");
    assert!(
        first > 5,
        "the list went back to the pick: first row {first}"
    );
}

/// The text drawn for a row's name: the shape that starts with `start`.
fn name_starting<'a>(shapes: &'a [Shape], start: &str) -> Option<&'a TextShape> {
    text_shapes(shapes)
        .into_iter()
        .find(|t| t.galley.text().starts_with(start))
}

/// The list at 100% in a window just wide enough for the narrowest list.
fn narrow_rig() -> Rig {
    let mut rig = Rig::new(100);
    rig.size = Vec2::new(520.0, 600.0);
    rig
}

#[test]
fn a_name_uses_the_whole_row_until_the_pill_shows() {
    let mut rig = narrow_rig();
    let mut lists = Lists {
        names: vec!["Default".to_owned(), "Benchmark".to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Default".to_owned())),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let idle = rig.list(1.0, &mut lists, Vec::new());
    assert!(
        name_text(&idle.shapes, "Benchmark").is_some(),
        "idle: the whole name, not cut for a pill that is not there"
    );
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[1].center());
    let pill = name_text(&frame.shapes, "Set Current").expect("pill").0;
    let name = name_starting(&frame.shapes, "Ben").expect("the name");
    let shown = name.galley.text().to_owned();
    assert!(
        shown.trim_end_matches('\u{2026}').len() <= "Benchmark".len()
            && "Benchmark".starts_with(shown.trim_end_matches('\u{2026}')),
        "while the pill shows the name is cut at its right end, not in the middle: {shown:?}"
    );
    assert!(
        name.pos.x + name.galley.size().x <= pill.x,
        "ends before the pill"
    );
}

#[test]
fn a_long_name_only_loses_its_right_end_when_the_pill_shows() {
    let long = "A Very Long Dimension Style Name That Cannot Fit";
    let mut rig = narrow_rig();
    let mut lists = Lists {
        names: vec!["Default".to_owned(), long.to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Default".to_owned())),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let idle = rig.list(1.0, &mut lists, Vec::new());
    let idle_text = name_starting(&idle.shapes, "A Very")
        .expect("idle name")
        .galley
        .text()
        .to_owned();
    assert!(
        idle_text.contains('\u{2026}') && !idle_text.ends_with('\u{2026}'),
        "cut in the middle: {idle_text:?}"
    );
    let rows = row_rects(&mut rig, 1.0, &mut lists);
    let frame = hovering(&mut rig, 1.0, &mut lists, rows[1].center());
    let hot = name_starting(&frame.shapes, "A Very")
        .expect("hot name")
        .galley
        .text()
        .to_owned();
    let hot_core = hot.trim_end_matches('\u{2026}');
    assert!(
        idle_text.starts_with(hot_core) && hot.len() <= idle_text.len() + 3,
        "the name may only be cut shorter at its right end: {idle_text:?} then {hot:?}"
    );
}

#[test]
fn the_current_row_keeps_room_for_the_word_only() {
    let mut rig = narrow_rig();
    let mut lists = Lists {
        names: vec!["Benchmark".to_owned(), "Other".to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Benchmark".to_owned())),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let frame = rig.list(1.0, &mut lists, Vec::new());
    assert!(
        name_text(&frame.shapes, "Benchmark").is_some(),
        "whole name beside Current"
    );
    let word = name_text(&frame.shapes, "Current").expect("word");
    let name = name_starting(&frame.shapes, "Benchmark").unwrap();
    assert!(name.pos.x + name.galley.size().x < word.0.x);
}

#[test]
fn the_current_word_reads_on_the_picked_rows_fill_in_every_theme() {
    use crate::setting_rows::tests::{every_theme, over, themed};
    let mut failures = Vec::new();
    for (name, palette) in every_theme() {
        let ctx = themed(&palette);
        let panel = ctx.global_style().visuals.panel_fill;
        let mut rig = Rig::new(100);
        rig.ctx = ctx;
        let mut lists = Lists {
            names: vec!["Default".to_owned(), "Other".to_owned()],
            view: Some(StyleListMode::List),
            current: Some(Some("Default".to_owned())),
            selected: Some(0),
            ..Default::default()
        };
        rig.list(1.0, &mut lists, Vec::new());
        let frame = rig.list(1.0, &mut lists, Vec::new());
        let word = text_shapes(&frame.shapes)
            .into_iter()
            .find(|t| t.galley.text() == "Current")
            .expect("the word");
        let ink = word.galley.job.sections[0].format.color;
        // The picked row's own fill: the filled rect that holds the word.
        let centre = word.pos + word.galley.size() / 2.0;
        let mut fill = panel;
        for shape in &frame.shapes {
            if let Shape::Rect(r) = shape {
                if r.fill.a() > 0 && r.rect.contains(centre) && r.rect.height() < 40.0 {
                    fill = over(r.fill, fill);
                }
            }
        }
        let ratio = crate::os_style::contrast_ratio(over(ink, fill), fill);
        if ratio < 4.5 {
            failures.push(format!("{name}: Current is {ratio:.2}:1 on {fill:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The changed dot's reset works inside a manager window: a row in the side,
/// in a folding group, inside the scroll area. Hover, then press and release.
#[test]
#[allow(deprecated)]
fn clicking_the_changed_dot_in_a_manager_window_resets() {
    use crate::folding_group::FoldingGroup;
    use crate::property_rows::PropertyMark;
    use crate::setting_rows::{SettingColumns, SettingRow};
    for percent in [100_u16, 150] {
        let mut rig = Rig::new(percent);
        let s = f32::from(percent) / 100.0;
        let found: Rc<Cell<Option<(Pos2, bool)>>> = Rc::new(Cell::new(None));
        let run = |rig: &mut Rig, events: Vec<Event>| {
            let slot = Rc::clone(&found);
            rig.frame_with(1.0, events, move |ui, b| {
                b.side(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let cols = SettingColumns::for_ui(ui);
                    FoldingGroup::new(Id::new("g"), "Group")
                        .default_open(true)
                        .show(ui, |rows, ui| {
                            for label in ["First", "Left size"] {
                                rows.row(ui, |ui| {
                                    let out = SettingRow::new(label)
                                        .mark(PropertyMark::Set {
                                            reset_to: Some("0.4"),
                                        })
                                        .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
                                    if label == "Left size" {
                                        let at = Pos2::new(
                                            cols.control - 8.0 * s,
                                            out.inner.rect.center().y,
                                        );
                                        let prior = slot.get().map_or(false, |p| p.1);
                                        slot.set(Some((at, prior | out.reset)));
                                    }
                                });
                            }
                        });
                });
                None
            });
        };
        for _ in 0..3 {
            run(&mut rig, Vec::new());
        }
        let (dot, _) = found.get().expect("the row ran");
        run(&mut rig, vec![Event::PointerMoved(dot)]);
        run(&mut rig, Vec::new());
        found.set(Some((dot, false)));
        for pressed in [true, false] {
            run(
                &mut rig,
                vec![Event::PointerButton {
                    pos: dot,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert!(
            found.get().unwrap().1,
            "{percent}%: the click on the dot resets"
        );
    }
}

/// Filled circles in `shapes` as `(center, radius, fill)`.
fn circles_in(shapes: &[Shape]) -> Vec<(Pos2, f32, egui::Color32)> {
    fn walk(shape: &Shape, out: &mut Vec<(Pos2, f32, egui::Color32)>) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            Shape::Circle(c) => out.push((c.center, c.radius, c.fill)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|s| walk(s, &mut out));
    out
}

/// The kit changed dot (radius, fill) painted in `rig` at 100% and 150%: the
/// dot SDB already paints for a changed field, which the list's dot must
/// match exactly at each scale.
fn changed_dot_reference(rig: &mut Rig) -> (f32, egui::Color32) {
    let at = Pos2::new(850.0, 550.0);
    let frame = rig.frame_with(1.0, Vec::new(), move |ui, _| {
        crate::settings::paint_changed_dot(ui, at);
        None
    });
    circles_in(&frame.shapes)
        .into_iter()
        .find(|(c, _, _)| *c == at)
        .map(|(_, r, fill)| (r, fill))
        .expect("the reference changed dot")
}

#[test]
fn an_unsaved_row_in_a_window_gets_the_changed_dot_and_its_hint() {
    for percent in [100_u16, 150] {
        let (radius, fill) = {
            let mut rig = Rig::new(percent);
            changed_dot_reference(&mut rig)
        };
        let mut rig = Rig::new(percent);
        let mut lists = Lists {
            names: vec!["Default".to_owned(), "Interiors".to_owned()],
            view: Some(StyleListMode::List),
            unsaved: Some("Interiors".to_owned()),
            ..Default::default()
        };
        rig.list(1.0, &mut lists, Vec::new());
        let frame = rig.list(1.0, &mut lists, Vec::new());
        let dots = circles_in(&frame.shapes);
        assert_eq!(dots.len(), 1, "{percent}%: one dot: {dots:?}");
        let (center, dot_radius, dot_fill) = dots[0];
        assert_eq!(
            (dot_radius, dot_fill),
            (radius, fill),
            "{percent}%: the list dot matches the changed dot exactly"
        );
        let name = name_starting(&frame.shapes, "Interiors").expect("the name");
        assert!(
            center.x > name.pos.x + name.galley.size().x,
            "{percent}%: the dot sits after the name: {center:?} vs {name:?}"
        );
        assert!(
            (center.y - (name.pos.y + name.galley.size().y / 2.0)).abs() < 3.0,
            "{percent}%: the dot is centred on the name's line: {center:?}"
        );

        // Hovering the dot shows the shared hint: move there once, then let
        // the frames pass (a PointerMoved a frame would restart the hover).
        rig.list(1.0, &mut lists, pointer(center));
        let mut seen = false;
        for _ in 0..80 {
            let frame = rig.list(1.0, &mut lists, Vec::new());
            seen |= text_shapes(&frame.shapes)
                .iter()
                .any(|t| t.galley.text() == crate::style_list::UNSAVED_HINT);
            if seen {
                break;
            }
        }
        assert!(seen, "{percent}%: hovering the dot shows its hint");
    }
}

#[test]
fn a_window_without_an_unsaved_row_has_no_dot() {
    let mut rig = Rig::new(100);
    let mut lists = two_rows();
    rig.list(1.0, &mut lists, Vec::new());
    let frame = rig.list(1.0, &mut lists, Vec::new());
    assert!(
        circles_in(&frame.shapes).is_empty(),
        "additive: no dot when no row asks for it"
    );
    assert!(name_text(&frame.shapes, "Interiors").is_some());
}

#[test]
fn an_unsaved_current_row_keeps_its_dot_clear_of_current() {
    let mut rig = Rig::new(100);
    let mut lists = Lists {
        names: vec!["Default".to_owned(), "Interiors".to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Default".to_owned())),
        unsaved: Some("Default".to_owned()),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let frame = rig.list(1.0, &mut lists, Vec::new());
    let dots = circles_in(&frame.shapes);
    assert_eq!(dots.len(), 1, "the current row's dot: {dots:?}");
    let word = name_text(&frame.shapes, "Current").expect("the word");
    assert!(
        dots[0].0.x + dots[0].1 < word.0.x,
        "the dot ends before Current: {:?} vs {word:?}",
        dots[0].0
    );
    assert!(name_text(&frame.shapes, "Default").is_some());
}

#[test]
fn an_unsaved_row_with_pointer_shows_dot_and_pill_without_overlap() {
    let mut rig = Rig::new(100);
    let mut lists = Lists {
        names: vec!["Default".to_owned(), "Interiors".to_owned()],
        view: Some(StyleListMode::List),
        current: Some(Some("Default".to_owned())),
        unsaved: Some("Interiors".to_owned()),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    // The pointer rests on Interiors for a few frames, so its pill shows.
    let on_row = {
        let frame = rig.list(1.0, &mut lists, Vec::new());
        let name = name_starting(&frame.shapes, "Interiors").expect("the name");
        Pos2::new(name.pos.x + 4.0, name.pos.y + name.galley.size().y / 2.0)
    };
    let mut frame = rig.list(1.0, &mut lists, pointer(on_row));
    for _ in 0..3 {
        frame = rig.list(1.0, &mut lists, pointer(on_row));
    }
    let dots = circles_in(&frame.shapes);
    assert_eq!(dots.len(), 1, "the unsaved row's dot: {dots:?}");
    let pill = name_starting(&frame.shapes, "Set Current").expect("the pill shows");
    assert!(
        dots[0].0.x + dots[0].1 < pill.pos.x,
        "the dot ends before the pill: {:?} vs {pill:?}",
        dots[0].0
    );
}

#[test]
fn an_unsaved_tile_in_a_window_gets_the_dot() {
    let mut rig = Rig::new(100);
    let mut lists = Lists {
        names: vec!["Default".to_owned(), "Interiors".to_owned()],
        view: Some(StyleListMode::Thumbnails),
        unsaved: Some("Interiors".to_owned()),
        ..Default::default()
    };
    rig.list(1.0, &mut lists, Vec::new());
    let frame = rig.list(1.0, &mut lists, Vec::new());
    let dots = circles_in(&frame.shapes);
    assert_eq!(dots.len(), 1, "the unsaved tile's dot: {dots:?}");
    let name = name_starting(&frame.shapes, "Interiors").expect("the tile name");
    assert!(
        dots[0].0.x > name.pos.x + name.galley.size().x,
        "after the tile's name: {:?} vs {name:?}",
        dots[0].0
    );
}
