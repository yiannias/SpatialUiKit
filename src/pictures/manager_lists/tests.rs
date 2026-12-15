//! Offscreen pictures of the manager list (Chris, 2026-12-12): the real
//! [`ManagerWindow`] at 1010 x 712 points, with a Table Styles list in List and
//! Thumbnails views, a rename in each, a 620-wide window with the longest names
//! and button words, and five wide line samples. No window opens: the ignored
//! test writes the triangles and the font atlas, and
//! `docs/render/manager-lists-pictures.py` draws them. Run:
//!
//! ```text
//! PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_manager_list_pictures -- --ignored
//! ```

use crate::manager_window::{
    equal_buttons, BodyState, Footer, ListButton, ListColumn, ManagerWindow,
};
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look, LOOKS};
use crate::sketch::StyleListMode;
use crate::style_list::{ListRow, StyleList};
use crate::theme::ThemePalette;
use egui::epaint::ClippedShape;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Ui, Vec2};

/// The list's key: the rename editor and menu are found by it.
const KEY: &str = "table_styles";
/// The window's size in points, as the target.
const WINDOW: Vec2 = Vec2::new(1010.0, 712.0);
/// The narrow window: 620 wide.
const NARROW: Vec2 = Vec2::new(620.0, 712.0);

/// What the scenes edit: the view, and the side's fields.
struct Values {
    icons: StyleListMode,
    name: String,
    title_height: f64,
    title_align: usize,
    header_height: f64,
    header_align: usize,
}

/// Which scene a [`manage`] call draws.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    List,
    Thumbnails,
    RenameList,
    RenameThumbnails,
    Narrow,
    Samples,
    /// A Dimension Styles list with Set Current on, the pointer on "Interiors".
    CurrentList,
    CurrentThumbnails,
    /// The narrowest list with Set Current on, the pointer on "Benchmark":
    /// the name keeps the whole row until the pill shows.
    CurrentNarrow,
    /// A Table Styles list where Legend has unapplied changes (the shared
    /// unsaved dot after its name); the other rows ask for no dot.
    UnsavedList,
    /// The same, in Thumbnails view.
    UnsavedThumbnails,
}

fn accept(_: &str, _: &str) -> Result<(), String> {
    Ok(())
}

/// A small table in `room`: a title band, a header row and two data rows, in
/// the theme's text colour. Nothing behind it is painted.
fn table(ui: &Ui, room: Rect, s: f32) {
    let p = ui.painter();
    let ink = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.0, ink);
    let area = Rect::from_center_size(
        room.center(),
        Vec2::new(room.width() * 0.8, room.height() * 0.8),
    );
    let font = FontId::proportional((area.height() * 0.16).clamp(6.0, 13.0 * s));
    let band = area.height() * 0.3;
    let row = area.height() * 0.23;
    let split = area.left() + area.width() * 0.2;
    p.rect_stroke(area, 0.0, stroke, egui::StrokeKind::Inside);
    p.line_segment(
        [
            Pos2::new(area.left(), area.top() + band),
            Pos2::new(area.right(), area.top() + band),
        ],
        stroke,
    );
    let header = area.top() + band + row;
    p.line_segment(
        [
            Pos2::new(area.left(), header),
            Pos2::new(area.right(), header),
        ],
        stroke,
    );
    p.line_segment(
        [
            Pos2::new(split, header - row),
            Pos2::new(split, area.bottom()),
        ],
        stroke,
    );
    // A thumbnail is the lines alone: its words would be too small to read.
    if room.width() < 140.0 * s {
        return;
    }
    p.text(
        area.center_top() + Vec2::new(0.0, band / 2.0),
        Align2::CENTER_CENTER,
        "PROJECT NOTES",
        font.clone(),
        ink,
    );
    p.text(
        Pos2::new(area.left() + 6.0 * s, header - row / 2.0),
        Align2::LEFT_CENTER,
        "No.",
        font.clone(),
        ink,
    );
    p.text(
        Pos2::new(split + 6.0 * s, header - row / 2.0),
        Align2::LEFT_CENTER,
        "Note",
        font.clone(),
        ink,
    );
    for (i, note) in [
        "Verify all dimensions in the field.",
        "Patch to match existing.",
    ]
    .iter()
    .enumerate()
    {
        let y = header + row * (i as f32 + 0.5);
        p.text(
            Pos2::new(area.left() + 6.0 * s, y),
            Align2::LEFT_CENTER,
            i + 1,
            font.clone(),
            ink,
        );
        p.text(
            Pos2::new(split + 6.0 * s, y),
            Align2::LEFT_CENTER,
            *note,
            font.clone(),
            ink,
        );
        if i == 0 {
            p.line_segment(
                [
                    Pos2::new(area.left(), header + row),
                    Pos2::new(area.right(), header + row),
                ],
                stroke,
            );
        }
    }
}

/// A dashed line across `room`: dashes of `dash` points with `gap` between, in the theme's text colour.
fn dashed(ui: &Ui, room: Rect, dash: f32, gap: f32) {
    let ink = ui.visuals().text_color();
    let y = room.center().y;
    let mut x = room.left();
    while x < room.right() {
        let end = (x + dash).min(room.right());
        ui.painter().line_segment(
            [Pos2::new(x, y), Pos2::new(end, y)],
            egui::Stroke::new(1.5, ink),
        );
        x += dash + gap;
    }
}

/// The List / Thumbnails window: the real [`ManagerWindow`], the list and its
/// buttons, the preview, and the side. `pick` chooses the scene's list.
fn manage(ui: &mut Ui, v: &mut Values, pick: Pick) {
    v.icons = match pick {
        Pick::Thumbnails
        | Pick::RenameThumbnails
        | Pick::CurrentThumbnails
        | Pick::UnsavedThumbnails => StyleListMode::Thumbnails,
        _ => StyleListMode::List,
    };
    let window =
        ManagerWindow::new(Id::unique("manager_lists_window"), 1.0).footer(Footer::default());
    window.show(ui, |ui, body| {
        let s = body.scale();
        let long = "A Very Long Table Style Name For Testing";
        let rename = matches!(pick, Pick::RenameList | Pick::RenameThumbnails);
        if rename && !crate::style_list::rename_is_open(ui.ctx(), KEY) {
            crate::style_list::start_rename(ui.ctx(), KEY, "Legend");
        }
        let tile = move |ui: &Ui, r: Rect| table(ui, r, s);
        let rows = match pick {
            Pick::Narrow => vec![
                ListRow::style("Project Notes").with_thumbnail(tile),
                ListRow::style("Legend").with_thumbnail(tile),
                ListRow::style("Revision").with_thumbnail(tile),
                ListRow::style(long).with_thumbnail(tile),
                ListRow::style("Built In")
                    .italic(true)
                    .locked()
                    .with_thumbnail(tile),
            ],
            Pick::Samples => [
                "Fine Dashed",
                "Medium Dashed",
                "Coarse Dashed",
                "Long Dashed",
                "Short Dashed",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let dash = [4.0, 10.0, 18.0, 30.0, 2.0][i] * s;
                let gap = [3.0, 6.0, 8.0, 10.0, 4.0][i] * s;
                ListRow::style(name)
                    .with_thumbnail(move |ui: &Ui, r: Rect| dashed(ui, r, dash, gap))
            })
            .collect(),
            Pick::CurrentNarrow => [
                "Default",
                "Benchmark",
                "Survey Point",
                "A Very Long Dimension Style Name For Testing",
            ]
            .into_iter()
            .map(|name| ListRow::style(name).with_thumbnail(tile))
            .collect(),
            Pick::CurrentList | Pick::CurrentThumbnails => [
                "Default",
                "Interiors",
                "Site Plan",
                "A Very Long Dimension Style Name For Testing",
            ]
            .into_iter()
            .map(|name| ListRow::style(name).with_thumbnail(tile))
            .collect(),
            _ => ["Project Notes", "Legend", "Revision"]
                .into_iter()
                .map(|name| {
                    ListRow::style(name)
                        .unsaved(
                            matches!(pick, Pick::UnsavedList | Pick::UnsavedThumbnails)
                                && name == "Legend",
                        )
                        .with_thumbnail(tile)
                })
                .collect(),
        };
        let accept_all: &dyn Fn(&str, &str) -> Result<(), String> = &accept;
        let list = if pick == Pick::Samples {
            StyleList::new(KEY, accept_all).wide_samples()
        } else {
            StyleList::new(KEY, accept_all)
        };
        let current = matches!(
            pick,
            Pick::CurrentList | Pick::CurrentThumbnails | Pick::CurrentNarrow
        );
        let list = if current {
            list.current_style(Some("Default"))
        } else {
            list
        };
        let column = ListColumn {
            heading: if current {
                "Dimension Styles"
            } else {
                "Table Styles"
            },
            search: None,
            view: Some(&mut v.icons),
            button_rows: 1,
        };
        let _ = body.style_list(ui, column, list, rows, Some(0), |ui| {
            if pick == Pick::Narrow {
                equal_buttons(
                    ui,
                    &[
                        ListButton::new("New Style"),
                        ListButton::new("Duplicate"),
                        ListButton::new("Delete"),
                    ],
                );
            } else {
                equal_buttons(
                    ui,
                    &[
                        ListButton::new("New"),
                        ListButton::new("Copy"),
                        ListButton::new("Delete").enabled(false),
                    ],
                );
            }
        });
        body.name(ui, "Project Notes");
        let room = body.preview(ui, 130.0);
        table(ui, room, s);
        body.side(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0 * s;
            ui.horizontal(|ui| {
                field_label(ui, "Name", 110.0);
                ui.add(egui::TextEdit::singleline(&mut v.name).desired_width(260.0 * s));
            });
            let options = [(0, "Left"), (1, "Center"), (2, "Right")];
            crate::folding_group::folding_group(
                ui,
                Id::unique("ml_title"),
                "Title",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| {
                        field_label(ui, "Text height", 110.0);
                        crate::value_field::NumberField::new(&mut v.title_height, 0.0..=20.0)
                            .decimals(3)
                            .suffix(" mm")
                            .width(72.0 * s)
                            .id(Id::unique("ml_title_height"))
                            .show(ui);
                    });
                    rows.row(ui, |ui| {
                        field_label(ui, "Alignment", 110.0);
                        crate::choice_toggle::choice_toggle(ui, &mut v.title_align, &options);
                    });
                    rows.row(ui, |ui| {
                        field_label(ui, "Fill", 110.0);
                        crate::swatch::color_swatch(ui, Color32::from_rgb(90, 90, 96));
                    });
                },
            );
            crate::folding_group::folding_group(
                ui,
                Id::unique("ml_header"),
                "Header",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| {
                        field_label(ui, "Text height", 110.0);
                        crate::value_field::NumberField::new(&mut v.header_height, 0.0..=20.0)
                            .decimals(3)
                            .suffix(" mm")
                            .width(72.0 * s)
                            .id(Id::unique("ml_header_height"))
                            .show(ui);
                    });
                    rows.row(ui, |ui| {
                        field_label(ui, "Alignment", 110.0);
                        crate::choice_toggle::choice_toggle(ui, &mut v.header_align, &options);
                    });
                    rows.row(ui, |ui| {
                        field_label(ui, "Fill", 110.0);
                        crate::swatch::color_swatch(ui, Color32::from_rgb(90, 90, 96));
                    });
                },
            );
        });
        // Nothing edited, so Apply stays off, as in the target.
        BodyState::default()
    });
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

fn list_view(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::List);
}
fn thumbnails_view(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::Thumbnails);
}
fn rename_list(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::RenameList);
}
fn rename_thumbnails(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::RenameThumbnails);
}
fn narrow(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::Narrow);
}
fn samples(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::Samples);
}

fn current_list(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::CurrentList);
}
fn current_narrow(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::CurrentNarrow);
}
fn current_thumbnails(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::CurrentThumbnails);
}
fn unsaved_list(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::UnsavedList);
}
fn unsaved_thumbnails(ui: &mut Ui, v: &mut Values) {
    manage(ui, v, Pick::UnsavedThumbnails);
}

/// A scene: its name, its size, what draws it, and the row whose name the
/// pointer rests on for the last frames (a pill shows there).
type Scene = (
    &'static str,
    Vec2,
    fn(&mut Ui, &mut Values),
    Option<&'static str>,
);

const SCENES: [Scene; 11] = [
    ("1-list", WINDOW, list_view, None),
    ("2-thumbnails", WINDOW, thumbnails_view, None),
    ("3-rename-list", WINDOW, rename_list, None),
    ("4-rename-thumbnails", WINDOW, rename_thumbnails, None),
    ("5-narrow", NARROW, narrow, None),
    ("6-wide-samples", WINDOW, samples, None),
    ("7-current-list", WINDOW, current_list, Some("Interiors")),
    (
        "8-current-thumbnails",
        WINDOW,
        current_thumbnails,
        Some("Interiors"),
    ),
    (
        "9-current-narrow",
        NARROW,
        current_narrow,
        Some("Benchmark"),
    ),
    ("10-unsaved-list", WINDOW, unsaved_list, None),
    ("11-unsaved-thumbnails", WINDOW, unsaved_thumbnails, None),
];

/// Where a text shape inside `shape` that reads `name` is drawn.
fn text_at(shape: &egui::Shape, name: &str) -> Option<Pos2> {
    match shape {
        egui::Shape::Text(t) if t.galley.text() == name => Some(t.pos + t.galley.size() / 2.0),
        egui::Shape::Vec(all) => all.iter().find_map(|s| text_at(s, name)),
        _ => None,
    }
}

/// Draws `scene` until it settles; returns its shapes and the font atlas.
fn draw(
    ctx: &egui::Context,
    scene: &Scene,
    canvas: f32,
) -> (Vec<ClippedShape>, egui::epaint::ColorImage) {
    let (_, size, add, hover) = scene;
    let size = *size * canvas;
    let mut values = Values {
        icons: StyleListMode::List,
        name: "Project Notes".to_owned(),
        title_height: 3.175,
        title_align: 1,
        header_height: 2.117,
        header_align: 0,
    };
    let mut atlas: Option<egui::epaint::ColorImage> = None;
    let mut shapes = Vec::new();
    let mut pointer: Option<Pos2> = None;
    for frame in 0..10 {
        if let (Some(name), 6) = (hover, frame) {
            pointer = shapes.iter().find_map(|clipped: &ClippedShape| {
                text_at(&clipped.shape, name).map(|at| {
                    // On the name's row, or over its tile.
                    let above = if scene.0.contains("thumbnails") {
                        40.0
                    } else {
                        0.0
                    };
                    at + Vec2::new(8.0, -above)
                })
            });
        }
        let events = pointer.map(egui::Event::PointerMoved).into_iter().collect();
        let input = egui::RawInput {
            events,
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            ui.scope_builder(egui::UiBuilder::new().max_rect(all), |ui| {
                add(ui, &mut values)
            });
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"))
}

/// Every scene draws in every look of the three themes without a panic.
#[test]
fn every_manager_list_scene_draws() {
    let palette = ThemePalette::light();
    let look: &Look = &LOOKS[0];
    for scene in &SCENES {
        let ctx = themed(&palette, look);
        let (shapes, _) = draw(&ctx, scene, look.canvas);
        assert!(!shapes.is_empty(), "{} paints something", scene.0);
    }
}

#[test]
#[ignore = "writes picture dumps; set PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_manager_list_pictures() {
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
            for scene in &SCENES {
                let ctx = themed(palette, look);
                let (shapes, atlas) = draw(&ctx, scene, look.canvas);
                let stem = format!("{}_{theme}_{}", scene.0, look.name);
                let canvas = scene.1 * look.canvas;
                let text = triangle_text(&ctx, shapes, canvas, look.ppp);
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}
