//! Offscreen pictures of the Command & Status panel (Chris, 2026-12-12, option
//! A with his four changes): the feed in the command typeface, the five drawing
//! aids top right, and the bottom line (prompt, live coordinates, framed scale,
//! framed fold). No window opens: the ignored test writes the triangles and the
//! font atlas, and `docs/render/command-status-pictures.py` draws them. Run:
//!
//! ```text
//! CSP_PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_command_status_pictures -- --ignored
//! ```
//!
//! The panel here is scaffolding around the kit's parts (the frame, the cap
//! glyphs, the feed lines): the host draws its own.

use crate::command_status_panel::{
    annunciator_response_styled, bottom_line, command_prompt, fold_button, scale_dropdown,
    AnnunciatorStyle, Glyph,
};
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look};
use crate::theme::ThemePalette;
use egui::epaint::ClippedShape;
use egui::{Color32, FontId, Pos2, Rect, Ui, UiBuilder, Vec2};

/// The looks, at 1.25 pixels per point like the proposal's pictures: the panel as
/// is, zoomed to 125% (the window's own Ctrl +/-), and at Text Size 150%.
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

fn zoom_of(look: &Look) -> f32 {
    if look.name == "125" {
        1.25
    } else {
        1.0
    }
}

/// A scene: its name in the files, the panel's width in points at 100% text,
/// and whether the live coordinates are on.
type Scene = (&'static str, f32, bool);

const SCENES: [Scene; 3] = [
    ("wide", 582.0, true),
    ("narrow", 340.0, true),
    ("wide-off", 582.0, false),
];

const READOUT: &str = "1500.000, 1000.000 mm";
const SCALES: [&str; 5] = ["1:1", "1:2", "1:5", "1:10", "1:100"];
const FEED: [&str; 3] = ["Created Circle", "zoomed to extents", "Undo[4]: Add Entity"];

/// The panel's feed and caps text sizes at 100% text, and the caps' size.
const TEXT_PT: f32 = 11.2;
const CAP: Vec2 = Vec2::new(40.0, 27.0);

fn glyphs(name: &str) -> Vec<Glyph> {
    match name {
        "GRID" => vec![
            Glyph::Dot(0.25, 0.25),
            Glyph::Dot(0.75, 0.25),
            Glyph::Dot(0.25, 0.75),
            Glyph::Dot(0.75, 0.75),
            Glyph::Dot(0.5, 0.5),
        ],
        "OSNAP" => vec![
            Glyph::Seg(0.15, 0.15, 0.85, 0.15),
            Glyph::Seg(0.85, 0.15, 0.85, 0.85),
            Glyph::Seg(0.85, 0.85, 0.15, 0.85),
            Glyph::Seg(0.15, 0.85, 0.15, 0.15),
            Glyph::Dot(0.5, 0.5),
        ],
        "ORTHO" => vec![
            Glyph::Seg(0.5, 0.1, 0.5, 0.9),
            Glyph::Seg(0.1, 0.9, 0.9, 0.9),
        ],
        "POLAR" => vec![
            Glyph::Seg(0.15, 0.85, 0.15, 0.15),
            Glyph::Seg(0.15, 0.85, 0.85, 0.15),
            Glyph::Seg(0.15, 0.85, 0.85, 0.85),
        ],
        _ => vec![
            Glyph::Seg(0.1, 0.25, 0.9, 0.25),
            Glyph::Seg(0.1, 0.5, 0.9, 0.5),
            Glyph::Seg(0.1, 0.75, 0.9, 0.75),
        ],
    }
}

/// The cap look from the theme's control tokens.
fn cap_style(palette: &ThemePalette) -> AnnunciatorStyle {
    let c = &palette.control;
    let background = c.cap_background.color32().expect("a cap color");
    AnnunciatorStyle {
        background,
        foreground: c.cap_foreground.color32().expect("a cap color"),
        border: c.cap_border.color32().expect("a cap color"),
        border_hovered: c.cap_border_hovered.color32().expect("a cap color"),
        backlit: crate::theme::is_dark(background),
    }
}

/// The panel in `width` points, its height whatever it comes to, zoomed by
/// `zoom`. Returns the bottom of the panel.
fn panel(ui: &mut Ui, palette: &ThemePalette, width: f32, coordinates: bool, zoom: f32) -> f32 {
    let fill = palette.surface.background.color32().expect("a fill");
    let border = (
        palette.surface.border_width.px().expect("a width"),
        palette.surface.border_color.color32().expect("a border"),
    );
    let rim = (
        palette.surface.rim_width.px().expect("a width"),
        palette.surface.rim_color.color32().expect("a rim"),
    );
    // The viewport the panel floats over.
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(53, 53, 53));
    let top = ui.max_rect().top() + 2.0;
    // The frame is painted behind, once the content's height is known: reserve
    // its shape slot now.
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let inside = Rect::from_min_size(
        Pos2::new(2.0 + 14.0 * zoom, top + 10.0 * zoom),
        Vec2::new(width - 4.0 - 28.0 * zoom, 3000.0),
    );
    let mut content = ui.new_child(UiBuilder::new().max_rect(inside));
    crate::window_zoom::apply(&mut content, zoom);
    let s = crate::theme::current_text_scale(&content);
    let font = FontId::monospace(TEXT_PT * s);
    let ink = ui.visuals().text_color();
    content.spacing_mut().item_spacing.y = 4.0 * s;
    // The five drawing aids, top right; the feed stops short of them.
    let cap = CAP * s;
    let gap = 4.0 * s;
    let row_w = 5.0 * cap.x + 4.0 * gap;
    let caps = Rect::from_min_size(
        Pos2::new(inside.right() - row_w, inside.top()),
        Vec2::new(row_w, cap.y),
    );
    // Older lines are dimmer; the newest is the text colour.
    let dim = crate::manager_window::muted_ink(&content);
    let feed_room = Rect::from_min_max(
        content.cursor().min,
        Pos2::new(caps.left() - 12.0 * s, inside.bottom()),
    );
    let mut feed = content.new_child(UiBuilder::new().max_rect(feed_room));
    feed.spacing_mut().item_spacing.y = 4.0 * s;
    for (i, line) in FEED.iter().enumerate() {
        let color = if i + 1 == FEED.len() { ink } else { dim };
        feed.add(
            egui::Label::new(egui::RichText::new(*line).font(font.clone()).color(color)).truncate(),
        );
    }
    content.advance_cursor_after_rect(feed.min_rect());
    content.add_space(8.0 * s);
    let mut prompt_text = String::new();
    bottom_line(
        &mut content,
        coordinates.then_some(READOUT),
        TEXT_PT * s,
        |ui| {
            command_prompt(
                ui,
                "prompt",
                &mut prompt_text,
                "Type a command…",
                TEXT_PT * s,
            );
        },
        |ui| {
            scale_dropdown(ui, "scale", "1:1", &SCALES, TEXT_PT * s);
        },
        |ui| {
            fold_button(ui, false);
        },
    );
    let bottom = content.min_rect().bottom();
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(caps)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing.x = gap;
    let accent = palette.interface_colors().map_or_else(
        || palette.control.accent.color32().expect("an accent"),
        |c| c.highlight,
    );
    let style = cap_style(palette);
    for (label, lit) in [
        ("GRID", true),
        ("OSNAP", true),
        ("ORTHO", false),
        ("POLAR", false),
        ("LWT", true),
    ] {
        annunciator_response_styled(&mut row, label, &glyphs(label), lit, accent, "", cap, style);
    }
    let outer = Rect::from_min_max(
        Pos2::new(2.0, top),
        Pos2::new(width - 2.0, bottom + 10.0 * zoom),
    );
    let radius = f32::from(crate::ribbon::FRAME_RADIUS as u8);
    ui.painter()
        .set(backdrop, egui::Shape::rect_filled(outer, radius, fill));
    crate::theme::paint_edge(ui.painter(), outer, radius, border, rim);
    outer.bottom() + 2.0
}

fn draw(
    ctx: &egui::Context,
    palette: &ThemePalette,
    look: &Look,
    scene: &Scene,
    height: f32,
) -> (Vec<ClippedShape>, egui::epaint::ColorImage, f32) {
    let width = scene.1 * look.canvas;
    let canvas = Vec2::new(width, height);
    let mut atlas: Option<egui::epaint::ColorImage> = None;
    let mut shapes = Vec::new();
    let mut bottom = 0.0;
    for frame in 0..6 {
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, canvas)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            bottom = panel(ui, palette, width, scene.2, zoom_of(look));
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"), bottom)
}

fn measure(palette: &ThemePalette, look: &Look, scene: &Scene) -> f32 {
    let ctx = themed(palette, look);
    draw(&ctx, palette, look, scene, 3000.0).2.ceil()
}

/// Every scene draws in every look; the line's parts do not overlap and the
/// 150% panel is taller than the 100% one.
#[test]
fn every_command_status_scene_draws() {
    let palette = ThemePalette::light();
    for scene in &SCENES {
        let heights: Vec<f32> = LOOKS.iter().map(|l| measure(&palette, l, scene)).collect();
        assert!(
            heights[1] > heights[0] && heights[2] > heights[0],
            "{}: {heights:?}",
            scene.0
        );
        let ctx = themed(&palette, &LOOKS[0]);
        let (shapes, _, _) = draw(&ctx, &palette, &LOOKS[0], scene, heights[0]);
        assert!(!shapes.is_empty());
    }
}

#[test]
#[ignore = "writes picture dumps; set CSP_PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_command_status_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("CSP_PICTURE_DIR"),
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
                let (shapes, atlas, _) = draw(&ctx, palette, look, scene, height);
                let stem = format!("{}_{theme}_{}", scene.0, look.name);
                let canvas = Vec2::new(scene.1 * look.canvas, height);
                let text = triangle_text(&ctx, shapes, canvas, look.ppp);
                std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
                let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
                bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
                std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
            }
        }
    }
}
