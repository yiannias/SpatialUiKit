//! Offscreen pictures of the main ribbon's sliding row, drawn by the real
//! `ribbon_panel_sliding` with the Designer's real button widths
//! (`SpatialDrawingBoard/docs/design/2026-12-12_main-ribbon-sim.py`). Settled
//! stills, and one moving run. Nothing opens a window. The ignored test writes
//! triangles, font atlases, pointer and open-pod timelines;
//! `docs/render/main-ribbon-pictures.py` draws them. Run:
//!
//! ```text
//! MAIN_RIBBON_PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test -j 4 --lib pictures::main_ribbon -- --ignored --nocapture
//! ```

use super::super::tests::{merge_textures, themed, triangle_text, Look, LOOKS};
use crate::icon_button::{paint_state, IconButtonState, RADIUS};
use crate::ribbon::{
    ribbon_panel_sliding, ModuleFrameStyle, PodStyle, RibbonButton, RibbonHost, SlidingItem,
    SlidingPod, SlidingRibbonOptions, SlidingRibbonOutput,
};
use crate::theme::ThemePalette;
use egui::epaint::ColorImage;
use egui::{
    Align2, Color32, Event, FontId, Id, PointerButton, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextStyle, UiBuilder, Vec2,
};
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The row's inset from the picture's left and right edges: the row is the window less 15.
const ROW_INSET: f32 = 7.5;
/// The row's top, and the room under it for the whole pointer.
const ROW_TOP: f32 = 12.0;
const ROW_ZONE: f32 = 60.0;
const CANVAS_H: f32 = 190.0;
/// A button is 40 points tall; its icon is a 22 point box, 3 points below its top.
const BUTTON_H: f32 = 40.0;
const ICON: f32 = 22.0;
const ICON_TOP: f32 = 3.0;
/// One display frame, and the time step the ribbon sees inside it.
const FRAME: f64 = 0.040;
const SUB: f64 = 0.008;
const SUBS_PER_FRAME: usize = 5;

/// One command of a pod: its key (unique across the ribbon; its last part names
/// the glyph), its caption, its real width, and whether it is a control.
#[derive(Clone, Copy)]
struct Cmd {
    key: &'static str,
    caption: &'static str,
    width: f32,
    control: bool,
}

const fn cmd(key: &'static str, caption: &'static str, width: f32) -> Cmd {
    Cmd {
        key,
        caption,
        width,
        control: false,
    }
}

const fn ctl(key: &'static str, width: f32) -> Cmd {
    Cmd {
        key,
        caption: "",
        width,
        control: true,
    }
}

/// One pod of the model: its label, what it keeps, its fill order, whether it is
/// whole (controls only, never compresses), and its commands.
struct PodSpec {
    label: &'static str,
    keep: usize,
    fill: u32,
    whole: bool,
    items: &'static [Cmd],
}

/// The pods of the Designer's model, with the real widths in points.
static PODS: [PodSpec; 12] = [
    PodSpec {
        label: "File",
        keep: 3,
        fill: 7,
        whole: false,
        items: &[
            cmd("file.new", "new", 29.8),
            cmd("file.open", "open", 30.0),
            cmd("file.save", "save", 30.0),
            cmd("file.import", "import", 30.0),
            cmd("file.export", "export", 30.0),
            cmd("file.link", "link", 30.0),
            cmd("file.output", "output", 29.8),
        ],
    },
    PodSpec {
        label: "Create",
        keep: 4,
        fill: 0,
        whole: false,
        items: &[
            cmd("create.line", "line", 30.2),
            cmd("create.arc", "arc", 30.0),
            cmd("create.circle", "circle", 30.4),
            cmd("create.polyline", "polyline", 30.8),
            cmd("create.ellipse", "ellipse", 32.4),
            cmd("create.spline", "spline", 34.0),
            cmd("create.fill", "fill", 34.0),
            cmd("create.point", "point", 32.0),
            cmd("create.sketch", "sketch", 30.3),
        ],
    },
    PodSpec {
        label: "Modify",
        keep: 4,
        fill: 2,
        whole: false,
        items: &[
            cmd("modify.move", "move", 29.7),
            cmd("modify.copy", "copy", 30.0),
            cmd("modify.rotate", "rotate", 34.2),
            cmd("modify.break", "break / split", 38.5),
            cmd("modify.divide", "divide", 34.2),
            cmd("modify.mirror", "mirror", 30.0),
            cmd("modify.extend", "extend", 30.0),
            cmd("modify.trim", "trim", 30.0),
            cmd("modify.offset", "offset", 30.0),
            cmd("modify.fillet", "fillet", 37.3),
            cmd("modify.filletchamfer", "fillet / chamfer", 44.6),
            cmd("modify.align", "align", 37.2),
            cmd("modify.array", "array", 30.0),
            cmd("modify.stretch", "stretch", 30.0),
            cmd("modify.match", "match", 30.0),
            cmd("modify.join", "join", 30.6),
            cmd("modify.explode", "explode", 32.0),
        ],
    },
    PodSpec {
        label: "Annotate",
        keep: 3,
        fill: 5,
        whole: false,
        items: &[
            cmd("annotate.text", "text", 29.8),
            cmd("annotate.leader", "leader", 32.9),
            cmd("annotate.dimension", "dimension", 40.3),
            cmd("annotate.centermark", "center mark", 44.6),
            cmd("annotate.centerline", "centerline", 42.1),
            cmd("annotate.breakline", "break line", 37.2),
            cmd("annotate.tags", "tags", 38.6),
            cmd("annotate.revision", "revision cloud", 49.0),
        ],
    },
    PodSpec {
        label: "Transform",
        keep: 4,
        fill: 1,
        whole: false,
        items: &[
            cmd("transform.move", "move", 29.8),
            cmd("transform.copy", "copy", 30.0),
            cmd("transform.rotate", "rotate", 30.0),
            cmd("transform.scale", "scale", 30.0),
            cmd("transform.mirror", "mirror", 30.0),
            cmd("transform.align", "align", 30.0),
            cmd("transform.stretch", "stretch", 30.0),
            cmd("transform.join", "join", 30.6),
            cmd("transform.explode", "explode", 31.6),
        ],
    },
    PodSpec {
        label: "Category",
        keep: 2,
        fill: 99,
        whole: true,
        // One control: a 90 point box reading Default, then a pencil button, 8 apart.
        items: &[ctl("category.control", 151.2)],
    },
    PodSpec {
        label: "Modify ",
        keep: 4,
        fill: 3,
        whole: false,
        items: &[
            cmd("modify2.trim", "trim", 34.4),
            cmd("modify2.break", "break / split", 38.5),
            cmd("modify2.divide", "divide", 34.2),
            cmd("modify2.extend", "extend", 30.0),
            cmd("modify2.fillet", "fillet", 30.8),
            cmd("modify2.chamfer", "chamfer", 31.7),
            cmd("modify2.offset", "offset", 34.9),
            cmd("modify2.closeshape", "close shape", 38.1),
            cmd("modify2.delete", "delete", 33.8),
        ],
    },
    PodSpec {
        label: "Groups",
        keep: 2,
        fill: 8,
        whole: false,
        items: &[
            cmd("groups.group", "group", 31.3),
            cmd("groups.ungroup", "ungroup", 32.2),
            cmd("groups.addto", "add to", 35.7),
            cmd("groups.editinplace", "edit in place", 39.2),
            cmd("groups.origin", "origin", 34.4),
        ],
    },
    PodSpec {
        label: "Array",
        keep: 2,
        fill: 10,
        whole: false,
        items: &[
            cmd("array.rect", "rect", 30.2),
            cmd("array.polar", "polar", 29.8),
        ],
    },
    PodSpec {
        label: "D.Order",
        keep: 2,
        fill: 9,
        whole: false,
        items: &[
            cmd("dorder.tofront", "to front", 31.8),
            cmd("dorder.forward", "forward", 33.6),
            cmd("dorder.backward", "backward", 34.9),
            cmd("dorder.toback", "to back", 32.6),
        ],
    },
    PodSpec {
        label: "Edit",
        keep: 2,
        fill: 4,
        whole: false,
        items: &[
            cmd("edit.undo", "undo", 30.1),
            cmd("edit.redo", "redo", 30.0),
            cmd("edit.cut", "cut", 30.0),
            cmd("edit.copy", "copy", 30.0),
            cmd("edit.paste", "paste", 29.9),
            ctl("edit.select", 130.0),
        ],
    },
    PodSpec {
        label: "View",
        keep: 2,
        fill: 6,
        whole: false,
        items: &[
            cmd("view.extents", "extents", 30.8),
            cmd("view.window", "window", 32.0),
            cmd("view.previous", "previous", 32.5),
            cmd("view.in", "in", 31.1),
            cmd("view.out", "out", 31.0),
            cmd("view.selected", "selected", 31.9),
            cmd("view.grid", "grid", 30.8),
        ],
    },
];

/// The pods each state shows, by label, in order.
const IDLE: [&str; 6] = ["File", "Create", "Modify", "Annotate", "Edit", "View"];
const SEL: [&str; 8] = [
    "Transform",
    "Category",
    "Modify ",
    "Groups",
    "Array",
    "D.Order",
    "Edit",
    "View",
];
const LINE: [&str; 4] = ["Create", "Category", "Edit", "View"];

fn labels_of(state: &str) -> &'static [&'static str] {
    match state {
        "sel" => &SEL,
        "line" => &LINE,
        _ => &IDLE,
    }
}

fn spec_of(label: &str) -> &'static PodSpec {
    PODS.iter()
        .find(|p| p.label == label)
        .unwrap_or_else(|| panic!("no pod {label}"))
}

/// The commands a state shows, controls included: the count the picture reports.
fn total_of(state: &str) -> usize {
    labels_of(state)
        .iter()
        .map(|l| spec_of(l).items.len())
        .sum()
}

/// The ribbon's colours from a theme, the same way the app takes them: the frame
/// of a pod from the surface and control tokens, its fill from the surface.
fn frame_style(palette: &ThemePalette) -> ModuleFrameStyle {
    ModuleFrameStyle {
        border: palette.surface.border_color.color32().expect("a border"),
        border_width: palette.surface.border_width.px().expect("a border width"),
        label_foreground: palette.control.label_foreground.color32().expect("a label"),
        label_background: palette.control.label_background.color32().expect("a label"),
        fill: Some(palette.surface.background.color32().expect("a surface")),
        shadow: None,
        rim: None,
    }
}

/// The interface highlight, used as the accent of selected and hovered buttons.
fn highlight(palette: &ThemePalette) -> Color32 {
    palette
        .interface_colors()
        .map_or_else(|| palette.control.accent.color32(), |c| Ok(c.highlight))
        .expect("an accent colour")
}

/// A ribbon id no other ribbon in the run has, so its pod state starts fresh.
fn fresh_id() -> Id {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    Id::unique((
        "main_ribbon_picture",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    ))
}

/// Points of a unit-square icon (y down) mapped into `rect`.
fn to_rect(rect: Rect, p: (f32, f32)) -> Pos2 {
    Pos2::new(
        rect.left() + p.0 * rect.width(),
        rect.top() + p.1 * rect.height(),
    )
}

/// Points along a circle arc from `a0` to `a1` (radians, y down), in unit coordinates.
fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
    (0..=16)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / 16.0;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// The strokes of one glyph, in unit coordinates. Simple stand-in art: the
/// commands without their own stroke get a box with a bar through it.
fn strokes(name: &str) -> Vec<Vec<(f32, f32)>> {
    let closed = |mut v: Vec<(f32, f32)>| {
        v.push(v[0]);
        v
    };
    match name {
        "line" => vec![vec![(0.15, 0.85), (0.85, 0.15)]],
        "arc" => vec![arc(0.5, 0.75, 0.6, -std::f32::consts::PI, -0.25)],
        "circle" => vec![closed(arc(0.5, 0.5, 0.38, 0.0, std::f32::consts::TAU))],
        "polyline" => vec![vec![(0.1, 0.8), (0.35, 0.3), (0.6, 0.7), (0.9, 0.2)]],
        "spline" => vec![vec![
            (0.1, 0.85),
            (0.3, 0.25),
            (0.5, 0.6),
            (0.7, 0.35),
            (0.9, 0.15),
        ]],
        "fill" => vec![
            closed(vec![(0.15, 0.2), (0.85, 0.2), (0.85, 0.8), (0.15, 0.8)]),
            vec![(0.15, 0.6), (0.4, 0.8)],
            vec![(0.4, 0.35), (0.65, 0.2)],
            vec![(0.6, 0.8), (0.85, 0.55)],
        ],
        "text" => vec![
            vec![(0.1, 0.9), (0.5, 0.1), (0.9, 0.9)],
            vec![(0.28, 0.6), (0.72, 0.6)],
        ],
        "point" => vec![
            vec![(0.5, 0.42), (0.5, 0.58)],
            vec![(0.42, 0.5), (0.58, 0.5)],
            closed(arc(0.5, 0.5, 0.42, 0.0, std::f32::consts::TAU)),
        ],
        "move" => vec![
            vec![(0.5, 0.1), (0.5, 0.9)],
            vec![(0.1, 0.5), (0.9, 0.5)],
            vec![(0.4, 0.2), (0.5, 0.1), (0.6, 0.2)],
            vec![(0.4, 0.8), (0.5, 0.9), (0.6, 0.8)],
            vec![(0.2, 0.4), (0.1, 0.5), (0.2, 0.6)],
            vec![(0.8, 0.4), (0.9, 0.5), (0.8, 0.6)],
        ],
        "copy" => vec![
            closed(vec![(0.12, 0.12), (0.62, 0.12), (0.62, 0.62), (0.12, 0.62)]),
            closed(vec![(0.38, 0.38), (0.88, 0.38), (0.88, 0.88), (0.38, 0.88)]),
        ],
        "rotate" => vec![
            arc(0.5, 0.5, 0.38, -0.6, 4.4),
            vec![(0.6, 0.12), (0.84, 0.3), (0.5, 0.36)],
        ],
        "mirror" => vec![
            closed(vec![(0.1, 0.85), (0.45, 0.15), (0.45, 0.85)]),
            closed(vec![(0.9, 0.85), (0.55, 0.15), (0.55, 0.85)]),
        ],
        "scale" => vec![
            closed(vec![(0.1, 0.35), (0.6, 0.35), (0.6, 0.85), (0.1, 0.85)]),
            vec![(0.6, 0.35), (0.9, 0.1)],
            vec![(0.7, 0.1), (0.9, 0.1), (0.9, 0.3)],
        ],
        "trim" => vec![
            vec![(0.1, 0.5), (0.4, 0.5)],
            vec![(0.6, 0.5), (0.9, 0.5)],
            vec![(0.5, 0.15), (0.5, 0.35)],
            vec![(0.5, 0.65), (0.5, 0.85)],
        ],
        "extend" => vec![
            vec![(0.1, 0.5), (0.6, 0.5)],
            vec![(0.5, 0.36), (0.66, 0.5), (0.5, 0.64)],
            vec![(0.9, 0.15), (0.9, 0.85)],
        ],
        "delete" => vec![
            vec![(0.18, 0.3), (0.82, 0.3)],
            vec![(0.38, 0.3), (0.38, 0.14), (0.62, 0.14), (0.62, 0.3)],
            vec![(0.28, 0.3), (0.33, 0.88), (0.67, 0.88), (0.72, 0.3)],
        ],
        "undo" => vec![
            arc(0.5, 0.62, 0.36, -std::f32::consts::PI, 0.0),
            vec![(0.14, 0.3), (0.14, 0.58), (0.4, 0.58)],
        ],
        "redo" => vec![
            arc(0.5, 0.62, 0.36, 0.0, std::f32::consts::PI),
            vec![(0.86, 0.3), (0.86, 0.58), (0.6, 0.58)],
        ],
        "paste" => vec![
            closed(vec![(0.18, 0.18), (0.82, 0.18), (0.82, 0.92), (0.18, 0.92)]),
            closed(vec![(0.36, 0.08), (0.64, 0.08), (0.64, 0.26), (0.36, 0.26)]),
        ],
        "pencil" => vec![
            vec![(0.15, 0.85), (0.7, 0.3)],
            vec![(0.7, 0.3), (0.85, 0.15)],
            vec![(0.15, 0.85), (0.1, 0.92), (0.2, 0.9)],
        ],
        _ => vec![
            closed(vec![(0.15, 0.15), (0.85, 0.15), (0.85, 0.85), (0.15, 0.85)]),
            vec![(0.15, 0.5), (0.85, 0.5)],
        ],
    }
}

/// The glyph name of a button key: its last part (`"modify.move"` is `"move"`).
fn glyph_name(key: &str) -> &str {
    key.rsplit('.').next().unwrap_or(key)
}

fn paint_glyph(painter: &egui::Painter, rect: Rect, name: &str, color: Color32) {
    let width = (rect.width() / 20.0 * 1.6).max(1.2);
    for line in strokes(name) {
        let points: Vec<Pos2> = line.into_iter().map(|p| to_rect(rect, p)).collect();
        painter.add(Shape::line(points, Stroke::new(width, color)));
    }
}

fn text_font(ui: &egui::Ui, style: TextStyle) -> FontId {
    ui.style()
        .text_styles
        .get(&style)
        .cloned()
        .unwrap_or_else(|| FontId::proportional(12.0))
}

/// The host: draws each button with the shared state chrome, a glyph and a
/// caption below it, and records where each button was drawn this tick.
struct Host {
    frame: ModuleFrameStyle,
    highlight: Color32,
    caption: bool,
    rects: RefCell<Vec<(String, Rect)>>,
    shown: Cell<usize>,
}

impl Host {
    /// The real width of a button, or the bare 40 point box when captions are hidden.
    fn width_of(&self, key: &str) -> f32 {
        if !self.caption {
            return BUTTON_H;
        }
        PODS.iter()
            .flat_map(|p| p.items.iter())
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("no button {key}"))
            .width
    }
}

impl RibbonHost for Host {
    fn icon_button(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        label: &str,
        selected: bool,
        enabled: bool,
        _disabled_hint: &str,
    ) -> egui::Response {
        let size = Vec2::new(self.width_of(key), BUTTON_H);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        self.rects.borrow_mut().push((key.to_owned(), rect));
        self.shown.set(self.shown.get() + 1);
        let state = IconButtonState {
            on: selected,
            enabled,
            hovered: response.hovered(),
        };
        let fg = paint_state(ui, rect, self.highlight, state);
        let icon = if self.caption {
            Rect::from_min_size(
                Pos2::new(rect.center().x - ICON / 2.0, rect.top() + ICON_TOP),
                Vec2::splat(ICON),
            )
        } else {
            Rect::from_center_size(rect.center(), Vec2::splat(ICON))
        };
        paint_glyph(ui.painter(), icon, glyph_name(key), fg);
        if self.caption {
            ui.painter().text(
                Pos2::new(rect.center().x, icon.bottom()),
                Align2::CENTER_TOP,
                label,
                text_font(ui, TextStyle::Small),
                fg,
            );
        }
        response
    }

    fn button_size(&self) -> Vec2 {
        Vec2::new(BUTTON_H, BUTTON_H)
    }

    fn button_width(&self, _ui: &egui::Ui, key: &str, _label: &str) -> f32 {
        self.width_of(key)
    }

    fn module_frame_style(&self) -> ModuleFrameStyle {
        self.frame.clone()
    }

    fn row_end_gap(&self) -> f32 {
        0.0
    }
}

/// Draws a control: the Category box with its pencil, or the Select box with its arrow.
/// Controls take no click here, so they return no actions.
fn draw_control(ui: &mut egui::Ui, host: &Host, key: &str, width: f32) -> Vec<&'static str> {
    host.shown.set(host.shown.get() + 1);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, BUTTON_H), Sense::hover());
    let painter = ui.painter().clone();
    let font = text_font(ui, TextStyle::Button);
    let ink = ui.visuals().text_color();
    let edge = Stroke::new(host.frame.border_width, host.frame.border);
    if key == "category.control" {
        let bx = Rect::from_min_size(rect.min, Vec2::new(90.0, BUTTON_H));
        painter.rect_stroke(bx, RADIUS, edge, StrokeKind::Inside);
        painter.text(bx.center(), Align2::CENTER_CENTER, "Default", font, ink);
        let pencil = Rect::from_min_max(Pos2::new(rect.left() + 98.0, rect.top()), rect.max);
        let hovered = ui.rect_contains_pointer(pencil);
        let fg = paint_state(
            ui,
            pencil,
            host.highlight,
            IconButtonState {
                on: false,
                enabled: true,
                hovered,
            },
        );
        let icon = Rect::from_center_size(pencil.center(), Vec2::splat(ICON));
        paint_glyph(&painter, icon, "pencil", fg);
    } else {
        painter.rect_stroke(rect, RADIUS, edge, StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, "Select", font, ink);
        let c = Pos2::new(rect.right() - 14.0, rect.center().y);
        let arrow = vec![
            c + Vec2::new(-4.0, -2.0),
            c + Vec2::new(0.0, 2.0),
            c + Vec2::new(4.0, -2.0),
        ];
        painter.add(Shape::line(arrow, Stroke::new(1.5, ink)));
    }
    Vec::new()
}

/// The pods of `labels`, with their items: buttons selected by `armed`, and controls drawn by `draw_control`.
fn pods_for<'a>(
    labels: &[&'static str],
    armed: Option<&'static str>,
    host: &'a Host,
) -> Vec<SlidingPod<'a, &'static str>> {
    labels
        .iter()
        .map(|label| {
            let spec = spec_of(label);
            let items = spec
                .items
                .iter()
                .map(|c| {
                    if c.control {
                        let (key, width) = (c.key, c.width);
                        SlidingItem::Control {
                            width,
                            render: Box::new(move |ui: &mut egui::Ui| {
                                draw_control(ui, host, key, width)
                            }),
                        }
                    } else {
                        SlidingItem::Button(RibbonButton {
                            key: c.key,
                            label: c.caption,
                            action: c.key,
                            selected: armed == Some(c.key),
                            // Redo is off, as it is with nothing undone.
                            enabled: c.key != "edit.redo",
                            disabled_hint: "",
                            flyout: None,
                        })
                    }
                })
                .collect();
            SlidingPod {
                label: spec.label,
                items,
                keep: spec.keep,
                fill: spec.fill,
                whole: spec.whole,
            }
        })
        .collect()
}

/// Where a pointer goes: a fixed place, a command by its key, the first shown
/// command whose key starts with a prefix, or the side arrow of the pod whose
/// keys start with a prefix (just right of its last shown command).
#[derive(Clone, Copy, Debug)]
enum Aim {
    At(f32, f32),
    Cmd(&'static str),
    First(&'static str),
    Arrow(&'static str),
}

/// One beat of a scripted run. Times are in seconds.
#[derive(Clone, Copy, Debug)]
enum Beat {
    /// The pointer stays where it is.
    Hold(f64),
    /// The pointer moves straight at a steady speed.
    Sweep(Aim, f64),
    /// The pointer eases to its aim.
    Glide(Aim, f64),
    /// The pointer clicks its aim: down, then up 0.08 s later.
    Click(Aim),
}

/// One ribbon being drawn: its context, its frame and colours, its width, and the last tick's output.
struct Rig {
    ctx: egui::Context,
    frame: ModuleFrameStyle,
    highlight: Color32,
    ppp: f32,
    width: f32,
    id: Id,
    now: f64,
    atlas: Option<ColorImage>,
    shapes: Vec<egui::epaint::ClippedShape>,
    rect: Rect,
    /// Where the pointer is now, if it is over the picture.
    pointer: Option<Pos2>,
    /// The armed command, by key. Armed `create.line` shows the line state.
    armed: Option<&'static str>,
    /// The state the pods start from: `idle` or `sel`.
    state: &'static str,
    caption: bool,
    styles: Vec<(&'static str, PodStyle)>,
    /// Each button drawn by the last tick, by key, with its rectangle.
    rects: Vec<(String, Rect)>,
    /// Commands drawn by the last tick.
    shown: usize,
    /// The pod open now, by label.
    open: Option<&'static str>,
}

impl Rig {
    fn new(
        palette: &ThemePalette,
        look: &Look,
        width: f32,
        state: &'static str,
        caption: bool,
    ) -> Self {
        Self {
            ctx: themed(palette, look),
            frame: frame_style(palette),
            highlight: highlight(palette),
            ppp: look.ppp,
            width,
            id: fresh_id(),
            now: 0.0,
            atlas: None,
            shapes: Vec::new(),
            rect: Rect::ZERO,
            pointer: None,
            armed: None,
            state,
            caption,
            styles: Vec::new(),
            rects: Vec::new(),
            shown: 0,
            open: None,
        }
    }

    fn size(&self) -> Vec2 {
        Vec2::new(self.width, CANVAS_H)
    }

    /// One pass of the ribbon at `now`, with `events`.
    fn tick(&mut self, events: Vec<Event>) {
        // Clicking line shows the line state: its pods and its morph.
        let state = if self.armed == Some("create.line") {
            "line"
        } else {
            self.state
        };
        let host = Host {
            frame: self.frame.clone(),
            highlight: self.highlight,
            caption: self.caption,
            rects: RefCell::new(Vec::new()),
            shown: Cell::new(0),
        };
        let morphs = [("Category", "Modify")];
        let options = SlidingRibbonOptions {
            width: self.width - 2.0 * ROW_INSET,
            morphs: &morphs,
            pod_styles: &self.styles,
            quiet: false,
            frozen: false,
            icon_mid: self.caption.then_some(ICON_TOP + ICON / 2.0),
        };
        let input = egui::RawInput {
            time: Some(self.now),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size())),
            events,
            ..Default::default()
        };
        let row_id = self.id;
        let labels = labels_of(state);
        let armed = self.armed;
        let mut result: Option<SlidingRibbonOutput<&'static str>> = None;
        let mut out = self.ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            let mut row = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(ROW_INSET, ROW_TOP),
                Vec2::new(self.width - 2.0 * ROW_INSET, ROW_ZONE),
            )));
            let pods = pods_for(labels, armed, &host);
            result = Some(ribbon_panel_sliding(
                &mut row, row_id, pods, &options, &host,
            ));
        });
        let result = result.expect("the row drew");
        self.rects = host.rects.into_inner();
        self.shown = host.shown.get();
        self.rect = result.rect;
        self.open = result.open;
        // Only Create and Modify commands arm; clicking the armed one again lets go.
        for action in result.actions {
            if action.starts_with("create.")
                || action.starts_with("modify.")
                || action.starts_with("modify2.")
            {
                self.armed = if self.armed == Some(action) {
                    None
                } else {
                    Some(action)
                };
            }
        }
        merge_textures(&mut self.atlas, &out);
        out.textures_delta.clear();
        self.shapes = std::mem::take(&mut out.shapes);
    }

    /// Where an aim is this tick.
    fn resolve(&self, aim: Aim) -> Pos2 {
        match aim {
            Aim::At(x, y) => Pos2::new(x, y),
            Aim::Cmd(key) => self
                .rects
                .iter()
                .find(|(k, _)| k.as_str() == key)
                .map(|(_, r)| r.center())
                .unwrap_or_else(|| panic!("{key} is not shown")),
            Aim::First(prefix) => self
                .rects
                .iter()
                .find(|(k, _)| k.starts_with(prefix))
                .map(|(_, r)| r.center())
                .unwrap_or_else(|| panic!("nothing with {prefix} is shown")),
            Aim::Arrow(prefix) => {
                let last = self
                    .rects
                    .iter()
                    .filter(|(k, _)| k.starts_with(prefix))
                    .map(|(_, r)| *r)
                    .max_by(|a, b| a.right().total_cmp(&b.right()))
                    .unwrap_or_else(|| panic!("{prefix} has nothing shown"));
                let mid = if self.caption {
                    ICON_TOP + ICON / 2.0
                } else {
                    BUTTON_H / 2.0
                };
                // The arrow sits 13 points in from the pod's right edge: 5 past its last command.
                Pos2::new(last.right() + 5.0, last.top() + mid)
            }
        }
    }

    /// Text of the triangles of the last tick, for the rasterizer.
    fn triangles(&self) -> String {
        triangle_text(&self.ctx, self.shapes.clone(), self.size(), self.ppp)
    }

    /// The font atlas as bytes, for the rasterizer.
    fn atlas_bytes(&self) -> Vec<u8> {
        let atlas = self.atlas.as_ref().expect("the font atlas");
        let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
        bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
        bytes
    }

    /// Ticks the ribbon through `secs` at the sub-frame step, with no pointer events.
    fn idle(&mut self, secs: f64) {
        let ticks = (secs / SUB).round() as usize;
        for _ in 0..ticks {
            self.tick(Vec::new());
            self.now += SUB;
        }
    }

    /// Starts the ribbon's pods afresh, drawn once so its commands exist before the first beat aims at them.
    fn reset(&mut self) {
        self.id = fresh_id();
        self.tick(Vec::new());
        self.now += SUB;
    }

    /// Warms the font atlas: each state at 1900 wide, so the captions are drawn
    /// before any picture is dumped. The rig keeps its own state and width.
    fn warm_up(&mut self) {
        let (width, state, armed) = (self.width, self.state, self.armed);
        self.width = 1900.0;
        for (s, a) in [("idle", None), ("sel", None), ("idle", Some("create.line"))] {
            self.state = s;
            self.armed = a;
            self.idle(0.1);
        }
        self.width = width;
        self.state = state;
        self.armed = armed;
    }
}

/// Plays `beats` on `rig` at the sub-frame step, from the pointer's current place.
/// `on_frame` runs after each display frame with the frame's index.
fn play(rig: &mut Rig, beats: &[Beat], mut on_frame: impl FnMut(&mut Rig, usize)) {
    let mut frame = 0usize;
    let mut sub_in_frame = 0usize;
    for beat in beats {
        let mut from = rig.pointer;
        let mut to: Option<Pos2> = None;
        let mut elapsed = 0.0;
        let mut pressed = false;
        let duration = beat_secs(*beat);
        let mut ticks_left = (duration / SUB).round() as usize;
        loop {
            let mut events = Vec::new();
            if let Beat::Sweep(aim, _) | Beat::Glide(aim, _) | Beat::Click(aim) = *beat {
                if to.is_none() {
                    let target = rig.resolve(aim);
                    to = Some(target);
                    // A pointer that is not over the picture yet arrives where it is aimed.
                    if from.is_none() {
                        from = Some(target);
                    }
                }
                let (a, b) = (from.unwrap(), to.unwrap());
                let t = (elapsed / duration).min(1.0) as f32;
                let f = match *beat {
                    Beat::Sweep(..) => t,
                    _ => t * t * (3.0 - 2.0 * t),
                };
                let pos = Pos2::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
                rig.pointer = Some(pos);
                events.push(Event::PointerMoved(pos));
                if matches!(*beat, Beat::Click(_)) && !pressed {
                    pressed = true;
                    events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    });
                }
                if matches!(*beat, Beat::Click(_)) && elapsed > 0.0 && ticks_left == 1 {
                    events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    });
                }
            }
            rig.tick(events);
            rig.now += SUB;
            elapsed += SUB;
            sub_in_frame += 1;
            if sub_in_frame == SUBS_PER_FRAME {
                sub_in_frame = 0;
                on_frame(rig, frame);
                frame += 1;
            }
            if ticks_left <= 1 {
                break;
            }
            ticks_left -= 1;
        }
        // Keep the final place of a glide, so the next beat starts from it.
        if let Some(p) = to {
            rig.pointer = Some(p);
        }
    }
}

/// The seconds a beat takes.
fn beat_secs(beat: Beat) -> f64 {
    match beat {
        Beat::Hold(t) | Beat::Sweep(_, t) | Beat::Glide(_, t) => t,
        Beat::Click(_) => 0.08,
    }
}

/// Writes the triangles, the atlas and the meta (rectangle, pointer, commands shown) of the rig to `dir/stem.*`.
fn write_still(rig: &Rig, state: &str, dir: &Path, stem: &str) {
    let mut meta = String::new();
    let _ = writeln!(
        meta,
        "rect {} {} {} {}",
        rig.rect.left(),
        rig.rect.top(),
        rig.rect.right(),
        rig.rect.bottom()
    );
    match rig.pointer {
        Some(p) => {
            let _ = writeln!(meta, "pointer {} {}", p.x, p.y);
        }
        None => meta.push_str("pointer none\n"),
    }
    let _ = writeln!(meta, "shown {} of {}", rig.shown, total_of(state));
    std::fs::write(dir.join(format!("{stem}.tri")), rig.triangles()).expect("triangles");
    std::fs::write(dir.join(format!("{stem}.atlas")), rig.atlas_bytes()).expect("atlas");
    std::fs::write(dir.join(format!("{stem}.meta")), meta).expect("meta");
}

/// One settled still: its name in the picture files, its width, its state, its
/// beats, and what it starts with.
struct Still {
    name: &'static str,
    width: f32,
    state: &'static str,
    armed: Option<&'static str>,
    caption: bool,
    category_frame: bool,
    beats: Vec<Beat>,
}

fn still(name: &'static str, width: f32, state: &'static str, beats: Vec<Beat>) -> Still {
    Still {
        name,
        width,
        state,
        armed: None,
        caption: true,
        category_frame: false,
        beats,
    }
}

/// The settled stills, in order. "Modify open" holds the pointer on Modify's first
/// command, then re-aims once the pod has opened and reflowed.
fn still_rows() -> Vec<Still> {
    use Aim::{Arrow, At, First};
    use Beat::{Click, Glide, Hold};
    let open_modify = || {
        vec![
            Glide(First("modify."), 0.3),
            Hold(0.6),
            Glide(First("modify."), 0.2),
            Hold(1.2),
        ]
    };
    vec![
        still("1-idle-1400-rest", 1400.0, "idle", vec![Hold(0.8)]),
        still("2-idle-1400-modify-open", 1400.0, "idle", open_modify()),
        still(
            "3-idle-1400-edit-by-arrow",
            1400.0,
            "idle",
            // Straight to the click: a rest on the arrow would open the pod first.
            vec![
                Click(Arrow("edit.")),
                Hold(0.3),
                Glide(At(700.0, 120.0), 0.4),
                Hold(1.0),
            ],
        ),
        still("4-idle-1024-rest", 1024.0, "idle", vec![Hold(0.8)]),
        still("5-idle-1024-modify-open", 1024.0, "idle", open_modify()),
        still("6-idle-1900-rest", 1900.0, "idle", vec![Hold(0.8)]),
        Still {
            armed: Some("create.line"),
            ..still("7-line-1400-rest", 1400.0, "idle", vec![Hold(0.8)])
        },
        Still {
            category_frame: true,
            ..still("8-sel-1400-rest", 1400.0, "sel", vec![Hold(0.8)])
        },
        still("9-sel-1024-rest", 1024.0, "sel", vec![Hold(0.8)]),
        Still {
            caption: false,
            ..still("10-idle-1400-no-captions", 1400.0, "idle", vec![Hold(0.8)])
        },
        Still {
            armed: Some("modify.explode"),
            ..still(
                "11-idle-1024-explode-selected",
                1024.0,
                "idle",
                vec![Hold(0.8)],
            )
        },
    ]
}

/// The moving run at 1400 wide: a fast crossing up and back down with nothing
/// opened, a rest on Modify, on to Edit, back to the drawing, a rest on Create,
/// a click on line, then a click on line again to let go.
fn moving_script() -> Vec<Beat> {
    use Aim::{At, Cmd, First};
    use Beat::{Click, Glide, Hold, Sweep};
    vec![
        Glide(At(700.0, 170.0), 0.1),
        Sweep(At(700.0, 2.0), 0.2),
        Sweep(At(700.0, 170.0), 0.3),
        Glide(First("modify."), 0.5),
        Hold(0.3),
        Glide(First("modify."), 0.3),
        Hold(0.6),
        Glide(First("modify."), 0.2),
        Hold(1.2),
        Glide(First("edit."), 0.8),
        Hold(1.2),
        Glide(At(700.0, 120.0), 0.6),
        Hold(0.8),
        Glide(First("create."), 0.5),
        Hold(1.2),
        Click(Cmd("create.line")),
        Hold(1.2),
        Glide(Cmd("create.line"), 0.5),
        Hold(0.4),
        Click(Cmd("create.line")),
        Hold(0.8),
        Glide(At(700.0, 120.0), 0.5),
        Hold(0.8),
    ]
}

#[test]
#[ignore = "writes main ribbon picture dumps; set MAIN_RIBBON_PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_main_ribbon_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("MAIN_RIBBON_PICTURE_DIR"),
        std::env::var_os("PICTURE_GRAPHITE"),
    ) else {
        return;
    };
    let dir = PathBuf::from(dir);
    let stills = dir.join("stills");
    let moving = dir.join("moving");
    std::fs::create_dir_all(&stills).expect("the stills folder");
    std::fs::create_dir_all(&moving).expect("the moving folder");
    let graphite = std::fs::read_to_string(graphite).expect("the Graphite theme file");
    let graphite: ThemePalette = serde_json::from_str(&graphite).expect("a theme");
    let themes = [
        ("graphite", graphite),
        ("dark", ThemePalette::dark()),
        ("light", ThemePalette::light()),
    ];
    let shot = &LOOKS[1];
    for (theme, palette) in &themes {
        for row in still_rows() {
            let mut rig = Rig::new(palette, shot, row.width, row.state, row.caption);
            rig.warm_up();
            rig.armed = row.armed;
            if row.category_frame {
                rig.styles = vec![(
                    "Category",
                    PodStyle {
                        border: Some(rig.highlight),
                        ..PodStyle::default()
                    },
                )];
            }
            rig.reset();
            play(&mut rig, &row.beats, |_, _| {});
            let stem = format!("{}_{theme}_{}", row.name, shot.name);
            let state = if row.armed == Some("create.line") {
                "line"
            } else {
                row.state
            };
            write_still(&rig, state, &stills, &stem);
        }
    }
    // The moving run: one continuous ribbon, Graphite, 125%, 1400 wide, captions on.
    let (_, graphite) = &themes[0];
    let mut rig = Rig::new(graphite, shot, 1400.0, "idle", true);
    rig.warm_up();
    rig.reset();
    let mut timeline = String::new();
    play(&mut rig, &moving_script(), |rig, index| {
        let time = index as f64 * FRAME;
        let name = format!("frame_{index:03}");
        std::fs::write(moving.join(format!("{name}.tri")), rig.triangles()).expect("triangles");
        let p = rig
            .pointer
            .map_or("none".to_owned(), |p| format!("{},{}", p.x, p.y));
        let _ = writeln!(
            timeline,
            "{index}\t{time:.3}\t{p}\t{}\t{}",
            rig.armed.unwrap_or("none"),
            rig.open.map_or("none", str::trim)
        );
    });
    std::fs::write(moving.join("atlas.atlas"), rig.atlas_bytes()).expect("atlas");
    std::fs::write(moving.join("timeline.txt"), timeline).expect("timeline");
}
