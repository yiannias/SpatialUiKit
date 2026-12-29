//! Command & Status Panel mechanics shared between the host application and
//! the host application: the floating translucent "squircle" that anchors to
//! the drawing viewport's edges, its auto-fading notification feed, cockpit-
//! style annunciator push-buttons, and its resize/context-menu chrome.
//!
//! **Named the Passive Panel until 2026-08-10 (the host app) / 2026-08-21 (the host app).**
//! Both apps retired "passive": the panel takes command input, toggles
//! drafting aids, and (in the host app) sets a stored drafting-scale document
//! property, so the word was wrong as well as vague. This module -- and
//! `theme::COMMAND_STATUS_PANEL_TEXT_SIZE` -- carried the old name for a
//! stretch after the host app's rename since it's public API shared with the host app and a
//! module rename needed the host app's agreement first (ADR 0010); both apps now use
//! the new name throughout.
//!
//! Investigating both apps' current `chrome::passive_panel.rs` (2026-07-20,
//! ahead of this extraction) found them already nearly identical in
//! mechanics -- `fit_to_viewport`, the annunciator painting, the feed
//! fade-out math, the resize grip, and the right-click menu were essentially
//! copy-identical between the two, differing only in which annunciators each
//! app wires up and small policy choices (the host app gates margin recapture on an
//! actual drag and edge-snaps; the host app recaptures every valid frame). This module
//! is a **utils-style extraction**, not a generic-trait one like `menu`: none
//! of these functions touch either app's `Action`/`UiContext` type at all --
//! they operate on plain geometry, `FeedEntry`/`FeedKind`, and closures for
//! the two callback points (reset, hide) that do need app state.
//!
//! What deliberately stays app-specific: the actual list of annunciators
//! wired up (which toggle, which icon, which tooltip -- inherently tied to
//! each app's own settings/`Action` set), the annunciator icon glyph *data*
//! (visually similar but conceptually app-owned), the tool-prompt/command-line
//! row, and the margin-recapture *policy* (when to call [`capture_margins`],
//! not the capture math itself).

use std::collections::VecDeque;
use std::time::Instant;

use crate::tooltips::ResponseTooltipExt;

mod bottom_line;
mod collapse_pill;
mod edges;
pub mod placement;
mod shell;
pub use bottom_line::*;
pub use collapse_pill::*;
pub use edges::*;
pub use shell::{PanelSnapshot, PanelState, ShellLayout};

/// What kind of feed entry -- controls the text color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedKind {
    /// Transient app status ("Fuse needs 2+ selected solids").
    Info,
    /// A command's success response ("OK").
    Success,
    /// A command's error response ("ERR: ...").
    Error,
    /// The echo of a typed command line ("> create.line ...").
    Echo,
}

/// The mark drawn before a feed line: success and error differ by **form**,
/// not by colour alone (Chris, 2026-11-27).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FeedMark {
    /// A check (success).
    Check,
    /// A cross (error).
    Cross,
}

/// The mark drawn before a feed line of `kind`: a check for success, a cross
/// for an error, none otherwise.
pub fn feed_mark(kind: FeedKind) -> Option<FeedMark> {
    match kind {
        FeedKind::Success => Some(FeedMark::Check),
        FeedKind::Error => Some(FeedMark::Cross),
        FeedKind::Info | FeedKind::Echo => None,
    }
}

/// Text color for a feed entry's `FeedKind` from a theme's interface colours
/// (SDB TASK-384).
pub fn feed_color_with(
    kind: FeedKind,
    c: &crate::interface_tokens::InterfaceColors,
) -> egui::Color32 {
    match kind {
        FeedKind::Info => c.text,
        FeedKind::Success => c.highlight,
        FeedKind::Error => c.error,
        FeedKind::Echo => c.feed_echo,
    }
}

/// The text color of a feed line in `ui`. A theme's colors (the built-in
/// Dark, or any published theme) give the same colors they always have. With
/// no theme colors, which is the built-in Light with nothing published, the
/// line takes the window's own ink, so it reads on the window's fill. Light
/// has no separate success or error color, so errors use the strong ink and
/// their cross mark tells them apart.
fn feed_color(ui: &egui::Ui, kind: FeedKind) -> egui::Color32 {
    match crate::interface_tokens::theme_colors(ui) {
        Some(c) => feed_color_with(kind, &c),
        None => match kind {
            FeedKind::Error => ui.visuals().strong_text_color(),
            FeedKind::Info | FeedKind::Success | FeedKind::Echo => ui.visuals().text_color(),
        },
    }
}

pub struct FeedEntry {
    pub kind: FeedKind,
    pub text: String,
    pub at: Instant,
}

/// How long a feed entry stays fully visible, and how long it fades.
pub const FEED_HOLD_SECS: f32 = 5.0;
pub const FEED_FADE_SECS: f32 = 3.0;

/// The window frame's fixed contribution to the outer size: inner margins
/// (14, 10) on each side plus a 1px hairline -- exact, so margin math never
/// drifts. Identical in both apps.
pub const FRAME_PAD: egui::Vec2 = egui::vec2(30.0, 22.0);

/// Fit the panel's outer rect to `vp` from its stored margins: both
/// horizontal margins preserved (width stretches); vertically, only the
/// `anchor_bottom`-selected edge's margin is honored (that edge stays fixed,
/// the other floats) -- an explicit, stable choice rather than a per-call
/// "nearer edge" guess, which visibly jumps when floating-point-close
/// top/bottom margins flip which one counts as nearer across a resize.
/// `min_outer` is the app's own minimum outer size (the host app use
/// different values).
pub fn fit_to_viewport(
    margins: (f32, f32, f32, f32),
    anchor_bottom: bool,
    height: f32,
    vp: egui::Rect,
    min_outer: egui::Vec2,
) -> egui::Rect {
    let (l, t, r, b) = margins;
    let w = (vp.width() - l - r).max(min_outer.x);
    let h = height.clamp(min_outer.y, (vp.height() - 24.0).max(min_outer.y));
    // Nearer horizontal edge wins if the width had to be clamped.
    let x = if r <= l {
        vp.right() - r - w
    } else {
        vp.left() + l
    };
    let y = if anchor_bottom {
        vp.bottom() - b - h
    } else {
        vp.top() + t
    };
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

/// Derives fresh margins (left, top, right, bottom) from the panel's
/// rendered `rect` against the viewport `vp` -- the pure math half of margin
/// bookkeeping. Callers decide *when* to call this (every valid frame, or
/// only on an actual drag -- see this module's doc comment) and may run the
/// result through [`snap_edge`] first.
pub fn capture_margins(rect: egui::Rect, vp: egui::Rect) -> (f32, f32, f32, f32) {
    (
        (rect.left() - vp.left()).clamp(0.0, vp.width()),
        (rect.top() - vp.top()).clamp(0.0, vp.height()),
        (vp.right() - rect.right()).clamp(0.0, vp.width()),
        (vp.bottom() - rect.bottom()).clamp(0.0, vp.height()),
    )
}

/// True if the panel's rendered `rect` now sits in the bottom half of the
/// viewport `vp` -- the raw signal `anchor_bottom` gets updated from,
/// **only** on a frame where the panel actually moved for a reason other
/// than the module's own re-fit (see each app's `command_status_panel` for
/// the `refit_this_frame` gate this must be paired with).
pub fn capture_anchor_bottom(rect: egui::Rect, vp: egui::Rect) -> bool {
    rect.center().y - vp.top() > vp.height() * 0.5
}

/// Rounds `raw` to `edge_margin` if it's within `threshold` of the edge, so a
/// drag that ends up "roughly" near an edge consistently lands at exactly the
/// same gap instead of whatever pixel the user happened to release on.
/// Optional -- the host app uses this on its drag-captured margins, the host app doesn't call
/// it at all.
pub fn snap_edge(raw: f32, edge_margin: f32, threshold: f32) -> f32 {
    if raw <= threshold { edge_margin } else { raw }
}

// ---------------------------------------------------------------------------
// Annunciator icon painting -- tiny vector glyphs in a unit square (y down),
// painted directly with the egui painter rather than a rasterized icon
// texture: the caps need per-state tinting and a painted glow halo, which a
// baked single-color texture can't do. The glyph *data* (which shapes make
// up e.g. an OSNAP icon) stays app-specific; only the enum shape and the
// painter are shared.
// ---------------------------------------------------------------------------

pub enum Glyph {
    /// Line segment (x0, y0) -> (x1, y1).
    Seg(f32, f32, f32, f32),
    /// Small filled dot at (x, y).
    Dot(f32, f32),
    /// Circular arc: center, radius, start/end angle in degrees (screen
    /// space, y down -- so negative angles sweep upward).
    Arc(f32, f32, f32, f32, f32),
}

pub fn paint_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    glyphs: &[Glyph],
    color: egui::Color32,
    width: f32,
) {
    let map = |x: f32, y: f32| {
        egui::pos2(
            rect.min.x + x * rect.width(),
            rect.min.y + y * rect.height(),
        )
    };
    let stroke = egui::Stroke::new(width, color);
    for g in glyphs {
        match *g {
            Glyph::Seg(x0, y0, x1, y1) => {
                painter.line_segment([map(x0, y0), map(x1, y1)], stroke);
            }
            Glyph::Dot(x, y) => {
                painter.circle_filled(map(x, y), width * 0.9, color);
            }
            Glyph::Arc(cx, cy, r, a0, a1) => {
                let n = 12;
                let mut prev: Option<egui::Pos2> = None;
                for i in 0..=n {
                    let t = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                    let p = map(cx + r * t.cos(), cy + r * t.sin());
                    if let Some(q) = prev {
                        painter.line_segment([q, p], stroke);
                    }
                    prev = Some(p);
                }
            }
        }
    }
}

/// Cockpit-style annunciator push-button: dark rounded cap, icon + caption
/// back-illuminated in `accent` when `lit` (layered wide-to-narrow strokes
/// approximate the bloom of a light behind the lens), dim gray when not.
/// Returns the raw `Response` so callers needing more than a plain
/// left-click (e.g. a right-click submenu) can attach their own handling --
/// see [`annunciator`] for the common "just want a bool" case.
pub fn annunciator_response(
    ui: &mut egui::Ui,
    label: &str,
    glyphs: &[Glyph],
    lit: bool,
    accent: egui::Color32,
    tip: &str,
) -> egui::Response {
    annunciator_response_sized(ui, label, glyphs, lit, accent, tip, ANNUNCIATOR_SIZE)
}

/// Everything about an annunciator cap that isn't its accent, its glyphs or
/// its size -- the colors of the cap itself, and whether the lit state is
/// *back-illuminated* (soft accent bloom under a crisp stroke, plus a halo
/// behind the caption) or painted flat.
///
/// Added 2026-09-13. Until then every one of these was a literal inside
/// [`annunciator_response_sized`], which made this widget a permanently dark
/// cockpit lamp regardless of the app's theme -- fine in dark mode (it is
/// the look Chris asked for and likes), a row of near-black blocks with a
/// glow around them in light mode. Chris, 2026-09-13, on light mode
/// specifically: the caps should be "a very light grey background with a
/// fairly dark grey text overlay", and "No glow either."
///
/// [`AnnunciatorStyle::cockpit`] is the pre-2026-09-13 look exactly, and is
/// what every un-styled entry point still uses, so the host app -- which has no theme
/// tokens -- is unaffected.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AnnunciatorStyle {
    /// Cap fill when unlit. The lit fill is this nudged toward `accent` (see
    /// [`AnnunciatorStyle::lit_fill`]) rather than a separate token, so a
    /// recolored cap and a recolored accent can't drift apart.
    pub background: egui::Color32,
    /// Icon and caption color when unlit.
    pub foreground: egui::Color32,
    pub border: egui::Color32,
    pub border_hovered: egui::Color32,
    /// Whether a lit cap gets the layered under-paint + caption halo. See
    /// [`crate::theme::is_dark`], which is how a themed host decides this
    /// (from the cap color itself, not a separate switch that could
    /// disagree with it).
    pub backlit: bool,
}

impl AnnunciatorStyle {
    /// The historical dark cockpit lamp: near-black cap, dim grey glyph,
    /// back-illuminated when lit.
    pub fn cockpit() -> Self {
        Self {
            background: egui::Color32::from_rgb(24, 24, 27),
            foreground: egui::Color32::from_rgb(104, 104, 112),
            border: egui::Color32::from_rgb(58, 58, 64),
            border_hovered: egui::Color32::from_rgb(110, 110, 118),
            backlit: true,
        }
    }

    /// The cap fill for a lit button: `background` shifted a small, fixed
    /// fraction of the way toward `accent`. On the dark cockpit cap this
    /// reproduces the previous literal blend (`24 + accent.r * 26 / 255`,
    /// etc.) exactly; on a light cap it tints just enough to read as "on"
    /// without turning the chip into a solid block of accent.
    fn lit_fill(&self, accent: egui::Color32) -> egui::Color32 {
        let mix = |base: u8, acc: u8| base.saturating_add((acc as u32 * 26 / 255) as u8);
        egui::Color32::from_rgb(
            mix(self.background.r(), accent.r()),
            mix(self.background.g(), accent.g()),
            mix(self.background.b(), accent.b()),
        )
    }
}

impl Default for AnnunciatorStyle {
    fn default() -> Self {
        Self::cockpit()
    }
}

/// The historical (and still default) annunciator cap size -- what
/// [`annunciator_response`] uses, and what the host app's panel is laid out around.
pub const ANNUNCIATOR_SIZE: egui::Vec2 = egui::vec2(58.0, 40.0);

/// Below this cap height there is no room for both the icon and its caption,
/// so [`annunciator_response_sized`] drops the caption and centers the icon
/// (the label still reaches the user through the hover tooltip).
const CAPTION_MIN_HEIGHT: f32 = 26.0;

/// [`annunciator_response`] with an explicit cap `size`, so a caller can
/// shrink the buttons to fit a panel the user has dragged skinnier instead of
/// letting them overflow or clip. Every internal metric (corner radius, icon
/// box, caption baseline, stroke widths) is derived from `size` rather than
/// hardcoded, and the caption is dropped entirely below
/// `CAPTION_MIN_HEIGHT`. Added for the host app's flowing passive bar (Chris,
/// 2026-08-01: "the Ortho/Snap etc. buttons are too big... should flow in
/// order to allow the user to adjust the height of the passive bar");
/// `annunciator_response`/[`annunciator`] keep their exact previous look, so
/// the host app is unaffected.
pub fn annunciator_response_sized(
    ui: &mut egui::Ui,
    label: &str,
    glyphs: &[Glyph],
    lit: bool,
    accent: egui::Color32,
    tip: &str,
    size: egui::Vec2,
) -> egui::Response {
    annunciator_response_styled(
        ui,
        label,
        glyphs,
        lit,
        accent,
        tip,
        size,
        AnnunciatorStyle::cockpit(),
    )
}

/// [`annunciator_response_sized`] with the cap's own colors and lit
/// treatment supplied by the caller instead of baked in -- see
/// [`AnnunciatorStyle`] for why. Passing [`AnnunciatorStyle::cockpit`] is
/// bit-for-bit what this widget drew before the style existed.
#[allow(clippy::too_many_arguments)]
pub fn annunciator_response_styled(
    ui: &mut egui::Ui,
    label: &str,
    glyphs: &[Glyph],
    lit: bool,
    accent: egui::Color32,
    tip: &str,
    size: egui::Vec2,
    style: AnnunciatorStyle,
) -> egui::Response {
    let size = egui::vec2(size.x.max(18.0), size.y.max(14.0));
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    let fill = if lit {
        style.lit_fill(accent)
    } else {
        style.background
    };
    let border = if hovered {
        style.border_hovered
    } else if lit && style.backlit {
        // A faint accent rim: on the dark cockpit cap the glow inside is
        // what announces "on", so the rim only has to hint.
        egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70)
    } else if lit {
        // Flat cap: with no glow inside (Chris, 2026-09-13), a crisp full-
        // strength accent outline is what has to carry "on" instead -- the
        // same 70-alpha rim over a light chip is barely a tint.
        accent
    } else {
        style.border
    };
    // Everything below is proportional to the cap so a shrunken button stays
    // a scaled-down version of the full-size one rather than a clipped one.
    let scale = (size.y / ANNUNCIATOR_SIZE.y).clamp(0.4, 1.0);
    let radius = 7.0 * scale;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let with_caption = size.y >= CAPTION_MIN_HEIGHT;
    let icon_side = if with_caption {
        15.0 * scale
    } else {
        (size.y - 6.0).min(size.x - 6.0)
    };
    let icon_center_y = if with_caption {
        rect.min.y + 15.0 * scale
    } else {
        rect.center().y
    };
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, icon_center_y),
        egui::vec2(icon_side, icon_side),
    );
    let caption_pos = egui::pos2(rect.center().x, rect.max.y - 8.5 * scale);
    // Bypasses egui's style system entirely (raw `painter.text`), so scale
    // it manually against the app's text-size setting -- see
    // `crate::theme::current_text_scale`'s doc comment.
    let font = egui::FontId::monospace(
        crate::theme::COMMAND_STATUS_PANEL_TEXT_SIZE * crate::theme::current_text_scale(ui) * scale,
    );
    // Whole physical pixels (SDB TASK-350, wave 5): 1.0 px up to 125%, 1.5 px at
    // 150%, scaled with the panel's own scale and never under 1.0 px.
    let ppp = painter.pixels_per_point();
    let base_px = if ppp >= 1.5 { 1.5 } else { 1.0 };
    let stroke_w = ((base_px * scale.max(0.75) / 0.5).round() * 0.5).max(1.0) / ppp;
    if lit {
        if style.backlit {
            // Back-illumination: wide translucent underpaints beneath the
            // crisp stroke, and a soft halo behind the caption. Skipped
            // entirely for a flat style -- against a light cap this is not a
            // bloom, it is a smudge (Chris, 2026-09-13: "No glow either").
            paint_icon(
                painter,
                icon_rect,
                glyphs,
                accent.gamma_multiply(0.16),
                stroke_w * 3.2,
            );
            paint_icon(
                painter,
                icon_rect,
                glyphs,
                accent.gamma_multiply(0.38),
                stroke_w * 2.0,
            );
        }
        paint_icon(painter, icon_rect, glyphs, accent, stroke_w);
        if with_caption {
            if style.backlit {
                let halo = accent.gamma_multiply(0.3);
                for off in [
                    egui::vec2(-1.0, 0.0),
                    egui::vec2(1.0, 0.0),
                    egui::vec2(0.0, -1.0),
                    egui::vec2(0.0, 1.0),
                ] {
                    painter.text(
                        caption_pos + off,
                        egui::Align2::CENTER_CENTER,
                        label,
                        font.clone(),
                        halo,
                    );
                }
            }
            painter.text(
                caption_pos,
                egui::Align2::CENTER_CENTER,
                label,
                font,
                accent,
            );
        }
    } else {
        let dim = style.foreground;
        paint_icon(painter, icon_rect, glyphs, dim, stroke_w);
        if with_caption {
            painter.text(caption_pos, egui::Align2::CENTER_CENTER, label, font, dim);
        }
    }
    resp.on_hover_text(tip)
}

/// A text "capsule": a pill-shaped, clickable readout sized to its own text,
/// styled to sit alongside the [`annunciator_response`] caps. Used for values
/// that are *read* far more often than toggled and don't reduce to an on/off
/// lamp -- the host app's drafting-scale readout ("1:40", `1/4" = 1'-0"`) is the first.
/// Returns the raw `Response` so the caller can hang a click handler or a
/// `context_menu` / popup off it.
pub fn capsule(
    ui: &mut egui::Ui,
    text: &str,
    accent: egui::Color32,
    height: f32,
    tip: &str,
) -> egui::Response {
    capsule_styled(ui, text, accent, height, tip, AnnunciatorStyle::cockpit())
}

/// [`capsule`] with caller-supplied cap colors, so a themed app's scale
/// readout matches the annunciator caps it sits beside instead of staying a
/// near-black pill in light mode. Same [`AnnunciatorStyle`] the annunciators
/// take (Chris, 2026-09-13, named the two together: "the button/capsule
/// 'labels'"); only `background`/`border`/`border_hovered` apply here, since
/// a capsule's text is always the accent and it has no lit/unlit state to
/// back-illuminate.
pub fn capsule_styled(
    ui: &mut egui::Ui,
    text: &str,
    accent: egui::Color32,
    height: f32,
    tip: &str,
    style: AnnunciatorStyle,
) -> egui::Response {
    let scale = (height / ANNUNCIATOR_SIZE.y).clamp(0.4, 1.0);
    let font = egui::FontId::monospace(
        crate::theme::COMMAND_STATUS_PANEL_TEXT_SIZE
            * crate::theme::current_text_scale(ui)
            * scale.max(0.7),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), accent);
    let pad_x = 9.0 * scale.max(0.6);
    let size = egui::vec2(galley.size().x + pad_x * 2.0, height.max(14.0));
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let radius = rect.height() * 0.5;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, style.background);
    let border = if resp.hovered() {
        style.border_hovered
    } else if style.backlit {
        egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70)
    } else {
        // Flat style: see `annunciator_response_styled`'s identical branch --
        // a 70-alpha rim over a light chip is barely a tint.
        accent
    };
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        egui::pos2(rect.min.x + pad_x, rect.center().y - galley.size().y * 0.5),
        galley,
        accent,
    );
    resp.on_hover_text(tip)
}

/// Plain-bool convenience wrapper over [`annunciator_response`], for the
/// common case where only a left-click matters.
pub fn annunciator(
    ui: &mut egui::Ui,
    label: &str,
    glyphs: &[Glyph],
    lit: bool,
    accent: egui::Color32,
    tip: &str,
) -> bool {
    annunciator_response(ui, label, glyphs, lit, accent, tip).clicked()
}

/// Renders the panel's translucent rounded-rect frame at the given opacity
/// (0.25-1.0, clamped), with the historical hardcoded near-black base color.
/// Identical styling in both apps. A themed app uses [`panel_frame_themed`].
pub fn panel_frame(opacity: f32) -> egui::Frame {
    panel_frame_themed(opacity, crate::theme::DARK_SURFACE_BACKGROUND, 14)
}

/// Same as [`panel_frame`], with a caller-supplied base fill color and
/// corner radius -- lets a themeable app match this panel's background to its
/// own "surface" token (`theme::SurfaceTokens`) and its corners to
/// `spatial_ui_kit::ribbon::FRAME_RADIUS` (8) rather than this panel's own
/// historical 14, per Chris (2026-09-05): the docked panels, the ribbon, and
/// the CSP should all round the same amount. `alpha` (opacity) still comes
/// from `opacity`, not from `background`'s own alpha channel.
pub fn panel_frame_themed(
    opacity: f32,
    background: egui::Color32,
    corner_radius: u8,
) -> egui::Frame {
    let alpha = (opacity.clamp(0.25, 1.0) * 255.0) as u8;
    panel_frame_bordered(
        opacity,
        background,
        corner_radius,
        egui::Stroke::new(
            1.0,
            egui::Color32::from_rgba_unmultiplied(90, 90, 100, alpha.max(120)),
        ),
    )
}

/// Same as [`panel_frame_themed`], with the border stroke also caller-
/// supplied -- added 2026-09-13 so the host app's Command & Status Panel can draw the
/// *same* border as the ribbon's module capsules
/// (`theme::SurfaceTokens::border_color`/`border_width`) instead of this
/// module's own lighter, panel-opacity-modulated `rgba(90, 90, 100,
/// alpha.max(120))`. Chris: the two should match, "for both light and dark
/// mode."
///
/// The stroke is used verbatim, **not** faded with `opacity` the way the
/// fill is -- the ribbon's border has never varied with anything, and
/// "same color" only holds if this one doesn't either. `panel_frame_themed`
/// above keeps the old opacity-tied stroke, so the host app is unaffected.
pub fn panel_frame_bordered(
    opacity: f32,
    background: egui::Color32,
    corner_radius: u8,
    border: egui::Stroke,
) -> egui::Frame {
    let alpha = (opacity.clamp(0.25, 1.0) * 255.0) as u8;
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(
            background.r(),
            background.g(),
            background.b(),
            alpha,
        ))
        .stroke(border)
        .corner_radius(corner_radius)
        .inner_margin(egui::Margin::symmetric(14, 10))
}

/// Builds the fixed-size, title-bar-less, movable panel window. Size is
/// fully owned by the margin model above (egui's own resize memory can't be
/// driven from viewport changes), so the window is fixed-size and resizing
/// goes through [`resize_grip`] instead.
pub fn panel_window(
    content_size: egui::Vec2,
    frame: egui::Frame,
    pending_pos: Option<(f32, f32)>,
) -> egui::Window<'static> {
    panel_window_with_id(
        egui::Id::unique("command_status_panel"),
        content_size,
        frame,
        pending_pos,
    )
}

fn panel_window_with_id(
    id: egui::Id,
    content_size: egui::Vec2,
    frame: egui::Frame,
    pending_pos: Option<(f32, f32)>,
) -> egui::Window<'static> {
    let mut window = egui::Window::new("command_status_panel")
        .id(id)
        .title_bar(false)
        .resizable(false)
        .movable(true)
        .frame(frame)
        .fixed_size(content_size);
    if let Some((x, y)) = pending_pos {
        window = window.current_pos([x, y]);
    }
    window
}

/// Draws the feed: either the full scrollback (`show_history`) or the
/// last-few entries fading out with age. `monospace` matches the host app's styling
/// choice (the host app renders proportional).
/// Requests a repaint while anything is still fading or visible, so the fade
/// animation actually advances frame to frame.
pub fn render_feed(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    feed: &VecDeque<FeedEntry>,
    show_history: bool,
    feed_h: f32,
    monospace: bool,
) {
    let style_label = |ui: &mut egui::Ui, entry: &FeedEntry, color: egui::Color32| {
        let size =
            crate::theme::COMMAND_STATUS_PANEL_TEXT_SIZE * crate::theme::current_text_scale(ui);
        // A marked line starts at its mark: leading spaces some messages
        // carry for alignment would open a gap after it.
        let text = if feed_mark(entry.kind).is_some() {
            entry.text.trim_start()
        } else {
            entry.text.as_str()
        };
        let mut rt = egui::RichText::new(text).color(color).size(size);
        if monospace {
            rt = rt.monospace();
        }
        match feed_mark(entry.kind) {
            Some(mark) => {
                // A drawn mark, not a font glyph: the feed's monospace font
                // has no check or cross, and a missing glyph renders as a box.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = size * 0.6;
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(size * 0.7, size), egui::Sense::hover());
                    let mark_rect = egui::Rect::from_center_size(
                        rect.center(),
                        egui::vec2(size * 0.6, size * 0.6),
                    );
                    match mark {
                        FeedMark::Check => crate::glyphs::check(ui.painter(), mark_rect, color),
                        FeedMark::Cross => crate::glyphs::close_x(ui.painter(), mark_rect, color),
                    }
                    ui.label(rt);
                });
            }
            None => {
                ui.label(rt);
            }
        }
    };

    if show_history {
        // `min_height` (not just `max_height`) forces this region to always
        // occupy the full `feed_h` allotted to it -- otherwise a short feed
        // leaves empty space *below* the scroll area, between it and the
        // prompt row the caller renders next, instead of the prompt sitting
        // flush at the bottom with history above it.
        egui::ScrollArea::vertical()
            .id_salt("command_status_panel_feed")
            .min_scrolled_height(feed_h)
            .max_height(feed_h)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for entry in feed {
                    style_label(ui, entry, feed_color(ui, entry.kind));
                }
            });
        return;
    }

    let visible_rows = ((feed_h / 16.0).floor() as usize).clamp(1, 3);
    let recent: Vec<(&FeedEntry, f32)> = feed
        .iter()
        .rev()
        .take(visible_rows)
        .filter_map(|e| {
            let age = e.at.elapsed().as_secs_f32();
            if age > FEED_HOLD_SECS + FEED_FADE_SECS {
                return None;
            }
            let a = (1.0 - (age - FEED_HOLD_SECS) / FEED_FADE_SECS).clamp(0.0, 1.0);
            Some((e, a))
        })
        .collect();
    // Bottom-up + fixed-size allocation: the visible rows anchor to the
    // *bottom* of the `feed_h` region (right above the prompt row the caller
    // renders next), with any leftover space pushed above the oldest visible
    // row instead of appearing below everything.
    let any_fading = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), feed_h),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                let mut any_fading = false;
                for (entry, a) in recent.iter() {
                    if *a < 1.0 {
                        any_fading = true;
                    }
                    style_label(ui, entry, feed_color(ui, entry.kind).gamma_multiply(*a));
                }
                any_fading
            },
        )
        .inner;
    if any_fading || !recent.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Draws the bottom-right corner resize grip and applies any drag delta
/// directly to `size` (clamped to `min_outer`). The window itself is
/// fixed-size (see [`panel_window`]) -- this is the only way the user
/// resizes it.
///
/// Returns the grip's own drag `Response` -- a caller whose window also
/// re-derives its size/position from fixed margins every frame (as the host app's
/// Command & Status Panel does, see its own doc comments) needs to know a
/// resize-only drag is in progress, not just a whole-window move-drag, or
/// that per-frame re-derivation overwrites the grip's own change the very
/// next frame before the drag ever gets to recapture new margins from it.
pub fn resize_grip(
    ui: &mut egui::Ui,
    size: &mut (f32, f32),
    min_outer: egui::Vec2,
) -> egui::Response {
    let grip_rect = egui::Rect::from_min_size(
        ui.max_rect().max - egui::vec2(6.0, 6.0),
        egui::vec2(16.0, 16.0),
    );
    let grip = ui.interact(
        grip_rect,
        ui.scope_id().with("resize_grip"),
        egui::Sense::drag(),
    );
    let c = crate::interface_tokens::interface_colors(ui.ctx());
    let grip_color = if grip.hovered() || grip.dragged() {
        c.text_label
    } else {
        c.grip
    };
    let painter = ui.painter();
    let c = grip_rect.min + egui::vec2(8.0, 8.0);
    painter.line_segment(
        [c + egui::vec2(-4.0, 4.0), c + egui::vec2(4.0, -4.0)],
        egui::Stroke::new(1.2, grip_color),
    );
    painter.line_segment(
        [c + egui::vec2(0.0, 4.0), c + egui::vec2(4.0, 0.0)],
        egui::Stroke::new(1.2, grip_color),
    );
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    }
    if grip.dragged() {
        let d = grip.drag_delta();
        size.0 = (size.0 + d.x).max(min_outer.x);
        size.1 = (size.1 + d.y).max(min_outer.y);
    }
    grip
}

/// Right-click context menu: opacity slider, show-history checkbox, reset
/// position, hide panel. `on_reset`/`on_hide` are called on click (before
/// the menu closes) -- each app wires these to its own `PassivePanelState`
/// methods/fields.
pub fn context_menu(
    response: &egui::Response,
    opacity: &mut f32,
    show_history: &mut bool,
    on_reset: impl FnOnce(),
    on_hide: impl FnOnce(),
) {
    context_menu_with(response, opacity, show_history, |_| {}, on_reset, on_hide);
}

/// [`context_menu`] with the app's own `rows` above Reset position (the named
/// places in [`placement::PANEL_PLACES`], say).
pub fn context_menu_with(
    response: &egui::Response,
    opacity: &mut f32,
    show_history: &mut bool,
    rows: impl FnOnce(&mut egui::Ui),
    on_reset: impl FnOnce(),
    on_hide: impl FnOnce(),
) {
    let reset = ResetRow::default();
    context_menu_with_reset(
        response,
        opacity,
        show_history,
        rows,
        reset,
        on_reset,
        on_hide,
    );
}

/// The words of the menu's reset row, from the app.
#[derive(Clone, Copy, Debug)]
pub struct ResetRow<'a> {
    pub words: &'a str,
    /// The hover hint, or empty for none.
    pub hover: &'a str,
}

impl Default for ResetRow<'_> {
    fn default() -> Self {
        Self {
            words: "Reset position",
            hover: "",
        }
    }
}

/// [`context_menu_with`] where the app words the reset row.
pub fn context_menu_with_reset(
    response: &egui::Response,
    opacity: &mut f32,
    show_history: &mut bool,
    rows: impl FnOnce(&mut egui::Ui),
    reset: ResetRow<'_>,
    on_reset: impl FnOnce(),
    on_hide: impl FnOnce(),
) {
    response.context_menu(|ui| {
        ui.add(
            egui::Slider::new(opacity, 0.25..=1.0)
                .text("Opacity")
                .show_value(false),
        );
        ui.checkbox(show_history, "Show history");
        rows(ui);
        let mut row = ui.button(reset.words);
        if !reset.hover.is_empty() {
            row = row.hover_hint(reset.hover);
        }
        if row.clicked() {
            on_reset();
            ui.close();
        }
        if ui.button("Hide panel").clicked() {
            on_hide();
            ui.close();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Right-clicks a target, then runs `menu` through the frames that follow.
    /// `at` picks a row's words to move to and click. Returns every text of
    /// the last frame with its middle.
    fn open_menu(
        menu: &dyn Fn(&egui::Response),
        at: Option<&str>,
    ) -> Vec<(String, egui::Pos2)> {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut run = |events: Vec<egui::Event>| {
            time += 0.5;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(vp(600.0, 400.0)),
                events,
                ..Default::default()
            };
            let out = crate::layout_output(ctx.run_ui(input, |ui| {
                let target = ui.allocate_response(egui::vec2(100.0, 100.0), egui::Sense::click());
                menu(&target);
            }));
            out.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().center(),
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let button = |pos, button, pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let target = egui::pos2(20.0, 20.0);
        let secondary = egui::PointerButton::Secondary;
        run(vec![egui::Event::PointerMoved(target)]);
        run(vec![button(target, secondary, true)]);
        run(vec![button(target, secondary, false)]);
        let shown = run(vec![]);
        let Some(words) = at else {
            return shown;
        };
        let row = shown.iter().find(|t| t.0 == words).expect("the row").1;
        run(vec![egui::Event::PointerMoved(row)]);
        // Held still, so a hover hint shows.
        run(vec![]);
        let hovered = run(vec![]);
        let primary = egui::PointerButton::Primary;
        run(vec![button(row, primary, true)]);
        run(vec![button(row, primary, false)]);
        hovered
    }

    #[test]
    fn the_reset_row_keeps_its_words_and_takes_the_apps() {
        let resets = std::cell::Cell::new(0);
        let count = || resets.set(resets.get() + 1);
        let usual = |r: &egui::Response| {
            context_menu_with(r, &mut 1.0, &mut true, |_| {}, count, || {});
        };
        open_menu(&usual, Some("Reset position"));
        assert_eq!(resets.get(), 1);

        let worded = |r: &egui::Response| {
            let reset = ResetRow {
                words: "Put it back",
                hover: "Back to the corner",
            };
            context_menu_with_reset(r, &mut 1.0, &mut true, |_| {}, reset, count, || {});
        };
        let shown = open_menu(&worded, Some("Put it back"));
        assert_eq!(resets.get(), 2);
        assert!(shown.iter().any(|t| t.0 == "Back to the corner"), "{shown:?}");
        assert!(!shown.iter().any(|t| t.0 == "Reset position"), "{shown:?}");
    }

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

    /// One feed line per kind, painted in `visuals` on its window fill. Returns
    /// each painted text with its color.
    fn paint_feed(visuals: egui::Visuals) -> Vec<(String, egui::Color32)> {
        let ctx = egui::Context::default();
        ctx.set_visuals(visuals);
        let feed: VecDeque<FeedEntry> = [
            FeedKind::Info,
            FeedKind::Success,
            FeedKind::Error,
            FeedKind::Echo,
        ]
        .into_iter()
        .map(|kind| FeedEntry {
            kind,
            text: format!("{kind:?} line"),
            at: Instant::now(),
        })
        .collect();
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(vp(600.0, 400.0)),
                ..Default::default()
            },
            |ui| {
                let fill = ui.visuals().window_fill;
                egui::Frame::new().fill(fill).show(ui, |ui| {
                    let ctx = ui.ctx().clone();
                    render_feed(ui, &ctx, &feed, true, 200.0, false);
                });
            },
        );
        let output = crate::layout_output(output);
        let mut found = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let color = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map_or(egui::Color32::TRANSPARENT, |s| s.format.color);
                found.push((t.galley.text().to_owned(), color));
            }
        }
        found
    }

    #[test]
    fn feed_text_keeps_the_dark_colors_in_dark_visuals() {
        let dark = crate::interface_tokens::InterfaceColors::DARK;
        let expected = [
            ("Info line", dark.text),
            ("Success line", dark.highlight),
            ("Error line", dark.error),
            ("Echo line", dark.feed_echo),
        ];
        let painted = paint_feed(egui::Visuals::dark());
        for (text, color) in expected {
            let (_, got) = painted
                .iter()
                .find(|(t, _)| t == text)
                .unwrap_or_else(|| panic!("{text} is not painted"));
            assert_eq!(*got, color, "{text} changed color in dark visuals");
        }
    }

    #[test]
    fn feed_text_reads_on_the_fill_in_light_visuals_with_nothing_published() {
        let visuals = egui::Visuals::light();
        let fill = visuals.window_fill;
        let painted = paint_feed(visuals);
        assert_eq!(painted.len(), 4, "every feed line is painted");
        for (text, color) in painted {
            let ratio = contrast(color, fill);
            assert!(
                ratio >= 4.5,
                "{text} is {color:?} on {fill:?}: contrast {ratio:.2} is under 4.5"
            );
        }
    }

    fn vp(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))
    }

    const MIN_OUTER: egui::Vec2 = egui::vec2(400.0, 100.0);

    #[test]
    fn width_stretches_to_hold_both_horizontal_margins() {
        let margins = (100.0, 0.0, 50.0, 20.0);
        let wide = fit_to_viewport(margins, true, 150.0, vp(1600.0, 900.0), MIN_OUTER);
        assert_eq!(wide.width(), 1600.0 - 100.0 - 50.0);
        assert_eq!(vp(1600.0, 900.0).right() - wide.right(), 50.0);

        let narrow = fit_to_viewport(margins, true, 150.0, vp(900.0, 900.0), MIN_OUTER);
        assert_eq!(narrow.width(), 900.0 - 100.0 - 50.0);
        assert_eq!(vp(900.0, 900.0).right() - narrow.right(), 50.0);
    }

    #[test]
    fn vertical_anchor_is_stable_across_repeated_resizes() {
        let margins = (20.0, 40.0, 20.0, 20.0);
        let mut last_bottom_gap = None;
        for h in [900.0, 850.0, 920.0, 700.0, 1200.0, 640.0, 1000.0] {
            let rect = fit_to_viewport(margins, true, 150.0, vp(1000.0, h), MIN_OUTER);
            let gap = vp(1000.0, h).bottom() - rect.bottom();
            if let Some(prev) = last_bottom_gap {
                assert_eq!(gap, prev, "bottom margin drifted across a resize");
            }
            last_bottom_gap = Some(gap);
        }
    }

    #[test]
    fn top_anchor_is_honored_independent_of_raw_margin_size() {
        let margins = (20.0, 500.0, 20.0, 5.0);
        let rect = fit_to_viewport(margins, false, 150.0, vp(1000.0, 900.0), MIN_OUTER);
        assert_eq!(rect.top() - vp(1000.0, 900.0).top(), 500.0);
    }

    #[test]
    fn shrinking_viewport_clamps_the_fit_rect_without_needing_state_mutation() {
        let margins = (20.0, 20.0, 20.0, 20.0);
        let rect = fit_to_viewport(margins, true, 900.0, vp(1000.0, 200.0), MIN_OUTER);
        assert!(rect.height() < 900.0);
        assert!(rect.height() <= 200.0 - 24.0);
    }

    #[test]
    fn snap_edge_rounds_near_misses_to_exact_margin() {
        assert_eq!(snap_edge(3.0, 7.0, 24.0), 7.0);
        assert_eq!(snap_edge(24.0, 7.0, 24.0), 7.0);
        assert_eq!(snap_edge(25.0, 7.0, 24.0), 25.0);
    }

    /// `AnnunciatorStyle::cockpit` must keep reproducing the exact literals
    /// that were inlined in `annunciator_response_sized` before the
    /// 2026-09-13 style pass -- the host app still renders through it unchanged, and
    /// the host app's dark mode does too (Chris: "Dark mode is good as it is").
    #[test]
    fn the_cockpit_style_reproduces_the_literals_it_replaced() {
        let s = AnnunciatorStyle::cockpit();
        assert_eq!(s.background, egui::Color32::from_rgb(24, 24, 27));
        assert_eq!(s.foreground, egui::Color32::from_rgb(104, 104, 112));
        assert_eq!(s.border, egui::Color32::from_rgb(58, 58, 64));
        assert_eq!(s.border_hovered, egui::Color32::from_rgb(110, 110, 118));
        assert!(s.backlit);

        // The lit-cap blend, against the app's amber accent: previously the
        // literal `24 + accent.r * 26 / 255`, `24 + g`, `27 + b`.
        let amber = egui::Color32::from_rgb(255, 178, 82);
        assert_eq!(
            s.lit_fill(amber),
            egui::Color32::from_rgb(
                24 + (amber.r() as u32 * 26 / 255) as u8,
                24 + (amber.g() as u32 * 26 / 255) as u8,
                27 + (amber.b() as u32 * 26 / 255) as u8,
            )
        );
    }

    /// The light palette's cap is near-white, so the same `+26/255` nudge
    /// that lifts a near-black cap must not wrap around into a dark color --
    /// `saturating_add` is load-bearing, not decoration.
    #[test]
    fn a_light_cap_tints_toward_the_accent_without_wrapping() {
        let light = AnnunciatorStyle {
            background: egui::Color32::from_rgb(226, 227, 232),
            foreground: egui::Color32::from_rgb(74, 76, 84),
            border: egui::Color32::from_rgb(190, 191, 198),
            border_hovered: egui::Color32::from_rgb(120, 122, 130),
            backlit: false,
        };
        let blue = egui::Color32::from_rgb(40, 100, 185);
        let lit = light.lit_fill(blue);
        assert!(lit.r() >= light.background.r());
        assert!(lit.g() >= light.background.g());
        assert!(lit.b() >= light.background.b());
        assert!(crate::theme::is_dark(light.foreground));
        assert!(!crate::theme::is_dark(lit));
    }

    #[test]
    fn capture_margins_clamps_to_viewport_bounds() {
        let vp = vp(1000.0, 800.0);
        // A rect entirely outside vp on the left still clamps to [0, width].
        let rect = egui::Rect::from_min_size(egui::pos2(-500.0, 50.0), egui::vec2(300.0, 100.0));
        let (l, t, r, b) = capture_margins(rect, vp);
        assert_eq!(l, 0.0);
        assert_eq!(t, 50.0);
        assert!(r <= vp.width());
        assert!(b <= vp.height());
    }
}
