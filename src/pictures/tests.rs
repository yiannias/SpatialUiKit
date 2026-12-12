//! Offscreen pictures of the one-look parts (Chris, 2026-12-12), in Graphite,
//! Dark and Light at 100% and 125% pixels per point, and at 150% text. No window opens: the ignored test writes
//! the triangles and the font atlas, and `docs/render/one-look-pictures.py`
//! draws them. Run:
//!
//! ```text
//! PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_one_look_pictures -- --ignored
//! ```

use crate::manager_window::{self, BodyState, Footer, ListColumn, ManagerWindow};
use crate::sketch::StyleListMode;
use crate::theme::ThemePalette;
use egui::epaint::{ColorImage, ImageData, Primitive};
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Ui, Vec2};
use std::fmt::Write as _;

/// What the scenes edit.
struct Values {
    number: f64,
    slider: f64,
    paper: bool,
    icons: StyleListMode,
    query: String,
    drop: usize,
    ends: [usize; 2],
    direction: usize,
    position: usize,
    left_size: f64,
    right_size: f64,
    tick_weight: f64,
    tick_on: bool,
    text_height: f64,
    text_gap: f64,
    border_width: f64,
    corner: f64,
    shadow: f64,
    /// Where the pointer rests (over a row), so its Set Current pill shows.
    hover: Option<Pos2>,
}

fn label(ui: &mut Ui, text: &str) {
    let size = Vec2::new(110.0, 22.0);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_width(size.x);
        ui.label(text);
    });
}

fn dropdown(ui: &mut Ui, id: &str, chosen: &mut usize) {
    const ITEMS: [&str; 3] = ["Diagonal Tick", "Closed Arrow", "Dot"];
    let _ = crate::dropdown::Dropdown::new(id)
        .width(ui.available_width().min(150.0))
        .show_value(ui, chosen, 0..ITEMS.len(), |i| ITEMS[*i].to_owned());
}

/// Step 1: the parts of the reference sheet (docs/design/2026-12-12_one-look-parts.png),
/// in its three rows: the row controls, the row buttons and swatches, and the footer.
fn controls(ui: &mut Ui, v: &mut Values) {
    ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            crate::row_button::row_button(ui, "Button");
            dropdown(ui, "ends", &mut v.drop);
            crate::value_field::NumberField::new(&mut v.number, 0.0..=10.0)
                .decimals(3)
                .suffix(" mm")
                .show(ui);
            let options = [(true, "On paper"), (false, "On screen")];
            crate::choice_toggle::choice_toggle(ui, &mut v.paper, &options);
            let (mut on, mut off) = (true, false);
            crate::off_on_switch::switch(ui, &mut on, "On");
            crate::off_on_switch::switch(ui, &mut off, "Off");
            ui.allocate_ui(Vec2::new(150.0, 22.0), |ui| {
                crate::slider::round_slider(ui, &mut v.slider, 0.0..=100.0, None);
            });
            crate::swatch::color_swatch(ui, Color32::from_rgb(255, 176, 80));
        });
        ui.horizontal(|ui| {
            for name in ["New", "Copy", "Delete"] {
                crate::row_button::row_button(ui, name);
            }
            crate::style_list::view_mode_switch_in_row(
                ui,
                Id::unique("one_look_view"),
                &mut v.icons,
            );
            for color in [
                Color32::WHITE,
                Color32::BLACK,
                Color32::from_rgb(40, 110, 200),
            ] {
                crate::swatch::color_swatch(ui, color);
            }
        });
        crate::style_list::close_button(ui);
    });
}

/// Step 2: a list's groups: nested, a group of one, and a closed one.
fn groups(ui: &mut Ui, v: &mut Values) {
    use crate::folding_group::{folding_group, FoldingGroup, TitleStyle};
    ui.spacing_mut().item_spacing.y = 6.0;
    folding_group(ui, Id::unique("w"), "Walls", Some("5"), true, |rows, ui| {
        rows.row(ui, |ui| ui.label("Exterior"));
        rows.row(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(90.0, 32.0), egui::Sense::hover());
            let well = Rect::from_center_size(area.center(), Vec2::new(60.0, 24.0));
            let ink = ui.visuals().weak_text_color();
            ui.painter()
                .rect_stroke(well, 4.0, (1.0, ink), egui::StrokeKind::Inside);
            let mid = well.center().y;
            ui.painter().line_segment(
                [
                    Pos2::new(well.left() + 6.0, mid),
                    Pos2::new(well.right() - 6.0, mid),
                ],
                (1.0, ink),
            );
        });
        rows.row_with_note(
            ui,
            |ui| {
                label(ui, "Weight");
                crate::value_field::NumberField::new(&mut v.number, 0.0..=10.0)
                    .decimals(2)
                    .width(90.0)
                    .id(Id::unique("picture_weight"))
                    .show(ui);
            },
            "Heavier lines print darker.",
        );
        rows.group(ui, Id::unique("i"), "Interior", true, |rows, ui| {
            for name in ["Fire Rated", "Glazed"] {
                rows.row(ui, |ui| ui.label(name));
            }
        });
    });
    folding_group(ui, Id::unique("d"), "Doors", None, true, |rows, ui| {
        rows.row(ui, |ui| ui.label("Only one, so no branch"));
    });
    folding_group(ui, Id::unique("f"), "Furniture", None, false, |_, _| {});
    for (title, style) in [
        ("Quiet Group", TitleStyle::Quiet),
        ("Plain Group", TitleStyle::Plain),
    ] {
        FoldingGroup::new(Id::unique(title), title)
            .style(style)
            .default_open(true)
            .show(ui, |rows, ui| {
                rows.row(ui, |ui| ui.label("First row"));
                rows.row(ui, |ui| ui.label("Second row"));
            });
    }
}

/// A label `width` at 100%, scaled with the text.
fn field_label(ui: &mut Ui, text: &str, width: f32) {
    let s = crate::theme::current_text_scale(ui);
    let size = Vec2::new(width * s, 22.0 * s);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_width(size.x);
        ui.label(text);
    });
}

/// A quiet word, such as "x text" after a field.
fn quiet(ui: &mut Ui, text: &str) {
    let ink = manager_window::muted_ink(ui);
    ui.label(egui::RichText::new(text).color(ink));
}

/// A dropdown of `items` that takes the room left to the column's right edge.
fn fill_dropdown(ui: &mut Ui, id: &str, chosen: &mut usize, items: &'static [&'static str]) {
    let room = (ui.max_rect().right() - ui.cursor().left()).max(0.0);
    let _ = crate::dropdown::Dropdown::new(id).width(room).show_value(
        ui,
        chosen,
        0..items.len(),
        |i| items[*i].to_owned(),
    );
}

const END_STYLES: &[&str] = &["Diagonal Tick", "Closed Arrow", "Dot"];
const DIRECTIONS: &[&str] = &["Aligned", "Horizontal", "Vertical"];
const POSITIONS: &[&str] = &["Above Line", "In Line", "Below Line"];

/// The Ticks and Arrows group: ends, sizes, and the tick line weight.
fn ticks_group(rows: &mut crate::folding_group::GroupRows, ui: &mut Ui, v: &mut Values, s: f32) {
    rows.row(ui, |ui| {
        field_label(ui, "Left end", 104.0);
        fill_dropdown(ui, "dim_left_end", &mut v.ends[0], END_STYLES);
    });
    rows.row(ui, |ui| {
        field_label(ui, "Right end", 104.0);
        fill_dropdown(ui, "dim_right_end", &mut v.ends[1], END_STYLES);
    });
    rows.row(ui, |ui| {
        field_label(ui, "Left size", 104.0);
        crate::value_field::NumberField::new(&mut v.left_size, 0.0..=10.0)
            .decimals(3)
            .width(72.0 * s)
            .id(Id::unique("dim_left_size"))
            .show(ui);
        quiet(ui, "x text");
    });
    rows.row(ui, |ui| {
        field_label(ui, "Right size", 104.0);
        crate::value_field::NumberField::new(&mut v.right_size, 0.0..=10.0)
            .decimals(3)
            .width(72.0 * s)
            .id(Id::unique("dim_right_size"))
            .show(ui);
        quiet(ui, "x text");
    });
    rows.row(ui, |ui| {
        field_label(ui, "Tick line weight", 104.0);
        crate::value_field::NumberField::new(&mut v.tick_weight, 0.0..=10.0)
            .decimals(0)
            .suffix(" mm")
            .width(72.0 * s)
            .id(Id::unique("dim_tick_weight"))
            .show(ui);
        crate::off_on_switch::switch(ui, &mut v.tick_on, "");
    });
}

/// The Text group: basis, height, gap, direction and position.
fn text_group(rows: &mut crate::folding_group::GroupRows, ui: &mut Ui, v: &mut Values, s: f32) {
    rows.row(ui, |ui| {
        field_label(ui, "Size basis", 74.0);
        let options = [(true, "Paper"), (false, "Drawing")];
        crate::choice_toggle::choice_toggle(ui, &mut v.paper, &options);
    });
    rows.row(ui, |ui| {
        field_label(ui, "Text height", 74.0);
        crate::value_field::NumberField::new(&mut v.text_height, 0.0..=20.0)
            .decimals(3)
            .suffix(" mm")
            .width(72.0 * s)
            .id(Id::unique("dim_text_height"))
            .show(ui);
    });
    rows.row(ui, |ui| {
        field_label(ui, "Text gap", 74.0);
        crate::value_field::NumberField::new(&mut v.text_gap, 0.0..=10.0)
            .decimals(3)
            .width(72.0 * s)
            .id(Id::unique("dim_text_gap"))
            .show(ui);
        quiet(ui, "x text");
    });
    rows.row(ui, |ui| {
        field_label(ui, "Direction", 74.0);
        fill_dropdown(ui, "dim_direction", &mut v.direction, DIRECTIONS);
    });
    rows.row(ui, |ui| {
        field_label(ui, "Position", 74.0);
        fill_dropdown(ui, "dim_position", &mut v.position, POSITIONS);
    });
}

/// A dimension line between two extension lines, with ticks and its text.
fn dimension_drawing(ui: &Ui, room: Rect, s: f32) {
    let p = ui.painter();
    let ink = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.0, ink);
    let x0 = room.left() + room.width() * 0.2;
    let x1 = room.right() - room.width() * 0.2;
    let y_dim = room.top() + 40.0 * s;
    let y_low = room.bottom() - 12.0 * s;
    for x in [x0, x1] {
        p.line_segment(
            [Pos2::new(x, y_dim - 10.0 * s), Pos2::new(x, y_low)],
            stroke,
        );
        // A 45 degree tick across the dimension line.
        p.line_segment(
            [
                Pos2::new(x - 5.0 * s, y_dim + 5.0 * s),
                Pos2::new(x + 5.0 * s, y_dim - 5.0 * s),
            ],
            egui::Stroke::new(1.5, ink),
        );
    }
    p.line_segment([Pos2::new(x0, y_dim), Pos2::new(x1, y_dim)], stroke);
    p.text(
        Pos2::new(room.center().x, y_dim - 6.0 * s),
        Align2::CENTER_BOTTOM,
        "100.000 mm",
        FontId::proportional(13.7 * s),
        ink,
    );
    let base = room.bottom() - 4.0 * s;
    p.line_segment(
        [
            Pos2::new(room.left() + 6.0 * s, base),
            Pos2::new(room.right() - 6.0 * s, base),
        ],
        stroke,
    );
}

/// A short leader to a note: a slanted line, a shelf, and its text.
fn leader_drawing(ui: &Ui, room: Rect, s: f32) {
    let p = ui.painter();
    let ink = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.0, ink);
    let base = room.bottom() - 4.0 * s;
    let top = Pos2::new(room.left() + room.width() * 0.2, room.top() + 14.0 * s);
    let foot = Pos2::new(top.x + 13.0 * s, base);
    p.line_segment([top, foot], stroke);
    p.line_segment([top, Pos2::new(top.x + 18.0 * s, top.y)], stroke);
    let font = FontId::proportional(13.7 * s);
    // One line when it fits the room to the right of the shelf, else two.
    let one = ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap("100.000 mm".to_owned(), font.clone(), ink)
            .size()
            .x
    });
    let at = Pos2::new(top.x + 22.0 * s, top.y);
    if at.x + one <= room.right() {
        p.text(at, Align2::LEFT_CENTER, "100.000 mm", font, ink);
    } else {
        p.text(at, Align2::LEFT_BOTTOM, "100.000", font.clone(), ink);
        p.text(at, Align2::LEFT_TOP, "mm", font, ink);
    }
    p.line_segment(
        [
            Pos2::new(room.left() + 6.0 * s, base),
            Pos2::new(foot.x + 14.0 * s, base),
        ],
        stroke,
    );
}

/// The Dimension Styles window: the list with its Interiors row hovered, the
/// Default style's previews, and the two folding columns.
fn dimension(ui: &mut Ui, v: &mut Values) {
    let window = ManagerWindow::new(Id::unique("dim_window"), 1.0).footer(Footer::default());
    window.show(ui, |ui, body| {
        let s = body.scale();
        let column = ListColumn {
            heading: "Dimension Styles",
            search: None,
            view: Some(&mut v.icons),
            button_rows: 1,
        };
        let mut interiors = None;
        body.list(
            ui,
            column,
            |ui| {
                manager_window::list_row_current(ui, "Default", true, true);
                let (row, _) = manager_window::list_row_current(ui, "Interiors", false, false);
                interiors = Some(row.rect);
                manager_window::list_row_current(ui, "Site Plan", false, false);
            },
            |ui| {
                for name in ["New", "Copy", "Delete"] {
                    crate::row_button::row_button(ui, name);
                }
            },
        );
        v.hover = interiors.map(|r| r.center());
        body.name(ui, "Default");
        let rooms = body.previews(ui, 110.0, &[("Dimension", 1.9), ("Moved text", 1.0)]);
        dimension_drawing(ui, rooms[0], s);
        leader_drawing(ui, rooms[1], s);
        body.side(ui, |ui| {
            // A 22 control and 8 between rows: the sheet's 30 point settings row.
            ui.spacing_mut().item_spacing.y = 8.0 * s;
            let narrow = ui.available_width() < 480.0 * s;
            let gap = 14.0 * s;
            if narrow {
                ui.vertical(|ui| {
                    folding_column(ui, "Ticks and Arrows", |rows, ui| {
                        ticks_group(rows, ui, v, s)
                    });
                    ui.add_space(gap);
                    folding_column(ui, "Text", |rows, ui| text_group(rows, ui, v, s));
                });
            } else {
                // Two columns, each half the room less the gap, placed by their
                // rectangles: nothing wider than its half can push the other out.
                let avail = ui.available_width();
                let half = ((avail - gap) / 2.0).max(0.0);
                let cursor = ui.cursor();
                let size = Vec2::new(half, 2000.0 * s);
                let left = Rect::from_min_size(cursor.min, size);
                let right =
                    Rect::from_min_size(Pos2::new(cursor.left() + half + gap, cursor.top()), size);
                let a = ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
                    folding_column(ui, "Ticks and Arrows", |rows, ui| {
                        ticks_group(rows, ui, v, s)
                    });
                });
                let b = ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                    folding_column(ui, "Text", |rows, ui| text_group(rows, ui, v, s));
                });
                let height = a.response.rect.height().max(b.response.rect.height());
                ui.allocate_space(Vec2::new(avail, height));
            }
        });
        BodyState::default()
    });
}

/// One open folding group in a column, with its rows.
fn folding_column(
    ui: &mut Ui,
    title: &str,
    rows: impl FnOnce(&mut crate::folding_group::GroupRows, &mut Ui),
) {
    crate::folding_group::folding_group(ui, Id::unique(title), title, None, true, rows);
}

/// The swatch colours of the built-in themes, as the reference sheet shows them:
/// each theme's window and its accent.
const THEME_SWATCHES: [(&str, Color32, Color32); 9] = [
    (
        "Dark",
        Color32::from_rgb(34, 34, 38),
        Color32::from_rgb(255, 176, 80),
    ),
    (
        "Light",
        Color32::from_rgb(250, 250, 250),
        Color32::from_rgb(40, 110, 200),
    ),
    (
        "Graphite",
        Color32::from_rgb(52, 54, 58),
        Color32::from_rgb(255, 176, 80),
    ),
    (
        "Slate",
        Color32::from_rgb(40, 48, 62),
        Color32::from_rgb(100, 170, 210),
    ),
    (
        "Sandstone",
        Color32::from_rgb(56, 50, 44),
        Color32::from_rgb(200, 160, 110),
    ),
    (
        "High Contrast",
        Color32::from_rgb(40, 40, 40),
        Color32::from_rgb(255, 255, 255),
    ),
    (
        "Neutral White",
        Color32::from_rgb(255, 255, 255),
        Color32::from_rgb(40, 100, 210),
    ),
    (
        "Parchment",
        Color32::from_rgb(246, 240, 226),
        Color32::from_rgb(160, 140, 90),
    ),
    (
        "Light Grey",
        Color32::from_rgb(232, 232, 234),
        Color32::from_rgb(110, 120, 135),
    ),
];

/// The Themes window: the built-in list, the preview, and the settings search.
fn themes(ui: &mut Ui, v: &mut Values) {
    let window = ManagerWindow::new(Id::unique("themes_window"), 1.0).footer(Footer {
        message: "0 changes in Dark",
        primary: Some("Use Theme"),
        ..Default::default()
    });
    window.show(ui, |ui, body| {
        let s = body.scale();
        let column = ListColumn {
            heading: "Themes",
            search: None,
            view: None,
            button_rows: 1,
        };
        body.list(
            ui,
            column,
            |ui| {
                manager_window::list_heading(ui, "Built in");
                for (i, (name, window_fill, accent)) in THEME_SWATCHES.iter().enumerate() {
                    let picked = i == 0;
                    let line = crate::sketch::control_line(ui);
                    manager_window::list_row_with(ui, name, "", picked, 44.0, |p, lead| {
                        let y = lead.center().y;
                        for (k, fill) in [*window_fill, *accent].into_iter().enumerate() {
                            let x = lead.left() + 8.0 * s + k as f32 * 18.0 * s;
                            let r = Rect::from_center_size(
                                Pos2::new(x + 7.0 * s, y),
                                Vec2::new(14.0 * s, 12.0 * s),
                            );
                            p.rect_filled(r, 2.0 * s, fill);
                            p.rect_stroke(r, 2.0 * s, (1.0, line), egui::StrokeKind::Inside);
                        }
                    });
                }
                manager_window::list_heading(ui, "Yours");
                let ink = manager_window::muted_ink(ui);
                ui.label(egui::RichText::new("No themes yet").color(ink));
            },
            |ui| {
                for name in ["Import...", "Duplicate"] {
                    crate::row_button::row_button(ui, name);
                }
            },
        );
        let room = body.aside(ui, "Preview", 400.0);
        let well = Color32::from_rgb(20, 20, 22);
        ui.painter().rect_filled(room, 6.0 * s, well);
        ui.painter().line_segment(
            [
                room.left_bottom() + Vec2::new(20.0, -20.0) * s,
                room.right_top() + Vec2::new(-20.0, 20.0) * s,
            ],
            egui::Stroke::new(1.0, Color32::from_rgb(230, 230, 230)),
        );
        body.name(ui, "Dark");
        body.side_with_search(ui, &mut v.query, "Search colors and sizes", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0 * s;
            folding_column(ui, "Panels and Cards", |rows, ui| {
                rows.row(ui, |ui| {
                    field_label(ui, "Background", 110.0);
                    crate::swatch::color_swatch(ui, Color32::from_rgb(30, 30, 34));
                });
                rows.row(ui, |ui| {
                    field_label(ui, "Border", 110.0);
                    crate::swatch::color_swatch(ui, Color32::from_rgb(70, 70, 76));
                });
                rows.row(ui, |ui| {
                    field_label(ui, "Border width", 110.0);
                    crate::value_field::NumberField::new(&mut v.border_width, 0.0..=10.0)
                        .decimals(0)
                        .suffix(" px")
                        .width(72.0 * s)
                        .id(Id::unique("theme_border_width"))
                        .show(ui);
                });
            });
            ui.add_space(14.0 * s);
            folding_column(ui, "Controls", |rows, ui| {
                for name in [
                    "Accent",
                    "Field background",
                    "Field text",
                    "Key background",
                    "Key text",
                    "Key border",
                ] {
                    rows.row(ui, |ui| {
                        field_label(ui, name, 110.0);
                        crate::swatch::color_swatch(ui, Color32::from_rgb(90, 90, 96));
                    });
                }
            });
            ui.add_space(14.0 * s);
            folding_column(ui, "Windows", |rows, ui| {
                rows.row(ui, |ui| {
                    field_label(ui, "Background", 110.0);
                    crate::swatch::color_swatch(ui, Color32::from_rgb(30, 30, 34));
                });
                rows.row(ui, |ui| {
                    field_label(ui, "Corner radius", 110.0);
                    crate::value_field::NumberField::new(&mut v.corner, 0.0..=40.0)
                        .decimals(0)
                        .suffix(" px")
                        .width(72.0 * s)
                        .id(Id::unique("theme_corner"))
                        .show(ui);
                });
                rows.row(ui, |ui| {
                    field_label(ui, "Shadow blur", 110.0);
                    crate::value_field::NumberField::new(&mut v.shadow, 0.0..=40.0)
                        .decimals(0)
                        .suffix(" px")
                        .width(72.0 * s)
                        .id(Id::unique("theme_shadow"))
                        .show(ui);
                });
            });
        });
        BodyState {
            ready: true,
            ..Default::default()
        }
    });
}

/// Step 4: the sliding choice at each level, and the slider.
fn sliding(ui: &mut Ui, v: &mut Values) {
    ui.spacing_mut().item_spacing.y = 10.0;
    for level in 0..3 {
        let mut level = level;
        let id = Id::unique(("level", level));
        let words = ["Simple", "Advanced", "Developer"];
        crate::slide_choice::slide_choice(ui, id, &mut level, &words);
    }
    for (index, share) in [0.0, 40.0, 100.0].into_iter().enumerate() {
        ui.push_id(index, |ui| {
            let mut value = share;
            crate::slider::round_slider(ui, &mut value, 0.0..=100.0, None);
        });
    }
    crate::number_slider::NumberSlider::new(&mut v.slider, 0.0..=100.0).show(ui);
}

type Scene = (&'static str, Vec2, fn(&mut Ui, &mut Values));

const SCENES: [Scene; 6] = [
    ("1-frames", Vec2::new(790.0, 150.0), controls),
    ("2-groups", Vec2::new(340.0, 640.0), groups),
    ("3-dimension-styles", Vec2::new(860.0, 620.0), dimension),
    ("3-themes", Vec2::new(1200.0, 760.0), themes),
    ("3-manager-small", Vec2::new(560.0, 420.0), dimension),
    ("4-sliding", Vec2::new(330.0, 210.0), sliding),
];

/// One look: its name in the picture files, its pixels per point, its Text Size
/// percentage, and how much larger its canvas is (the 150% text needs room).
pub(super) struct Look {
    pub(super) name: &'static str,
    pub(super) ppp: f32,
    pub(super) text: u16,
    pub(super) canvas: f32,
}

pub(super) const LOOKS: [Look; 3] = [
    Look {
        name: "100",
        ppp: 1.0,
        text: 100,
        canvas: 1.0,
    },
    Look {
        name: "125",
        ppp: 1.25,
        text: 100,
        canvas: 1.0,
    },
    Look {
        name: "text150",
        ppp: 1.0,
        text: 150,
        canvas: 1.5,
    },
];

pub(super) fn themed(palette: &ThemePalette, look: &Look) -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(look.ppp);
    let colors = palette.interface_colors();
    let accent = Color32::from_rgb(0, 120, 215);
    let visuals = crate::os_style::platform_visuals_with(palette.base, accent, colors.as_ref());
    let mut visuals = visuals;
    // SDB fills its windows with the theme's popup colour (`window_look`).
    if let Some(c) = colors {
        visuals.panel_fill = c.popup_background;
    }
    ctx.set_visuals(visuals);
    crate::interface_tokens::set_interface_colors(&ctx, colors);
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(look.text));
    ctx
}

/// Adds the font atlas pieces in `out` to `atlas`; the whole atlas comes first.
pub(super) fn merge_textures(atlas: &mut Option<ColorImage>, out: &egui::FullOutput) {
    for delta in out
        .textures_delta
        .set
        .iter()
        .flat_map(|(_, deltas)| deltas.iter())
    {
        let ImageData::Color(image) = &delta.image;
        let Some([x, y]) = delta.pos else {
            *atlas = Some((**image).clone());
            continue;
        };
        let full = atlas.as_mut().expect("the whole atlas comes first");
        for row in 0..image.size[1] {
            let from = row * image.size[0];
            let to = (y + row) * full.size[0] + x;
            full.pixels[to..to + image.size[0]]
                .copy_from_slice(&image.pixels[from..from + image.size[0]]);
        }
    }
}

/// Draws `scene` until it settles; returns its shapes and the font atlas.
fn draw(
    ctx: &egui::Context,
    scene: &Scene,
    canvas: f32,
) -> (Vec<egui::epaint::ClippedShape>, ColorImage) {
    let (name, size, add) = scene;
    let size = *size * canvas;
    let mut values = Values {
        number: 2.5,
        slider: 40.0,
        paper: true,
        icons: StyleListMode::List,
        query: String::new(),
        drop: 0,
        ends: [0, 1],
        direction: 0,
        position: 0,
        left_size: 0.4,
        right_size: 0.4,
        tick_weight: 0.0,
        tick_on: false,
        text_height: 2.5,
        text_gap: 0.25,
        border_width: 1.0,
        corner: 12.0,
        shadow: 20.0,
        hover: None,
    };
    let mut atlas: Option<ColorImage> = None;
    let mut shapes = Vec::new();
    for frame in 0..8 {
        // From the fifth frame, the pointer rests where the scene put it last
        // frame (over a row), so the row's pill shows.
        let events = match values.hover {
            Some(at) if frame >= 4 => vec![egui::Event::PointerMoved(at)],
            _ => Vec::new(),
        };
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            let margin = if name.starts_with('3') { 0.0 } else { 16.0 };
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            let inside = egui::UiBuilder::new().max_rect(all.shrink(margin));
            ui.scope_builder(inside, |ui| add(ui, &mut values));
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"))
}

/// The `.tri` text the rasterizer reads: a size line, then one triangle a line.
pub(super) fn triangle_text(
    ctx: &egui::Context,
    shapes: Vec<egui::epaint::ClippedShape>,
    canvas: Vec2,
    ppp: f32,
) -> String {
    let mut text = format!("S {} {} {ppp}\n", canvas.x, canvas.y);
    for part in ctx.tessellate(shapes, ppp) {
        let Primitive::Mesh(mesh) = &part.primitive else {
            continue;
        };
        let c = part.clip_rect;
        for corners in mesh.indices.chunks_exact(3) {
            let _ = write!(text, "T {} {} {} {}", c.min.x, c.min.y, c.max.x, c.max.y);
            for &i in corners {
                let p = mesh.vertices[i as usize];
                let [r, g, b, a] = p.color.to_array();
                let _ = write!(
                    text,
                    " {} {} {} {} {r} {g} {b} {a}",
                    p.pos.x, p.pos.y, p.uv.x, p.uv.y
                );
            }
            text.push('\n');
        }
    }
    text
}

#[test]
#[ignore = "writes picture dumps; set PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_one_look_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("PICTURE_DIR"),
        std::env::var_os("PICTURE_GRAPHITE"),
    ) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("the folder");
    let graphite = std::fs::read_to_string(graphite).expect("the Graphite theme file");
    let graphite: ThemePalette = serde_json::from_str(&graphite).expect("a theme");
    let themes = [
        ("graphite", graphite),
        ("dark", ThemePalette::dark()),
        ("light", ThemePalette::light()),
    ];
    for (theme, palette) in &themes {
        for look in &LOOKS {
            let ppp = look.ppp;
            for scene in &SCENES {
                let ctx = themed(palette, look);
                let (shapes, atlas) = draw(&ctx, scene, look.canvas);
                let stem = format!("{}_{theme}_{}", scene.0, look.name);
                let canvas = scene.1 * look.canvas;
                let text = triangle_text(&ctx, shapes, canvas, ppp);
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}

/// Item D: in one row, a row button, the List / Thumbnails switch, a number
/// field, a dropdown, a word choice and a swatch share one height and centre.
#[test]
fn one_look_row_controls_share_height_and_centre() {
    for percent in [100u16, 150] {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        let mut found: Vec<(&str, Rect)> = Vec::new();
        for _ in 0..2 {
            found.clear();
            let mut icons = StyleListMode::List;
            let mut number = 1.0f64;
            let mut drop = 0usize;
            let mut paper = true;
            let _ = crate::layout_output(ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
                    ui.horizontal(|ui| {
                        let r = ui.scope(|ui| {
                            crate::row_button::row_button(ui, "New");
                        });
                        found.push(("button", r.response.rect));
                        let r = ui.scope(|ui| {
                            crate::style_list::view_mode_switch_in_row(
                                ui,
                                Id::unique("row_switch"),
                                &mut icons,
                            );
                        });
                        found.push(("switch", r.response.rect));
                        let r = ui.scope(|ui| {
                            crate::value_field::NumberField::new(&mut number, 0.0..=10.0)
                                .decimals(3)
                                .suffix(" mm")
                                .show(ui);
                        });
                        found.push(("number", r.response.rect));
                        let r = ui.scope(|ui| dropdown(ui, "row_drop", &mut drop));
                        found.push(("dropdown", r.response.rect));
                        let r = ui.scope(|ui| {
                            let options = [(true, "On paper"), (false, "On screen")];
                            crate::choice_toggle::choice_toggle(ui, &mut paper, &options);
                        });
                        found.push(("word", r.response.rect));
                        let r = ui.scope(|ui| {
                            crate::swatch::color_swatch(ui, Color32::WHITE);
                        });
                        found.push(("swatch", r.response.rect));
                    });
                },
            ));
        }
        let (_, first) = found[0];
        for (name, rect) in &found {
            assert!(
                near_pair(rect.height(), first.height()),
                "{name} at {percent}%: height {} vs {}",
                rect.height(),
                first.height()
            );
            assert!(
                near_pair(rect.center().y, first.center().y),
                "{name} at {percent}%: centre {} vs {}",
                rect.center().y,
                first.center().y
            );
        }
    }
}

fn near_pair(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}
