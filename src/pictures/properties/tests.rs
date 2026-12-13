//! Offscreen pictures of the Properties panel parts (Chris, 2026-12-12):
//! step 1 (rows, marks, nested branches, headings) and step 2 (the two-by-two
//! block) together, in a card 300 and 360 wide, at 100% and 125% panel zoom
//! (the Text Size scale, as Ctrl+wheel gives), 1.25 pixels per point like the
//! study's own pictures. No window opens: the ignored test writes the
//! triangles and the font atlas, and `docs/render/properties-pictures.py`
//! draws them. Run:
//!
//! ```text
//! PROPERTIES_PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_properties_pictures -- --ignored
//! ```

use crate::dropdown::{ControlSample, Dropdown};
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look};
use crate::property_rows::{
    nested_rows, property_heading, property_tiles, PropertyMark, PropertyRow, PropertyTile,
};
use crate::theme::ThemePalette;
use crate::value_field::{NumberField, ValueField};
use egui::epaint::ClippedShape;
use egui::{Align, Color32, Id, Pos2, Rect, Shape, Stroke, Ui, UiBuilder, Vec2};

/// The panel zoom looks: 100% and 125% panel zoom (the window's own Ctrl +/-
/// zoom, which scales the 22 point controls with the text), both at 1.25
/// pixels per point. `text` stays 100: Text Size is not what is zoomed.
const LOOKS: [Look; 2] = [
    Look {
        name: "100",
        ppp: 1.25,
        text: 100,
        canvas: 1.0,
    },
    Look {
        name: "125",
        ppp: 1.25,
        text: 100,
        canvas: 1.0,
    },
];

/// What a card is: where its contents start, in from the card's edges.
const SIDE: f32 = 16.0;
const TOP: f32 = 12.0;
/// The contents are the card's width less 46 (16 each side, 14 for the bar).
const CONTENTS_LESS: f32 = 46.0;

/// Which scene a card draws.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// A line: Category, then Appearance as two by two. Lineweight is set.
    Line,
    /// A dimension: Appearance, then the rows, Units set to Custom with its
    /// four nested rows.
    Dimension,
}

/// What the cards edit, and where they ended.
#[derive(Default)]
struct Values {
    text: String,
    rotation: f64,
    precision: f64,
    increment: f64,
    bottom: f32,
}

/// A scene: its name, its card width, what it draws, and the text whose row
/// the pointer rests on (the dot there becomes the arrow).
type Scene = (&'static str, f32, Pick, &'static str);

const SCENES: [Scene; 4] = [
    ("1-line-300", 300.0, Pick::Line, "Lineweight"),
    ("1-line-360", 360.0, Pick::Line, "Lineweight"),
    ("2-dimension-300", 300.0, Pick::Dimension, "Leader for"),
    ("2-dimension-360", 360.0, Pick::Dimension, "Leader for"),
];

fn menu<'a>(salt: &'static str, text: &str, options: &[&'a str], width: f32) -> Dropdown<'a> {
    // A value that follows its category is gray (`followed`), set by the caller.
    Dropdown::new(salt)
        .selected_text(text)
        .options(options.iter().copied())
        .width(width)
        .truncate()
}

/// A color tile: a set color has a swatch and no words; one that follows its
/// category says "By category" in followed gray beside the swatch.
fn color_tile(ui: &mut Ui, color: Color32, name: &'static str, followed: bool) {
    let w = ui.available_width();
    let text = if followed { "By category" } else { "" };
    menu(name, text, &["By category", "Choose a color"], w)
        .control_sample(ControlSample::swatch(color))
        .followed(followed)
        .show(ui);
}

fn line_tile(
    ui: &mut Ui,
    salt: &'static str,
    text: &str,
    thickness: f32,
    options: &[&str],
    followed: bool,
) {
    let w = ui.available_width();
    let ink = ui.visuals().text_color();
    menu(salt, text, options, w)
        .control_sample(ControlSample::line(thickness, ink))
        .followed(followed)
        .show(ui);
}

fn plain_tile(ui: &mut Ui, salt: &'static str, text: &str, options: &[&str], followed: bool) {
    let w = ui.available_width();
    menu(salt, text, options, w).followed(followed).show(ui);
}

/// Appearance: a line sets its color and lineweight (dots) and follows its
/// category for the rest (gray); a dimension follows it for all.
fn appearance(ui: &mut Ui, count: usize, set_here: bool) {
    let set = if set_here {
        PropertyMark::Set {
            reset_to: Some("0.25 mm"),
        }
    } else {
        PropertyMark::None
    };
    let (weight, swatch) = if set_here {
        ("0.50 mm", Color32::from_rgb(196, 92, 60))
    } else {
        ("0.25 mm", Color32::BLACK)
    };
    property_tiles(ui, |ui, tiles| {
        tiles.tile(
            ui,
            PropertyTile::new("Color").mark(if set_here {
                PropertyMark::Set {
                    reset_to: Some("By category"),
                }
            } else {
                PropertyMark::None
            }),
            |ui| color_tile(ui, swatch, "color", !set_here),
        );
        tiles.tile(ui, PropertyTile::new("Lineweight").mark(set), |ui| {
            line_tile(
                ui,
                "weight",
                weight,
                1.9,
                &["By category", "0.25 mm", "0.50 mm"],
                !set_here,
            )
        });
        if count > 3 {
            tiles.tile(ui, PropertyTile::new("Pattern"), |ui| {
                line_tile(
                    ui,
                    "pattern",
                    "Continuous",
                    1.1,
                    &["By category", "Continuous", "Dashed"],
                    true,
                )
            });
        }
        tiles.tile(ui, PropertyTile::new("Transparency"), |ui| {
            plain_tile(
                ui,
                "transparency",
                "0%",
                &["By category", "0%", "50%"],
                true,
            )
        });
    });
}

/// The card's contents, in the card's own coordinates.
fn contents(ui: &mut Ui, v: &mut Values, pick: Pick) {
    let s = crate::theme::current_text_scale(ui);
    let colors = crate::sketch::control_line(ui);
    if pick == Pick::Line {
        ui.label("Line");
        let (well, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 86.0 * s),
            egui::Sense::hover(),
        );
        ui.painter()
            .rect_filled(well, 10.0 * s, crate::sketch::field_fill(ui));
        ui.painter().rect_stroke(
            well,
            10.0 * s,
            Stroke::new(1.0, colors),
            egui::StrokeKind::Inside,
        );
        let y = well.center().y;
        ui.painter().line_segment(
            [
                Pos2::new(well.left() + 24.0 * s, y),
                Pos2::new(well.right() - 24.0 * s, y),
            ],
            Stroke::new(1.5 * s, ui.visuals().strong_text_color()),
        );
        ui.add_space(8.0 * s);
    }
    // Category sits outside any group: its label is at the panel's edge.
    PropertyRow::new("Category")
        .label_at_edge(true)
        .show(ui, |ui| {
            plain_tile(ui, "category", "Default", &["Default", "Walls"], false)
        });
    if property_heading(
        ui,
        Id::unique(("appearance", pick as u8)),
        "Appearance",
        true,
    ) {
        appearance(
            ui,
            if pick == Pick::Line { 4 } else { 3 },
            pick == Pick::Line,
        );
    }
    if pick == Pick::Line {
        property_heading(ui, Id::unique("geometry"), "Geometry", false);
        return;
    }
    if property_heading(ui, Id::unique("dimension"), "Dimension", true) {
        PropertyRow::new("Text").show(ui, |ui| {
            let w = ui.available_width();
            ValueField::singleline(&mut v.text)
                .followed(true)
                .with(|t| t.desired_width(w))
                .show(ui);
        });
        PropertyRow::new("Units")
            .mark(PropertyMark::Set {
                reset_to: Some("Project Default"),
            })
            .show(ui, |ui| {
                plain_tile(
                    ui,
                    "units",
                    "Custom",
                    &["Project Default", "Custom", "Millimeters"],
                    false,
                )
            });
        nested_rows(ui, |ui, rows| {
            rows.row(
                ui,
                PropertyRow::new("Precision").mark(PropertyMark::Set {
                    reset_to: Some("3"),
                }),
                |ui| {
                    let w = ui.available_width();
                    NumberField::new(&mut v.precision, 0.0..=8.0)
                        .decimals(0)
                        .width(w)
                        .align(Align::Max)
                        .id(Id::unique("precision"))
                        .show(ui);
                },
            );
            rows.row(ui, PropertyRow::new("Rounding"), |ui| {
                plain_tile(ui, "rounding", "Nearest", &["Nearest", "Up", "Down"], true)
            });
            rows.row(ui, PropertyRow::new("Rounding increment"), |ui| {
                let w = ui.available_width();
                NumberField::new(&mut v.increment, 0.0..=100.0)
                    .decimals(3)
                    .trim_decimals(true)
                    .followed(true)
                    .width(w)
                    .align(Align::Max)
                    .id(Id::unique("increment"))
                    .show(ui);
            });
            rows.row(ui, PropertyRow::new("Suffix"), |ui| {
                let w = ui.available_width();
                let mut none = "None".to_owned();
                ValueField::singleline(&mut none)
                    .followed(true)
                    .with(|t| t.desired_width(w))
                    .show(ui);
            });
        });
        PropertyRow::new("Leader for moved text")
            .mark(PropertyMark::Set {
                reset_to: Some("Arc"),
            })
            .show(ui, |ui| {
                plain_tile(ui, "leader", "Arc", &["Arc", "Straight", "None"], false)
            });
        PropertyRow::new("Text rotation").show(ui, |ui| {
            let w = ui.available_width();
            NumberField::new(&mut v.rotation, -360.0..=360.0)
                .decimals(1)
                .suffix("°")
                .followed(true)
                .width(w)
                .align(Align::Max)
                .id(Id::unique("rotation"))
                .show(ui);
        });
    }
}

/// Draws the card: its frame, its title, and the contents. `height` is the
/// card's height; the contents' bottom is left in `v.bottom`.
fn card(ui: &mut Ui, v: &mut Values, width: f32, height: f32, zoom: f32, pick: Pick) {
    let outer = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
    let fill = ui.visuals().panel_fill;
    ui.painter().rect_filled(outer, 0.0, fill);
    let frame = crate::sketch::control_line(ui);
    ui.painter().rect_stroke(
        outer.shrink(4.0),
        8.0,
        Stroke::new(1.0, frame),
        egui::StrokeKind::Inside,
    );
    let inside = Rect::from_min_size(
        Pos2::new(SIDE, TOP + 8.0),
        Vec2::new(width - CONTENTS_LESS, 3000.0),
    );
    let mut child = ui.new_child(UiBuilder::new().max_rect(inside));
    crate::window_zoom::apply(&mut child, zoom);
    contents(&mut child, v, pick);
    v.bottom = child.min_rect().bottom() + SIDE;
}

fn values() -> Values {
    Values {
        text: "<>".to_owned(),
        rotation: 0.0,
        precision: 1.0,
        increment: 0.0,
        bottom: 0.0,
    }
}

/// Where a text shape inside `shape` that starts with `name` is drawn.
fn text_at(shape: &Shape, name: &str) -> Option<Pos2> {
    match shape {
        Shape::Text(t) if t.galley.text().starts_with(name) => Some(t.pos + t.galley.size() / 2.0),
        Shape::Vec(all) => all.iter().find_map(|s| text_at(s, name)),
        _ => None,
    }
}

/// Draws `scene` until it settles at `height`; returns its shapes, the font
/// atlas, and where the contents ended.
fn draw(
    ctx: &egui::Context,
    scene: &Scene,
    zoom: f32,
    height: f32,
) -> (Vec<ClippedShape>, egui::epaint::ColorImage, f32) {
    let (_, width, pick, hover) = *scene;
    let size = Vec2::new(width, height);
    let mut v = values();
    let mut atlas: Option<egui::epaint::ColorImage> = None;
    let mut shapes = Vec::new();
    let mut pointer: Option<Pos2> = None;
    for frame in 0..10 {
        if frame == 6 {
            pointer = shapes.iter().find_map(|c: &ClippedShape| {
                text_at(&c.shape, hover).map(|at| at + Vec2::new(10.0, 0.0))
            });
        }
        let events = pointer.map(egui::Event::PointerMoved).into_iter().collect();
        let input = egui::RawInput {
            events,
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| card(ui, &mut v, width, height, zoom, pick));
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"), v.bottom)
}

/// The panel zoom a look draws at.
fn zoom_of(look: &Look) -> f32 {
    if look.name == "125" {
        1.25
    } else {
        1.0
    }
}

/// The card's height at `look`: where its contents end, measured once.
fn measure(palette: &ThemePalette, look: &Look, scene: &Scene) -> f32 {
    let ctx = themed(palette, look);
    draw(&ctx, scene, zoom_of(look), 3000.0).2.ceil()
}

/// Every scene draws in every look of the three themes without a panic, and
/// the 125% card is taller than the 100% one.
#[test]
fn every_properties_scene_draws() {
    let palette = ThemePalette::light();
    for scene in &SCENES {
        let heights: Vec<f32> = LOOKS.iter().map(|l| measure(&palette, l, scene)).collect();
        assert!(heights[1] > heights[0], "{}: {heights:?}", scene.0);
        let ctx = themed(&palette, &LOOKS[0]);
        let (shapes, _, _) = draw(&ctx, scene, 1.0, heights[0]);
        assert!(!shapes.is_empty(), "{} paints something", scene.0);
    }
}

#[test]
#[ignore = "writes picture dumps; set PROPERTIES_PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_properties_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("PROPERTIES_PICTURE_DIR"),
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
                let height = measure(palette, look, scene);
                let ctx = themed(palette, look);
                let (shapes, atlas, _) = draw(&ctx, scene, zoom_of(look), height);
                let stem = format!("{}_{theme}_{}", scene.0, look.name);
                let canvas = Vec2::new(scene.1, height);
                let text = triangle_text(&ctx, shapes, canvas, look.ppp);
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}
