//! Offscreen pictures of the sliding mode of the mini ribbon: settled stills and
//! one moving run, drawn by the real ribbon from real pointer events. Nothing
//! opens a window. The ignored test writes triangles, font atlases and a
//! timeline; `docs/render/sliding-pods-pictures.py` draws them. Run:
//!
//! ```text
//! SLIDING_PICTURE_DIR=<dir> PICTURE_GRAPHITE=<SDB docs/design/themes/graphite.json>
//!     cargo test --lib dump_sliding_pictures -- --ignored
//! ```

use super::super::tests::{merge_textures, themed, triangle_text, Look, LOOKS};
use crate::mini_ribbon::{
    show_sliding_floating, GlyphPainter, MiniRibbonGroup, MiniRibbonItem, MiniRibbonStyle,
    MiniRibbonTheme, SlidingGroup, SlidingOptions,
};
use crate::theme::ThemePalette;
use egui::epaint::ColorImage;
use egui::{Color32, Event, Id, Key, PointerButton, Pos2, Rect, Shape, Stroke, Vec2};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Space around the ribbon in the picture, in points.
const MARGIN: f32 = 16.0;
/// The picture's height in points: the ribbon row plus room for the whole pointer below it.
const CANVAS_H: f32 = 170.0;
/// One display frame, and the time step inside it that the ribbon sees.
const FRAME: f64 = 0.040;
const SUB: f64 = 0.004;

/// The 23 Symbol Editor commands, in the four groups the Symbol Editor has.
/// Each id is also its glyph key.
fn commands(armed: Option<&'static str>) -> Vec<MiniRibbonGroup<&'static str>> {
    const GROUPS: [(&str, &[(&str, &str)]); 4] = [
        (
            "Create",
            &[
                ("c.line", "line"),
                ("c.arc", "arc"),
                ("c.circle", "circle"),
                ("c.polyline", "polyline"),
                ("c.spline", "spline"),
                ("c.fill", "fill"),
                ("c.text", "text"),
                ("c.point", "point"),
            ],
        ),
        (
            "Modify",
            &[
                ("m.move", "move"),
                ("m.copy", "copy"),
                ("m.rotate", "rotate"),
                ("m.mirror", "mirror"),
                ("m.scale", "scale"),
                ("m.trim", "trim"),
                ("m.extend", "extend"),
                ("m.delete", "delete"),
            ],
        ),
        (
            "Symbol",
            &[
                ("s.insertion", "insertion"),
                ("s.attach", "attach"),
                ("s.fit", "fit"),
            ],
        ),
        (
            "Edit",
            &[
                ("e.undo", "undo"),
                ("e.redo", "redo"),
                ("e.copy", "copy"),
                ("e.paste", "paste"),
            ],
        ),
    ];
    GROUPS
        .iter()
        .map(|&(label, items)| MiniRibbonGroup {
            label,
            items: items
                .iter()
                .map(|&(id, text)| MiniRibbonItem {
                    id,
                    glyph: id,
                    label: text,
                    tooltip: "",
                    action: id,
                    selected: Some(id) == armed,
                    // Redo is off, as it is with nothing undone.
                    enabled: id != "e.redo",
                    flyout: Vec::new(),
                })
                .collect(),
        })
        .collect()
}

/// Create and Modify keep two commands and fill last; the others are unlisted.
const SLIDING: [SlidingGroup; 2] = [
    SlidingGroup {
        label: "Create",
        keep: 2,
        fill: 0,
    },
    SlidingGroup {
        label: "Modify",
        keep: 2,
        fill: 0,
    },
];

/// A ribbon id no other ribbon in the run has, so its pod state starts fresh.
fn fresh_id() -> Id {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    Id::unique((
        "sliding_picture",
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

/// The strokes of one command's icon, in unit coordinates. Simple, one-line art.
fn strokes(key: &str) -> Vec<Vec<(f32, f32)>> {
    let closed = |mut v: Vec<(f32, f32)>| {
        v.push(v[0]);
        v
    };
    match key {
        "c.line" => vec![vec![(0.15, 0.85), (0.85, 0.15)]],
        "c.arc" => vec![arc(0.5, 0.75, 0.6, -std::f32::consts::PI, -0.25)],
        "c.circle" => vec![closed(arc(0.5, 0.5, 0.38, 0.0, std::f32::consts::TAU))],
        "c.polyline" => vec![vec![(0.1, 0.8), (0.35, 0.3), (0.6, 0.7), (0.9, 0.2)]],
        "c.spline" => vec![vec![
            (0.1, 0.85),
            (0.3, 0.25),
            (0.5, 0.6),
            (0.7, 0.35),
            (0.9, 0.15),
        ]],
        "c.fill" => vec![
            closed(vec![(0.15, 0.2), (0.85, 0.2), (0.85, 0.8), (0.15, 0.8)]),
            vec![(0.15, 0.6), (0.4, 0.8)],
            vec![(0.4, 0.35), (0.65, 0.2)],
            vec![(0.6, 0.8), (0.85, 0.55)],
        ],
        "c.text" => vec![
            vec![(0.1, 0.9), (0.5, 0.1), (0.9, 0.9)],
            vec![(0.28, 0.6), (0.72, 0.6)],
        ],
        "c.point" => vec![
            vec![(0.5, 0.42), (0.5, 0.58)],
            vec![(0.42, 0.5), (0.58, 0.5)],
            closed(arc(0.5, 0.5, 0.42, 0.0, std::f32::consts::TAU)),
        ],
        "m.move" => vec![
            vec![(0.5, 0.1), (0.5, 0.9)],
            vec![(0.1, 0.5), (0.9, 0.5)],
            vec![(0.4, 0.2), (0.5, 0.1), (0.6, 0.2)],
            vec![(0.4, 0.8), (0.5, 0.9), (0.6, 0.8)],
            vec![(0.2, 0.4), (0.1, 0.5), (0.2, 0.6)],
            vec![(0.8, 0.4), (0.9, 0.5), (0.8, 0.6)],
        ],
        "m.copy" => vec![
            closed(vec![(0.12, 0.12), (0.62, 0.12), (0.62, 0.62), (0.12, 0.62)]),
            closed(vec![(0.38, 0.38), (0.88, 0.38), (0.88, 0.88), (0.38, 0.88)]),
        ],
        "m.rotate" => vec![
            arc(0.5, 0.5, 0.38, -0.6, 4.4),
            vec![(0.6, 0.12), (0.84, 0.3), (0.5, 0.36)],
        ],
        "m.mirror" => vec![
            closed(vec![(0.1, 0.85), (0.45, 0.15), (0.45, 0.85)]),
            closed(vec![(0.9, 0.85), (0.55, 0.15), (0.55, 0.85)]),
        ],
        "m.scale" => vec![
            closed(vec![(0.1, 0.35), (0.6, 0.35), (0.6, 0.85), (0.1, 0.85)]),
            vec![(0.6, 0.35), (0.9, 0.1)],
            vec![(0.7, 0.1), (0.9, 0.1), (0.9, 0.3)],
        ],
        "m.trim" => vec![
            vec![(0.1, 0.5), (0.4, 0.5)],
            vec![(0.6, 0.5), (0.9, 0.5)],
            vec![(0.5, 0.15), (0.5, 0.35)],
            vec![(0.5, 0.65), (0.5, 0.85)],
        ],
        "m.extend" => vec![
            vec![(0.1, 0.5), (0.6, 0.5)],
            vec![(0.5, 0.36), (0.66, 0.5), (0.5, 0.64)],
            vec![(0.9, 0.15), (0.9, 0.85)],
        ],
        "m.delete" => vec![
            vec![(0.18, 0.3), (0.82, 0.3)],
            vec![(0.38, 0.3), (0.38, 0.14), (0.62, 0.14), (0.62, 0.3)],
            vec![(0.28, 0.3), (0.33, 0.88), (0.67, 0.88), (0.72, 0.3)],
        ],
        "s.insertion" => vec![
            closed(arc(0.5, 0.5, 0.36, 0.0, std::f32::consts::TAU)),
            vec![(0.5, 0.1), (0.5, 0.9)],
            vec![(0.1, 0.5), (0.9, 0.5)],
        ],
        "s.attach" => vec![
            vec![(0.1, 0.85), (0.4, 0.5), (0.9, 0.15)],
            closed(vec![(0.06, 0.8), (0.2, 0.8), (0.2, 0.94), (0.06, 0.94)]),
            closed(vec![(0.8, 0.06), (0.94, 0.06), (0.94, 0.2), (0.8, 0.2)]),
        ],
        "s.fit" => vec![
            vec![(0.1, 0.32), (0.1, 0.1), (0.32, 0.1)],
            vec![(0.68, 0.1), (0.9, 0.1), (0.9, 0.32)],
            vec![(0.1, 0.68), (0.1, 0.9), (0.32, 0.9)],
            vec![(0.68, 0.9), (0.9, 0.9), (0.9, 0.68)],
        ],
        "e.undo" => vec![
            arc(0.5, 0.62, 0.36, -std::f32::consts::PI, 0.0),
            vec![(0.14, 0.3), (0.14, 0.58), (0.4, 0.58)],
        ],
        "e.redo" => vec![
            arc(0.5, 0.62, 0.36, 0.0, std::f32::consts::PI),
            vec![(0.86, 0.3), (0.86, 0.58), (0.6, 0.58)],
        ],
        "e.copy" => vec![
            closed(vec![(0.2, 0.12), (0.7, 0.12), (0.7, 0.62), (0.2, 0.62)]),
            closed(vec![(0.36, 0.36), (0.86, 0.36), (0.86, 0.88), (0.36, 0.88)]),
        ],
        "e.paste" => vec![
            closed(vec![(0.18, 0.18), (0.82, 0.18), (0.82, 0.92), (0.18, 0.92)]),
            closed(vec![(0.36, 0.08), (0.64, 0.08), (0.64, 0.26), (0.36, 0.26)]),
        ],
        _ => Vec::new(),
    }
}

/// The glyph painter for the ribbon: every command has its icon, in `color`.
fn glyph(
    painter: &egui::Painter,
    _: &egui::Context,
    rect: Rect,
    key: &str,
    color: Color32,
) -> bool {
    let lines = strokes(key);
    if lines.is_empty() {
        return false;
    }
    let width = (rect.width() / 20.0 * 1.6).max(1.2);
    for line in lines {
        let points: Vec<Pos2> = line.into_iter().map(|p| to_rect(rect, p)).collect();
        painter.add(Shape::line(points, Stroke::new(width, color)));
    }
    true
}

/// The ribbon's colours from a theme: the surface, border and label colours of
/// its control and surface tokens, and the interface highlight as the accent.
fn ribbon_theme(palette: &ThemePalette) -> MiniRibbonTheme {
    let accent = palette
        .interface_colors()
        .map_or_else(|| palette.control.accent.color32(), |c| Ok(c.highlight))
        .expect("an accent colour");
    MiniRibbonTheme {
        surface: palette.surface.background.color32().expect("a surface"),
        border: palette.surface.border_color.color32().expect("a border"),
        border_width: palette.surface.border_width.px().expect("a border width"),
        label_foreground: palette.control.label_foreground.color32().expect("a label"),
        label_background: palette.control.label_background.color32().expect("a label"),
        tool_accent: accent,
    }
}

/// Where a pointer goes: a fixed place, a command by id, the first shown command
/// with a prefix (its group's first command in the layout as it is now), or a pod
/// by its label (its side arrow when it hides commands, else its first shown command).
#[derive(Clone, Copy, Debug)]
enum Aim {
    At(f32, f32),
    Command(&'static str),
    First(&'static str),
    /// A command by id where it is shown, else the first shown command with a prefix.
    Or(&'static str, &'static str),
    Pod(&'static str),
}

/// One beat of a scripted run. Times are in seconds.
#[derive(Clone, Copy, Debug)]
enum Beat {
    /// The pointer stays where it is.
    Hold(f64),
    /// The pointer moves straight at a steady speed (a sweep).
    Sweep(Aim, f64),
    /// The pointer eases to its aim.
    Glide(Aim, f64),
    /// The pointer clicks its aim: down, then up 0.08 s later.
    Click(Aim),
    /// The keyboard presses a key once.
    Key(Key),
}

/// The caption for each phase of the moving run, in order. A phase starts when its
/// event happens on screen, and its caption stays until the next phase starts.
const CAPTIONS: [&str; 10] = [
    "At rest. Each small arrow means the pod holds more.",
    "The pointer crosses without stopping. Nothing opens.",
    "It stops on Create, and Create opens around it.",
    "One click on spline. It stays lit.",
    "It stops on Modify. Create shrinks but keeps spline.",
    "It stops on Edit, and Edit opens to the left.",
    "The pointer leaves, and everything goes back.",
    "A click on the side arrow opens Modify and holds it.",
    "It stays open with the pointer away.",
    "A click elsewhere closes it.",
];

/// One ribbon being drawn: its context, its theme and width, and the last frame's output.
struct Rig {
    ctx: egui::Context,
    theme: MiniRibbonTheme,
    ppp: f32,
    width: f32,
    id: Id,
    now: f64,
    atlas: Option<ColorImage>,
    shapes: Vec<egui::epaint::ClippedShape>,
    rect: Rect,
    /// Where the pointer is now, if it is over the picture.
    pointer: Option<Pos2>,
    armed: Option<&'static str>,
    phase: usize,
    caption: &'static str,
}

impl Rig {
    /// A rig with its own pods. Hover hints show only when `hints` is set: the
    /// stills leave them out, the moving picture keeps them.
    fn new(palette: &ThemePalette, look: &Look, width: f32, hints: bool) -> Self {
        let ctx = themed(palette, look);
        if !hints {
            ctx.global_style_mut(|s| s.interaction.tooltip_delay = 1.0e6);
        }
        Self {
            ctx,
            theme: ribbon_theme(palette),
            ppp: look.ppp,
            width,
            id: fresh_id(),
            now: 0.0,
            atlas: None,
            shapes: Vec::new(),
            rect: Rect::ZERO,
            pointer: None,
            armed: None,
            phase: 0,
            caption: CAPTIONS[0],
        }
    }

    fn size(&self) -> Vec2 {
        Vec2::new(self.width + 2.0 * MARGIN, CANVAS_H)
    }

    /// One pass of the ribbon at `now`, with `events`. Keeps its shapes and any new
    /// atlas pieces, and arms or lets go of the tool each command it returns names.
    fn tick(&mut self, events: Vec<Event>) {
        let groups = commands(self.armed);
        let style = MiniRibbonStyle::default();
        let glyphs: GlyphPainter<'_> = &glyph;
        let options = SlidingOptions {
            groups: &SLIDING,
            quiet: false,
            frozen: false,
        };
        let input = egui::RawInput {
            time: Some(self.now),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size())),
            events,
            ..Default::default()
        };
        let mut rect = Rect::ZERO;
        let mut actions = Vec::new();
        let mut out = self.ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            let shown = show_sliding_floating(
                ui,
                self.id,
                Pos2::new(MARGIN, MARGIN),
                self.width,
                &groups,
                &style,
                &self.theme,
                glyphs,
                &options,
            );
            rect = shown.rect;
            actions = shown.actions;
        });
        // Only Create and Modify commands arm; clicking the armed one again lets go.
        for action in actions {
            if action.starts_with("c.") || action.starts_with("m.") {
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
        self.rect = rect;
    }

    /// Where the test hook put each command's and pod's arrow this tick.
    fn centres(&self) -> Vec<(&'static str, Pos2)> {
        self.ctx
            .data(|d| d.get_temp(self.id.with("centres")))
            .unwrap_or_default()
    }

    /// The pod edges this tick: label, left edge, and width.
    fn edges(&self) -> Vec<(&'static str, f32, f32)> {
        self.ctx
            .data(|d| d.get_temp(self.id.with("edges")))
            .unwrap_or_default()
    }

    /// Reads the ribbon's state after a display frame and moves the caption on when
    /// its event has started: a pod has opened or closed, spline is armed, or the
    /// pointer has left.
    fn observe(&mut self) {
        let open: Option<&'static str> = self
            .ctx
            .data(|d| d.get_temp(self.id.with("open")))
            .flatten();
        let in_ribbon = self.pointer.is_some_and(|p| self.rect.contains(p));
        let next = match self.phase {
            0 if in_ribbon => 1,
            1 if open == Some("Create") => 2,
            2 if self.armed == Some("c.spline") => 3,
            3 if open == Some("Modify") => 4,
            4 if open == Some("Edit") => 5,
            5 if open.is_none() => 6,
            6 if open == Some("Modify") => 7,
            7 if !in_ribbon => 8,
            8 if open.is_none() => 9,
            p => p,
        };
        if next != self.phase {
            self.phase = next;
            self.caption = CAPTIONS[next];
        }
    }

    fn resolve(&self, aim: Aim) -> Pos2 {
        let centres = self.centres();
        match aim {
            Aim::At(x, y) => Pos2::new(x, y),
            Aim::Command(id) => centres
                .iter()
                .find(|(k, _)| *k == id)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("{id} is not shown")),
            Aim::Or(id, prefix) => centres
                .iter()
                .find(|(k, _)| *k == id)
                .or_else(|| centres.iter().find(|(k, _)| k.starts_with(prefix)))
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("nothing with {prefix} is shown")),
            Aim::First(prefix) => centres
                .iter()
                .find(|(k, _)| k.starts_with(prefix))
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("nothing with {prefix} is shown")),
            Aim::Pod(label) => centres
                .iter()
                .find(|(k, _)| *k == label)
                .or_else(|| {
                    // No arrow: the pod's first shown command.
                    let prefix = match label {
                        "Create" => "c.",
                        "Modify" => "m.",
                        "Symbol" => "s.",
                        _ => "e.",
                    };
                    centres.iter().find(|(k, _)| k.starts_with(prefix))
                })
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("{label} has nothing shown")),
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

    /// Starts the ribbon's pods afresh at the current width, drawn once so its
    /// command places exist before the first beat aims at them.
    fn reset(&mut self) {
        self.id = fresh_id();
        self.tick(Vec::new());
        self.now += SUB;
    }

    /// Warms the font atlas: every command shown at once, so each caption is drawn
    /// before any picture is dumped.
    fn warm_up(&mut self) {
        let width = self.width;
        self.width = 900.0;
        self.idle(0.4);
        self.width = width;
    }
}

/// Plays `beats` on `rig` at the sub-frame step, from the pointer's current place.
/// `on_frame` runs after each display frame (every ten sub-steps) with the frame's
/// index. Returns nothing; the rig keeps the pointer's place at the end.
fn play(rig: &mut Rig, beats: &[Beat], mut on_frame: impl FnMut(&mut Rig, usize)) {
    let mut frame = 0usize;
    let mut sub_in_frame = 0usize;
    for beat in beats {
        let mut from = rig.pointer;
        let mut to = None;
        let mut elapsed = 0.0;
        let mut pressed = false;
        let duration = beat_secs(*beat);
        let mut ticks_left = (duration / SUB).round() as usize;
        loop {
            let mut events = Vec::new();
            match *beat {
                Beat::Hold(_) => {}
                Beat::Key(key) => {
                    if elapsed == 0.0 {
                        events.push(Event::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
                Beat::Sweep(aim, _) | Beat::Glide(aim, _) | Beat::Click(aim) => {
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
            }
            rig.tick(events);
            rig.now += SUB;
            elapsed += SUB;
            sub_in_frame += 1;
            if sub_in_frame == 10 {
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
            if matches!(*beat, Beat::Sweep(..) | Beat::Glide(..) | Beat::Click(_)) {
                rig.pointer = Some(p);
            }
        }
    }
}

/// Writes the triangles, the atlas and the pointer of the rig to `dir/stem.*`.
/// The pointer is left out when it is not over the picture.
fn write_still(rig: &Rig, dir: &Path, stem: &str) {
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
    std::fs::write(dir.join(format!("{stem}.tri")), rig.triangles()).expect("triangles");
    std::fs::write(dir.join(format!("{stem}.atlas")), rig.atlas_bytes()).expect("atlas");
    std::fs::write(dir.join(format!("{stem}.meta")), meta).expect("meta");
}

/// One still row: its name, its width, its beats, and whether the pointer is gone
/// from the picture at the end.
type StillRow = (&'static str, f32, Vec<Beat>, bool);

/// The seven still rows, in order: a title, the width, and the beats that settle them.
fn still_rows() -> Vec<StillRow> {
    use Aim::{At, Command, First, Or, Pod};
    use Beat::{Click, Glide, Hold};
    vec![
        ("1-rest", 510.0, vec![Hold(0.8)], false),
        (
            "2-create",
            510.0,
            vec![Glide(Or("c.circle", "c."), 0.3), Hold(1.0)],
            false,
        ),
        (
            "3-modify",
            510.0,
            // Modify opens under the pointer and reflows, so the aim is taken again once it has settled.
            vec![
                Glide(First("m."), 0.3),
                Hold(0.6),
                Glide(First("m."), 0.2),
                Hold(1.2),
            ],
            false,
        ),
        (
            "4-create-to-edit",
            510.0,
            vec![
                Glide(Or("c.circle", "c."), 0.3),
                Hold(0.9),
                Glide(Pod("Edit"), 0.5),
                Hold(1.2),
            ],
            false,
        ),
        (
            "5-spline-active",
            510.0,
            vec![
                Glide(Or("c.circle", "c."), 0.3),
                Hold(0.9),
                Glide(Command("c.spline"), 0.3),
                Hold(0.3),
                Click(Aim::Command("c.spline")),
                Hold(0.3),
                Glide(At(260.0, 132.0), 0.4),
                Hold(1.2),
            ],
            true,
        ),
        (
            "6-keyboard",
            510.0,
            vec![
                Beat::Key(Key::Tab),
                Hold(0.5),
                Beat::Key(Key::Tab),
                Hold(0.5),
                Beat::Key(Key::ArrowRight),
                Hold(0.2),
                Beat::Key(Key::ArrowRight),
                Hold(0.8),
            ],
            false,
        ),
        ("7-room-900", 900.0, vec![Hold(0.8)], false),
    ]
}

/// The moving run, in order. About 14 s at 25 frames a second. Each opened pod
/// rests at least a second before the pointer moves on.
fn moving_script() -> Vec<Beat> {
    use Aim::{At, Command, First, Pod};
    use Beat::{Click, Glide, Hold, Sweep};
    vec![
        Hold(1.0),
        Glide(At(20.0, 28.0), 0.1),
        Sweep(At(505.0, 28.0), 1.2),
        Glide(Command("c.circle"), 0.3),
        Hold(1.2),
        Glide(Command("c.spline"), 0.4),
        Click(Command("c.spline")),
        Hold(1.0),
        Glide(First("m."), 0.4),
        Hold(0.6),
        Glide(First("m."), 0.2),
        Hold(1.2),
        // Edit opens when the pointer rests on one of its commands, not on its arrow.
        Glide(Pod("Edit"), 0.8),
        Hold(1.2),
        Glide(At(260.0, 132.0), 0.6),
        Hold(0.8),
        Glide(Pod("Modify"), 0.5),
        Click(Pod("Modify")),
        Hold(1.2),
        Glide(At(300.0, 132.0), 0.5),
        Hold(1.2),
        Click(At(480.0, 132.0)),
        Hold(1.4),
    ]
}

/// The seconds a beat takes.
fn beat_secs(beat: Beat) -> f64 {
    match beat {
        Beat::Hold(t) | Beat::Sweep(_, t) | Beat::Glide(_, t) => t,
        Beat::Click(_) => 0.08,
        Beat::Key(_) => 0.04,
    }
}

#[test]
#[ignore = "writes sliding picture dumps; set SLIDING_PICTURE_DIR and PICTURE_GRAPHITE, run with --ignored"]
fn dump_sliding_pictures() {
    let (Some(dir), Some(graphite)) = (
        std::env::var_os("SLIDING_PICTURE_DIR"),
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
        for (row, width, beats, hide) in still_rows() {
            let mut rig = Rig::new(palette, shot, width, false);
            rig.warm_up();
            rig.width = width;
            rig.reset();
            play(&mut rig, &beats, |_, _| {});
            if hide {
                rig.pointer = None;
            }
            write_still(&rig, &stills, &format!("{row}_{theme}_{}", shot.name));
        }
    }
    // Text Size 150 at 510 and at 765 of width, Graphite, rows 1 to 3.
    let big = &LOOKS[2];
    for width in [510.0_f32, 765.0] {
        for (row, _, beats, _) in still_rows().into_iter().take(3) {
            let mut rig = Rig::new(&themes[0].1, big, width, false);
            rig.warm_up();
            rig.width = width;
            rig.reset();
            play(&mut rig, &beats, |_, _| {});
            write_still(
                &rig,
                &stills,
                &format!("{row}_graphite_{}_{width}", big.name),
            );
        }
    }
    // The moving run: one continuous ribbon, Graphite, 125%, 510 wide, hints kept.
    let script = moving_script();
    let mut rig = Rig::new(&themes[0].1, shot, 510.0, true);
    rig.warm_up();
    rig.width = 510.0;
    rig.reset();
    let mut timeline = String::new();
    play(&mut rig, &script, |rig, index| {
        rig.observe();
        let time = index as f64 * FRAME;
        let name = format!("frame_{index:03}");
        std::fs::write(moving.join(format!("{name}.tri")), rig.triangles()).expect("triangles");
        let p = rig
            .pointer
            .map_or("none".to_owned(), |p| format!("{} {}", p.x, p.y));
        let edges: Vec<String> = rig
            .edges()
            .iter()
            .map(|(label, x, w)| format!("{label}:{x}:{w}"))
            .collect();
        let _ = writeln!(
            timeline,
            "{index} {time:.3} {p} {} | {}",
            edges.join(" "),
            rig.caption
        );
    });
    std::fs::write(moving.join("atlas.atlas"), rig.atlas_bytes()).expect("atlas");
    std::fs::write(moving.join("timeline.txt"), timeline).expect("timeline");
}
