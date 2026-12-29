//! Offscreen pictures of the loading notice (SketchPad TASK-156, Chris's markup
//! of 2026-12-28). No window opens: the ignored test writes the triangles and
//! the font atlas, and `docs/render/loading-notice-pictures.py` draws them. Run:
//!
//! ```text
//! LOADING_PICTURE_DIR=<dir> cargo test --lib dump_loading_pictures -- --ignored
//! ```
//!
//! The drawing, cards and panel around the notice are stand-ins for a host's.

use crate::layers::Layer;
use crate::message_box::{loading_notice, LoadingNotice, LoadingStep, StepState};
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look};
use crate::theme::ThemePalette;
use egui::{Pos2, Rect, Stroke, Vec2};

struct Scene {
    name: &'static str,
    light: bool,
    ppp: f32,
    text: u16,
    canvas: Vec2,
    /// The cards' width at the right; the clear area ends where they start.
    cards: f32,
    /// The bottom-left panel, width and height.
    panel: Vec2,
    /// The running step (0 to 2) and whether it has a true total.
    now: usize,
}

const FOLDED: Vec2 = Vec2::new(210.0, 34.0);

const BASE: Scene = Scene {
    name: "folded",
    light: false,
    ppp: 1.0,
    text: 100,
    canvas: Vec2::new(1000.0, 420.0),
    cards: 210.0,
    panel: FOLDED,
    now: 1,
};

const SCENES: [Scene; 9] = [
    BASE,
    Scene {
        name: "panel-in-the-way",
        panel: Vec2::new(420.0, 150.0),
        ..BASE
    },
    Scene {
        name: "no-total",
        now: 2,
        ..BASE
    },
    Scene {
        name: "narrow",
        canvas: Vec2::new(380.0, 300.0),
        cards: 108.0,
        panel: Vec2::new(100.0, 30.0),
        ..BASE
    },
    Scene {
        name: "light",
        light: true,
        ..BASE
    },
    Scene {
        name: "light-no-total",
        light: true,
        now: 2,
        ..BASE
    },
    Scene {
        name: "150-percent",
        ppp: 1.5,
        ..BASE
    },
    Scene {
        name: "200-percent",
        ppp: 2.0,
        ..BASE
    },
    Scene {
        name: "text-150",
        text: 150,
        canvas: Vec2::new(1000.0, 460.0),
        ..BASE
    },
];

fn draw(scene: &Scene) -> (egui::Context, String, egui::epaint::ColorImage) {
    let palette = if scene.light {
        ThemePalette::light()
    } else {
        ThemePalette::dark()
    };
    let look = Look {
        name: scene.name,
        ppp: scene.ppp,
        text: scene.text,
        canvas: 1.0,
    };
    let ctx = themed(&palette, &look);
    // The message box's own size at 100% text.
    let text_size = 11.0 * f32::from(scene.text) / 100.0;
    // The narrow scene has long words, to show where they are cut.
    let (title, second) = if scene.name == "narrow" {
        (
            "Opening Harbor Tower, North Wing and Garage",
            "Rebuilding shapes and their faces",
        )
    } else {
        ("Opening Harbor Tower", "Rebuilding shapes")
    };
    let steps = [
        ("Reading the file", "100,000"),
        (second, "26,500 of 100,000"),
        ("Preparing the view", ""),
    ];
    let steps: Vec<LoadingStep<'_>> = steps
        .iter()
        .enumerate()
        .map(|(i, &(name, count))| {
            let state = match i.cmp(&scene.now) {
                std::cmp::Ordering::Less => StepState::Done,
                std::cmp::Ordering::Equal => StepState::Now,
                std::cmp::Ordering::Greater => StepState::ToCome,
            };
            let count = match state {
                StepState::Done => "100,000",
                StepState::Now => count,
                StepState::ToCome => "",
            };
            LoadingStep {
                name,
                state,
                count,
                share: (state == StepState::Now && !count.is_empty()).then_some(0.265),
            }
        })
        .collect();
    let screen = Rect::from_min_size(Pos2::ZERO, scene.canvas);
    let mut atlas = None;
    let mut shapes = Vec::new();
    for frame in 0..6 {
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let visuals = ui.visuals().clone();
            let painter = ui.painter();
            painter.rect_filled(screen, 0.0, visuals.extreme_bg_color);
            let line = Stroke::new(1.0, visuals.text_color().gamma_multiply(0.5));
            painter.line_segment([Pos2::new(60.0, 40.0), Pos2::new(230.0, 130.0)], line);
            painter.line_segment([Pos2::new(230.0, 130.0), Pos2::new(330.0, 60.0)], line);
            let area = Rect::from_min_max(
                screen.min,
                Pos2::new(screen.right() - scene.cards, screen.bottom()),
            );
            let cards = Rect::from_min_max(Pos2::new(area.right() + 4.0, 8.0), screen.max)
                .shrink2(Vec2::new(0.0, 4.0));
            let panel = Rect::from_min_size(
                Pos2::new(6.0, screen.bottom() - 6.0 - scene.panel.y),
                scene.panel,
            );
            let edge = visuals.widgets.noninteractive.bg_stroke;
            for card in [cards, panel] {
                painter.rect_filled(card, 8.0, visuals.window_fill);
                painter.rect_stroke(card, 8.0, edge, egui::StrokeKind::Inside);
            }
            loading_notice(
                ui,
                &LoadingNotice {
                    name: title,
                    steps: &steps,
                    elapsed: std::time::Duration::from_secs(12),
                    cancel: "Cancel",
                },
                area,
                Some(panel),
                text_size,
                Layer::Floating,
            );
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    let text = triangle_text(&ctx, shapes, scene.canvas, scene.ppp);
    (ctx, text, atlas.expect("the font atlas"))
}

#[test]
fn every_loading_scene_draws() {
    for scene in &SCENES {
        assert!(draw(scene).1.lines().count() > 100, "{}", scene.name);
    }
}

#[test]
#[ignore = "writes picture dumps; set LOADING_PICTURE_DIR, run with --ignored"]
fn dump_loading_pictures() {
    let Some(dir) = std::env::var_os("LOADING_PICTURE_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("the folder");
    for scene in &SCENES {
        let (_, text, atlas) = draw(scene);
        std::fs::write(dir.join(format!("{}.tri", scene.name)), text).expect("triangles");
        let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
        bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
        std::fs::write(dir.join(format!("{}.atlas", scene.name)), bytes).expect("atlas");
    }
}
