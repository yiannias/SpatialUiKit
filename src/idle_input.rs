//! Idle-timeout command-alias buffer, generic over an app-supplied action
//! type `A` -- ported from the host application's `chrome::alias_buffer`
//! (`crates/sdb_ui/src/chrome/alias_buffer.rs`), ADR 0010's alias-resolving
//! command line had kept this app-specific; this module is the reversal for
//! that one piece, following the same generic-over-`A` shape as
//! [`crate::menu`] and [`crate::ribbon`].
//!
//! What it is: the AutoCAD-style "just start typing" command path. The user
//! types a command alias (e.g. `L`, `CO`, `M`) *anywhere*, without first
//! clicking into a command-line text field; after a short pause with no new
//! keystrokes, the accumulated buffer is resolved against the app's alias
//! table and dispatched. It's the idle-timeout complement to an
//! always-available, Enter-driven command line -- both can coexist (the host app's
//! passive panel command line keeps its own unconditional Enter-driven
//! resolution regardless of this module's timeout mode).
//!
//! Unlike [`crate::menu::MenuNode`], this module has **no `Ctx` type
//! parameter**. The menu tree is built once and cached across many frames
//! (hence needing `Fn(&Ctx) -> bool` closures to re-evaluate live state each
//! frame), whereas [`update`] runs fresh every frame and simply takes
//! whatever state it needs (`enter_only`, `tool_active`, `timeout_ms`) as
//! plain arguments the caller reads from its own context that frame --
//! there's nothing to cache, so there's nothing to genericize over.
//!
//! What stays app-specific: the alias table itself (what strings resolve to
//! what command, and their display names) -- supplied through the
//! [`AliasResolver`] trait -- and turning a resolved command id into the
//! app's own action `A`, supplied as a closure by the caller.

use std::time::{Duration, Instant};

/// How long a resolved alias's flash confirmation stays visible in
/// [`capsule`]. Matches the host app's original constant.
pub const DEFAULT_FLASH_DURATION: Duration = Duration::from_millis(450);

/// Per-frame accumulator state, owned by the caller (one instance per app,
/// analogous to the host app's `App::alias_buffer` field).
#[derive(Default)]
pub struct IdleInputState {
    buffer: String,
    last_key_time: Option<Instant>,
    flash: Option<(String, Instant)>,
}

impl IdleInputState {
    /// Discard any in-progress buffer and pending flash immediately (called
    /// on `Escape`, and when the app switches into "Enter Required" mode).
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.last_key_time = None;
    }

    /// Start the green confirmation flash for `name` without going through
    /// the typed-alias path, so any other launch source (Space, Enter,
    /// right-click repeat, ribbon, menu) shows the same pill the same way.
    pub fn show_flash(&mut self, ctx: &egui::Context, name: &str) {
        self.flash = Some((name.to_string(), Instant::now()));
        ctx.request_repaint_after(DEFAULT_FLASH_DURATION);
    }

    /// Drop a running confirmation flash (an app that hides the pill for one
    /// launch source clears the flash the alias path just started).
    pub fn clear_flash(&mut self) {
        self.flash = None;
    }

    /// The buffer's current contents, for a caller that wants to draw its
    /// own capsule instead of using [`capsule`].
    pub fn text(&self) -> &str {
        &self.buffer
    }
}

/// One alias match: the resolved command's stable id (handed to the
/// caller's action-constructing closure) and its display name (shown in the
/// flash confirmation).
pub struct AliasMatch {
    pub id: &'static str,
    pub display_name: &'static str,
}

/// The app's own alias table lookup -- mirrors the host app's
/// `keybindings::AliasOverrides::resolve` + `keybindings::find` pair. Kept
/// as a trait rather than a closure since a real implementation typically
/// needs two related lookups (resolve the alias, then look up the resolved
/// command's display name); a single `resolve` call returning both avoids
/// forcing the caller to search twice.
pub trait AliasResolver {
    fn resolve(&self, text: &str) -> Option<AliasMatch>;
}

/// Advance the idle-input buffer by one frame: gate on the caller's current
/// mode/focus state, accumulate typed characters, and once the idle
/// timeout elapses, resolve and return an action if the buffer matched.
///
/// - `enter_only`: the app's "Enter Required" preference is on -- when
///   true, this function does nothing (mirrors the host app's
///   `command_entry_enter_only`).
/// - `tool_active`: an interactive tool/command is currently running and
///   owns typed keys instead (e.g. dynamic input shorthand like `10<45`) --
///   when true, this function does nothing (mirrors the host app's
///   `!active_tool_is_none`).
/// - `timeout_ms`: idle duration after the last keystroke before the buffer
///   is resolved and dispatched.
///
/// Also does nothing while an egui widget has keyboard focus, so it never
/// steals keystrokes from a real text field -- that check is generic and
/// needs no app input, unlike the two flags above.
pub fn update<A>(
    ui: &mut egui::Ui,
    state: &mut IdleInputState,
    resolver: &impl AliasResolver,
    make_action: impl Fn(&'static str) -> A,
    enter_only: bool,
    tool_active: bool,
    timeout_ms: u64,
) -> Option<A> {
    if enter_only || tool_active {
        state.clear();
        return None;
    }
    // Don't fight typing into an actual widget (a command line, a rename
    // field, a dialog, ...).
    if ui.memory(|m| m.focused().is_some()) {
        return None;
    }

    let egui_ctx = ui.ctx().clone();

    if egui_ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.clear();
        return None;
    }

    let mut appended = false;
    egui_ctx.input(|i| {
        for ev in &i.events {
            if let egui::Event::Text(s) = ev {
                for c in s.chars() {
                    if c.is_ascii_alphanumeric() {
                        state.buffer.push(c.to_ascii_uppercase());
                        appended = true;
                    }
                }
            }
        }
    });
    if appended {
        state.last_key_time = Some(Instant::now());
    }

    if state.buffer.is_empty() {
        return None;
    }
    let Some(last) = state.last_key_time else {
        return None;
    };
    let timeout = Duration::from_millis(timeout_ms);
    if last.elapsed() < timeout {
        // Make sure we get a frame right around the timeout even if
        // nothing else is animating.
        egui_ctx.request_repaint_after(timeout - last.elapsed());
        return None;
    }

    let result = resolver.resolve(&state.buffer);
    state.clear();

    match result {
        Some(AliasMatch { id, display_name }) => {
            state.flash = Some((display_name.to_string(), Instant::now()));
            egui_ctx.request_repaint_after(DEFAULT_FLASH_DURATION);
            Some(make_action(id))
        }
        None => None,
    }
}

/// Floating pill anchored over the bottom-left corner of `viewport_rect`
/// (not the cursor), showing the buffer's live contents while typing, or
/// the resolved command's name briefly flashing green after it fires.
/// No-op while both are empty/expired.
pub fn capsule(ui: &mut egui::Ui, viewport_rect: egui::Rect, state: &IdleInputState) {
    capsule_styled(ui, viewport_rect, state, &CapsuleStyle::default());
}

/// Where the capsule sits inside the viewport rect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CapsuleAnchor {
    #[default]
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    TopRight,
    /// Just below and right of the pointer (falls back to bottom-left when
    /// the pointer is outside the window).
    NearCursor,
}

/// Size, place and colour of the capsule. `Default` is the original look
/// (bottom-left, 28 pt, amber typing / green flash).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapsuleStyle {
    /// Multiplies the 28 pt text size and the padding.
    pub scale: f32,
    pub anchor: CapsuleAnchor,
    /// Overrides both the typing and the flash colour when set.
    pub color: Option<egui::Color32>,
}

impl Default for CapsuleStyle {
    fn default() -> Self {
        Self {
            scale: 1.0,
            anchor: CapsuleAnchor::BottomLeft,
            color: None,
        }
    }
}

/// [`capsule`] with an explicit [`CapsuleStyle`].
pub fn capsule_styled(
    ui: &mut egui::Ui,
    viewport_rect: egui::Rect,
    state: &IdleInputState,
    style: &CapsuleStyle,
) {
    capsule_styled_with_margin(ui, viewport_rect, state, style, egui::vec2(24.0, 24.0));
}

/// [`capsule_styled`] with the distance from the viewport's edges chosen by
/// the host (the default is 24). Added for SDB TASK-427, where every floating
/// readout keeps the one surface gap from the window edge.
pub fn capsule_styled_with_margin(
    ui: &mut egui::Ui,
    viewport_rect: egui::Rect,
    state: &IdleInputState,
    style: &CapsuleStyle,
    margin: egui::Vec2,
) {
    let flashing = state
        .flash
        .as_ref()
        .is_some_and(|(_, at)| at.elapsed() < DEFAULT_FLASH_DURATION);
    if state.buffer.is_empty() && !flashing {
        return;
    }
    let ctx = ui.ctx().clone();

    let rect = if viewport_rect.width() > 1.0 && viewport_rect.height() > 1.0 {
        viewport_rect
    } else {
        ui.max_rect()
    };
    let (pos, pivot) = match style.anchor {
        CapsuleAnchor::BottomLeft => (
            egui::pos2(rect.left() + margin.x, rect.bottom() - margin.y),
            egui::Align2::LEFT_BOTTOM,
        ),
        CapsuleAnchor::BottomCenter => (
            egui::pos2(rect.center().x, rect.bottom() - margin.y),
            egui::Align2::CENTER_BOTTOM,
        ),
        CapsuleAnchor::BottomRight => (
            egui::pos2(rect.right() - margin.x, rect.bottom() - margin.y),
            egui::Align2::RIGHT_BOTTOM,
        ),
        CapsuleAnchor::TopLeft => (
            egui::pos2(rect.left() + margin.x, rect.top() + margin.y),
            egui::Align2::LEFT_TOP,
        ),
        CapsuleAnchor::TopRight => (
            egui::pos2(rect.right() - margin.x, rect.top() + margin.y),
            egui::Align2::RIGHT_TOP,
        ),
        CapsuleAnchor::NearCursor => match ui.input(|i| i.pointer.hover_pos()) {
            Some(p) if rect.contains(p) => (p + egui::vec2(24.0, 24.0), egui::Align2::LEFT_TOP),
            _ => (
                egui::pos2(rect.left() + margin.x, rect.bottom() - margin.y),
                egui::Align2::LEFT_BOTTOM,
            ),
        },
    };

    let ink = capsule_ink(ui);
    let (text, color): (&str, egui::Color32) = if flashing {
        let (name, _) = state.flash.as_ref().unwrap();
        (name.as_str(), style.color.unwrap_or(ink.flash))
    } else {
        (&state.buffer, style.color.unwrap_or(ink.typing))
    };

    egui::Area::new(egui::Id::unique("idle_input_capsule"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .pivot(pivot)
        .interactable(false)
        .show(&ctx, |ui| {
            egui::Frame::new()
                .fill(ink.fill)
                .stroke(egui::Stroke::new(2.0, color))
                .corner_radius(20)
                .inner_margin(egui::Margin::symmetric(
                    (20.0 * style.scale) as i8,
                    (10.0 * style.scale) as i8,
                ))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(egui::FontId::monospace(28.0 * style.scale))
                                .strong()
                                .color(color),
                        )
                        .extend(),
                    );
                });
        });
}

/// The capsule's fill and its two ink colors in `ui`. A theme's colors give
/// the same colors they always have. With no theme colors, which is the
/// built-in Light with nothing published, the capsule takes the window's own
/// fill and strong ink, so the text reads on its fill. Light has no separate
/// typing and flash color, so both use the strong ink.
struct CapsuleInk {
    fill: egui::Color32,
    typing: egui::Color32,
    flash: egui::Color32,
}

fn capsule_ink(ui: &egui::Ui) -> CapsuleInk {
    match crate::interface_tokens::theme_colors(ui) {
        Some(c) => CapsuleInk {
            fill: c.capsule,
            typing: c.attention,
            flash: c.highlight,
        },
        None => {
            let v = ui.visuals();
            CapsuleInk {
                fill: v.extreme_bg_color,
                typing: v.strong_text_color(),
                flash: v.strong_text_color(),
            }
        }
    }
}

/// Paints a static sample capsule reading `text` inside `area` with the same
/// size, anchor and colour [`capsule_styled`] would use, for a settings
/// preview. `typing` picks the typing colour instead of the flash colour.
pub fn paint_capsule_preview(
    ui: &egui::Ui,
    area: egui::Rect,
    text: &str,
    typing: bool,
    style: &CapsuleStyle,
) {
    let ink = capsule_ink(ui);
    let color = style.color.unwrap_or(if typing { ink.typing } else { ink.flash });
    // The real capsule's 24 px margin and 28 pt text, scaled down to the
    // preview box so a Large pill still fits.
    let fit = (area.height() / 160.0).clamp(0.3, 1.0);
    let k = style.scale * fit;
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), egui::FontId::monospace(28.0 * k), color);
    let pad = egui::vec2(20.0 * k, 10.0 * k);
    let size = galley.size() + pad * 2.0;
    let m = 24.0 * fit;
    let min = match style.anchor {
        CapsuleAnchor::BottomLeft => egui::pos2(area.left() + m, area.bottom() - m - size.y),
        CapsuleAnchor::BottomCenter => {
            egui::pos2(area.center().x - size.x / 2.0, area.bottom() - m - size.y)
        }
        CapsuleAnchor::BottomRight => {
            egui::pos2(area.right() - m - size.x, area.bottom() - m - size.y)
        }
        CapsuleAnchor::TopLeft => egui::pos2(area.left() + m, area.top() + m),
        CapsuleAnchor::TopRight => egui::pos2(area.right() - m - size.x, area.top() + m),
        // A sample cursor position: a little right of center and above the middle.
        CapsuleAnchor::NearCursor => egui::pos2(
            area.center().x + 8.0 * fit,
            area.center().y - size.y / 2.0 + 8.0 * fit,
        ),
    };
    let rect = egui::Rect::from_min_size(min, size);
    let painter = ui.painter().with_clip_rect(area);
    painter.rect(
        rect,
        20.0 * k,
        ink.fill,
        egui::Stroke::new(2.0 * k.max(0.5), color),
        egui::StrokeKind::Inside,
    );
    painter.galley(min + pad, galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an sRGB color.
    fn luminance(c: egui::Color32) -> f32 {
        let lin = |v: u8| {
            let s = f32::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    /// The WCAG contrast ratio between two colors, from 1 to 21.
    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (hi, lo) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));
        (hi + 0.05) / (lo + 0.05)
    }

    /// Every shape in `shape`, including the ones nested in groups.
    fn collect_shapes(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|s| collect_shapes(s, out)),
            other => out.push(other.clone()),
        }
    }

    /// Paints the capsule for `state` in `visuals`. Returns the capsule's
    /// text with its color, and the fill of the rectangle behind it.
    fn paint(
        visuals: egui::Visuals,
        state: &IdleInputState,
    ) -> Option<((String, egui::Color32), egui::Color32)> {
        let ctx = egui::Context::default();
        ctx.set_visuals(visuals);
        // An area fades in; no fade, so the painted colors are the real ones.
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        // A new area is hidden during its sizing pass, so the first frame
        // only sizes it. The second frame is the one that paints.
        let mut output = None;
        for _ in 0..2 {
            let frame = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ui| capsule(ui, viewport, state),
            );
            output = Some(crate::layout_output(frame));
        }
        let output = output.expect("two frames ran");
        let mut shapes = Vec::new();
        for clipped in &output.shapes {
            collect_shapes(&clipped.shape, &mut shapes);
        }
        let mut text = None;
        let mut fills = Vec::new();
        for shape in &shapes {
            match shape {
                egui::Shape::Text(t) => {
                    let color = t
                        .galley
                        .job
                        .sections
                        .first()
                        .map_or(egui::Color32::TRANSPARENT, |s| s.format.color);
                    let at = t.pos + t.galley.size() / 2.0;
                    text = Some((t.galley.text().to_owned(), color, at));
                }
                egui::Shape::Rect(r) => fills.push((r.rect, r.fill)),
                _ => {}
            }
        }
        let (words, color, at) = text?;
        // The fill behind the text is the most opaque rectangle around its
        // centre; a translucent drop shadow sits under the capsule's fill.
        let fill = fills
            .iter()
            .filter(|(rect, _)| rect.contains(at))
            .max_by_key(|(_, fill)| fill.a())?
            .1;
        Some(((words, color), fill))
    }

    fn typing() -> IdleInputState {
        IdleInputState {
            buffer: "CO".to_owned(),
            last_key_time: None,
            flash: None,
        }
    }

    fn flashing() -> IdleInputState {
        IdleInputState {
            buffer: String::new(),
            last_key_time: None,
            flash: Some(("COPY".to_owned(), std::time::Instant::now())),
        }
    }

    #[test]
    fn the_capsule_keeps_the_dark_colors_in_dark_visuals() {
        let dark = crate::interface_tokens::InterfaceColors::DARK;
        let ((_, typed), fill) = paint(egui::Visuals::dark(), &typing()).expect("painted");
        assert_eq!(typed, dark.attention, "typing color changed in dark");
        assert_eq!(fill, dark.capsule, "capsule fill changed in dark");
        let ((_, flash), fill) = paint(egui::Visuals::dark(), &flashing()).expect("painted");
        assert_eq!(flash, dark.highlight, "flash color changed in dark");
        assert_eq!(fill, dark.capsule, "capsule fill changed in dark");
    }

    #[test]
    fn the_capsule_text_reads_on_its_fill_in_light_visuals_with_nothing_published() {
        for state in [typing(), flashing()] {
            let visuals = egui::Visuals::light();
            let (want_fill, want_ink) = (visuals.extreme_bg_color, visuals.strong_text_color());
            let ((words, text), fill) = paint(visuals, &state).expect("painted");
            assert_eq!(fill, want_fill, "the capsule keeps Dark's fill in light visuals");
            assert_eq!(text, want_ink, "{words:?} keeps Dark's ink in light visuals");
            let ratio = contrast(text, fill);
            assert!(
                ratio >= 4.5,
                "capsule text {words:?} is {text:?} on {fill:?}: contrast {ratio:.2} is under 4.5"
            );
        }
    }

    #[test]
    fn clear_resets_buffer_and_timer() {
        let mut state = IdleInputState {
            buffer: "CO".to_string(),
            last_key_time: Some(Instant::now()),
            flash: None,
        };
        state.clear();
        assert_eq!(state.text(), "");
        assert!(state.last_key_time.is_none());
    }
}
