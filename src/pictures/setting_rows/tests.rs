//! Offscreen pictures of the manager setting rows (Chris, 2026-12-12, the one
//! look): a settings side with every kind of control, changed and unchanged,
//! disabled, in a folding group and in a group inside a group, at 100% and
//! 125% window zoom and at Text Size 150%, 1.25 pixels per point like the
//! sheet's pictures. No window opens: the ignored test writes the triangles
//! and the font atlas, and `docs/render/setting-rows-pictures.py` draws them.
//! Run:
//!
//! ```text
//! SETTING_ROWS_PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_setting_rows_pictures -- --ignored
//! ```

use crate::choice_toggle::choice_toggle;
use crate::dropdown::Dropdown;
use crate::folding_group::FoldingGroup;
use crate::off_on_switch::switch;
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look};
use crate::property_rows::PropertyMark;
use crate::setting_rows::{SettingColumns, SettingRow};
use crate::theme::ThemePalette;
use crate::value_field::{NumberField, ValueField};
use egui::epaint::ClippedShape;
use egui::{Align, Color32, Id, Pos2, Rect, Shape, Stroke, Ui, UiBuilder, Vec2};

const LOOKS: [Look; 3] = [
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
        canvas: 1.25,
    },
    Look {
        name: "text150",
        ppp: 1.25,
        text: 150,
        canvas: 1.5,
    },
];

/// The card's inset from its edge to the settings side's contents.
const SIDE: f32 = 16.0;
const TOP: f32 = 16.0;

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// A dimension style's column: a note row, then two groups, one with a
    /// group inside it.
    Dimension,
    /// A text style's side: flat rows, then a group with a nested group.
    Text,
}

/// A scene: its name, the contents' width in points at 100%, what it draws,
/// and the text whose row the pointer rests on (its dot becomes the arrow).
type Scene = (&'static str, f32, Pick, &'static str);

const SCENES: [Scene; 2] = [
    ("1-dimension", 268.0, Pick::Dimension, "Left size"),
    ("2-text", 404.0, Pick::Text, "Bold"),
];

#[derive(Default)]
struct Values {
    numbers: [f64; 12],
    text: String,
    name: String,
    bold: bool,
    italic: bool,
    border: bool,
    background: bool,
    basis: usize,
    tick: bool,
    bottom: f32,
}

fn menu(salt: &'static str, text: &str, options: &[&str], width: f32) -> Dropdown<'static> {
    let options: Vec<String> = options.iter().map(|o| (*o).to_owned()).collect();
    Dropdown::new(salt)
        .selected_text(text)
        .options(options)
        .width(width)
        .truncate()
}

fn number(
    ui: &mut Ui,
    cols: &SettingColumns,
    label: &'static str,
    value: &mut f64,
    decimals: usize,
    suffix: Option<&'static str>,
    mark: Option<&'static str>,
) {
    let mut row = SettingRow::new(label);
    if let Some(default) = mark {
        row = row.mark(PropertyMark::Set {
            reset_to: Some(default),
        });
    }
    if let Some(suffix) = suffix {
        row = row.suffix(suffix);
    }
    row.show(ui, cols, |ui| {
        NumberField::new(value, 0.0..=100.0)
            .decimals(decimals)
            .width(cols.number_width())
            .align(Align::Max)
            .id(Id::unique(("number", label)))
            .show(ui);
    });
}

fn dropdown_row(
    ui: &mut Ui,
    cols: &SettingColumns,
    label: &'static str,
    text: &'static str,
    options: &[&str],
    mark: Option<&'static str>,
) {
    let mut row = SettingRow::new(label);
    if let Some(default) = mark {
        row = row.mark(PropertyMark::Set {
            reset_to: Some(default),
        });
    }
    row.show(ui, cols, |ui| {
        menu(label, text, options, cols.control_width()).show(ui);
    });
}

fn switch_row(
    ui: &mut Ui,
    cols: &SettingColumns,
    label: &'static str,
    on: &mut bool,
    mark: Option<&'static str>,
    disabled: Option<&'static str>,
) {
    let mut row = SettingRow::new(label);
    if let Some(default) = mark {
        row = row.mark(PropertyMark::Set {
            reset_to: Some(default),
        });
    }
    if let Some(why) = disabled {
        row = row.disabled(why);
    }
    row.show(ui, cols, |ui| {
        switch(ui, on, label);
    });
}

fn dimension(ui: &mut Ui, v: &mut Values) {
    let cols = SettingColumns::for_ui(ui);
    let n = &mut v.numbers;
    for (i, value) in [0.0, 0.4, 0.4, 1.0, 0.0, 0.25, 0.0, 0.0]
        .into_iter()
        .enumerate()
    {
        n[i] = value;
    }
    SettingRow::new("Default line weight")
        .note("Used by any part whose own weight is off.")
        .show(ui, &cols, |ui| {
            NumberField::new(&mut n[0], 0.0..=100.0)
                .decimals(0)
                .suffix(" mm")
                .width(cols.number_width())
                .align(Align::Max)
                .id(Id::unique("weight"))
                .show(ui);
        });
    FoldingGroup::new(Id::unique("ticks"), "Ticks and Arrows")
        .default_open(true)
        .show(ui, |rows, ui| {
            rows.row(ui, |ui| {
                dropdown_row(
                    ui,
                    &cols,
                    "Left end",
                    "Diagonal Tick",
                    &["Diagonal Tick", "Arrow", "Dot"],
                    Some("Arrow"),
                )
            });
            rows.row(ui, |ui| {
                dropdown_row(
                    ui,
                    &cols,
                    "Right end",
                    "Diagonal Tick",
                    &["Diagonal Tick", "Arrow", "Dot"],
                    None,
                )
            });
            rows.row(ui, |ui| {
                number(
                    ui,
                    &cols,
                    "Left size",
                    &mut n[1],
                    3,
                    Some("× text"),
                    Some("0.250"),
                )
            });
            rows.row(ui, |ui| {
                number(ui, &cols, "Right size", &mut n[2], 3, Some("× text"), None)
            });
            rows.row(ui, |ui| {
                SettingRow::new("Drawn length")
                    .mark(PropertyMark::Locked)
                    .show(ui, &cols, |ui| {
                        ui.label("1.000 mm, 1.000 mm");
                    });
            });
            rows.row(ui, |ui| {
                SettingRow::new("Tick line weight")
                    .disabled("Turn on the tick line first.")
                    .show(ui, &cols, |ui| {
                        NumberField::new(&mut n[4], 0.0..=100.0)
                            .decimals(0)
                            .suffix(" mm")
                            .width(cols.number_width())
                            .align(Align::Max)
                            .id(Id::unique("tick"))
                            .show(ui);
                        switch(ui, &mut v.tick, "Tick line");
                    });
            });
            rows.row(ui, |ui| {
                number(
                    ui,
                    &cols,
                    "Radius arrow",
                    &mut n[5],
                    3,
                    Some("× text"),
                    None,
                )
            });
            rows.row(ui, |ui| {
                number(ui, &cols, "Center mark", &mut n[6], 3, Some("× text"), None)
            });
        });
    FoldingGroup::new(Id::unique("text"), "Text")
        .default_open(true)
        .show(ui, |rows, ui| {
            rows.row(ui, |ui| {
                SettingRow::new("Size basis").show(ui, &cols, |ui| {
                    choice_toggle(ui, &mut v.basis, &[(0, "Paper"), (1, "Drawing")]);
                });
            });
            rows.row(ui, |ui| {
                number(ui, &cols, "Text height", &mut n[7], 3, Some(" mm"), None)
            });
            rows.row(ui, |ui| {
                dropdown_row(
                    ui,
                    &cols,
                    "Direction",
                    "Aligned",
                    &["Aligned", "Horizontal"],
                    None,
                )
            });
            rows.group_with(
                ui,
                FoldingGroup::new(Id::unique("more-text"), "More text settings (3)")
                    .default_open(true),
                |rows, ui| {
                    rows.row(ui, |ui| {
                        number(ui, &cols, "Stack spacing", &mut n[8], 3, None, None)
                    });
                    rows.row(ui, |ui| {
                        number(
                            ui,
                            &cols,
                            "Distance from the dimension line to the text",
                            &mut n[9],
                            3,
                            None,
                            None,
                        )
                    });
                    rows.row(ui, |ui| {
                        SettingRow::new("Text color").show(ui, &cols, |ui| {
                            crate::swatch::color_swatch(ui, Color32::from_rgb(196, 92, 60));
                        });
                    });
                },
            );
        });
}

fn text_style(ui: &mut Ui, v: &mut Values) {
    let cols = SettingColumns::for_ui(ui);
    let width = cols.control_width();
    v.text = "AVATAR To Wa".to_owned();
    v.name = "Default".to_owned();
    SettingRow::new("Sample text").show(ui, &cols, |ui| {
        ValueField::singleline(&mut v.text)
            .with(|t| t.desired_width(width))
            .show(ui);
    });
    SettingRow::new("Name").show(ui, &cols, |ui| {
        ValueField::singleline(&mut v.name)
            .with(|t| t.desired_width(width))
            .show(ui);
    });
    dropdown_row(ui, &cols, "Leader style", "None", &["None", "Arc"], None);
    FoldingGroup::new(Id::unique("appearance"), "Appearance")
        .default_open(true)
        .show(ui, |rows, ui| {
            rows.row(ui, |ui| {
                dropdown_row(
                    ui,
                    &cols,
                    "Typeface",
                    "Each text keeps its own",
                    &["Each text keeps its own", "Ubuntu"],
                    None,
                )
            });
            rows.row(ui, |ui| {
                SettingRow::new("Bold")
                    .mark(PropertyMark::Set {
                        reset_to: Some("Off"),
                    })
                    .show(ui, &cols, |ui| {
                        switch(ui, &mut v.bold, "Bold");
                    });
            });
            v.bold = true;
            rows.row(ui, |ui| {
                switch_row(ui, &cols, "Italic", &mut v.italic, None, None)
            });
            rows.row(ui, |ui| {
                SettingRow::new("Size").show(ui, &cols, |ui| {
                    choice_toggle(ui, &mut v.basis, &[(0, "On paper"), (1, "Drawing units")]);
                });
            });
            rows.row(ui, |ui| {
                number(ui, &cols, "Height", &mut v.numbers[0], 3, Some(" mm"), None)
            });
            rows.row(ui, |ui| {
                switch_row(ui, &cols, "Border", &mut v.border, None, None)
            });
            rows.row(ui, |ui| {
                switch_row(
                    ui,
                    &cols,
                    "Background",
                    &mut v.background,
                    None,
                    Some("Turn on Border first."),
                )
            });
        });
    FoldingGroup::new(Id::unique("spacing"), "More spacing settings (5)")
        .default_open(true)
        .show(ui, |rows, ui| {
            for (i, label) in [
                "Line spacing",
                "Tracking",
                "Word gap",
                "Paragraph gap",
                "First line indent",
            ]
            .into_iter()
            .enumerate()
            {
                rows.row(ui, |ui| {
                    let mut value = 1.0 + i as f64 * 0.25;
                    number(ui, &cols, label, &mut value, 3, Some("× text"), None)
                });
            }
        });
}

fn card(ui: &mut Ui, v: &mut Values, width: f32, height: f32, zoom: f32, pick: Pick) {
    let outer = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
    let fill = ui.visuals().panel_fill;
    ui.painter().rect_filled(outer, 0.0, fill);
    let frame = crate::sketch::control_line(ui);
    ui.painter().rect_stroke(
        outer.shrink(4.0),
        12.0,
        Stroke::new(1.0, frame),
        egui::StrokeKind::Inside,
    );
    let inside = Rect::from_min_size(Pos2::new(SIDE, TOP), Vec2::new(width - 2.0 * SIDE, 3000.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inside));
    crate::window_zoom::apply(&mut child, zoom);
    child.spacing_mut().item_spacing.y = 0.0;
    match pick {
        Pick::Dimension => dimension(&mut child, v),
        Pick::Text => text_style(&mut child, v),
    }
    v.bottom = child.min_rect().bottom() + SIDE;
}

fn text_at(shape: &Shape, name: &str) -> Option<Pos2> {
    match shape {
        Shape::Text(t) if t.galley.text().starts_with(name) => Some(t.pos + t.galley.size() / 2.0),
        Shape::Vec(all) => all.iter().find_map(|s| text_at(s, name)),
        _ => None,
    }
}

/// The card's width: the contents' width, scaled with the window zoom and the
/// text size, plus the sides.
fn card_width(contents: f32, look: &Look) -> f32 {
    contents * zoom_of(look) * f32::from(look.text) / 100.0 + 2.0 * SIDE
}

fn zoom_of(look: &Look) -> f32 {
    if look.name == "125" {
        1.25
    } else {
        1.0
    }
}

fn draw(
    ctx: &egui::Context,
    scene: &Scene,
    look: &Look,
    height: f32,
) -> (Vec<ClippedShape>, egui::epaint::ColorImage, f32, f32) {
    let (_, contents, pick, hover) = *scene;
    let width = card_width(contents, look);
    let size = Vec2::new(width, height);
    let mut v = Values::default();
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
        let mut out = ctx.run_ui(input, |ui| {
            card(ui, &mut v, width, height, zoom_of(look), pick)
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"), v.bottom, width)
}

fn measure(palette: &ThemePalette, look: &Look, scene: &Scene) -> f32 {
    let ctx = themed(palette, look);
    draw(&ctx, scene, look, 3000.0).2.ceil()
}

#[test]
fn every_setting_scene_draws_in_every_look() {
    let palette = ThemePalette::light();
    for scene in &SCENES {
        let heights: Vec<f32> = LOOKS.iter().map(|l| measure(&palette, l, scene)).collect();
        assert!(heights[1] > heights[0], "{}: {heights:?}", scene.0);
        assert!(heights[2] > heights[0], "{}: {heights:?}", scene.0);
        let ctx = themed(&palette, &LOOKS[0]);
        let (shapes, _, _, _) = draw(&ctx, scene, &LOOKS[0], heights[0]);
        assert!(!shapes.is_empty(), "{} paints something", scene.0);
    }
}

#[test]
#[ignore = "writes picture dumps; set SETTING_ROWS_PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_setting_rows_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("SETTING_ROWS_PICTURE_DIR"),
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
                let (shapes, atlas, _, width) = draw(&ctx, scene, look, height);
                let stem = format!("{}_{theme}_{}", scene.0, look.name);
                let canvas = Vec2::new(width, height);
                let text = triangle_text(&ctx, shapes, canvas, look.ppp);
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}
