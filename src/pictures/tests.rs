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
use egui::{Color32, Id, Pos2, Rect, Ui, Vec2};
use std::fmt::Write as _;

/// What the scenes edit.
struct Values {
    number: f64,
    slider: f64,
    paper: bool,
    icons: StyleListMode,
    query: String,
    drop: usize,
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
            let scale = crate::theme::current_text_scale(ui);
            let size = crate::choice_toggle::icon_choice_toggle_size(2, 22.0 / 24.0 * scale);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            crate::style_list::view_mode_switch_at(
                ui,
                rect,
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

/// Step 3: a style manager, with more settings than fit.
fn manager(ui: &mut Ui, v: &mut Values) {
    let footer = Footer {
        leading: Some("Reset"),
        message: "2 styles changed",
        ..Default::default()
    };
    let window = ManagerWindow::new(Id::unique("m"), 1.0).footer(footer);
    window.show(ui, |ui, body| {
        let column = ListColumn {
            heading: "Dimension Styles",
            search: Some((&mut v.query, "Search styles")),
            view: Some(&mut v.icons),
            button_rows: 1,
        };
        body.list(
            ui,
            column,
            |ui| {
                manager_window::list_row(ui, "Default", "Current", true);
                for name in ["Interiors", "Site Plan", "A Long Style Name That Is Cut"] {
                    manager_window::list_row(ui, name, "", false);
                }
            },
            |ui| {
                for name in ["New", "Copy", "Delete"] {
                    crate::row_button::row_button(ui, name);
                }
            },
        );
        body.name(ui, "Default");
        body.preview(ui, 90.0);
        body.side(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (group, count) in [("Ticks and Arrows", 5), ("Text", 4), ("Base Line", 3)] {
                let id = Id::unique(group);
                crate::folding_group::folding_group(ui, id, group, None, true, |rows, ui| {
                    for i in 0..count {
                        rows.row(ui, |ui| {
                            label(ui, ["Left end", "Right end", "Size", "Gap", "Weight"][i]);
                            if i < 2 {
                                dropdown(ui, &format!("{group}{i}"), &mut v.drop);
                            } else {
                                crate::value_field::NumberField::new(&mut v.number, 0.0..=9.0)
                                    .decimals(3)
                                    .width(90.0)
                                    .id(Id::unique((group, i)))
                                    .show(ui);
                            }
                        });
                    }
                });
            }
        });
        BodyState {
            ready: true,
            unsaved: true,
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

const SCENES: [Scene; 5] = [
    ("1-frames", Vec2::new(790.0, 150.0), controls),
    ("2-groups", Vec2::new(340.0, 640.0), groups),
    ("3-manager", Vec2::new(860.0, 560.0), manager),
    ("3-manager-small", Vec2::new(560.0, 420.0), manager),
    ("4-sliding", Vec2::new(330.0, 210.0), sliding),
];

/// One look: its name in the picture files, its pixels per point, its Text Size
/// percentage, and how much larger its canvas is (the 150% text needs room).
struct Look {
    name: &'static str,
    ppp: f32,
    text: u16,
    canvas: f32,
}

const LOOKS: [Look; 3] = [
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

fn themed(palette: &ThemePalette, look: &Look) -> egui::Context {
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
    };
    let mut atlas: Option<ColorImage> = None;
    let mut shapes = Vec::new();
    for frame in 0..8 {
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            let margin = if name.starts_with('3') { 0.0 } else { 16.0 };
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            let inside = egui::UiBuilder::new().max_rect(all.shrink(margin));
            ui.scope_builder(inside, |ui| add(ui, &mut values));
        });
        for delta in out
            .textures_delta
            .set
            .iter()
            .flat_map(|(_, deltas)| deltas.iter())
        {
            let ImageData::Color(image) = &delta.image;
            let Some([x, y]) = delta.pos else {
                atlas = Some((**image).clone());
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
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"))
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
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}
