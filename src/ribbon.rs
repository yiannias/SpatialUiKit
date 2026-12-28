//! Ribbon rendering shell, shared between the host application and
//! the host application (the host app's first ribbon -- it had none before this).
//!
//! Split the same way the host app's original `panels/ribbon/` was: this module is
//! purely *how to draw* a mode tag + button groups. *What* buttons/groups
//! are visible for a given app state is app-specific business logic and
//! stays in each app's own `panels/ribbon/context.rs`-equivalent, generic
//! over that app's own `Action` type -- `RibbonButton<A>`/`RibbonGroup<A>`
//! here are thin generic containers, not full context computation.
//!
//! Icon drawing needs each app's own icon atlas, so it goes through a
//! [`RibbonHost`] trait implementation, the same pattern `menu::MenuHost`
//! uses.
//!
//! **2026-08-14, module-frame visual pass (the host app ribbon study, `docs/design/
//! ribbon-conditional-layout.md`):** the original "quiet workshop" treatment
//! (flat borderless buttons, a group's name in small type *below* its button
//! row, a hairline `ui.separator()` between groups) is gone, replaced by
//! [`module_frame`] -- a rounded-corner box around each group/module with a
//! small vertical, all-caps label pill along its left edge. Chris's reasoning
//! (2026-08-14): a caption row under every group stacked a second text row
//! under the ribbon's own menu-bar row -- a "wedding cake" of stacked text --
//! and cost vertical space that bigger icons could use instead once
//! `RibbonHost::button_size` (new, defaulted) lets a host grow its buttons to
//! fill the row when it hides per-button captions (the host app's `ribbon_show_labels`
//! toggle). A same-day follow-up (still 2026-08-14) dropped the separate
//! DRAFT/EDIT/tool-armed mode tag that used to sit to the left of the first
//! module -- Chris: it "has no use" -- and moved its filled-pill visual
//! treatment onto every module's own label instead of leaving it a one-off
//! (see [`vertical_label_pill`]). `RibbonMode`/`mode_tag` are gone entirely,
//! not just unused -- there was nothing else reading tool-armed state through
//! this module, so nothing else needed to change.
//!
//! **This is a breaking visual change for the host application**, whose own
//! ribbon is a second, unmodified caller of [`ribbon_panel`] through this
//! same path-dependency source. Chris, 2026-08-14: the host app's ribbon work is
//! paused, and it's fine for this to land as either a silent visual change
//! there or a documented stop-gap -- **it lands as the former**. Nothing
//! about the compile surface changed (`RibbonButton`/`RibbonGroup`/
//! `RibbonHost::icon_button` are untouched, and the new `button_size` trait
//! method is defaulted), so the host app keeps building with zero code changes, but
//! the next time anyone builds it, its ribbon will render group frames +
//! vertical labels instead of captions-below at the same fixed 40x40 button
//! size (the default `button_size()`) -- no icon growth, since that only
//! happens for a host that overrides `button_size()`, which the host app's doesn't.
//! **What a future the host app session should know:** if the host app wants the icon-growth
//! half of this pass too (buttons filling the row when captions are hidden),
//! it needs its own `ribbon_show_labels`-equivalent setting and a
//! `RibbonHost::button_size` override on its own host type, mirroring
//! `SdbRibbonHost`'s in `sdb_ui::panels::ribbon::render`. If the frame/label
//! look itself needs tuning for the host app's UI (colors, `LABEL_STRIP_W`,
//! `FRAME_RADIUS` below), those are file-local constants here, not
//! per-host-configurable -- widen them to parameters if the host app's needs
//! diverge from the host app's rather than forking the file.

use crate::motion::MotionSpec;

/// One button in a ribbon group, generic over the app's action type.
/// `selected` is precomputed by the caller (each app compares its own
/// "is this the active tool" state) rather than carrying a tool-type field
/// here, since that comparison is app-specific.
pub struct RibbonButton<A> {
    /// Icon key, looked up by the app's own [`RibbonHost::icon_button`].
    pub key: &'static str,
    pub label: &'static str,
    pub action: A,
    pub selected: bool,
    /// Grayed-out when false. The button stays visible so the ribbon
    /// teaches the full vocabulary of each state.
    pub enabled: bool,
    /// Hover text shown on a disabled button explaining why.
    pub disabled_hint: &'static str,
    /// A hold-past-threshold flyout attached to this button -- see
    /// [`RibbonFlyout`] and [`button_with_flyout_joined`]. `None` for the common
    /// case of a plain single-action button.
    ///
    /// **Breaking, 2026-09-24:** this field is new on `RibbonButton`, so
    /// every existing struct literal (the host app's and the host app's) needs a value now.
    /// Logged in `spatialuikit/docs/ssp-migration-notes.md`.
    pub flyout: Option<RibbonFlyout<A>>,
}

/// Which kind of choice a [`RibbonFlyout`] offers -- drives whether picking
/// an item is remembered and replaces the pod button (per
/// `docs/design/2026-09-24_ribbon-pods-spec.md`'s "Click-and-hold flyouts").
/// The kit itself does not implement the remembering (that's a per-app user
/// setting, e.g. the host app's `ribbon_flyout_picks`); this only tags which kind of
/// flyout the button carries so an app's dispatch code can tell them apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlyoutKind {
    /// The flyout offers alternative ways to run a related command (Save →
    /// Save As, Paste → Paste in Place/as Group). The main button's own
    /// action and look never change.
    Alternatives,
    /// The flyout picks a *variant* of the main command (Output →
    /// print/pdf/image/publish). An app that remembers the pick swaps the
    /// main button's icon/label/action for the chosen item's.
    Variant,
}

/// One row of a [`RibbonFlyout`]'s column -- icon + caption like a ribbon
/// button, but firing a caller-chosen bundle of actions on pick rather than
/// one action on click, so an app can dispatch "remember this pick" and "do
/// it" together (e.g. `[SetRibbonFlyoutPick, ExportPdf]`).
pub struct FlyoutItem<A> {
    /// Icon key, looked up the same way [`RibbonButton::key`] is.
    pub key: &'static str,
    pub label: &'static str,
    pub actions: Vec<A>,
    pub enabled: bool,
    pub disabled_hint: &'static str,
}

/// A hold-flyout attached to a [`RibbonButton`] -- see
/// `docs/design/2026-09-24_ribbon-pods-spec.md`'s "Click-and-hold flyouts".
pub struct RibbonFlyout<A> {
    pub kind: FlyoutKind,
    pub items: Vec<FlyoutItem<A>>,
}

/// One labeled cluster of buttons, drawn with a hairline separator before
/// every group except the first and its name in small type below the row.
pub struct RibbonGroup<A> {
    pub label: &'static str,
    pub buttons: Vec<RibbonButton<A>>,
}

/// One module in a ribbon row -- generalizes `RibbonGroup` so a row can also
/// carry a caller-rendered group (e.g. the host app's tool option fields: text edits,
/// checkboxes, choice combos) that still gets the same group-box treatment
/// -- separator before it, label below it -- as an icon-button group, so it
/// reads as one more group in the row rather than a differently-styled
/// insert. See the host app's `docs/design/ribbon-conditional-layout.md`, "Options
/// field group".
pub enum RibbonModule<'a, A> {
    Buttons(RibbonGroup<A>),
    Custom {
        label: &'static str,
        /// Width of the group's content area, in points. `Buttons` derives
        /// this from its button count; a custom group has no such count to
        /// derive it from, so the caller states it directly.
        width: f32,
        render: Box<dyn FnOnce(&mut egui::Ui) -> Vec<A> + 'a>,
    },
}

impl<A> From<RibbonGroup<A>> for RibbonModule<'_, A> {
    fn from(group: RibbonGroup<A>) -> Self {
        RibbonModule::Buttons(group)
    }
}

/// App-specific icon-button drawing, since it needs each app's own icon
/// atlas. Mirrors `menu::MenuHost`.
pub trait RibbonHost {
    fn icon_button(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        label: &str,
        selected: bool,
        enabled: bool,
        disabled_hint: &str,
    ) -> egui::Response;

    /// Per-button footprint, used to size each module's frame and the
    /// overall ribbon row height (`row_h = button_size().y + GAP*2`).
    /// Defaults to the original fixed 40x40 button, so a host that doesn't
    /// override this (the host app's, as of the 2026-08-14 module-frame pass above)
    /// keeps its existing button size. A host that grows its icons to fill
    /// the row when it hides per-button captions overrides this instead.
    fn button_size(&self) -> egui::Vec2 {
        egui::vec2(40.0, 40.0)
    }

    /// The module capsule's border and label-pill colors. Defaults to the
    /// file-local constants this module has always used, so a host that
    /// doesn't override it (the host app's) renders exactly as before -- see
    /// [`ModuleFrameStyle::default`].
    ///
    /// Added 2026-09-13, when Chris asked for the light-mode capsule titles
    /// (a near-black pill with mid-grey text, fine in dark mode, a jarring
    /// dark block in light) to come from the theme instead. The module doc
    /// comment above anticipated this exact case -- "widen them to
    /// parameters if the host app's needs diverge from the host app's rather than forking the
    /// file" -- and a defaulted `RibbonHost` method is the widening, since
    /// `RibbonHost` is already how every other app-specific decision
    /// (icons, button size) reaches this file.
    fn module_frame_style(&self) -> ModuleFrameStyle {
        ModuleFrameStyle::default()
    }

    /// Empty space the row leaves before its first pod and after its last.
    /// Defaults to [`GAP`], as always. A host that already insets the whole
    /// ribbon from the window itself returns `0.0`, so the window-to-pod gap
    /// is its inset alone instead of the inset plus `GAP` (SDB TASK-427:
    /// the "double inset" that made 15 px where every other gap was 6).
    fn row_end_gap(&self) -> f32 {
        GAP
    }

    /// The gap between buttons inside one pod. Pod-to-pod gaps are not
    /// affected. `None` (the default) uses the ui's `item_spacing.x`, as
    /// always. A host that hides button labels returns `Some(2.0)` to pull
    /// the buttons of a pod together.
    fn button_gap(&self) -> Option<f32> {
        None
    }

    /// The icon's own sub-rect within a button's full `button_rect` --
    /// used to place the "hold for more" hover-hint triangle
    /// ([`button_with_flyout_joined`]) at its lower-right corner, above any
    /// caption. Defaults to the whole button rect, which is correct for a
    /// host with no separate icon/caption split. A host that draws a
    /// caption below a smaller icon box (the host app's `SdbRibbonHost`) overrides
    /// this to match, so the hint lands on the icon, not straddling the
    /// caption.
    fn icon_rect(&self, button_rect: egui::Rect) -> egui::Rect {
        button_rect
    }

    /// This one button's own footprint width, height still `button_size().y`
    /// -- used both to size the module frame's content width (so it matches
    /// what `icon_button` actually draws) and, per-button, by
    /// [`draw_button_row`]/[`button_with_flyout_joined`] to allocate that width.
    /// Defaults to `button_size().x`, i.e. every button the same fixed
    /// width, which is what every host did before this method existed (the host app
    /// still does).
    ///
    /// **Added 2026-09-24** (`docs/design/2026-09-24_ribbon-pods-spec.md`,
    /// "Button width: max(glyph, caption text) -- variable, not a fixed
    /// slot"): the host app's `SdbRibbonHost` overrides this to measure `label`
    /// against the glyph box so each button is only as wide as its own
    /// content needs, per the sketch. A defaulted method, not a breaking
    /// signature change, so the host app's fixed-width layout is untouched.
    fn button_width(&self, ui: &egui::Ui, key: &str, label: &str) -> f32 {
        let _ = (ui, key, label);
        self.button_size().x
    }

    /// The sliding ribbon calls this with true just before it draws a button
    /// with a fly-out, and with false after, so a host can paint its own cue.
    fn set_has_flyout(&self, _has_flyout: bool) {}

    /// While true, a pod that appears in the fallback row
    /// (`ribbon_panel_modules_styled`) starts at its natural width with
    /// no spring and no content crossfade, and morphs are ignored.
    /// The host returns true while its window width is changing, so a
    /// fold or unfold caused by the width itself presents the pod at
    /// full width on the frame it appears, instead of growing from 0
    /// (the default seeding) or reshaping from a morph source. A pod
    /// that appears for any other reason (selection, tool) while the
    /// host returns false keeps the animated entrance and morphs.
    /// Added 2026-12-14 (F9): the default false keeps every existing
    /// host's behaviour exactly as before.
    fn appear_at_natural_width(&self) -> bool {
        false
    }
}

mod sliding;
pub use sliding::*;

/// Optional per-theme colors and effects for [`module_frame`]'s capsule.
/// Plain resolved `Color32`s, not `ColorToken`s: this crate's drawing code
/// should never be parsing token strings mid-frame. The optional fill and
/// shadow default to no override so existing hosts retain their current look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ModuleFrameStyle {
    pub border: egui::Color32,
    pub border_width: f32,
    pub label_foreground: egui::Color32,
    pub label_background: egui::Color32,
    /// Optional capsule fill override; `None` uses `ui.visuals().window_fill()`.
    pub fill: Option<egui::Color32>,
    /// Optional capsule shadow, painted behind this pod only.
    pub shadow: Option<egui::epaint::Shadow>,
    /// Outer rim `(width, color)` drawn just outside the border (see
    /// [`crate::theme::SurfaceTokens::rim_color`]); `None` draws none.
    /// Added 2026-11-10 at the end so existing hosts are unaffected.
    pub rim: Option<(f32, egui::Color32)>,
}

impl Default for ModuleFrameStyle {
    /// The dark-only look this module shipped with from 2026-08-14 to
    /// 2026-09-13. Kept as the default so the host app -- an unmodified second caller
    /// of [`ribbon_panel`] through the same path dependency -- is untouched
    /// by the host app's theming work, exactly as [`panel_frame`] was kept for it.
    ///
    /// [`panel_frame`]: crate::command_status_panel::panel_frame
    fn default() -> Self {
        Self {
            border: FRAME_STROKE,
            border_width: 1.0,
            label_foreground: MODULE_LABEL_FG,
            label_background: MODULE_LABEL_BG,
            fill: None,
            shadow: None,
            rim: None,
        }
    }
}

/// Per-pod exceptions to the row's shared look, passed to
/// [`ribbon_panel_modules_styled`] keyed by the pod's label. Every field
/// defaults to "as the row draws it", so a pod with no entry, and every host
/// that keeps calling [`ribbon_panel_modules`], renders exactly as before.
///
/// Added 2026-11-27 for SDB TASK-406 (Chris's ribbon round 2 and 3 answers):
/// the pods that belong to the selection get their frame in the interface
/// highlight colour, wrapping the vertical tag as well, and a pod may be
/// taller than its row (a double-height Text pod).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PodStyle {
    /// The pod's own outer height. `None`, or anything shorter than the row,
    /// is the row's height. A taller pod keeps its top on the row and hangs
    /// below it: the row still allocates only its ordinary height, so
    /// whatever the host lays out under the ribbon does not move.
    pub height: Option<f32>,
    /// Frame colour for this pod, in place of [`ModuleFrameStyle::border`].
    /// When set, the frame is painted over the tag too, so it wraps the
    /// whole pod instead of stopping at the tag's edge.
    pub border: Option<egui::Color32>,
    /// Tag fill for this pod, in place of
    /// [`ModuleFrameStyle::label_background`] (a dimmed highlight, say).
    pub label_background: Option<egui::Color32>,
    /// Tag text colour for this pod, in place of
    /// [`ModuleFrameStyle::label_foreground`].
    pub label_foreground: Option<egui::Color32>,
}

impl PodStyle {
    /// This pod's outer height in a row `row_h` tall.
    fn outer_height(&self, row_h: f32) -> f32 {
        self.height.map_or(row_h, |h| h.max(row_h))
    }
}

/// How long the clicked-button flash lasts, seconds.
const FLASH_SECS: f64 = 0.28;

/// How long a button must be held before its [`RibbonFlyout`] opens --
/// `docs/design/2026-09-24_ribbon-pods-spec.md`'s "Click-and-hold flyouts"
/// ("Paste uses 0.35s today"). `pub` since every flyout in the app shares
/// this one threshold rather than each caller guessing its own.
pub const FLYOUT_HOLD_SECS: f64 = 0.35;

/// The one gap dimension the whole row is built from -- top/bottom padding
/// inside a module frame, the horizontal gap between adjacent frames (and
/// between the mode tag and the first one), and (via `SdbRibbonHost`'s own
/// panel margin, kept equal to this on purpose) the ribbon panel's own
/// top/bottom/side margin. Chris, 2026-08-14, after the first module-frame
/// pass shipped with mismatched numbers here: "the vertical and horizontal
/// gaps... between frames are all about the same" is the thing that matters,
/// more than the exact pixel count -- one constant is what keeps that true
/// instead of three independent guesses drifting apart.
///
/// `pub` since 2026-09-05: Chris asked for the docked side panels' own
/// inset-from-the-window-edge gap (`sdb_app::frame::docked_side_area`) and
/// the Command & Status Panel's edge margin
/// (`spatial_ui_kit::command_status_panel::EDGE_MARGIN`) to match this one
/// number instead of each guessing its own -- same motivation as the doc
/// comment above, extended past just the ribbon's own modules.
pub const GAP: f32 = 8.0;
/// Width of a module frame's vertical-label pill. `pub(crate)` so the mini ribbon's
/// sliding mode draws its name strips at the same width.
pub(crate) const LABEL_STRIP_W: f32 = 16.0;
/// `pub` since 2026-09-05: Chris asked for the docked side panels' own
/// corner radius (`sdb_app::frame::docked_side_area`) and the Command &
/// Status Panel's corner radius
/// (`spatial_ui_kit::command_status_panel::panel_frame_themed`) to
/// match this one number instead of each guessing its own -- same
/// motivation as `GAP`'s own `pub` doc comment.
pub const FRAME_RADIUS: f32 = 8.0;
/// Proportion of the pod's own height `row_h` that its corner radius (and,
/// per [`pod_corner_radius`]'s doc comment, the flow-out fillet radius) is
/// drawn at -- `docs/design/2026-09-24_ribbon-pods-spec.md`'s proportion
/// table: "Pod corner radius: 18 sketch units / 0.138 of H / 8px at H=56".
const FRAME_RADIUS_PROPORTION: f32 = 0.138;
const FRAME_STROKE: egui::Color32 = egui::Color32::from_rgb(58, 59, 64);
/// A module label pill's own colors -- the same pair the old DRAFT tag used,
/// carried over because Chris liked that look ("I like the graphical
/// appearance of it") even after asking for the tag itself to go.
const MODULE_LABEL_FG: egui::Color32 = egui::Color32::from_rgb(141, 142, 150);
const MODULE_LABEL_BG: egui::Color32 = egui::Color32::from_rgb(43, 44, 49);

/// Draws a filled box with a small vertical (rotated 90° CCW), all-caps
/// label inside it -- every module's own label pill, `corner_radius` rounded
/// only on the corners at its *outer* edge and square where it abuts the
/// module's icon container (see `module_frame`). Callers pass an
/// already-uppercased/abbreviated `text`; this only handles layout and
/// drawing, not wording -- see `module_frame`'s own doc comment for why
/// abbreviation lives with the caller.
pub(crate) fn vertical_label_pill(
    ui: &egui::Ui,
    rect: egui::Rect,
    text: &str,
    fg: egui::Color32,
    bg: egui::Color32,
    corner_radius: egui::CornerRadius,
    font_size: f32,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, corner_radius, bg);
    // Proportional, not monospace -- `docs/design/
    // 2026-09-24_ribbon-pods-spec.md`'s proportion table specs "Inter
    // Regular... ALL CAPS", and monospace read visibly wider/blockier than
    // the sketch's label pill text once compared side by side.
    let galley =
        painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(font_size), fg);
    // Rotated 90 CCW: reads bottom-to-top. The layout origin lands at the
    // bottom-left of the rotated text run.
    let pos = egui::pos2(
        rect.center().x - galley.size().y / 2.0,
        rect.center().y + galley.size().x / 2.0,
    );
    let shape =
        egui::epaint::TextShape::new(pos, galley, fg).with_angle(-std::f32::consts::FRAC_PI_2);
    painter.add(shape);
}

/// A group/module's content width -- each button's own
/// [`RibbonHost::button_width`], with `n - 1` gaps of the ui's own item
/// spacing between them. Shared by both entry points below and by
/// `module_frame`'s caller, which needs this number before it can allocate
/// the frame. Sums each button's own
/// [`RibbonHost::button_width`] instead of assuming they're all the same, so
/// the module frame's content width matches what `icon_button` will actually
/// draw (see that method's 2026-09-24 doc comment). Falls back to the exact
/// same total as `group_content_width` for a host that doesn't override
/// `button_width`.
fn group_content_width_var<A>(
    ui: &egui::Ui,
    buttons: &[RibbonButton<A>],
    host: &impl RibbonHost,
    spacing_x: f32,
) -> f32 {
    let gap = host.button_gap().unwrap_or(spacing_x);
    buttons
        .iter()
        .map(|b| host.button_width(ui, b.key, b.label))
        .sum::<f32>()
        + buttons.len().saturating_sub(1) as f32 * gap
}

/// Draws one module's rounded-corner frame, with a filled label pill along
/// its left edge (see `vertical_label_pill`), then hands back a child `Ui`
/// scoped to the interior content area for the caller to draw buttons/fields
/// into. The frame's own space is allocated here, in the *caller's* `ui` --
/// the returned child `Ui` is a plain [`egui::Ui::new_child`] over that
/// already-reserved rect, so drawing into it does not double-allocate.
///
/// The label pill's corners are rounded only on its left (the frame's own
/// outer edge, where the two curves are meant to read as one continuous
/// corner) and square on its right, where it abuts the button row flush --
/// Chris's sketch shows this exact condition and asked for it explicitly
/// (2026-08-14): a rounded outside, a square inside where the label meets
/// the icon container.
///
/// `label` is drawn in all caps (Chris, 2026-08-14: "the icon groups'
/// labels should be all caps"). Abbreviation for a label too long to read
/// comfortably down the pill (e.g. "Dimension" -> "DIM", "Leaders & Styles"
/// -> "LEADER") is **not** done here -- it's wording, which belongs with
/// whoever wrote the label in the first place (`context.rs`'s group
/// constructors), not a generic truncation rule that would produce
/// nonsense like "DIME" for an arbitrary cutoff.
/// Corner radius for a pod (module capsule) *and* its flow-out fillets,
/// derived from the pod's own height `row_h` -- `0.138 * row_h`, per
/// `docs/design/2026-09-24_ribbon-pods-spec.md`'s proportion table (8px at
/// the default `row_h` = 56).
///
/// **Root cause of "flares lose their place when Interface Scale is
/// raised"** (2026-09-24 designer markup, `docs/design/
/// 2026-09-24_flyout-end-condition.md`): the flyout fillet and the pod's own
/// corner used to both read the flat literal `FRAME_RADIUS` independently --
/// two call sites that happened to agree only because nobody had yet made
/// `row_h` vary without also changing that literal by hand. `row_h` itself
/// already scales correctly with Interface Scale/Text Size (it flows from
/// `RibbonHost::button_size()`, all in egui points, so `ctx.set_zoom_factor`
/// scales it uniformly like everything else painted in points) -- the bug
/// was never really a points-vs-pixels mismatch, it was that the corner and
/// the fillet had no enforced relationship, so any future divergence between
/// them (a host overriding button size, a proportion tweak on one call site
/// and not the other) reads as the fillet drifting off the corner it is
/// supposed to continue. Routing both through this one function makes that
/// class of bug impossible instead of merely coincidentally absent.
pub fn pod_corner_radius(row_h: f32) -> f32 {
    (row_h * FRAME_RADIUS_PROPORTION).max(1.0)
}

/// egui temp-data key for the pod [`module_frame`] most recently drew.
fn current_pod_rect_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::current_pod_rect")
}

/// egui temp-data key for every pod drawn in the current frame.
fn current_pod_rects_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::current_pod_rects")
}

/// All pod outer rects drawn in the previous frame, in draw order.
///
/// `current_pod_rect_id` only remembers the most recent pod (a flyout needs
/// the one it grows out of). Hosts that paint behind the pods -- SDB's
/// shared floating-surface backdrop, for one -- need every pod, and need
/// them from the preceding frame so the backdrop `Area` can be registered
/// before the ribbon `Area` paints its fills. Entries are tagged with the
/// frame they were drawn in, so a host reading them at the start of a frame
/// gets exactly the pods that are still on screen, not an accumulating
/// history.
pub fn last_frame_pod_rects(ctx: &egui::Context) -> Vec<egui::Rect> {
    let previous = ctx.cumulative_frame_nr().saturating_sub(1);
    ctx.data(|data| {
        data.get_temp::<Vec<(u64, egui::Rect)>>(current_pod_rects_id())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(drawn, rect)| (drawn == previous).then_some(rect))
            .collect()
    })
}

fn remember_pod_rect(ui: &egui::Ui, rect: egui::Rect) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|data| {
        let entries =
            data.get_temp_mut_or_default::<Vec<(u64, egui::Rect)>>(current_pod_rects_id());
        entries.retain(|(drawn, _)| *drawn == frame);
        entries.push((frame, rect));
    });
}

/// egui temp-data key for that pod's fill color.
fn current_pod_fill_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::current_pod_fill")
}

/// egui temp-data key for the label of the pod drawn most recently.
fn current_pod_label_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::current_pod_label")
}

/// egui temp-data key holding the frame a pull-down was last drawn in, and
/// the label of the pod it grows from.
fn pull_down_shown_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::pull_down_shown")
}

/// Records that a pull-down is drawn this frame, from the pod `pod`.
fn mark_pull_down_shown(ctx: &egui::Context, pod: Option<String>) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(pull_down_shown_id(), (now, pod)));
}

/// Whether the pull-down of pod `label` was drawn this frame or the one
/// before. Pods are drawn before their pull-down, so a pod reads the
/// previous frame's stamp. Other pods in the row never match.
fn pull_down_shown_recently(ctx: &egui::Context, label: &str) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(u64, Option<String>)>(pull_down_shown_id()))
        .is_some_and(|(stamp, pod)| {
            stamp.saturating_add(1) >= now && pod.as_deref() == Some(label)
        })
}

/// egui temp-data key for that pod's own corner radius -- read back by
/// [`draw_flyout_column`] so its combined pod+column paint uses the exact
/// radius the pod itself was drawn with, rather than a value recomputed
/// from a possibly-different `row_h`. See [`flow_out_outline`]'s doc comment
/// for why this consistency is the whole point of the 2026-09-24 rethink.
fn current_pod_radius_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::current_pod_radius")
}

fn module_frame(
    ui: &mut egui::Ui,
    label: &str,
    content_w: f32,
    row_h: f32,
    style: ModuleFrameStyle,
) -> (egui::Ui, PodOutline) {
    let outer_size = egui::vec2(LABEL_STRIP_W + GAP + content_w + GAP, row_h);
    let (outer_rect, _) = ui.allocate_exact_size(outer_size, egui::Sense::hover());
    module_frame_at(
        ui,
        outer_rect,
        label,
        content_w,
        row_h,
        style,
        PodStyle::default(),
        1.0,
    )
}

/// As [`module_frame`], but painted at a caller-given `outer_rect` instead
/// of sequentially allocating one -- [`ribbon_panel_modules`]'s spring-
/// animated pods need this: their rect comes from a per-pod position/width
/// spring, not from egui's own left-to-right cursor, since several pods'
/// rects change together every frame while their springs settle (see that
/// function's doc comment). `content_opacity` scales the content child
/// (`Ui::set_opacity`) as well as the frame/border paint, for a pod
/// fading in its content (a morph target) or as a whole (a fully-transparent
/// caller could fade the frame too, though no current caller does).
///
/// `outer_rect` may be taller than `row_h` (a [`PodStyle::height`] pod): the
/// tag and the content area then run the pod's full height, while the corner
/// radius stays the row's, so a tall pod's corners match its neighbours'.
#[allow(clippy::too_many_arguments)]
fn module_frame_at(
    ui: &mut egui::Ui,
    outer_rect: egui::Rect,
    label: &str,
    content_w: f32,
    row_h: f32,
    style: ModuleFrameStyle,
    pod: PodStyle,
    content_opacity: f32,
) -> (egui::Ui, PodOutline) {
    let pod_h = outer_rect.height().max(row_h);
    // Clamp the label strip to the pod's own current width so a pod mid-
    // shrink (or a brand-new one still growing from near-zero) never draws
    // a label wider than the capsule it's supposed to sit inside.
    let label_w = LABEL_STRIP_W.min(outer_rect.width().max(0.0));
    let label_rect = egui::Rect::from_min_size(outer_rect.min, egui::vec2(label_w, pod_h));
    let frame_radius = pod_corner_radius(row_h);
    if pod_h > row_h + 0.5 && outer_rect.width() > 0.5 {
        // The part of a tall pod below the row is outside whatever the host
        // allocated for the ribbon, so nothing there would stop a click from
        // reaching what lies underneath. Claim the pod's own rect; the
        // controls drawn into it afterwards sit on top and still get theirs.
        ui.interact(
            outer_rect,
            ui.scope_id()
                .with(("spatial_ui_kit::ribbon::tall_pod", label)),
            egui::Sense::click_and_drag(),
        );
    }
    // Remembered for this frame so a flyout on the pod's first/last button
    // can sit flush with the pod's *outer* edge, not the button's (the pod
    // has end padding past its last button).
    ui.data_mut(|d| d.insert_temp(current_pod_rect_id(), outer_rect));
    remember_pod_rect(ui, outer_rect);
    // And its fill: the flyout paints in its own foreground `Area`, whose
    // style isn't the ribbon's themed one, so reading `window_fill()` there
    // gave a different color than the pod it grows out of.
    let pod_fill = style.fill.unwrap_or_else(|| ui.visuals().window_fill());
    // While this pod's pull-down is open, the pod is solid, so a see-through pod
    // does not show the panel behind it. Other pods and closed pods keep their fill.
    ui.data_mut(|d| d.insert_temp(current_pod_label_id(), label.to_string()));
    let pod_fill = if pull_down_shown_recently(ui.ctx(), label) {
        pod_fill.to_opaque()
    } else {
        pod_fill
    };
    ui.data_mut(|d| d.insert_temp(current_pod_fill_id(), pod_fill));
    ui.data_mut(|d| d.insert_temp(current_pod_radius_id(), frame_radius));
    if ui.is_rect_visible(outer_rect) && outer_rect.width() > 0.5 {
        // Filled, not just outlined -- Chris, 2026-08-30 (`docs/design/
        // 2026-08-30_chrome-ideas-sketch.md` idea 1): the ribbon's own
        // full-width panel strip is gone (see `ribbon_panel_modules`'s
        // caller in `sdb_ui::build_ui`, a floating `Area` rather than a
        // `Panel` reserving its own space), so each module is now the only
        // thing giving the row a solid backing -- "the 'pods'/'capsules'
        // [should] be the solid elements", with the viewport visible
        // through the gaps around them. (An intermediate version reserved
        // Panel space with a transparent fill instead -- fixed a docked-
        // panel layout bug it caused, but Chris confirmed live the result
        // lost the visual contrast entirely, "back where we started" --
        // see `sdb_app::frame`'s dock-`Area` doc comment for the fuller
        // fix that replaced it.)
        if let Some(shadow) = style.shadow {
            ui.painter()
                .with_clip_rect(ui.ctx().content_rect())
                .add(shadow.as_shape(outer_rect, frame_radius));
        }
        ui.painter().rect_filled(outer_rect, frame_radius, pod_fill);
        // The outline is not painted here: the caller paints it after the
        // contents (see `paint_pod_outline`), so it is the last thing the
        // pod draws, over the tag and the contents' backgrounds.
        if label_w > 4.0 {
            let radius = frame_radius.round().clamp(0.0, u8::MAX as f32) as u8;
            let pill_radius = egui::CornerRadius {
                nw: radius,
                sw: radius,
                ne: 0,
                se: 0,
            };
            vertical_label_pill(
                ui,
                label_rect,
                &label.to_uppercase(),
                pod.label_foreground.unwrap_or(style.label_foreground),
                pod.label_background.unwrap_or(style.label_background),
                pill_radius,
                8.6,
            );
        }
    }
    let content_left = (outer_rect.min.x + label_w + GAP).min(outer_rect.max.x);
    let content_rect = egui::Rect::from_min_size(
        egui::pos2(content_left, outer_rect.min.y),
        egui::vec2(
            (outer_rect.max.x - content_left)
                .max(0.0)
                .min(content_w.max(0.0)),
            pod_h,
        ),
    );
    // A scope id of its own, from the row and the pod's label. An auto-
    // numbered child takes its id from how many things the row drew before
    // it, so every id inside shifted when a pod came or went and a press
    // landed on an id that did not exist the frame before.
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .scope_id(pod_scope_id(ui, label))
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(content_rect.intersect(ui.clip_rect()));
    child.set_opacity(content_opacity.clamp(0.0, 1.0));
    let outline = PodOutline {
        rect: outer_rect,
        radius: frame_radius,
        border: (style.border_width, pod.border.unwrap_or(style.border)),
        rim: style.rim.unwrap_or((0.0, egui::Color32::TRANSPARENT)),
        visible: ui.is_rect_visible(outer_rect) && outer_rect.width() > 0.5,
    };
    (child, outline)
}

/// The stable scope id of the pod called `label` in `ui`'s row. Two pods with
/// the same label in one pass get different ids (the order they are drawn in
/// breaks the tie), so they never share widget ids.
fn pod_scope_id(ui: &egui::Ui, label: &str) -> egui::Id {
    let seen = ui
        .scope_id()
        .with(("spatial_ui_kit::ribbon::pod_seen", label));
    let pass = ui.ctx().cumulative_pass_nr();
    let nth = ui.data_mut(|d| {
        let slot = d.get_temp_mut_or::<(u64, u32)>(seen, (pass, 0));
        if slot.0 != pass {
            *slot = (pass, 0);
        }
        let nth = slot.1;
        slot.1 += 1;
        nth
    });
    ui.scope_id()
        .with(("spatial_ui_kit::ribbon::pod", label, nth))
}

/// A pod's outline, handed back by [`module_frame_at`] so the caller can paint
/// it after the pod's contents (see [`paint_pod_outline`]).
#[must_use]
pub(crate) struct PodOutline {
    rect: egui::Rect,
    radius: f32,
    border: (f32, egui::Color32),
    rim: (f32, egui::Color32),
    visible: bool,
}

/// Paints a pod's outline. Call it after the pod's tag and contents, so the
/// one colour and width runs all the way round and nothing covers it.
pub(crate) fn paint_pod_outline(ui: &egui::Ui, outline: PodOutline) {
    if outline.visible {
        crate::theme::paint_edge(
            ui.painter(),
            outline.rect,
            outline.radius,
            outline.border,
            outline.rim,
        );
    }
}

/// Paints the activation flash: a brief amber pulse over a just-clicked
/// button, keyed by `flash_id` in egui temp data (not caller state, since
/// it's pure presentation). Shared by [`draw_button_row`] and
/// [`button_with_flyout_joined`] so a flyout button's main click gets the same
/// feedback as a plain one.
fn paint_flash(ui: &egui::Ui, rect: egui::Rect, flash_id: egui::Id) {
    if let Some(t0) = ui.ctx().data(|d| d.get_temp::<f64>(flash_id)) {
        let dt = ui.ctx().input(|i| i.time) - t0;
        if dt < FLASH_SECS {
            let a = (1.0 - dt / FLASH_SECS) as f32;
            let amber = crate::interface_tokens::interface_colors(ui.ctx()).attention;
            ui.painter()
                .rect_filled(rect, 6.0, amber.gamma_multiply(0.22 * a));
            ui.painter().rect_stroke(
                rect,
                6.0,
                egui::Stroke::new(1.5, amber.gamma_multiply(a)),
                egui::StrokeKind::Outside,
            );
            ui.ctx().request_repaint();
        } else {
            ui.ctx().data_mut(|d| d.remove::<f64>(flash_id));
        }
    }
}

/// Draws one button group's row of icon buttons (no label -- the caller's
/// [`module_frame`] already drew one) into `ui`, which is expected to already
/// be scoped to the group's content area with a left-to-right layout. Every
/// button goes through [`button_with_flyout_joined`] -- a plain button (`flyout:
/// None`) behaves exactly as before.
fn draw_button_row<A: Clone>(
    ui: &mut egui::Ui,
    group: &RibbonGroup<A>,
    host: &impl RibbonHost,
    actions: &mut Vec<A>,
) {
    let last = group.buttons.len().saturating_sub(1);
    let saved_spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = host.button_gap().unwrap_or(saved_spacing);
    for (i, button) in group.buttons.iter().enumerate() {
        // First/last button in the pod gets a Flush join on its *outer*
        // side (left for the first, right for the last) -- an "L" end
        // condition, per `docs/design/2026-09-24_flyout-end-condition.md`.
        // A pod with exactly one button is both first and last: both sides
        // flush, the mirror-image degenerate case.
        let left = if i == 0 { Join::Flush } else { Join::Flare };
        let right = if i == last { Join::Flush } else { Join::Flare };
        actions.extend(button_with_flyout_joined(ui, host, button, left, right));
    }
    ui.spacing_mut().item_spacing.x = saved_spacing;
}

/// Whether `key`'s button currently has a hold in progress or its flyout
/// open -- the same temp-data state [`button_with_flyout_joined`] itself tracks,
/// exposed so a host's `icon_button` can suppress its own hover tooltip
/// while true. Without this, the tooltip (attached inside `icon_button`,
/// which runs *before* `button_with_flyout_joined` knows whether a hold started)
/// pops up over the flyout's own first item the moment the hold opens it --
/// `docs/design/2026-09-24_ribbon-pods-spec.md`'s flyout-fixes item (a).
pub fn is_holding(ctx: &egui::Context, key: &str) -> bool {
    if ctx
        .data(|d| d.get_temp::<bool>(drawing_flyout_items_id()))
        .unwrap_or(false)
    {
        return false;
    }
    let id_root = egui::Id::unique(("ribbon_flyout_button", key));
    let held_open = ctx
        .data(|d| d.get_temp::<bool>(id_root.with("held_open")))
        .unwrap_or(false);
    let pressing = ctx
        .data(|d| d.get_temp::<f64>(id_root.with("press_start")))
        .is_some();
    held_open || pressing
}

/// Pure hold-tracking update for [`button_with_flyout_joined`], decoupled from
/// egui so it's directly unit-testable: given the previous press/held state
/// and this frame's raw pointer facts, returns the updated `(press_start,
/// held_open)`. `pressed_on_button` is true only the frame the pointer goes
/// down directly on the button (`Response::is_pointer_button_down_on`);
/// once a hold latches `held_open` true, it stays true regardless of
/// `pressed_on_button` (the pointer may have dragged off the button onto
/// the flyout column by then) as long as `primary_down` stays true.
fn update_hold_state(
    press_start: Option<f64>,
    held_open: bool,
    has_flyout: bool,
    now: f64,
    primary_down: bool,
    pressed_on_button: bool,
) -> (Option<f64>, bool) {
    if !has_flyout {
        return (None, false);
    }
    let press_start = press_start.or(if pressed_on_button { Some(now) } else { None });
    let held_open =
        held_open || (primary_down && press_start.is_some_and(|s| now - s >= FLYOUT_HOLD_SECS));
    (press_start, held_open)
}

/// What releasing the pointer resolves to for a button with a flyout --
/// pure, so [`button_with_flyout_joined`]'s release-frame decision is directly
/// unit-testable without simulating real egui pointer input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReleaseOutcome {
    /// A short click (never held past the threshold): fire the button's own
    /// action.
    MainAction,
    /// Released over flyout item `usize`, which is enabled.
    Pick(usize),
    /// Held open, then released elsewhere or over a disabled item -- or a
    /// short press that didn't end in a click at all.
    Cancel,
}

/// `hovered_item` is the flyout item index under the pointer at release, if
/// any, **regardless of whether it's enabled** -- `item_enabled` is a
/// separate query so a disabled item under the pointer resolves to `Cancel`
/// rather than `Pick`, matching the spec's "disabled items grey with hover
/// hint" (they don't fire).
fn resolve_release(
    held_open: bool,
    main_clicked: bool,
    hovered_item: Option<usize>,
    item_enabled: impl Fn(usize) -> bool,
) -> ReleaseOutcome {
    if held_open {
        match hovered_item {
            Some(i) if item_enabled(i) => ReleaseOutcome::Pick(i),
            _ => ReleaseOutcome::Cancel,
        }
    } else if main_clicked {
        ReleaseOutcome::MainAction
    } else {
        ReleaseOutcome::Cancel
    }
}

/// Draws one button, plus its hold-flyout if it has one -- see
/// [`RibbonButton::flyout`] and `docs/design/2026-09-24_ribbon-pods-spec.md`'s
/// "Click-and-hold flyouts". Shared by [`draw_button_row`] (the kit's own
/// button-row drawing) and app `RibbonModule::Custom` renders that build a
/// button row by hand (the host app's EDIT/CREATE pods).
///
/// Behavior: a short click fires `button.action`. Holding past
/// [`FLYOUT_HOLD_SECS`] opens the flyout (grown out of the pod as one
/// outline, see [`draw_flyout_column`]); releasing over an enabled item
/// fires that item's `actions`; releasing elsewhere cancels with no action.
/// A disabled button never opens its flyout (it can't even fire its own
/// click). All state lives in egui temp memory keyed off `button.key`, so
/// nothing needs to be threaded back to the caller between frames.
///
/// `left` and `right` are the end-condition [`Join`]s for the flyout's own
/// sides: [`draw_button_row`] derives them from the button's position in its
/// group (`Flush` on the pod's own first/last button's outer side, `Flare`
/// everywhere else); a button never at a pod's edge flares both.
pub fn button_with_flyout_joined<A: Clone>(
    ui: &mut egui::Ui,
    host: &dyn RibbonHost,
    button: &RibbonButton<A>,
    left: Join,
    right: Join,
) -> Vec<A> {
    let mut actions: Vec<A> = Vec::new();
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let id_root = egui::Id::unique(("ribbon_flyout_button", button.key));
    let press_start_id = id_root.with("press_start");
    let held_open_id = id_root.with("held_open");
    let presence_id = id_root.with("presence");
    let flash_id = egui::Id::unique(("ribbon_flash", button.key));

    let resp = host.icon_button(
        ui,
        button.key,
        button.label,
        button.selected,
        button.enabled,
        button.disabled_hint,
    );

    let has_flyout = button.enabled && button.flyout.is_some();
    let primary_down = ctx.input(|i| i.pointer.primary_down());
    let primary_released = ctx.input(|i| i.pointer.primary_released());
    let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let swallow_id = flyout_swallow_id(button.key);

    // A latched pull-down (held, then released off an enabled item) stays open
    // until Esc, a press outside its column (the opening button included), or
    // a click on an enabled item. A latch that is not refreshed by drawing this
    // button goes stale in `latched_key`, so it never reopens by itself.
    let mut latched = has_flyout && latched_key(&ctx) == Some(button.key);
    let esc_closes = latched
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if esc_closes {
        set_latch(&ctx, None);
        crate::dropdown::mark_open(&ctx);
        latched = false;
    }
    let column_rect = ctx.data(|d| d.get_temp::<egui::Rect>(flyout_column_rect_id(button.key)));
    let outside_column = !column_rect.is_some_and(|r| pointer.is_some_and(|p| r.contains(p)));
    let press_closes = latched && primary_pressed && outside_column;
    if press_closes {
        set_latch(&ctx, None);
        ctx.data_mut(|d| d.insert_temp(swallow_id, true));
        latched = false;
    }
    if latched {
        set_latch(&ctx, Some(button.key));
    }
    let swallowing = press_closes
        || ctx
            .data(|d| d.get_temp::<bool>(swallow_id))
            .unwrap_or(false);

    // Hold tracking (pure -- see `update_hold_state`): `press_start` is set
    // the frame the pointer goes down directly on the button; `held_open`
    // latches true once the hold crosses the threshold and stays true (even
    // after the pointer drags off the button onto the flyout column below)
    // until release, since the primary button staying down is what "still
    // holding" means here, not staying over this one widget. A press that
    // closed a latch, or an Esc, starts no hold.
    let (press_start, held_hold) = if swallowing || latched || esc_closes {
        (None, false)
    } else {
        update_hold_state(
            ctx.data(|d| d.get_temp::<f64>(press_start_id)),
            ctx.data(|d| d.get_temp::<bool>(held_open_id))
                .unwrap_or(false),
            has_flyout,
            now,
            primary_down,
            resp.is_pointer_button_down_on(),
        )
    };
    let open = held_hold || latched;

    // Spring physics (2026-09-24, Chris: "gently bouncy, Apple spring"
    // feel) rather than the fixed-duration `MotionSpec` tween:
    // `FLYOUT_OPEN` opening is interruptible and velocity-preserving, so
    // five rapid hold/release cycles reverse smoothly instead of restarting
    // from a standstill each time. `SMOOTH` closing stays critically
    // damped (no bounce on the way out) regardless of the Flyout family's
    // own bounce/speed tuning -- see `Spring::scaled_by_bounce`. Tuned per
    // the Flyout family (`MotionFamily::Flyout`, `docs/design/
    // 2026-09-19_animated-reveals-transforms.md`'s "Per-family tuning")
    // rather than the legacy single global bounce amount, so the host app's Settings
    // > Motion > Flyout sliders reach this and only this family.
    let presence = crate::motion::spring_presence_family(
        &ctx,
        presence_id,
        open,
        crate::motion::MotionFamily::Flyout,
        crate::motion::Spring::FLYOUT_OPEN,
        crate::motion::Spring::SMOOTH,
    );

    let mut hovered_item: Option<usize> = None;
    if let Some(flyout) = &button.flyout {
        if presence.render {
            hovered_item = draw_flyout_column(
                ui, host, button.key, resp.rect, flyout, left, right, presence,
            );
        }
    }

    if has_flyout {
        if primary_released {
            if swallowing {
                // The press that closed the pull-down: its release fires nothing.
                ctx.data_mut(|d| d.remove::<bool>(swallow_id));
            } else if latched {
                // Latched: only a release over an enabled item picks it.
                if let (Some(i), Some(flyout)) = (hovered_item, &button.flyout) {
                    actions.extend(flyout.items[i].actions.iter().cloned());
                    ctx.data_mut(|d| d.insert_temp(flash_id, now));
                    set_latch(&ctx, None);
                }
            } else {
                let outcome = resolve_release(held_hold, resp.clicked(), hovered_item, |i| {
                    button.flyout.as_ref().is_some_and(|f| f.items[i].enabled)
                });
                match outcome {
                    ReleaseOutcome::MainAction => {
                        actions.push(button.action.clone());
                        ctx.data_mut(|d| d.insert_temp(flash_id, now));
                    }
                    ReleaseOutcome::Pick(i) => {
                        if let Some(flyout) = &button.flyout {
                            actions.extend(flyout.items[i].actions.iter().cloned());
                            ctx.data_mut(|d| d.insert_temp(flash_id, now));
                        }
                    }
                    // Released after a hold anywhere but an enabled item (the
                    // opening button, a disabled item, empty space): the
                    // pull-down latches open. A short press that never held
                    // does nothing here.
                    ReleaseOutcome::Cancel => {
                        if held_hold {
                            set_latch(&ctx, Some(button.key));
                        }
                    }
                }
            }
            let stays_latched = latched_key(&ctx) == Some(button.key);
            ctx.data_mut(|d| {
                d.remove::<f64>(press_start_id);
                d.insert_temp(held_open_id, stays_latched);
            });
        } else {
            ctx.data_mut(|d| {
                match press_start {
                    Some(s) => {
                        d.insert_temp(press_start_id, s);
                    }
                    None => {
                        d.remove::<f64>(press_start_id);
                    }
                }
                d.insert_temp(held_open_id, open);
            });
        }
    } else if resp.clicked() {
        actions.push(button.action.clone());
        ctx.data_mut(|d| d.insert_temp(flash_id, now));
    }

    paint_flash(ui, resp.rect, flash_id);

    // Hover hint: a small downward-pointing triangle at the lower-right of
    // the icon area, shown only while hovering a button that has a flyout --
    // "hold for more" (spec Decision 2). `resp.hovered()` alone (not
    // `held_open`) is deliberate: the hint's job is to advertise the flyout
    // before the user starts holding.
    if button.flyout.is_some() && button.enabled && resp.hovered() {
        draw_hold_hint(ui, host.icon_rect(resp.rect));
    }

    actions
}

/// The "hold for more" hint -- a small filled triangle pointing down, at the
/// lower-right corner of `icon_rect`, in the button's own foreground color
/// (approximated here as the hovered strong-text color, since this function
/// runs after `RibbonHost::icon_button` has already drawn the button and
/// has no way to hand back the exact color it used).
fn draw_hold_hint(ui: &egui::Ui, icon_rect: egui::Rect) {
    // Downward-pointing (apex at the bottom, base above it) -- Chris's spec
    // decision 2: "a small downward-facing triangle at the lower-right of
    // the icon". The previous shape had its two base points at the bottom
    // and its apex above, which reads as pointing *up*.
    let color = ui.visuals().strong_text_color();
    let size = (icon_rect.width().min(icon_rect.height()) * 0.22).clamp(4.0, 9.0);
    let apex = icon_rect.right_bottom();
    let base_left = apex - egui::vec2(size, size * 0.8);
    let base_right = apex - egui::vec2(0.0, size * 0.8);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![base_left, base_right, apex],
        color,
        egui::Stroke::NONE,
    ));
}

/// Number of sampled points per quarter-circle arc in [`flow_out_outline`],
/// not counting the arc's own start point (which is always the previous
/// point already pushed onto the path).
const FLOW_OUT_ARC_SEGMENTS: usize = 8;

/// How one side of a [`flow_out_outline`]/[`paint_flow_out`] shape meets the
/// pod above it -- `docs/design/2026-09-24_flyout-end-condition.md`: a
/// flyout under a *middle* button gets a flare on both sides (a "T" join); a
/// flyout under the pod's *first or last* button continues that side's
/// straight outer edge straight down instead (an "L" join, the flare only on
/// the inner side). The caller decides which from the held button's position
/// in its own pod -- this type just carries the decision into the geometry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    /// Concave fillet flaring outward from the pod's straight edge, into a
    /// convex rounded corner at the column's bottom on this side.
    Flare,
    /// This side continues the pod's straight outer edge straight down --
    /// no flare, no rounded corner, the column's edge flush with the pod's.
    Flush,
}

/// Points along a quarter-circle-or-less arc of radius `r` centred at
/// `centre`, from angle `from` to `to`, `FLOW_OUT_ARC_SEGMENTS` of them, not
/// including the arc's own mathematical start point (the caller's previous
/// point already coincides with it). Shared by [`flow_out_outline`] (the
/// stroked path) and [`paint_flow_out`] (the fanned fill wedges), so the two
/// can never sample an arc differently.
fn flow_out_arc_points(r: f32, centre: egui::Pos2, from: f32, to: f32) -> Vec<egui::Pos2> {
    (1..=FLOW_OUT_ARC_SEGMENTS)
        .map(|i| {
            let t = i as f32 / FLOW_OUT_ARC_SEGMENTS as f32;
            let theta = egui::lerp(from..=to, t);
            egui::pos2(centre.x + r * theta.cos(), centre.y + r * theta.sin())
        })
        .collect()
}

/// Clamps a fillet radius to what `column` can actually hold: at most half
/// its width, and at most half its own height above `y0` (the pod's bottom
/// edge) -- so a narrow or barely-open column still produces a valid, finite
/// outline. Shared by [`flow_out_outline`] and [`paint_flow_out`] so the two
/// can never clamp differently.
fn flow_out_radius(y0: f32, column: egui::Rect, r: f32) -> f32 {
    let vertical_room = ((column.bottom() - y0) / 2.0).max(0.0);
    r.min(column.width() / 2.0).min(vertical_room).max(0.0)
}

/// Builds the combined "flow-out" outline: a single CLOSED path around the
/// pod's own silhouette *and* the flyout column growing out of it, as one
/// shape -- the 2026-09-24 design rethink (`docs/design/
/// 2026-09-24_flyout-flush-edge-offset.md`) that replaced painting the pod
/// and the flyout separately and trying to patch the seam between them.
/// Traversed clockwise starting just past the pod's top-left corner:
///
/// - top edge, top-right corner (always rounded, radius `pod_radius`);
/// - right edge down to the pod's bottom edge `y0 = pod.bottom()`;
/// - **right side join**: [`Join::Flare`] draws the pod's own bottom-right
///   corner (rounded, `pod_radius`) and a flat run of pod-bottom-edge before
///   curving concave into the column (mirrors the old open path's right
///   arm); [`Join::Flush`] skips that corner entirely and continues the
///   pod's straight edge down past `y0` -- no separate corner to go out of
///   sync with the column, because there no longer is one;
/// - the column's bottom edge and its two bottom corners (always rounded,
///   radius `r`, clamped by [`flow_out_radius`]);
/// - **left side join**, mirroring the right;
/// - back up the pod's left edge to close.
///
/// `pod`/`pod_radius` are the pod's own outer rect and corner radius --
/// exactly the values [`module_frame_at`] paints the pod with, so a caller
/// that fills and strokes this outline is guaranteed to line up with it
/// pixel for pixel instead of drifting the way two independently-painted
/// shapes could. `column`/`r` are the flyout column's current (possibly
/// mid-morph) rect and fillet radius -- `r` may be smaller than
/// `pod_radius` while the flyout is still growing out of its neck; the
/// straight segments between them absorb the difference with no kink.
pub fn flow_out_outline(
    pod: egui::Rect,
    pod_radius: f32,
    column: egui::Rect,
    r: f32,
    left: Join,
    right: Join,
) -> Vec<egui::Pos2> {
    use std::f32::consts::{FRAC_PI_2, PI};

    let y0 = pod.bottom();
    let l = column.left();
    let right_x = column.right();
    let b = column.bottom();
    let r = flow_out_radius(y0, column, r);
    let pr = pod_radius
        .max(0.0)
        .min(pod.width() / 2.0)
        .min(pod.height() / 2.0);

    let mut pts = Vec::with_capacity(8 * FLOW_OUT_ARC_SEGMENTS + 16);

    // Top edge (top-left corner is closed implicitly at the end).
    pts.push(egui::pos2(pod.left() + pr, pod.top()));
    pts.push(egui::pos2(pod.right() - pr, pod.top()));
    // Top-right corner: -90deg -> 0deg, centred (R - pr, top + pr).
    pts.extend(flow_out_arc_points(
        pr,
        egui::pos2(pod.right() - pr, pod.top() + pr),
        -FRAC_PI_2,
        0.0,
    ));
    // Right edge down to just above the pod's bottom edge.
    pts.push(egui::pos2(pod.right(), y0 - pr));

    match right {
        Join::Flare => {
            // Pod's own bottom-right corner, still rounded (this side isn't
            // where the column attaches): 0deg -> 90deg.
            pts.extend(flow_out_arc_points(
                pr,
                egui::pos2(pod.right() - pr, y0 - pr),
                0.0,
                FRAC_PI_2,
            ));
            // Flat run along the pod bottom to the column's own flare start.
            pts.push(egui::pos2(right_x + r, y0));
            // Concave fillet down into the column: 270deg -> 180deg
            // (reverse of the old open path's forward sweep).
            pts.extend(flow_out_arc_points(
                r,
                egui::pos2(right_x + r, y0 + r),
                PI + FRAC_PI_2,
                PI,
            ));
        }
        Join::Flush => {
            // Continue the pod's own straight edge (`right_x == pod.right()`
            // here) straight down -- no corner, no flare tip. The
            // unconditional push below carries it the rest of the way.
        }
    }
    // Down the column's right side to its bottom-right corner, then the
    // corner itself: 0deg -> 90deg, centred (R - r, B - r).
    pts.push(egui::pos2(right_x, b - r));
    pts.extend(flow_out_arc_points(
        r,
        egui::pos2(right_x - r, b - r),
        0.0,
        FRAC_PI_2,
    ));

    // Column bottom edge, right to left.
    pts.push(egui::pos2(l + r, b));

    // Bottom-left column corner: 90deg -> 180deg, centred (L + r, B - r).
    pts.extend(flow_out_arc_points(
        r,
        egui::pos2(l + r, b - r),
        FRAC_PI_2,
        PI,
    ));

    match left {
        Join::Flare => {
            // Up the column's left side.
            pts.push(egui::pos2(l, y0 + r));
            // Concave fillet back out to the pod bottom: 0deg -> -90deg.
            pts.extend(flow_out_arc_points(
                r,
                egui::pos2(l - r, y0 + r),
                0.0,
                -FRAC_PI_2,
            ));
            // Flat run back to the pod's own bottom-left corner.
            pts.push(egui::pos2(pod.left() + pr, y0));
            // Pod's own bottom-left corner: 90deg -> 180deg.
            pts.extend(flow_out_arc_points(
                pr,
                egui::pos2(pod.left() + pr, y0 - pr),
                FRAC_PI_2,
                PI,
            ));
        }
        Join::Flush => {
            // Continue straight up the pod's own edge (`l == pod.left()`).
            pts.push(egui::pos2(l, y0 - pr));
        }
    }

    // Up the pod's left edge, and the top-left corner closes the loop.
    pts.push(egui::pos2(pod.left(), pod.top() + pr));
    pts.extend(flow_out_arc_points(
        pr,
        egui::pos2(pod.left() + pr, pod.top() + pr),
        PI,
        PI + FRAC_PI_2,
    ));

    pts
}

/// Paints the pod *and* its open flyout column as one silhouette -- the
/// 2026-09-24 rethink: the column/wedge fill below is drawn in the flyout's
/// own Foreground `Area` (which always paints after the module frame's
/// Middle-order pass -- see [`draw_flyout_column`]) from the exact same
/// `pod`/`pod_radius`/`fill`/`stroke` values [`module_frame_at`] used, so it
/// lines up with the pod pixel for pixel instead of drifting.
///
/// Fill (as convex pieces -- the combined outline is non-convex, so
/// `egui`'s fan-triangulated `convex_polygon` can't take the whole shape at
/// once):
/// - [`flow_out_pod_patches`]'s small patches, updating only the sliver of
///   the pod's *own* silhouette a held-open flyout actually changes (see
///   that function's doc comment for what and why -- notably, **not** the
///   whole pod, which is what this function used to fill and which is what
///   erased the pod's own buttons and label; see the 2026-09-25 note below);
/// - the column body, bottom corners rounded (radius `r`) on both sides --
///   flush or flare, the *column's* own bottom corner is always rounded,
///   only the *pod's* corner above it is conditionally squared off;
/// - each `Flare` side's fillet wedge, fanned from the pod-bottom corner
///   point, same as before.
///
/// Then the combined outline (pod + column, [`flow_out_outline`]) is
/// stroked once on top -- for the column/wedge region this is the only
/// visible line, since the fill there already covers everything it crosses;
/// for the pod's own unpatched edges it retraces a line [`module_frame_at`]
/// already stroked underneath, which is a harmless no-op overlay (same
/// position, same color).
///
/// `painter`'s clip rect must already include the flare (on whichever sides
/// have one) and the full `pod` rect -- callers should expand their clip by
/// `r + stroke.width` past `column` on a `Flare` side.
///
/// `label_background` is the pod's own label-pill color (`ModuleFrameStyle::
/// label_background`) -- needed only for [`flow_out_pod_patches`]'s
/// `Join::Flush`-left corner patch, which can land under the label strip;
/// see that function's doc comment for why.
///
/// **2026-09-25 fix** (Chris's screenshot, `docs/design/
/// 2026-09-25_flyout-hides-pod-icons.png`): this used to `rect_filled` the
/// *whole* `pod` rect here before anything else, on the theory that "just
/// repaint the capsule correctly, corner shape and all" was simpler than
/// patching a seam. It was simpler, but wrong: the pod's own buttons (drawn
/// by `draw_button_row`) and its label pill (`vertical_label_pill`) are
/// painted once, in the Middle order layer, by `module_frame_at` -- *before*
/// this function's caller (`draw_flyout_column`) runs its Foreground-order
/// `Area` this same frame. Re-filling the entire pod here therefore painted
/// an opaque rect straight over already-painted buttons and label, which is
/// exactly "the pod area above the column is an empty filled shape" from
/// Chris's report. [`flow_out_pod_patches`] replaces that with only the two
/// regions a held-open flyout actually changes.
///
/// One small opaque patch [`flow_out_pod_patches`] wants painted, tagged
/// with which color it needs -- factored out of [`paint_flow_out`] as data
/// (rather than inlined `painter.rect_filled` calls) so a test can assert
/// on the patch rects themselves, with no `egui::Painter`/`Context` needed,
/// and without duplicating the geometry a real paint pass uses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PodPatch {
    /// Erases the pod's old straight bottom border across the column's
    /// current span -- painted in the pod's own `fill`.
    Neck(egui::Rect),
    /// A `Join::Flush` side's old rounded corner, squared off -- painted in
    /// the pod's own `fill`. On the left side this sits *under* a
    /// [`LabelCorner`](PodPatch::LabelCorner) patch painted on top of it.
    Corner(egui::Rect),
    /// The part of a left [`Corner`](PodPatch::Corner) patch that falls
    /// under the label strip -- painted in `label_background` instead, on
    /// top of that `Corner` patch.
    LabelCorner(egui::Rect),
}

impl PodPatch {
    #[cfg(test)]
    fn rect(self) -> egui::Rect {
        match self {
            PodPatch::Neck(r) | PodPatch::Corner(r) | PodPatch::LabelCorner(r) => r,
        }
    }
}

/// The small patches that update the pod's *own* silhouette for a held-open
/// flyout -- everything [`paint_flow_out`] fills that is not the column body
/// or a fillet wedge (both of those are entirely below/beside the pod, never
/// overlapping its interior, so they need no such care). See
/// [`paint_flow_out`]'s doc comment (2026-09-25 fix) for why this exists at
/// all: a held-open flyout only actually changes two things about the pod's
/// own silhouette, and patching just those, instead of re-filling the whole
/// pod, is what keeps the pod's own buttons and label visible.
///
/// - **Neck**: the pod's bottom border needs to read as *open* into the
///   column, across whatever the column's current horizontal span is this
///   frame (the animating reveal rect while opening/closing, or the settled
///   full column once open) -- so this patch tracks it precisely with no
///   extra state of its own. Height is `stroke_width` (how far
///   `StrokeKind::Inside` draws the old border in from the edge), clamped to
///   `GAP` for the same reason as the corner patches below.
/// - **Corner** (`Join::Flush` sides only): the pod's own bottom corner
///   there needs to go from rounded to square, matching the new combined
///   outline -- a `Join::Flare` corner is unchanged (still the same rounded
///   shape), so nothing is patched there at all. Sized to the old rounded
///   corner's own bounding square, so the new stroked square corner has a
///   clean background instead of the old arc peeking out from underneath.
/// - **LabelCorner** (left `Join::Flush` only): that corner sits under the
///   pod's own label strip -- `Join::Flush` on the left is always the label
///   side (`draw_button_row`'s doc comment: the pod's first button gets
///   `Flush` on its *outer* side, and the label strip is always that
///   outer-left edge), not bare pod fill. `vertical_label_pill` painted its
///   own rounded corner there in `label_background`, on top of the plain pod
///   fill, so it needs re-squaring in that same color -- clipped to
///   `LABEL_STRIP_W`, since the corner patch's height (from `pod_radius`)
///   can exceed the label's fixed width at a large Interface Scale, and only
///   the label's own width is actually painted in its color.
///
/// Every patch height is clamped to `GAP` -- not just `pod_radius` -- for a
/// reason worth spelling out once here rather than at each call site:
/// `pod_radius` is `0.138 * row_h` ([`pod_corner_radius`]) and, at the
/// shipped default sizing, happens to land just under `GAP` (the button
/// row's own top/bottom inset, fixed regardless of Interface Scale) -- but
/// nothing *enforces* that relationship, and a host with a larger button-to-
/// row-height ratio could grow it past `GAP`. Clamping means a patch can
/// never reach as far as the button icons even then; in that (untested/
/// unusual) configuration the old corner arc's outermost sliver may not
/// fully erase, which is a far smaller visual glitch than eating a button.
fn flow_out_pod_patches(
    pod: egui::Rect,
    pod_radius: f32,
    column: egui::Rect,
    left: Join,
    right: Join,
    stroke_width: f32,
) -> Vec<PodPatch> {
    let y0 = pod.bottom();
    let l = column.left();
    let right_x = column.right();
    let pr = pod_radius
        .max(0.0)
        .min(pod.width() / 2.0)
        .min(pod.height() / 2.0);
    let corner_h = pr.min(GAP);

    let mut patches = Vec::with_capacity(4);

    if column.width() > 0.0 {
        let neck_h = stroke_width.max(1.0).min(GAP);
        patches.push(PodPatch::Neck(egui::Rect::from_min_max(
            egui::pos2(l, y0 - neck_h),
            egui::pos2(right_x, y0),
        )));
    }

    if left == Join::Flush && corner_h > 0.0 {
        let corner = egui::Rect::from_min_max(
            egui::pos2(pod.left(), y0 - corner_h),
            egui::pos2(pod.left() + corner_h, y0),
        );
        patches.push(PodPatch::Corner(corner));
        let label_patch_w = corner_h.min(LABEL_STRIP_W);
        if label_patch_w > 0.0 {
            patches.push(PodPatch::LabelCorner(egui::Rect::from_min_max(
                egui::pos2(pod.left(), y0 - corner_h),
                egui::pos2(pod.left() + label_patch_w, y0),
            )));
        }
    }
    if right == Join::Flush && corner_h > 0.0 {
        patches.push(PodPatch::Corner(egui::Rect::from_min_max(
            egui::pos2(pod.right() - corner_h, y0 - corner_h),
            egui::pos2(pod.right(), y0),
        )));
    }

    patches
}

pub fn paint_flow_out(
    painter: &egui::Painter,
    pod: egui::Rect,
    pod_radius: f32,
    column: egui::Rect,
    r: f32,
    left: Join,
    right: Join,
    fill: egui::Color32,
    stroke: egui::Stroke,
    label_background: egui::Color32,
) {
    let y0 = pod.bottom();
    let l = column.left();
    let right_x = column.right();
    let b = column.bottom();
    let r = flow_out_radius(y0, column, r);

    let outline = flow_out_outline(pod, pod_radius, column, r, left, right);

    // (a) Patch only what a held-open flyout actually changes about the
    // pod's own silhouette -- see this function's doc comment for why this
    // replaced a full-pod `rect_filled`, and `flow_out_pod_patches`' own doc
    // comment for the patches themselves and why each is safely clear of the
    // button icons and the bulk of the label pill.
    for patch in flow_out_pod_patches(pod, pod_radius, column, left, right, stroke.width) {
        match patch {
            PodPatch::Neck(rect) => painter.rect_filled(rect, 0.0, fill),
            PodPatch::Corner(rect) => painter.rect_filled(rect, 0.0, fill),
            PodPatch::LabelCorner(rect) => painter.rect_filled(rect, 0.0, label_background),
        };
    }

    // (b) the column body -- bottom corners always rounded (radius `r`),
    // regardless of join: the *pod's* corner above is what a `Flush` side
    // squares off, not the column's own.
    if b > y0 {
        let body = egui::Rect::from_min_max(egui::pos2(l, y0), egui::pos2(right_x, b));
        let flare_r = r.round().clamp(0.0, u8::MAX as f32) as u8;
        painter.rect_filled(
            body,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: flare_r,
                se: flare_r,
            },
            fill,
        );
    }

    if r > 0.0 {
        // (c) fillet wedges, `Flare` sides only.
        if left == Join::Flare {
            let mut left_wedge = Vec::with_capacity(FLOW_OUT_ARC_SEGMENTS + 2);
            left_wedge.push(egui::pos2(l, y0));
            left_wedge.push(egui::pos2(l - r, y0));
            left_wedge.extend(flow_out_arc_points(
                r,
                egui::pos2(l - r, y0 + r),
                -std::f32::consts::FRAC_PI_2,
                0.0,
            ));
            painter.add(egui::Shape::convex_polygon(
                left_wedge,
                fill,
                egui::Stroke::NONE,
            ));
        }
        if right == Join::Flare {
            let mut right_wedge = Vec::with_capacity(FLOW_OUT_ARC_SEGMENTS + 2);
            right_wedge.push(egui::pos2(right_x, y0));
            right_wedge.push(egui::pos2(right_x, y0 + r));
            right_wedge.extend(flow_out_arc_points(
                r,
                egui::pos2(right_x + r, y0 + r),
                std::f32::consts::PI,
                std::f32::consts::PI + std::f32::consts::FRAC_PI_2,
            ));
            painter.add(egui::Shape::convex_polygon(
                right_wedge,
                fill,
                egui::Stroke::NONE,
            ));
        }
    }

    // The combined outline -- pod + column as one closed, stroked shape.
    painter.add(egui::Shape::closed_line(outline, stroke));
}

/// Draws the flyout column "growing out of the pod as one outline" below
/// `anchor_rect` (the held button's own rect) -- same fill/border as the
/// module capsule, joined to it with no seam (the capsule's bottom border
/// segment under the button is overpainted, since this Foreground `Area`
/// always paints after the module frame's own `Middle`-order painting this
/// frame). Drawn in a Foreground `Area` so it never affects the ribbon row's
/// own height/layout. Returns the index of the item released over, this
/// frame, if any -- the caller (`button_with_flyout_joined`) decides whether that
/// counts as a pick (only while `presence.interactive`, i.e. not while
/// closing).
/// Fraction of the final width/height/radius the flyout starts at, at
/// `reveal == 0` -- the "small bump/neck emerging from the pod bottom" shape
/// the Dynamic-Island-style morph opens from
/// (`docs/design/2026-09-19_animated-reveals-transforms.md`), rather than a
/// full-width column that merely grows downward.
const FLOW_OUT_NECK_FRACTION: f32 = 0.4;

/// Reveal threshold past which items start fading/sliding in -- below this
/// the flyout is still mostly "shape", per the morph spec's "items fade/
/// slide in only after the shape is ~60% open". Also, run in reverse, the
/// reason closing reads as "items fade first, then the shape retracts": the
/// same single `presence.reveal` value drives both, so items reach zero
/// opacity at `reveal == ITEMS_REVEAL_THRESHOLD` while the shape itself
/// keeps shrinking all the way down to `reveal == 0`.
const ITEMS_REVEAL_THRESHOLD: f32 = 0.6;

fn draw_flyout_column<A>(
    ui: &mut egui::Ui,
    host: &dyn RibbonHost,
    key: &'static str,
    anchor_rect: egui::Rect,
    flyout: &RibbonFlyout<A>,
    left: Join,
    right: Join,
    presence: crate::motion::PresenceFrame,
) -> Option<usize> {
    let ctx = ui.ctx().clone();
    // A host that painted dark ink on a light surface (mini_ribbon) holds that
    // ink in its own scoped visuals; the flyout's foreground Area starts from
    // the context's visuals instead, so carry the scoped visuals over only
    // when they have dark ink under dark visuals. Every other case is untouched.
    let inherited_visuals = {
        let visuals = ui.visuals();
        (visuals.dark_mode && crate::theme::is_dark(visuals.strong_text_color()))
            .then(|| visuals.clone())
    };
    let pod_label = ctx.data(|d| d.get_temp::<String>(current_pod_label_id()));
    mark_pull_down_shown(&ctx, pod_label);
    let style = host.module_frame_style();
    let button_size = host.button_size();
    let item_h = button_size.y;
    let row_h = item_h + GAP * 2.0;
    let r = pod_corner_radius(row_h);

    // Padding around each item's glyph+caption, and around the column as a
    // whole -- `docs/design/2026-09-24_flyout-end-condition.md`: "we don't
    // have to be quite so stingy with the screen real estate", sized off the
    // pod's own proportion system (`~0.17*H` is the same gap the pod uses
    // between its own buttons; `~0.12*H`/`~0.15*H` are new flyout-only
    // proportions in that spirit).
    let pad_h = 0.17 * row_h;
    let pad_v_between = 0.12 * row_h;
    let pad_v_col = 0.15 * row_h;

    let n = flyout.items.len().max(1) as f32;
    let natural_h = 2.0 * pad_v_col + item_h * n + pad_v_between * (n - 1.0).max(0.0);

    // Wide enough for the anchor button *and* every item's own content, plus
    // horizontal padding each side -- fixes items with a longer caption than
    // the button that opens them (e.g. Output's flyout: "print"/"pdf"/
    // "image"/"publish" against the "output" button) reading clipped or
    // packed tight at the column's edge.
    let content_w = flyout
        .items
        .iter()
        .fold(anchor_rect.width().max(button_size.x), |w, item| {
            w.max(host.button_width(ui, item.key, item.label))
        });
    let mut final_w = content_w + 2.0 * pad_h;

    // The column's final left edge and horizontal centre -- symmetric growth
    // past the anchor button on both sides for a T join, but pinned flush to
    // the *pod's* outer edge (growing only inward) on a Flush side, per the
    // end-condition spec. The pod edge, not the button's: the pod has end
    // padding past its first/last button, and pinning to the button left the
    // column short of the pod's straight end (Chris, 2026-09-24 screenshots).
    // Widened if needed so the column still spans the whole button.
    let pod = ui
        .data(|d| d.get_temp::<egui::Rect>(current_pod_rect_id()))
        .filter(|p| p.x_range().contains(anchor_rect.center().x))
        .unwrap_or(anchor_rect);
    let final_left = match (left, right) {
        (Join::Flush, _) => {
            final_w = final_w.max(anchor_rect.right() - pod.left());
            pod.left()
        }
        (_, Join::Flush) => {
            final_w = final_w.max(pod.right() - anchor_rect.left());
            pod.right() - final_w
        }
        _ => anchor_rect.center().x - final_w / 2.0,
    };
    let final_centre_x = final_left + final_w / 2.0;

    // -- Shape morph: width, height and fillet radius all animate together
    // from a small neck to the final shape, using the same `presence.reveal`
    // (already `MotionSpec::EXPAND`'s springy back-out while opening,
    // `MotionSpec::COLLAPSE`'s plain ease-out while closing -- see
    // `button_with_flyout_joined`). Overshoot on each is capped at
    // `MotionSpec::EXPAND_OVERSHOOT_CAP_PX`, paint-only, and never feeds back
    // into ribbon layout (this whole function draws into a Foreground `Area`
    // that never affects row height).
    let grow = |start_frac: f32, target: f32| -> f32 {
        let start = target * start_frac;
        let span = (target - start).max(0.0);
        start
            + crate::motion::cap_overshoot(
                span * presence.reveal.max(0.0),
                span,
                MotionSpec::EXPAND_OVERSHOOT_CAP_PX,
            )
            .clamp(0.0, span + MotionSpec::EXPAND_OVERSHOOT_CAP_PX)
    };
    let revealed_w = grow(FLOW_OUT_NECK_FRACTION, final_w);
    let revealed_h = grow(FLOW_OUT_NECK_FRACTION, natural_h);
    let revealed_r = grow(FLOW_OUT_NECK_FRACTION, r);
    let revealed_left = final_centre_x - revealed_w / 2.0;

    // Shape opacity ramps in fast (this is a size morph, not a fade); item
    // opacity only starts past `ITEMS_REVEAL_THRESHOLD` -- see that const's
    // doc comment for why this also gives closing its "items fade first"
    // read for free.
    let shape_opacity = (presence.reveal.clamp(0.0, 1.0) / 0.15).min(1.0);
    let items_opacity = ((presence.reveal.clamp(0.0, 1.0) - ITEMS_REVEAL_THRESHOLD)
        / (1.0 - ITEMS_REVEAL_THRESHOLD))
        .clamp(0.0, 1.0);

    // The shape joins the *pod's* bottom edge, not the button's: pods
    // extend below their buttons, and attaching at the button's bottom put
    // the fillets inside the pod and left the pod's bottom border running
    // through the join (Chris, 2026-09-24 screenshot).
    let attach = egui::Rect::from_min_max(
        anchor_rect.min,
        egui::pos2(anchor_rect.max.x, pod.bottom().max(anchor_rect.bottom())),
    );
    let col_min = egui::pos2(revealed_left, attach.bottom());
    let full_rect = egui::Rect::from_min_size(
        egui::pos2(final_left, attach.bottom()),
        egui::vec2(final_w, natural_h),
    );
    let reveal_column = egui::Rect::from_min_size(col_min, egui::vec2(revealed_w, revealed_h));

    let mut picked = None;
    let primary_released = ctx.input(|i| i.pointer.primary_released());
    ctx.data_mut(|d| d.insert_temp(flyout_column_rect_id(key), full_rect));

    // Read back the exact radius `module_frame_at` painted this pod with --
    // see `current_pod_radius_id`'s doc comment. Falls back to the locally
    // computed `r` (which agrees with it in the ordinary case) if nothing
    // was recorded this frame, e.g. a test driving `draw_flyout_column`
    // directly without going through a module frame first.
    let pod_radius = ctx
        .data(|d| d.get_temp::<f32>(current_pod_radius_id()))
        .unwrap_or(r);

    egui::Area::new(egui::Id::unique(("ribbon_flyout_area", key)))
        .fixed_pos(full_rect.left_top())
        .order(egui::Order::Foreground)
        .interactable(presence.interactive)
        .show(&ctx, |ui| {
            if let Some(visuals) = &inherited_visuals {
                *ui.visuals_mut() = visuals.clone();
            }
            // Expand the clip past the widest the shape can get this frame
            // (`full_rect`, plus the flare past it on `Flare` sides) --
            // *and* past the whole pod, which this Area now repaints in
            // full (see `paint_flow_out`'s doc comment) -- otherwise the
            // fillets or the pod's own top/sides get cut off.
            let flare = r + style.border_width;
            let base = pod.union(full_rect);
            // The outline is stroked centred on its path, and the open spring
            // can overshoot `final_w` and `natural_h` by up to
            // `EXPAND_OVERSHOOT_CAP_PX` on every side it grows, so the clip
            // carries that margin past the sides and the bottom as well.
            let overshoot = MotionSpec::EXPAND_OVERSHOOT_CAP_PX;
            let paint_clip = egui::Rect::from_min_max(
                base.left_top()
                    - egui::vec2(flare + overshoot, style.border_width + flare + overshoot),
                base.right_bottom()
                    + egui::vec2(flare + overshoot, style.border_width + overshoot),
            );
            ui.set_clip_rect(paint_clip);
            ui.set_opacity(shape_opacity);

            let fill_color = ui
                .data(|d| d.get_temp::<egui::Color32>(current_pod_fill_id()))
                .unwrap_or_else(|| ui.visuals().window_fill());
            let stroke = egui::Stroke::new(style.border_width, style.border);
            paint_flow_out(
                ui.painter(),
                pod,
                pod_radius,
                reveal_column,
                revealed_r,
                left,
                right,
                fill_color,
                stroke,
                style.label_background,
            );

            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(full_rect)
                    .layout(egui::Layout::top_down(egui::Align::Center)),
            );
            child.set_opacity(items_opacity);
            child.spacing_mut().item_spacing.y = pad_v_between;
            child.add_space(pad_v_col);
            // The button's flyout cue (its chevron) belongs under the button
            // only; the column's items are not flyout buttons, so clear the
            // flag while they draw. `draw_button` restores it after this.
            host.set_has_flyout(false);
            ctx.data_mut(|d| d.insert_temp(drawing_flyout_items_id(), true));
            for (i, item) in flyout.items.iter().enumerate() {
                let resp = host.icon_button(
                    &mut child,
                    item.key,
                    item.label,
                    false,
                    item.enabled,
                    item.disabled_hint,
                );
                if presence.interactive && primary_released && item.enabled && resp.hovered() {
                    picked = Some(i);
                }
            }
            ctx.data_mut(|d| d.insert_temp(drawing_flyout_items_id(), false));
            host.set_has_flyout(true);
        });

    picked
}

/// Render the button groups. Returns the actions clicked this frame. One
/// row, horizontally scrollable if the groups exceed the window width --
/// groups must never wrap onto extra rows (each group is measured and
/// allocated exactly, since a bare child inside a horizontal row claims all
/// remaining width and stacks every group onto its own line).
pub fn ribbon_panel<A: Clone>(
    ui: &mut egui::Ui,
    groups: &[RibbonGroup<A>],
    host: &impl RibbonHost,
) -> Vec<A> {
    let mut actions: Vec<A> = Vec::new();
    let button_size = host.button_size();
    let row_h = button_size.y + GAP * 2.0;
    // Resolved once per row, not per module: it cannot vary between modules
    // (it's a theme lookup, not a per-group decision) and a host is free to
    // do real work in `module_frame_style` -- the host app's parses color tokens.
    let frame_style = host.module_frame_style();

    // Note, 2026-08-30: the host app (the only current caller of this crate that's
    // actively iterating on ribbon visuals) uses `ribbon_panel_modules`
    // below, not this function -- this one is the host app's entry point. Chris
    // asked for `ScrollArea` to come out of the host app's ribbon specifically
    // ("does NOT need any scrolling capability"); left untouched here
    // rather than silently changing the host app's own ribbon behavior too.
    egui::ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, group) in groups.iter().enumerate() {
                // Only before the *first* module -- egui's own
                // `item_spacing.x` (8.0 by default, the same as `GAP`)
                // already lands between every later pair of allocations
                // automatically. Adding `GAP` there too double-counted it
                // (Chris, 2026-08-14: the horizontal gap between frames read
                // wider than the vertical padding inside them). The first
                // module has no preceding allocation for `item_spacing` to
                // apply after, so it still needs an explicit space -- and
                // this is the one Chris confirmed reads correctly as-is,
                // so it's untouched.
                if i == 0 {
                    ui.add_space(GAP);
                }
                let content_w =
                    group_content_width_var(ui, &group.buttons, host, ui.spacing().item_spacing.x);
                let (mut child, outline) =
                    module_frame(ui, group.label, content_w, row_h, frame_style);
                draw_button_row(&mut child, group, host, &mut actions);
                paint_pod_outline(ui, outline);
            }
        });
    });

    actions
}

/// One pod's animated position/width -- `x` is the pod's left edge relative
/// to the row's own origin, `w` its full outer width (label strip + content
/// + padding, i.e. what `module_frame_at` calls `outer_rect.width()`), each
/// a spring so a change in the row's module set moves *every* pod's `x`
/// and `w` together as one continuous rebalancing motion rather than each
/// module jumping straight to its new slot (Chris, 2026-09-24, on the
/// Quickshell layout-morph reference: pods "shift and shuffle"). `x` and
/// `w` retarget together, from the same spring, every frame the packed
/// layout changes -- including frames where nothing *looks* different to
/// the caller, since a still-settling neighbour keeps nudging every later
/// pod's target `x` until it settles too.
#[derive(Clone, Copy, Debug)]
struct PodAnim {
    x: crate::motion::SpringTween,
    w: crate::motion::SpringTween,
    /// When this pod's *content* started fading in -- either just now (a
    /// brand-new pod) or the moment a morph replaced its predecessor. Only
    /// used for the content cross-fade opacity; position/width are the
    /// springs above.
    content_started: f64,
    /// The pod's own look as last drawn, so a pod on its way out keeps its
    /// height and frame colour while it collapses.
    style: PodStyle,
}

/// Per-row animation state, keyed by [`ribbon_panel_modules`]'s `row_id` in
/// `ctx` memory. `pods` is keyed by pod label, which doubles as this
/// function's stable per-pod identity -- see that function's doc comment.
#[derive(Clone, Default)]
struct RibbonRowAnim {
    pods: std::collections::HashMap<&'static str, PodAnim>,
}

/// How long a morph target's content takes to cross-fade in once its
/// outline starts reshaping from the pod it replaced -- `docs/design/
/// 2026-09-24_quickshell-morph-reference.md`: "contents cross-fade (old out
/// in the first ~40%, new in after ~50%)". A single linear ramp over the
/// whole window approximates that close enough for a pod-sized capsule
/// without a second animation channel per pod.
const POD_CONTENT_CROSSFADE_SECS: f64 = 0.22;

/// Render an ordered list of modules -- the generalized form of
/// `ribbon_panel` that also accepts `RibbonModule::Custom` groups (tool
/// option fields, category units, ...) alongside plain button groups, each
/// drawn with the same module-frame treatment so the row reads as one
/// consistent set of modules.
///
/// **Spring-animated pods** (2026-09-24, `docs/design/
/// 2026-09-24_ribbon-pods-spec.md` "Motion" +
/// `docs/design/2026-09-24_quickshell-morph-reference.md`): every pod's
/// outer rect (`x`, `w`) is a spring retargeted every frame from the
/// current packed layout, keyed by `row_id` + the pod's own `label` in
/// `ctx` memory, so:
/// - a pod entering the row grows its width from `0` while its `x` starts
///   already at its target slot (no slide-in from elsewhere);
/// - a pod leaving keeps rendering an emptying capsule outline (no content
///   -- see below) at its last `x`, width springing to `0`, while every
///   other pod's `x`/`w` retarget to the new packed layout *immediately*,
///   so neighbours visibly close the gap rather than waiting;
/// - `morphs` lets a caller declare "this pod (by label) replaces that one
///   from last frame" (e.g. CREATE -> a tool's own pod when a draw tool
///   activates): the new pod's spring state is seeded from the old pod's
///   current `(x, w)` instead of growing from `0`, so the outline reshapes
///   continuously rather than one pod vanishing and another popping in;
///   its content cross-fades in over `POD_CONTENT_CROSSFADE_SECS`.
///
/// **Limit, by design**: a leaving pod that isn't claimed by a `morphs`
/// entry has no content to keep rendering -- this function only ever
/// receives *this* frame's `modules`, and a pod the host stopped passing is
/// gone from that list for good, closure and all. It still shrinks
/// visually (an empty capsule outline, no icons/labels) so neighbours read
/// as sliding into its space rather than jumping, but "the departing pod's
/// own icons visibly shrinking away" would need the host to keep
/// supplying a leaving pod's module for its collapse duration, which no
/// the host app caller does yet -- call this out to Chris rather than fake it.
pub fn ribbon_panel_modules<A: Clone>(
    ui: &mut egui::Ui,
    row_id: egui::Id,
    modules: Vec<RibbonModule<A>>,
    morphs: &[(&'static str, &'static str)],
    host: &impl RibbonHost,
) -> Vec<A> {
    ribbon_panel_modules_styled(ui, row_id, modules, morphs, &[], host)
}

/// [`ribbon_panel_modules`] with per-pod looks: `pod_styles` pairs a pod's
/// label with the [`PodStyle`] it is drawn in. A pod with no entry is drawn
/// as the row draws every pod, so `&[]` is exactly [`ribbon_panel_modules`].
///
/// A pod whose style is taller than the row hangs below it. The row
/// allocates its ordinary height regardless, so the caller's layout under
/// the ribbon is unchanged; the caller must leave the row unclipped below
/// (a floating `Area` does) for the overhang to show.
pub fn ribbon_panel_modules_styled<A: Clone>(
    ui: &mut egui::Ui,
    row_id: egui::Id,
    modules: Vec<RibbonModule<A>>,
    morphs: &[(&'static str, &'static str)],
    pod_styles: &[(&'static str, PodStyle)],
    host: &impl RibbonHost,
) -> Vec<A> {
    let style_of = |label: &str| -> PodStyle {
        pod_styles
            .iter()
            .find(|(l, _)| *l == label)
            .map(|(_, s)| *s)
            .unwrap_or_default()
    };
    let mut actions: Vec<A> = Vec::new();
    let button_size = host.button_size();
    let row_h = button_size.y + GAP * 2.0;
    // See `ribbon_panel`'s identical lookup for why this is hoisted.
    let frame_style = host.module_frame_style();
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let reduce = crate::motion::reduce_motion(&ctx);
    // Pods family tuning (`MotionFamily::Pods`, `docs/design/
    // 2026-09-19_animated-reveals-transforms.md`'s "Per-family tuning") --
    // `PODS_REBALANCE`'s own baseline is already "not too much" (Chris,
    // 2026-09-24) at the shipped default, but unlike the old `SNAPPY`-based
    // global-bounce path, it's deliberately underdamped enough that turning
    // the Pods bounce slider up actually does something (see that const's
    // doc comment). `exit_spring` stays `SMOOTH` (no bounce leaving), still
    // tuned by the Pods family's speed so Reduce Motion/exaggeration reach
    // it too.
    let pods_tuning = crate::motion::family_tuning(&ctx, crate::motion::MotionFamily::Pods);
    let rebalance_spring =
        crate::motion::Spring::PODS_REBALANCE.tuned(pods_tuning.bounce, pods_tuning.speed);
    let exit_spring = crate::motion::Spring::SMOOTH.tuned(pods_tuning.bounce, pods_tuning.speed);
    let item_spacing = ui.spacing().item_spacing.x;

    struct Placed<'a, A> {
        label: &'static str,
        natural_content_w: f32,
        module: RibbonModule<'a, A>,
    }
    let mut placed: Vec<Placed<'_, A>> = Vec::new();
    for module in modules {
        let (label, natural_content_w) = match &module {
            RibbonModule::Buttons(group) => {
                let w = group_content_width_var(ui, &group.buttons, host, item_spacing);
                (group.label, w)
            }
            RibbonModule::Custom { label, width, .. } => (*label, *width),
        };
        placed.push(Placed {
            label,
            natural_content_w,
            module,
        });
    }

    // Pack target `(x, outer_w)` left to right at natural size -- the
    // layout every pod's spring is chasing this frame.
    let end_gap = host.row_end_gap();
    let mut cursor = end_gap;
    let mut targets: Vec<(f32, f32)> = Vec::with_capacity(placed.len());
    for (i, p) in placed.iter().enumerate() {
        if i > 0 {
            cursor += item_spacing;
        }
        let outer_w = LABEL_STRIP_W + GAP + p.natural_content_w + GAP;
        targets.push((cursor, outer_w));
        cursor += outer_w;
    }
    let total_w = cursor + end_gap;

    let anim_key = row_id.with("spatial_ui_kit::ribbon::row_anim");
    let mut anim: RibbonRowAnim = ctx.data(|d| d.get_temp(anim_key)).unwrap_or_default();
    let present: std::collections::HashSet<&'static str> = placed.iter().map(|p| p.label).collect();

    // F9: while the host says the width is changing, appearing pods
    // start at natural width and morphs are ignored (see
    // `RibbonHost::appear_at_natural_width`).
    let appear_natural = host.appear_at_natural_width();
    for (p, (tx, tw)) in placed.iter().zip(targets.iter()) {
        // Only steal a morph source that is *not* also present this frame --
        // 2026-09-25 crash (Chris): when the host app's FILL tool pod appeared while
        // its morph source (CREATE) was *also* still in this frame's module
        // list (a one-frame overlap from `ribbon_morphs`' mapping), removing
        // `old_label` here could delete the very entry the still-present
        // "CREATE" placement had already retargeted earlier in this same
        // loop -- orphaning it before the draw loop below looked it up,
        // which is what turned a bookkeeping slip into a panic. `present` is
        // computed once, above, before this loop, precisely so this check
        // doesn't care about iteration order between the two.
        let morph_source = if appear_natural {
            None
        } else {
            morphs
                .iter()
                .find(|(new_label, old_label)| {
                    *new_label == p.label && !present.contains(old_label)
                })
                .and_then(|(_, old_label)| anim.pods.remove(old_label))
        };
        // A pod appearing at natural width also starts past its
        // content crossfade, so nothing about its entrance animates.
        let content_started = if appear_natural {
            now - POD_CONTENT_CROSSFADE_SECS
        } else {
            now
        };
        anim.pods.entry(p.label).or_insert_with(|| {
            if let Some(seed) = morph_source {
                PodAnim {
                    x: seed.x,
                    w: seed.w,
                    content_started,
                    style: PodStyle::default(),
                }
            } else {
                PodAnim {
                    x: crate::motion::SpringTween::new(*tx),
                    w: crate::motion::SpringTween::new(if appear_natural { *tw } else { 0.0 }),
                    content_started,
                    style: PodStyle::default(),
                }
            }
        });
        let pod = anim.pods.get_mut(p.label).expect("just inserted above");
        pod.style = style_of(p.label);
        if reduce {
            pod.x.snap(*tx);
            pod.w.snap(*tw);
        } else {
            pod.x.retarget(now, *tx, rebalance_spring);
            pod.w.retarget(now, *tw, rebalance_spring);
        }
    }

    // Pods no longer present this frame: keep their `PodAnim` (so
    // neighbours' `x` keeps reading a real last-known slot instead of one
    // popping out of existence) and spring their width to `0`; drop them
    // once collapsed. See this function's doc comment for why they can't
    // keep rendering real content.
    anim.pods.retain(|label, pod| {
        if present.contains(label) {
            return true;
        }
        if reduce {
            pod.w.snap(0.0);
        } else {
            pod.w.retarget(now, 0.0, exit_spring);
        }
        pod.w.value(now) > 0.5 || pod.w.is_animating(now)
    });

    let leaving_labels: Vec<&'static str> = anim
        .pods
        .keys()
        .filter(|l| !present.contains(*l))
        .copied()
        .collect();

    let (row_rect, _) =
        ui.allocate_exact_size(egui::vec2(total_w.max(1.0), row_h), egui::Sense::hover());
    let row_origin = row_rect.min;
    let mut animating_any = false;

    // Leaving pods first, so present pods (drawn after) paint on top as
    // they slide across a shrinking neighbour's space.
    for label in leaving_labels {
        // A graceful skip, not an `.expect` -- this bookkeeping is meant to
        // be infallible (`label` came from `anim.pods.keys()` moments ago),
        // but the 2026-09-25 morph-overlap crash showed a hidden path can
        // desync it. Missing this frame's animation for one pod reads as a
        // dropped frame, not an app crash.
        let Some(pod) = anim.pods.get(label).copied() else {
            continue;
        };
        animating_any |= pod.w.is_animating(now) || pod.x.is_animating(now);
        let w = pod.w.value(now).max(0.0);
        if w < 0.5 {
            continue;
        }
        let x = pod.x.value(now);
        let outer = egui::Rect::from_min_size(
            row_origin + egui::vec2(x, 0.0),
            egui::vec2(w, pod.style.outer_height(row_h)),
        );
        let content_w = (w - LABEL_STRIP_W - 2.0 * GAP).max(0.0);
        let (_, outline) = module_frame_at(
            ui,
            outer,
            label,
            content_w,
            row_h,
            frame_style,
            pod.style,
            1.0,
        );
        paint_pod_outline(ui, outline);
    }

    for (p, (tx, tw)) in placed.into_iter().zip(targets.iter()) {
        // As above -- graceful skip rather than an `.expect` that turns a
        // bookkeeping miss into a panic. A pod that lost its anim state this
        // frame just doesn't draw (and re-enters growing from 0 next frame,
        // via the retarget loop's `or_insert_with` above) instead of taking
        // the whole app down.
        let Some(pod) = anim.pods.get(p.label).copied() else {
            continue;
        };
        animating_any |= pod.w.is_animating(now) || pod.x.is_animating(now);
        let x = pod.x.value(now);
        let w = pod.w.value(now).max(0.0);
        let outer = egui::Rect::from_min_size(
            row_origin + egui::vec2(x, 0.0),
            egui::vec2(w, pod.style.outer_height(row_h)),
        );
        let content_w = (w - LABEL_STRIP_W - 2.0 * GAP).max(0.0);

        let since_content = (now - pod.content_started).max(0.0);
        let content_opacity = if reduce {
            1.0
        } else {
            ((since_content / POD_CONTENT_CROSSFADE_SECS) as f32).clamp(0.0, 1.0)
        };
        if content_opacity < 1.0 {
            animating_any = true;
        }

        let (mut child, outline) = module_frame_at(
            ui,
            outer,
            p.label,
            content_w,
            row_h,
            frame_style,
            pod.style,
            content_opacity,
        );
        match p.module {
            RibbonModule::Buttons(group) => draw_button_row(&mut child, &group, host, &mut actions),
            RibbonModule::Custom { render, .. } => actions.extend(render(&mut child)),
        }
        paint_pod_outline(ui, outline);
        let _ = tx;
        let _ = tw;
    }

    if animating_any {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(anim_key, anim));

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a two-pod row in a floating `Area` at the origin, with
    /// `pod_styles` applied. Returns the Area's rect and the paint shapes.
    fn styled_row_frame(
        ctx: &egui::Context,
        pod_styles: &[(&'static str, PodStyle)],
        events: Vec<egui::Event>,
        under_clicked: &mut bool,
    ) -> (egui::Rect, Vec<egui::epaint::ClippedShape>) {
        let mut area_rect = egui::Rect::NOTHING;
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 400.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                // Something clickable under the whole window, as a canvas is.
                let under = ui.interact(
                    ui.ctx().content_rect(),
                    egui::Id::unique("under"),
                    egui::Sense::click(),
                );
                *under_clicked |= under.clicked();
                area_rect = egui::Area::new(egui::Id::unique("row"))
                    .fixed_pos(egui::Pos2::ZERO)
                    .show(ui.ctx(), |ui| {
                        let modules: Vec<RibbonModule<i32>> = vec![
                            RibbonModule::Custom {
                                label: "Tall",
                                width: 100.0,
                                render: Box::new(|_| Vec::new()),
                            },
                            RibbonModule::Custom {
                                label: "Plain",
                                width: 100.0,
                                render: Box::new(|_| Vec::new()),
                            },
                        ];
                        ribbon_panel_modules_styled(
                            ui,
                            egui::Id::unique("row_anim"),
                            modules,
                            &[],
                            pod_styles,
                            &TestHost,
                        );
                    })
                    .response
                    .rect;
            },
        ));
        (area_rect, output.shapes)
    }

    fn settle(ctx: &egui::Context, pod_styles: &[(&'static str, PodStyle)]) -> egui::Rect {
        crate::motion::set_reduce_motion(ctx, true);
        let mut rect = egui::Rect::NOTHING;
        for _ in 0..3 {
            rect = styled_row_frame(ctx, pod_styles, Vec::new(), &mut false).0;
        }
        rect
    }

    const TALL: PodStyle = PodStyle {
        height: Some(104.0),
        border: None,
        label_background: None,
        label_foreground: None,
    };

    #[test]
    fn a_tall_pod_does_not_grow_the_row() {
        let plain = settle(&egui::Context::default(), &[]);
        let tall = settle(&egui::Context::default(), &[("Tall", TALL)]);
        assert_eq!(plain.height(), 56.0, "row is one button plus two gaps");
        assert_eq!(
            tall, plain,
            "a taller pod must leave the row's allocation alone"
        );
    }

    #[test]
    fn a_tall_pod_paints_below_the_row_and_its_neighbour_does_not() {
        let ctx = egui::Context::default();
        settle(&ctx, &[("Tall", TALL)]);
        let (_, shapes) = styled_row_frame(&ctx, &[("Tall", TALL)], Vec::new(), &mut false);
        let mut bottoms: Vec<f32> = Vec::new();
        for clipped in &shapes {
            if let egui::Shape::Rect(r) = &clipped.shape {
                bottoms.push(r.rect.bottom());
            }
        }
        assert!(
            bottoms.iter().any(|b| (*b - 104.0).abs() < 0.01),
            "the tall pod's capsule ends at its own height: {bottoms:?}"
        );
        assert!(
            bottoms.iter().any(|b| (*b - 56.0).abs() < 0.01),
            "the other pod keeps the row's height: {bottoms:?}"
        );
    }

    #[test]
    fn a_click_on_a_tall_pods_overhang_does_not_reach_what_is_under_it() {
        let click = |pos: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        // Inside the tall pod, below the row.
        let ctx = egui::Context::default();
        settle(&ctx, &[("Tall", TALL)]);
        let mut under = false;
        styled_row_frame(
            &ctx,
            &[("Tall", TALL)],
            click(egui::pos2(60.0, 90.0)),
            &mut under,
        );
        styled_row_frame(&ctx, &[("Tall", TALL)], Vec::new(), &mut under);
        assert!(!under, "the overhang must take the click");

        // The same point with no tall pod is open canvas.
        let ctx = egui::Context::default();
        settle(&ctx, &[]);
        let mut under = false;
        styled_row_frame(&ctx, &[], click(egui::pos2(60.0, 90.0)), &mut under);
        styled_row_frame(&ctx, &[], Vec::new(), &mut under);
        assert!(
            under,
            "control: without the tall pod the click goes through"
        );
    }

    #[test]
    fn a_pods_own_frame_colour_is_painted_after_its_tag() {
        // A frame is the stroked rect over a pod's whole width; a tag is the
        // filled rect one label strip wide. (Colours are not compared: the
        // test Area is still fading in, which scales every alpha.)
        let order = |pod_styles: &[(&'static str, PodStyle)]| -> Vec<(usize, usize)> {
            let ctx = egui::Context::default();
            settle(&ctx, pod_styles);
            let (_, shapes) = styled_row_frame(&ctx, pod_styles, Vec::new(), &mut false);
            let rects: Vec<(usize, &egui::epaint::RectShape)> = shapes
                .iter()
                .enumerate()
                .filter_map(|(i, c)| match &c.shape {
                    egui::Shape::Rect(r) => Some((i, r)),
                    _ => None,
                })
                .collect();
            let mut pods = Vec::new();
            for (tag_at, tag) in rects
                .iter()
                .filter(|(_, r)| (r.rect.width() - LABEL_STRIP_W).abs() < 0.01)
            {
                let frame_at = rects
                    .iter()
                    .find(|(_, r)| {
                        r.stroke.color != egui::Color32::TRANSPARENT
                            && r.rect.left() == tag.rect.left()
                    })
                    .map(|(i, _)| *i)
                    .expect("every pod has a frame");
                pods.push((*tag_at, frame_at));
            }
            pods
        };
        let style = PodStyle {
            border: Some(egui::Color32::from_rgb(1, 200, 3)),
            label_background: Some(egui::Color32::from_rgb(4, 60, 5)),
            ..PodStyle::default()
        };
        let pods = order(&[("Tall", style)]);
        assert_eq!(pods.len(), 2);
        assert!(pods[0].1 > pods[0].0, "a styled frame wraps its tag");
        assert!(
            pods[1].1 > pods[1].0,
            "an unstyled pod's frame is painted after its tag too (2026-12-12)"
        );
    }

    /// A minimal `RibbonHost` for headless testing -- a fixed 40x40 button,
    /// same as `RibbonHost::button_size`'s own default, and no theming
    /// beyond `ModuleFrameStyle::default()`.
    struct TestHost;
    impl RibbonHost for TestHost {
        fn icon_button(
            &self,
            ui: &mut egui::Ui,
            _key: &str,
            _label: &str,
            _selected: bool,
            enabled: bool,
            _disabled_hint: &str,
        ) -> egui::Response {
            let sense = if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let (rect, resp) = ui.allocate_exact_size(self.button_size(), sense);
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::TRANSPARENT);
            resp
        }
    }

    // ---------------------------------------------------------------
    // Clicks while the set of pods changes.

    fn plain_pod(
        label: &'static str,
        key: &'static str,
        action: i32,
    ) -> RibbonModule<'static, i32> {
        RibbonGroup {
            label,
            buttons: vec![RibbonButton {
                key,
                label: key,
                action,
                selected: false,
                enabled: true,
                disabled_hint: "",
                flyout: None,
            }],
        }
        .into()
    }

    /// One frame at time `t` of a row whose pods are `with_front` (a pod
    /// "Front" before "Target", the pod under test) or not. Returns the
    /// actions fired and whether the target's button was hovered.
    fn pod_frame(
        ctx: &egui::Context,
        t: f64,
        with_front: bool,
        events: Vec<egui::Event>,
        target_rect: &mut egui::Rect,
    ) -> (Vec<i32>, bool) {
        let mut fired = Vec::new();
        let mut hovered = false;
        ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 200.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let mut modules = Vec::new();
                if with_front {
                    modules.push(RibbonModule::Custom {
                        label: "Front",
                        width: 0.0,
                        render: Box::new(|_| Vec::new()),
                    });
                }
                modules.push(plain_pod("Target", "target_key", 7));
                struct Rec<'a>(&'a std::cell::Cell<egui::Rect>, &'a std::cell::Cell<bool>);
                impl RibbonHost for Rec<'_> {
                    // Wider than the slide, so the pointer stays over it.
                    fn button_size(&self) -> egui::Vec2 {
                        egui::vec2(120.0, 40.0)
                    }

                    fn icon_button(
                        &self,
                        ui: &mut egui::Ui,
                        _key: &str,
                        _label: &str,
                        _selected: bool,
                        _enabled: bool,
                        _disabled_hint: &str,
                    ) -> egui::Response {
                        let (rect, resp) =
                            ui.allocate_exact_size(self.button_size(), egui::Sense::click());
                        self.0.set(rect);
                        self.1.set(resp.hovered());
                        resp
                    }
                }
                let rect = std::cell::Cell::new(egui::Rect::NOTHING);
                let hov = std::cell::Cell::new(false);
                fired = ribbon_panel_modules(
                    ui,
                    egui::Id::unique("click_row"),
                    modules,
                    &[],
                    &Rec(&rect, &hov),
                );
                *target_rect = rect.get();
                hovered = hov.get();
            },
        )
        .drop_without_applying_deltas();
        (fired, hovered)
    }

    /// A pod leaves from in front of a button, which slides into its place.
    /// A press on the button on one frame and a release on a later one must
    /// still click it, and the pointer over it must read as hovering on every
    /// frame, however many frames after the change the release comes.
    #[test]
    fn a_press_and_release_reach_a_button_while_the_pods_change() {
        const DT: f64 = 1.0 / 60.0;
        let press = |pos: egui::Pos2, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // Where the button rests with a pod in front of it and without one;
        // a point inside both is over it for the whole slide.
        let rest = |with_front: bool| {
            let ctx = egui::Context::default();
            let mut rect = egui::Rect::NOTHING;
            let mut t = 0.0;
            for _ in 0..240 {
                pod_frame(&ctx, t, with_front, Vec::new(), &mut rect);
                t += DT;
            }
            rect
        };
        let (before, after) = (rest(true), rest(false));
        let overlap = before.intersect(after);
        assert!(overlap.width() > 2.0, "{before:?} {after:?}");
        let pos = overlap.center();

        // Under egui's 0.8 s limit on how long a click may last.
        for release_after in 2..45 {
            let ctx = egui::Context::default();
            let mut rect = egui::Rect::NOTHING;
            let mut t = 0.0;
            for _ in 0..240 {
                pod_frame(&ctx, t, true, Vec::new(), &mut rect);
                t += DT;
            }
            // The front pod leaves; the pointer comes to rest on the button.
            pod_frame(
                &ctx,
                t,
                false,
                vec![egui::Event::PointerMoved(pos)],
                &mut rect,
            );
            t += DT;
            let mut all = Vec::new();
            let mut hovers = Vec::new();
            for frame in 0..=release_after {
                let events = match frame {
                    1 => vec![press(pos, true)],
                    f if f == release_after => vec![press(pos, false)],
                    _ => Vec::new(),
                };
                let (fired, hovered) = pod_frame(&ctx, t, false, events, &mut rect);
                t += DT;
                all.extend(fired);
                hovers.push(hovered);
            }
            assert_eq!(
                all,
                vec![7],
                "released {release_after} frames after the pod left"
            );
            assert!(
                hovers.iter().skip(1).all(|h| *h),
                "hover flickered: {hovers:?} (release after {release_after})"
            );
        }
    }

    /// Two pods with one label never share an id, and a pod keeps its id from
    /// one frame to the next whatever is drawn before it.
    #[test]
    fn a_pods_scope_id_is_stable_and_unique_per_label() {
        let ctx = egui::Context::default();
        let mut runs: Vec<(egui::Id, egui::Id, egui::Id)> = Vec::new();
        for extra_before in [0, 3, 1] {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                for _ in 0..extra_before {
                    ui.label("x");
                }
                runs.push((
                    pod_scope_id(ui, "Draw"),
                    pod_scope_id(ui, "Draw"),
                    pod_scope_id(ui, "Edit"),
                ));
            })
            .drop_without_applying_deltas();
        }
        assert_ne!(runs[0].0, runs[0].1, "same label, same frame");
        assert_ne!(runs[0].0, runs[0].2);
        assert!(runs.iter().all(|r| *r == runs[0]), "{runs:?}");
    }

    fn test_flyout() -> RibbonFlyout<i32> {
        RibbonFlyout {
            kind: FlyoutKind::Alternatives,
            items: vec![
                FlyoutItem {
                    key: "item_a",
                    label: "Item A",
                    actions: vec![10],
                    enabled: true,
                    disabled_hint: "",
                },
                FlyoutItem {
                    key: "item_b",
                    label: "Item B",
                    actions: vec![20],
                    enabled: false,
                    disabled_hint: "Not available yet",
                },
            ],
        }
    }

    fn test_button() -> RibbonButton<i32> {
        RibbonButton {
            key: "test_btn",
            label: "Test",
            action: 1,
            selected: false,
            enabled: true,
            disabled_hint: "",
            flyout: Some(test_flyout()),
        }
    }

    // ---------------------------------------------------------------
    // Pure interaction-logic tests (`update_hold_state`/`resolve_release`).
    //
    // These exercise the exact decision logic `button_with_flyout_joined` runs,
    // without going through egui's own pointer/hit-testing pipeline --
    // headless `egui::Context` passes can drive `RawInput::time`
    // deterministically (see `motion.rs`'s own tests), but egui's hit
    // testing always tests this frame's pointer position against *last*
    // frame's registered widget rects (`Context::begin_pass`), which makes
    // simulating a realistic multi-frame press/hold/release/re-hover
    // choreography from raw `Event`s exercise egui's own input plumbing far
    // more than this crate's logic. Factoring the decision itself out as
    // pure functions (same shape as `motion.rs`'s `Presence`) keeps the
    // *logic* directly, deterministically testable; the presence-driven
    // render/animate half is covered below the same way `motion.rs` covers
    // `Presence` itself.
    // ---------------------------------------------------------------

    #[test]
    fn short_click_fires_main_action_not_items() {
        // Never crosses the hold threshold -- held_open stays false.
        let (start, held) = update_hold_state(None, false, true, 0.0, true, true);
        let (start, held) = update_hold_state(start, held, true, 0.05, true, false);
        assert!(!held, "a short press must never latch open");

        let outcome = resolve_release(held, /* main_clicked */ true, None, |_| true);
        assert_eq!(
            outcome,
            ReleaseOutcome::MainAction,
            "a short click must fire the main action, not an item"
        );
        let _ = start;
    }

    #[test]
    fn hold_past_threshold_opens_without_firing_the_main_action() {
        let (start, held) = update_hold_state(None, false, true, 0.0, true, true);
        assert!(!held, "must not latch open before the threshold");
        let (_, held) = update_hold_state(start, held, true, FLYOUT_HOLD_SECS + 0.01, true, false);
        assert!(held, "must latch open once held past the threshold");

        // Crossing the threshold must not itself resolve to any outcome --
        // that only happens on release, which hasn't happened yet.
    }

    #[test]
    fn held_open_latches_even_after_the_pointer_leaves_the_button() {
        let (start, held) = update_hold_state(None, false, true, 0.0, true, true);
        // Pointer drags off the button (pressed_on_button = false) but the
        // primary button is still down -- held_open must still latch.
        let (_, held) = update_hold_state(start, held, true, FLYOUT_HOLD_SECS + 0.01, true, false);
        assert!(held);
    }

    #[test]
    fn release_over_an_enabled_item_picks_it() {
        let outcome = resolve_release(true, false, Some(0), |i| i == 0);
        assert_eq!(outcome, ReleaseOutcome::Pick(0));
    }

    #[test]
    fn release_over_a_disabled_item_cancels() {
        let outcome = resolve_release(true, false, Some(1), |i| i == 0);
        assert_eq!(
            outcome,
            ReleaseOutcome::Cancel,
            "a disabled item under the pointer must never fire"
        );
    }

    #[test]
    fn release_elsewhere_cancels() {
        let outcome = resolve_release(true, false, None, |_| true);
        assert_eq!(
            outcome,
            ReleaseOutcome::Cancel,
            "releasing off the flyout entirely must cancel"
        );
    }

    #[test]
    fn no_flyout_never_latches_open() {
        let (start, held) = update_hold_state(None, false, false, 0.0, true, true);
        let (_, held) = update_hold_state(start, held, false, FLYOUT_HOLD_SECS + 1.0, true, false);
        assert!(!held, "a button with no flyout must never open one");
    }

    // ---------------------------------------------------------------
    // Presence-driven render/animate tests (real `egui::Context`,
    // `RawInput::time`-driven).
    // ---------------------------------------------------------------

    /// A held-open flyout that starts closing must keep rendering
    /// (non-interactively) until its collapse animation finishes, then stop
    /// -- the same `Presence` guarantee `motion.rs` tests directly, here
    /// exercised through the exact id `button_with_flyout_joined` derives for its
    /// own presence state.
    #[test]
    fn closing_keeps_rendering_then_stops() {
        let ctx = egui::Context::default();
        let presence_id = egui::Id::unique(("ribbon_flyout_button", "test_btn")).with("presence");

        // Open at t=0, then request closed a frame later (real usage always
        // has *some* elapsed time between frames -- a spring, unlike a
        // fixed-duration tween, settles by distance-to-target, so retargeting
        // at the exact same instant as the previous retarget, with zero
        // elapsed time, is a degenerate case a real frame loop never hits).
        ctx.begin_pass(egui::RawInput {
            time: Some(0.0),
            ..Default::default()
        });
        let opened = crate::motion::spring_presence_with(
            &ctx,
            presence_id,
            true,
            crate::motion::Spring::BOUNCY,
            crate::motion::Spring::SMOOTH,
        );
        ctx.end_pass().drop_without_applying_deltas();
        assert!(opened.render);

        ctx.begin_pass(egui::RawInput {
            time: Some(0.05),
            ..Default::default()
        });
        let closing = crate::motion::spring_presence_with(
            &ctx,
            presence_id,
            false,
            crate::motion::Spring::BOUNCY,
            crate::motion::Spring::SMOOTH,
        );
        ctx.end_pass().drop_without_applying_deltas();
        assert!(
            closing.render && !closing.interactive,
            "must still render, non-interactively, right as closing starts"
        );

        // Advance a context pass well past the collapse spring's settling
        // time -- `should_render` is read at that later time, so drive the
        // input clock forward the way `motion.rs`'s own tests do.
        ctx.begin_pass(egui::RawInput {
            time: Some(2.0),
            ..Default::default()
        });
        let settled = crate::motion::spring_presence_with(
            &ctx,
            presence_id,
            false,
            crate::motion::Spring::BOUNCY,
            crate::motion::Spring::SMOOTH,
        );
        ctx.end_pass().drop_without_applying_deltas();
        assert!(!settled.render, "must stop rendering once collapse settles");
    }

    /// A flyout must never grow the module frame's own row height --
    /// `module_frame`/`ribbon_panel_modules` size the row from
    /// `RibbonHost::button_size()` alone, and the flyout column paints in a
    /// Foreground `Area` outside that allocation, so opening one must not
    /// move `content_rect`'s height. The button's own held-open state is
    /// written directly into egui temp data (rather than simulated via
    /// pointer events -- see the pure-logic tests above for why) so the
    /// flyout is genuinely open for the second measurement.
    #[test]
    fn ribbon_row_height_unchanged_with_a_flyout_open() {
        let ctx = egui::Context::default();
        let host = TestHost;
        let row_h = host.button_size().y + GAP * 2.0;

        let group = RibbonGroup {
            label: "Test",
            buttons: vec![test_button()],
        };

        let measure = |ctx: &egui::Context, t: f64| -> f32 {
            ctx.begin_pass(egui::RawInput {
                time: Some(t),
                ..Default::default()
            });
            let mut measured_h = 0.0;
            egui::Area::new(egui::Id::unique("ribbon_test_area"))
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ctx, |ui| {
                    let content_w = group_content_width_var(
                        ui,
                        &group.buttons,
                        &host,
                        ui.spacing().item_spacing.x,
                    );
                    let (mut child, outline) =
                        module_frame(ui, group.label, content_w, row_h, host.module_frame_style());
                    measured_h = child.max_rect().height();
                    draw_button_row(&mut child, &group, &host, &mut Vec::new());
                    paint_pod_outline(ui, outline);
                });
            ctx.end_pass().drop_without_applying_deltas();
            measured_h
        };

        let closed_h = measure(&ctx, 0.0);

        // Force the flyout open directly in temp data -- the same keys
        // `button_with_flyout_joined` itself writes.
        let id_root = egui::Id::unique(("ribbon_flyout_button", "test_btn"));
        ctx.data_mut(|d| {
            d.insert_temp(id_root.with("press_start"), 0.0_f64);
            d.insert_temp(id_root.with("held_open"), true);
        });
        let open_h = measure(&ctx, 0.01);
        assert_eq!(
            closed_h, open_h,
            "opening the flyout must not change row height"
        );
    }

    /// 2026-09-25 regression (Chris's screenshot, `docs/design/
    /// 2026-09-25_flyout-hides-pod-icons.png`): a held-open flyout used to
    /// `rect_filled` the *entire* pod rect before painting the column, which
    /// covered the pod's own already-painted buttons (and label) with an
    /// opaque fill -- "the pod area above the column is an empty filled
    /// shape". `flow_out_pod_patches` is the fix: only the pod's bottom
    /// border/corner sliver is patched, never the button icons.
    ///
    /// This fails before the fix (when `paint_flow_out` filled `pod` in
    /// full) because that patch is exactly the button rects' own bounds.
    /// Button icons sit inset from the pod's edges by `GAP` on every side
    /// (`row_h = button_size.y + GAP * 2.0`) -- this test builds that same
    /// inset rect and asserts none of the patches reach it, for every join
    /// combination a real pod can have (T-join, and both `Flush` end-pod
    /// cases -- FILE/CREATE-style).
    #[test]
    fn flow_out_pod_patches_never_cover_the_button_icons() {
        let row_h = 56.0;
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, row_h));
        let pod_radius = pod_corner_radius(row_h);
        // The button row's own content area: inset by `GAP` on every side,
        // same as `module_frame_at`'s `content_rect`/`child` layout.
        let button_area = pod.shrink(GAP);

        let column =
            egui::Rect::from_min_size(egui::pos2(100.0, pod.bottom()), egui::vec2(80.0, 120.0));

        for (left, right) in [
            (Join::Flare, Join::Flare), // middle button, T-join
            (Join::Flush, Join::Flare), // first button, pod's own left end
            (Join::Flare, Join::Flush), // last button, pod's own right end
            (Join::Flush, Join::Flush), // lone button, both ends flush
        ] {
            let patches = flow_out_pod_patches(pod, pod_radius, column, left, right, 1.0);
            assert!(
                !patches.is_empty() || (left == Join::Flare && right == Join::Flare),
                "a Flush side should always produce at least the neck patch"
            );
            for patch in patches {
                let rect = patch.rect();
                assert!(
                    !rect.intersects(button_area),
                    "patch {patch:?} (join {left:?}/{right:?}) must not cover \
                     the button icon area {button_area:?}, got {rect:?}"
                );
            }
        }
    }

    /// A middle-button (T-join, both sides `Flare`) pod, with the flyout
    /// column narrower than the pod -- the realistic case. No point of the
    /// combined outline may sit above the pod's own top edge, and the
    /// lowest point must reach the column's bottom.
    #[test]
    fn flow_out_outline_stays_within_pod_and_column_bounds() {
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(100.0, 90.0), egui::vec2(80.0, 120.0));
        let r = 8.0;

        let outline = flow_out_outline(pod, r, column, r, Join::Flare, Join::Flare);

        for p in &outline {
            assert!(
                p.y >= pod.top() - 1e-4,
                "point {p:?} is above the pod's top"
            );
            assert!(p.x >= pod.left() - 1e-4 && p.x <= pod.right() + 1e-4);
        }
        let max_y = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!(
            (max_y - column.bottom()).abs() < 1e-4,
            "outline must reach the column's bottom"
        );
    }

    /// The outline must never draw the crossed-out seam along the pod
    /// bottom directly under the column -- only points outside the column's
    /// own `[L, R]` span may sit at `y0 = pod.bottom()`.
    #[test]
    fn flow_out_outline_has_no_seam_under_the_column() {
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(100.0, 90.0), egui::vec2(80.0, 120.0));
        let r = 8.0;
        let y0 = pod.bottom();

        let outline = flow_out_outline(pod, r, column, r, Join::Flare, Join::Flare);
        for w in outline.windows(2) {
            let seg_on_y0 = (w[0].y - y0).abs() < 1e-4 && (w[1].y - y0).abs() < 1e-4;
            if seg_on_y0 {
                let both_outside = (w[0].x <= column.left() || w[0].x >= column.right())
                    && (w[1].x <= column.left() || w[1].x >= column.right());
                assert!(
                    both_outside,
                    "segment {:?}-{:?} lies along the seam under the column",
                    w[0], w[1]
                );
            }
        }
    }

    /// On a `Join::Flush` side, the outline runs a single straight line
    /// collinear with the pod's own edge, from above the (now-absent) pod
    /// corner all the way down to the column's own bottom corner -- no
    /// separate pod corner to drift out of alignment with the column.
    #[test]
    fn flow_out_outline_flush_side_collinear_with_pod_edge() {
        // Column pinned flush to the pod's right edge, as
        // `draw_flyout_column` does for the pod's last button.
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(170.0, 90.0), egui::vec2(80.0, 120.0));
        assert_eq!(pod.right(), column.right(), "test fixture must be flush");
        let r = 8.0;
        let y0 = pod.bottom();

        let outline = flow_out_outline(pod, r, column, r, Join::Flare, Join::Flush);

        // Every point between the top of the flush run and the column's own
        // bottom corner sits on the pod's right edge -- one straight line,
        // no kink.
        for p in &outline {
            if p.y >= y0 - r - 1e-3 && p.y <= column.bottom() - r + 1e-3 && p.x > pod.right() - r {
                assert!(
                    (p.x - pod.right()).abs() < 1e-3,
                    "point {p:?} is off the pod's flush edge (x = {})",
                    pod.right()
                );
            }
        }
    }

    /// All four of the pod's own corners are rounded (radius `pod_radius`)
    /// except a `Join::Flush` side's bottom corner, which the outline
    /// replaces with a sharp, unrounded transition straight into the
    /// column -- no interior arc points near that corner.
    #[test]
    fn flow_out_outline_rounds_pod_corners_except_flush_bottom() {
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(170.0, 90.0), egui::vec2(80.0, 120.0));
        let pr = 8.0;

        let outline = flow_out_outline(pod, pr, column, 8.0, Join::Flare, Join::Flush);

        // A rounded corner has at least one point strictly inside both
        // margins around the corner point (curving away from the two
        // straight edges); an unrounded (flush) corner has none.
        let has_curvature_near = |corner: egui::Pos2, sx: f32, sy: f32| {
            outline.iter().any(|p| {
                let dx = (p.x - corner.x) * sx;
                let dy = (p.y - corner.y) * sy;
                dx > 1e-3 && dx < pr - 1e-3 && dy > 1e-3 && dy < pr - 1e-3
            })
        };
        assert!(
            has_curvature_near(pod.left_top(), 1.0, 1.0),
            "top-left corner should be rounded"
        );
        assert!(
            has_curvature_near(pod.right_top(), -1.0, 1.0),
            "top-right corner should be rounded"
        );
        assert!(
            has_curvature_near(pod.left_bottom(), 1.0, -1.0),
            "bottom-left corner (Flare side) should be rounded"
        );
        assert!(
            !has_curvature_near(pod.right_bottom(), -1.0, -1.0),
            "bottom-right corner (Flush side) must not be rounded"
        );
    }

    /// The combined outline is pure geometry with no fixed pixel constants,
    /// so it must scale linearly: doubling every input (pod, column, radii)
    /// about the origin doubles every output point.
    #[test]
    fn flow_out_outline_scales_linearly_with_zoom() {
        let pod = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(200.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(100.0, 90.0), egui::vec2(80.0, 120.0));
        let r = 8.0;

        let base = flow_out_outline(pod, r, column, r, Join::Flare, Join::Flare);

        let scale = 2.0_f32;
        let scaled_rect = |rect: egui::Rect| {
            egui::Rect::from_min_max(
                (rect.min.to_vec2() * scale).to_pos2(),
                (rect.max.to_vec2() * scale).to_pos2(),
            )
        };
        let scaled = flow_out_outline(
            scaled_rect(pod),
            r * scale,
            scaled_rect(column),
            r * scale,
            Join::Flare,
            Join::Flare,
        );

        assert_eq!(base.len(), scaled.len());
        for (a, b) in base.iter().zip(scaled.iter()) {
            assert!(
                (b.x - a.x * scale).abs() < 1e-2 && (b.y - a.y * scale).abs() < 1e-2,
                "point {a:?} did not scale linearly to {b:?}"
            );
        }
    }

    /// A column too short to fit two full fillet radii still produces a
    /// finite, well-ordered outline (the clamp in `flow_out_outline`).
    #[test]
    fn flow_out_outline_clamps_radius_for_tiny_column() {
        let pod = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(80.0, 40.0));
        let column = egui::Rect::from_min_size(egui::pos2(100.0, 90.0), egui::vec2(80.0, 2.0));
        let r = 8.0;

        let outline = flow_out_outline(pod, r, column, r, Join::Flare, Join::Flare);
        assert!(outline.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        assert!(outline.iter().all(|p| p.y >= pod.top() - 1e-4));
        let max_y = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((max_y - column.bottom()).abs() < 1e-4);
    }

    // ---------------------------------------------------------------
    // `ribbon_panel_modules`'s spring-animated pods (2026-09-24): enter/
    // exit, rebalance-on-insert, and morph. Drives the public function
    // through real egui passes at explicit times, then inspects the
    // private `RibbonRowAnim` this module stores in `ctx` -- same pattern
    // `motion.rs`'s own tests use for `Presence`/`SpringPresence`.
    // ---------------------------------------------------------------

    fn run_row(ctx: &egui::Context, t: f64, row_id: egui::Id, labels: &[&'static str]) {
        ctx.begin_pass(egui::RawInput {
            time: Some(t),
            ..Default::default()
        });
        egui::Area::new(egui::Id::unique("pod_test_area"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let host = TestHost;
                let modules: Vec<RibbonModule<i32>> = labels
                    .iter()
                    .map(|&label| {
                        RibbonModule::Buttons(RibbonGroup {
                            label,
                            buttons: vec![test_button()],
                        })
                    })
                    .collect();
                ribbon_panel_modules(ui, row_id, modules, &[], &host);
            });
        ctx.end_pass().drop_without_applying_deltas();
    }

    fn anim_snapshot(ctx: &egui::Context, row_id: egui::Id) -> RibbonRowAnim {
        let key = row_id.with("spatial_ui_kit::ribbon::row_anim");
        ctx.data(|d| d.get_temp(key)).unwrap_or_default()
    }

    #[test]
    fn new_pod_width_grows_from_zero_then_settles() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_new_pod");
        run_row(&ctx, 0.0, row_id, &["FILE"]);
        let anim = anim_snapshot(&ctx, row_id);
        let pod = anim.pods.get("FILE").unwrap();
        assert_eq!(pod.w.value(0.0), 0.0, "brand-new pod starts at width 0");

        run_row(&ctx, 2.0, row_id, &["FILE"]);
        let anim = anim_snapshot(&ctx, row_id);
        let pod = anim.pods.get("FILE").unwrap();
        assert!(
            pod.w.value(2.0) > 10.0,
            "pod should have grown well past 0 by now"
        );
    }

    #[test]
    fn leaving_pod_shrinks_then_is_dropped() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_leaving");
        run_row(&ctx, 0.0, row_id, &["FILE", "CREATE"]);
        run_row(&ctx, 2.0, row_id, &["FILE", "CREATE"]);

        run_row(&ctx, 2.01, row_id, &["FILE"]);
        let anim = anim_snapshot(&ctx, row_id);
        assert!(
            anim.pods.contains_key("CREATE"),
            "must keep animating a departed pod, not drop it instantly"
        );

        run_row(&ctx, 6.0, row_id, &["FILE"]);
        let anim = anim_snapshot(&ctx, row_id);
        assert!(
            !anim.pods.contains_key("CREATE"),
            "must drop the pod once its collapse settles"
        );
    }

    #[test]
    fn inserting_a_pod_retargets_a_later_pods_x_smoothly() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_rebalance");
        run_row(&ctx, 0.0, row_id, &["FILE", "MODIFY"]);
        run_row(&ctx, 2.0, row_id, &["FILE", "MODIFY"]);
        let modify_x_before = anim_snapshot(&ctx, row_id)
            .pods
            .get("MODIFY")
            .unwrap()
            .x
            .value(2.0);

        run_row(&ctx, 2.01, row_id, &["FILE", "CREATE", "MODIFY"]);
        let anim = anim_snapshot(&ctx, row_id);
        let modify = anim.pods.get("MODIFY").unwrap();
        assert!(
            (modify.x.value(2.01) - modify_x_before).abs() < 1.0,
            "x must not jump instantly when a pod is inserted before it"
        );
        assert!(
            modify.x.target() > modify_x_before,
            "target should have moved right to make room for the new pod"
        );

        run_row(&ctx, 6.0, row_id, &["FILE", "CREATE", "MODIFY"]);
        let modify_x_settled = anim_snapshot(&ctx, row_id)
            .pods
            .get("MODIFY")
            .unwrap()
            .x
            .value(6.0);
        assert!(
            modify_x_settled > modify_x_before + 5.0,
            "must eventually settle at its new, further-right slot"
        );
    }

    #[test]
    fn morph_seeds_new_pod_from_old_pods_current_width() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_morph");
        run_row(&ctx, 0.0, row_id, &["CREATE"]);
        run_row(&ctx, 2.0, row_id, &["CREATE"]);
        let create_w = anim_snapshot(&ctx, row_id)
            .pods
            .get("CREATE")
            .unwrap()
            .w
            .value(2.0);
        assert!(create_w > 10.0);

        ctx.begin_pass(egui::RawInput {
            time: Some(2.01),
            ..Default::default()
        });
        egui::Area::new(egui::Id::unique("pod_test_area"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(&ctx, |ui| {
                let host = TestHost;
                let modules = vec![RibbonModule::Buttons(RibbonGroup {
                    label: "LINE_TOOL",
                    buttons: vec![test_button()],
                })];
                ribbon_panel_modules(ui, row_id, modules, &[("LINE_TOOL", "CREATE")], &host);
            });
        ctx.end_pass().drop_without_applying_deltas();

        let anim = anim_snapshot(&ctx, row_id);
        let morphed_w = anim.pods.get("LINE_TOOL").unwrap().w.value(2.01);
        assert!(
            morphed_w > create_w - 5.0,
            "morph target should start from the old pod's width ({create_w}), not 0 (got {morphed_w})"
        );
        assert!(
            !anim.pods.contains_key("CREATE"),
            "old pod's anim state should be consumed by the morph, not left behind separately"
        );
    }

    /// F9: a host that reports `appear_at_natural_width` (its window
    /// width is changing) gets appearing pods at full width on their
    /// first frame, with no spring or crossfade, and morphs ignored.
    struct AppearNaturalHost;

    impl RibbonHost for AppearNaturalHost {
        fn icon_button(
            &self,
            ui: &mut egui::Ui,
            key: &str,
            label: &str,
            selected: bool,
            enabled: bool,
            disabled_hint: &str,
        ) -> egui::Response {
            <TestHost as RibbonHost>::icon_button(
                &TestHost,
                ui,
                key,
                label,
                selected,
                enabled,
                disabled_hint,
            )
        }

        fn appear_at_natural_width(&self) -> bool {
            true
        }
    }

    fn run_row_with_host<H: RibbonHost>(
        ctx: &egui::Context,
        t: f64,
        row_id: egui::Id,
        labels: &[&'static str],
        morphs: &[(&'static str, &'static str)],
        host: &H,
    ) {
        ctx.begin_pass(egui::RawInput {
            time: Some(t),
            ..Default::default()
        });
        egui::Area::new(egui::Id::unique("pod_test_area"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let modules: Vec<RibbonModule<i32>> = labels
                    .iter()
                    .map(|&label| {
                        RibbonModule::Buttons(RibbonGroup {
                            label,
                            buttons: vec![test_button()],
                        })
                    })
                    .collect();
                ribbon_panel_modules(ui, row_id, modules, morphs, host);
            });
        ctx.end_pass().drop_without_applying_deltas();
    }

    #[test]
    fn appearing_pod_starts_at_natural_width_when_host_asks() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_appear_natural");
        run_row_with_host(&ctx, 0.0, row_id, &["FILE"], &[], &AppearNaturalHost);
        let anim = anim_snapshot(&ctx, row_id);
        let pod = anim.pods.get("FILE").unwrap();
        let w = pod.w.value(0.0);
        assert!(
            w > 10.0 && (w - pod.w.target()).abs() < 1e-4,
            "appearing pod should start at its natural width {target}, not grow from 0 (got {w})",
            target = pod.w.target()
        );
    }

    #[test]
    fn morph_is_ignored_when_host_asks_for_natural_appearances() {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique("test_row_appear_natural_morph");
        run_row(&ctx, 0.0, row_id, &["CREATE"]);
        run_row(&ctx, 2.0, row_id, &["CREATE"]);

        run_row_with_host(
            &ctx,
            2.01,
            row_id,
            &["LINE_TOOL"],
            &[("LINE_TOOL", "CREATE")],
            &AppearNaturalHost,
        );
        let anim = anim_snapshot(&ctx, row_id);
        let pod = anim.pods.get("LINE_TOOL").unwrap();
        assert!(
            (pod.w.value(2.01) - pod.w.target()).abs() < 1e-4,
            "with morphs ignored the new pod starts at natural width, not at the morph source's"
        );
        assert!(
            anim.pods.contains_key("CREATE"),
            "the morph source must not be consumed while morphs are ignored (it leaves separately)"
        );
    }

    /// 2026-09-25 crash regression: a morph's `old_label` can be present in
    /// the *same* frame as its `new_label` (the host app's FILL tool pod appearing
    /// while `ribbon_morphs` still lists CREATE, its morph source, for one
    /// frame). Before the fix, `remove(old_label)` deleted CREATE's freshly-
    /// retargeted entry out from under its own still-present placement,
    /// which the draw loop's `.expect` then panicked on. Runs both module-
    /// list orders, since the original bug only reproduced in one of them
    /// (whichever put the morph consumer after its source in `placed`).
    fn morph_source_present_same_frame_does_not_panic(order: &[&'static str]) {
        let ctx = egui::Context::default();
        let row_id = egui::Id::unique(("test_row_morph_overlap", order));
        run_row(&ctx, 0.0, row_id, &["CREATE"]);
        run_row(&ctx, 2.0, row_id, &["CREATE"]);

        ctx.begin_pass(egui::RawInput {
            time: Some(2.01),
            ..Default::default()
        });
        egui::Area::new(egui::Id::unique("pod_test_area"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(&ctx, |ui| {
                let host = TestHost;
                let modules = order
                    .iter()
                    .map(|&label| {
                        RibbonModule::Buttons(RibbonGroup {
                            label,
                            buttons: vec![test_button()],
                        })
                    })
                    .collect();
                // Does not panic -- that's the regression this test guards.
                ribbon_panel_modules(ui, row_id, modules, &[("FILL_TOOL", "CREATE")], &host);
            });
        ctx.end_pass().drop_without_applying_deltas();

        let anim = anim_snapshot(&ctx, row_id);
        assert!(
            anim.pods.contains_key("CREATE"),
            "CREATE is still present this frame and must still draw/animate, not vanish"
        );
    }

    #[test]
    fn morph_overlap_does_not_panic_new_label_first() {
        morph_source_present_same_frame_does_not_panic(&["FILL_TOOL", "CREATE"]);
    }

    #[test]
    fn morph_overlap_does_not_panic_old_label_first() {
        morph_source_present_same_frame_does_not_panic(&["CREATE", "FILL_TOOL"]);
    }
}

#[cfg(test)]
mod pod_outline_tests {
    //! The outline is the last thing a pod paints (Chris, 2026-12-12): after
    //! the fill, the tag and the contents, so one colour and width runs all the
    //! way round and nothing covers it.
    use super::*;

    /// Draws one pod in a headless frame, with a content background that
    /// reaches the pod's edges, and returns the pod's outer rect and the last
    /// shape the frame painted.
    fn last_shape_of_pod(
        style: PodStyle,
        content_opacity: f32,
        pixels_per_point: f32,
    ) -> (egui::Rect, egui::epaint::Shape) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(pixels_per_point);
        let row_h = 40.0;
        let outer = egui::Rect::from_min_size(
            egui::pos2(10.0, 10.0),
            egui::vec2(200.0, style.outer_height(row_h)),
        );
        let frame = |ctx: &egui::Context| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 200.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let (child, outline) = module_frame_at(
                        ui,
                        outer,
                        "Tall",
                        outer.width() - LABEL_STRIP_W - 2.0 * GAP,
                        row_h,
                        ModuleFrameStyle::default(),
                        style,
                        content_opacity,
                    );
                    // A content background running to the pod's edges, as a
                    // button's hover fill does.
                    child
                        .painter()
                        .rect_filled(child.max_rect(), 0.0, egui::Color32::RED);
                    paint_pod_outline(ui, outline);
                },
            )
        };
        // The first frames of a context fade in and request repaints; draw
        // one settled frame and keep its shapes.
        frame(&ctx).textures_delta.clear();
        let mut out = frame(&ctx);
        out.textures_delta.clear();
        let last = out
            .shapes
            .last()
            .expect("the pod paints something")
            .shape
            .clone();
        (outer, last)
    }

    /// The outline is a stroked rect over the pod's whole outer rect, with
    /// nothing filled, in the frame colour.
    fn is_outline_of(shape: &egui::epaint::Shape, rect: egui::Rect, color: egui::Color32) -> bool {
        match shape {
            egui::epaint::Shape::Rect(r) => {
                r.rect == rect && r.fill == egui::Color32::TRANSPARENT && r.stroke.color == color
            }
            _ => false,
        }
    }

    #[test]
    fn a_normal_pod_paints_its_outline_last_in_dark_and_light_at_100_and_125_percent() {
        for ppp in [1.0, 1.25] {
            let (rect, last) = last_shape_of_pod(PodStyle::default(), 1.0, ppp);
            assert!(
                is_outline_of(&last, rect, FRAME_STROKE),
                "at {ppp}x the outline must be the last shape, got {last:?}"
            );
        }
    }

    #[test]
    fn a_highlighted_pod_paints_its_own_outline_last() {
        let style = PodStyle {
            border: Some(egui::Color32::from_rgb(1, 200, 3)),
            label_background: Some(egui::Color32::from_rgb(4, 60, 5)),
            ..PodStyle::default()
        };
        let (rect, last) = last_shape_of_pod(style, 1.0, 1.0);
        assert!(is_outline_of(
            &last,
            rect,
            egui::Color32::from_rgb(1, 200, 3)
        ));
    }

    #[test]
    fn a_tall_pod_paints_its_outline_last_over_its_full_height() {
        let style = PodStyle {
            height: Some(80.0),
            ..PodStyle::default()
        };
        let (rect, last) = last_shape_of_pod(style, 1.0, 1.25);
        assert_eq!(rect.height(), 80.0);
        assert!(is_outline_of(&last, rect, FRAME_STROKE));
    }

    #[test]
    fn an_animating_pod_paints_its_outline_last_while_its_content_fades_in() {
        let (rect, last) = last_shape_of_pod(PodStyle::default(), 0.4, 1.0);
        assert!(is_outline_of(&last, rect, FRAME_STROKE));
    }
}

#[cfg(test)]
mod pod_render_dump {
    //! Dumps the triangles egui paints for pods and a fly-out column, for
    //! `docs/render/2026-12-12_pod-corners-render.py` (Chris, 2026-12-12: the
    //! outline is the last thing a pod paints, at 100% and 125%, dark and
    //! light). Run: `POD_DUMP_DIR=<dir> cargo test --lib dump_pod_corners -- --ignored`.
    //! Labels are empty, so the render has no text: the corners are what is
    //! checked. Each pod's content background runs to the pod's right edge.
    use super::*;
    use egui::epaint::Primitive;
    use egui::{Pos2, Rect, Vec2, Visuals};
    use std::fmt::Write as _;
    use std::io::Write as _;

    const ROW_H: f32 = 56.0;

    fn scene(ctx: &egui::Context, dark: bool) -> Vec<egui::epaint::ClippedShape> {
        let mut style = ModuleFrameStyle::default();
        if !dark {
            style.border = egui::Color32::from_rgb(150, 151, 158);
            style.label_background = egui::Color32::from_rgb(0xDD, 0xDE, 0xE2);
            style.label_foreground = egui::Color32::from_rgb(0x33, 0x34, 0x38);
            style.fill = Some(egui::Color32::from_rgb(0xF0, 0xF0, 0xF2));
        }
        let highlight = egui::Color32::from_rgb(255, 178, 82);
        let pods: [(&str, Rect, PodStyle, f32); 4] = [
            (
                "normal",
                Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(150.0, ROW_H)),
                PodStyle::default(),
                1.0,
            ),
            (
                "highlighted",
                Rect::from_min_size(Pos2::new(200.0, 20.0), Vec2::new(150.0, ROW_H)),
                PodStyle {
                    border: Some(highlight),
                    label_background: Some(highlight.gamma_multiply(0.35)),
                    ..PodStyle::default()
                },
                1.0,
            ),
            (
                "tall",
                Rect::from_min_size(Pos2::new(380.0, 20.0), Vec2::new(150.0, 90.0)),
                PodStyle {
                    height: Some(90.0),
                    ..PodStyle::default()
                },
                1.0,
            ),
            (
                "animating",
                Rect::from_min_size(Pos2::new(20.0, 120.0), Vec2::new(150.0, ROW_H)),
                PodStyle::default(),
                0.4,
            ),
        ];
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(560.0, 260.0))),
                ..Default::default()
            },
            |ui| {
                for (_, outer, pod, opacity) in pods.iter() {
                    let (child, outline) = module_frame_at(
                        ui,
                        *outer,
                        "",
                        outer.width() - 16.0 - 16.0,
                        ROW_H,
                        style,
                        *pod,
                        *opacity,
                    );
                    let fill = Rect::from_min_max(
                        Pos2::new(child.max_rect().min.x, outer.min.y),
                        Pos2::new(outer.max.x, outer.max.y),
                    );
                    child
                        .painter()
                        .rect_filled(fill, 0.0, egui::Color32::from_rgb(190, 60, 60));
                    paint_pod_outline(ui, outline);
                }
            },
        );
        out.textures_delta.clear();
        out.shapes
    }

    fn flow_out_scene(ctx: &egui::Context, dark: bool) -> Vec<egui::epaint::ClippedShape> {
        let pod = Rect::from_min_size(Pos2::new(200.0, 120.0), Vec2::new(150.0, ROW_H));
        let column =
            Rect::from_min_size(Pos2::new(pod.left(), pod.bottom()), Vec2::new(110.0, ROW_H));
        let fill = if dark {
            egui::Color32::from_rgb(0x2A, 0x2B, 0x30)
        } else {
            egui::Color32::from_rgb(0xF0, 0xF0, 0xF2)
        };
        let stroke_colour = egui::Color32::from_rgb(255, 178, 82);
        let stroke = egui::Stroke::new(1.0, stroke_colour);
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(560.0, 260.0))),
                ..Default::default()
            },
            |ui| {
                // The pod's own frame first, then the fly-out's combined outline in
                // its own foreground layer, as the app draws it.
                let painter = ui.painter().clone();
                painter.rect_filled(pod, pod_corner_radius(ROW_H), fill);
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("pod_corner_flow_out"),
                ));
                paint_flow_out(
                    &painter,
                    pod,
                    pod_corner_radius(ROW_H),
                    column,
                    pod_corner_radius(ROW_H),
                    Join::Flush,
                    Join::Flare,
                    fill,
                    stroke,
                    egui::Color32::TRANSPARENT,
                );
            },
        );
        out.textures_delta.clear();
        out.shapes
    }

    fn dump(
        path: &std::path::Path,
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        ppp: f32,
    ) {
        let primitives = ctx.tessellate(shapes, ppp);
        let mut text = String::new();
        for clipped in &primitives {
            let Primitive::Mesh(mesh) = &clipped.primitive else {
                continue;
            };
            let clip = clipped.clip_rect;
            for tri in mesh.indices.chunks_exact(3) {
                let _ = write!(
                    text,
                    "T {} {} {} {}",
                    clip.min.x, clip.min.y, clip.max.x, clip.max.y
                );
                for &i in tri {
                    let v = mesh.vertices[i as usize];
                    let c = v.color;
                    let _ = write!(
                        text,
                        " {} {} {} {} {} {}",
                        v.pos.x,
                        v.pos.y,
                        c.r(),
                        c.g(),
                        c.b(),
                        c.a()
                    );
                }
                text.push('\n');
            }
        }
        std::fs::File::create(path)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .expect("write the triangle dump");
    }

    #[test]
    #[ignore = "writes render dumps; set POD_DUMP_DIR and run with --ignored"]
    fn dump_pod_corners_for_the_render() {
        let Some(dir) = std::env::var_os("POD_DUMP_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("out dir");
        for (theme, dark) in [("dark", true), ("light", false)] {
            for ppp in [1.0f32, 1.25] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(ppp);
                ctx.set_visuals(if dark {
                    Visuals::dark()
                } else {
                    Visuals::light()
                });
                // Warm up so egui's first-frame fade is settled.
                let _ = scene(&ctx, dark);
                let _ = flow_out_scene(&ctx, dark);
                let pods = scene(&ctx, dark);
                let flow = flow_out_scene(&ctx, dark);
                let mut all = pods;
                all.extend(flow);
                dump(
                    &dir.join(format!("pods-{theme}-{}.txt", (ppp * 100.0) as u32)),
                    &ctx,
                    all,
                    ppp,
                );
            }
        }
    }
}

#[cfg(test)]
mod button_gap_tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Buttons are 40 square and record the rectangle each one is drawn in.
    struct RecHost {
        gap: Option<f32>,
        rects: RefCell<Vec<egui::Rect>>,
    }

    impl RibbonHost for RecHost {
        fn button_gap(&self) -> Option<f32> {
            self.gap
        }

        fn icon_button(
            &self,
            ui: &mut egui::Ui,
            _key: &str,
            _label: &str,
            _selected: bool,
            _enabled: bool,
            _disabled_hint: &str,
        ) -> egui::Response {
            let (rect, resp) = ui.allocate_exact_size(self.button_size(), egui::Sense::click());
            self.rects.borrow_mut().push(rect);
            resp
        }
    }

    fn button(key: &'static str) -> RibbonButton<i32> {
        RibbonButton {
            key,
            label: "",
            action: 0,
            selected: false,
            enabled: true,
            disabled_hint: "",
            flyout: None,
        }
    }

    fn three_button_group() -> RibbonGroup<i32> {
        RibbonGroup {
            label: "Pod",
            buttons: vec![button("a"), button("b"), button("c")],
        }
    }

    fn run_frame(mut f: impl FnMut(&mut egui::Ui)) {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 400.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::Area::new(egui::Id::unique("button_gap_test"))
                    .fixed_pos(egui::Pos2::ZERO)
                    .show(ui.ctx(), |ui| f(ui));
            },
        );
        output.textures_delta.clear();
    }

    fn drawn_rects(gap: Option<f32>) -> Vec<egui::Rect> {
        let host = RecHost {
            gap,
            rects: RefCell::new(Vec::new()),
        };
        run_frame(|ui| {
            ribbon_panel(ui, &[three_button_group()], &host);
        });
        host.rects.into_inner()
    }

    fn content_width(gap: Option<f32>) -> f32 {
        let host = RecHost {
            gap,
            rects: RefCell::new(Vec::new()),
        };
        let width = Cell::new(0.0_f32);
        run_frame(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            width.set(group_content_width_var(
                ui,
                &three_button_group().buttons,
                &host,
                spacing,
            ));
        });
        width.get()
    }

    #[test]
    fn a_host_gap_puts_the_buttons_of_one_pod_that_far_apart() {
        let rects = drawn_rects(Some(2.0));
        assert_eq!(rects.len(), 3);
        for pair in rects.windows(2) {
            let gap = pair[1].left() - pair[0].right();
            assert!((gap - 2.0).abs() < 0.01, "button gap was {gap}, wanted 2.0");
        }
    }

    #[test]
    fn a_pod_is_as_wide_as_its_buttons_at_the_host_gap() {
        // Three 40-point buttons with two gaps of 2.
        assert!((content_width(Some(2.0)) - 124.0).abs() < 0.01);
    }

    #[test]
    fn no_host_gap_keeps_the_item_spacing_exactly() {
        let spacing = egui::Style::default().spacing.item_spacing.x;
        let rects = drawn_rects(None);
        for pair in rects.windows(2) {
            let gap = pair[1].left() - pair[0].right();
            assert!((gap - spacing).abs() < 0.01, "gap was {gap}, wanted {spacing}");
        }
        let expected = 120.0 + 2.0 * spacing;
        assert!((content_width(None) - expected).abs() < 0.01);
    }

    /// Records the `set_has_flyout` flag as each column item is drawn.
    struct FlagHost {
        flag: std::cell::Cell<bool>,
        seen: std::cell::RefCell<Vec<(String, bool)>>,
    }
    impl RibbonHost for FlagHost {
        fn icon_button(
            &self,
            ui: &mut egui::Ui,
            key: &str,
            _label: &str,
            _selected: bool,
            _enabled: bool,
            _disabled_hint: &str,
        ) -> egui::Response {
            self.seen.borrow_mut().push((key.to_string(), self.flag.get()));
            let (_rect, resp) = ui.allocate_exact_size(self.button_size(), egui::Sense::click());
            resp
        }
        fn set_has_flyout(&self, has_flyout: bool) {
            self.flag.set(has_flyout);
        }
    }

    fn column_test_flyout() -> RibbonFlyout<i32> {
        let item = |key: &'static str| FlyoutItem {
            key,
            label: key,
            actions: vec![1],
            enabled: true,
            disabled_hint: "",
        };
        RibbonFlyout {
            kind: FlyoutKind::Alternatives,
            items: vec![item("item_a"), item("item_b")],
        }
    }

    fn column_presence(reveal: f32) -> crate::motion::PresenceFrame {
        crate::motion::PresenceFrame {
            reveal,
            render: true,
            interactive: true,
            animating: false,
        }
    }

    /// One settled frame of an open column. The Area fades in over its first
    /// frames (opacity 0 paints `Shape::Noop`), so a warm-up frame runs first,
    /// as `styled_row_frame` and `pod_outline_tests` do.
    fn settled_column_frame(
        ctx: &egui::Context,
        host: &FlagHost,
        flyout: &RibbonFlyout<i32>,
        anchor: egui::Rect,
        reveal: f32,
    ) -> egui::FullOutput {
        let mut last = None;
        for _ in 0..2 {
            host.seen.borrow_mut().clear();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    // What `draw_button` does around the whole flyout button.
                    host.set_has_flyout(true);
                    draw_flyout_column(
                        ui,
                        host,
                        "settled_column",
                        anchor,
                        flyout,
                        Join::Flare,
                        Join::Flare,
                        column_presence(reveal),
                    );
                },
            );
            out.textures_delta.clear();
            last = Some(out);
        }
        last.expect("two frames ran")
    }

    /// Items inside an open pull-down must not show the button's own
    /// flyout cue (the chevron): `draw_flyout_column` must clear the flag
    /// while it draws them, then restore it for the rest of the button.
    #[test]
    fn flyout_column_items_are_drawn_without_the_flyout_cue() {
        let ctx = egui::Context::default();
        let host = FlagHost {
            flag: std::cell::Cell::new(false),
            seen: std::cell::RefCell::new(Vec::new()),
        };
        let flyout = column_test_flyout();
        let anchor = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(40.0, 40.0));
        let _ = settled_column_frame(&ctx, &host, &flyout, anchor, 1.0);
        let seen = host.seen.borrow();
        assert_eq!(seen.len(), 2, "both items must be drawn");
        assert!(
            seen.iter().all(|(_, flag)| !flag),
            "items must see has_flyout == false, got {seen:?}"
        );
        assert!(
            host.flag.get(),
            "has_flyout must be restored to true after the column"
        );
    }

    /// Every stroked outline the open column paints must sit inside the clip
    /// rect it was painted with (outline bounds grown by half the stroke), or
    /// its bottom edge and corners get cut off. Checked settled, mid-open,
    /// and during the spring's overshoot past full size.
    #[test]
    fn flyout_column_outline_lies_within_its_clip_rect() {
        let flyout = column_test_flyout();
        let anchor = egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(40.0, 40.0));
        for reveal in [0.5_f32, 1.0, 1.2] {
            let ctx = egui::Context::default();
            let host = FlagHost {
                flag: std::cell::Cell::new(false),
                seen: std::cell::RefCell::new(Vec::new()),
            };
            let out = settled_column_frame(&ctx, &host, &flyout, anchor, reveal);
            let mut checked = 0;
            for clipped in &out.shapes {
                let egui::Shape::Path(path) = &clipped.shape else {
                    continue;
                };
                let half = path.stroke.width / 2.0;
                if half <= 0.0 {
                    continue; // fills carry no stroke
                }
                let mut bounds = egui::Rect::NOTHING;
                for p in &path.points {
                    bounds.extend_with(*p);
                }
                let grown = bounds.expand(half);
                assert!(
                    clipped.clip_rect.contains_rect(grown),
                    "reveal {reveal}: outline {grown:?} (stroke {}) is cut by clip {:?}",
                    path.stroke.width,
                    clipped.clip_rect
                );
                checked += 1;
            }
            assert!(checked > 0, "reveal {reveal}: no outline was painted");
        }
    }
}

/// The one pull-down latched open by a hold: the opening button's key, and the
/// pass it was last drawn in. A latch whose button stops drawing goes stale
/// and is dropped (see [`latched_key`]), so it never reopens by itself.
#[derive(Clone, Copy, Debug)]
struct FlyoutLatch {
    key: &'static str,
    drawn_pass: u64,
}

/// Per viewport: each window has its own frame count, so a latch in one window
/// must not hold Escape or freeze the sliding ribbon in another.
fn flyout_latch_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit::ribbon::flyout_latch", ctx.viewport_id()))
}

/// True while [`draw_flyout_column`] draws its items, so [`is_holding`] reads
/// false for every item even one whose key equals the opening button's.
fn drawing_flyout_items_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit::ribbon::drawing_flyout_items")
}

/// The column's last drawn rect for `key`, for the press-outside test.
fn flyout_column_rect_id(key: &str) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit::ribbon::flyout_column_rect", key))
}

/// Set when a press closed `key`'s pull-down: the press's own release fires
/// nothing and a hold cannot start until that release.
fn flyout_swallow_id(key: &str) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit::ribbon::flyout_swallow", key))
}

/// The key of the latched pull-down, if its button was drawn in the previous
/// pass or this one.
fn latched_key(ctx: &egui::Context) -> Option<&'static str> {
    let now = ctx.cumulative_pass_nr();
    let id = flyout_latch_id(ctx);
    ctx.data(|d| d.get_temp::<FlyoutLatch>(id))
        .filter(|latch| latch.drawn_pass + 1 >= now)
        .map(|latch| latch.key)
}

/// Latches `key`'s pull-down open (replacing any other), or clears the latch.
fn set_latch(ctx: &egui::Context, key: Option<&'static str>) {
    let pass = ctx.cumulative_pass_nr();
    let id = flyout_latch_id(ctx);
    ctx.data_mut(|d| match key {
        Some(key) => {
            d.insert_temp(id, FlyoutLatch { key, drawn_pass: pass });
        }
        None => {
            d.remove::<FlyoutLatch>(id);
        }
    });
}

/// Whether a click-and-hold pull-down is latched open: it was held, then
/// released somewhere other than an enabled item, and stays open until a
/// press outside it, Esc, or a click on an enabled item.
pub fn flyout_latched(ctx: &egui::Context) -> bool {
    latched_key(ctx).is_some()
}

#[cfg(test)]
mod latched_flyout_tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2};

    /// Records every icon drawn (key and rect), and whether `is_holding` read true
    /// for the opening button at the moment that icon was drawn.
    #[derive(Default)]
    struct RecHost {
        rects: std::cell::RefCell<Vec<(String, Rect)>>,
        holding_while_drawn: std::cell::RefCell<Vec<(String, bool)>>,
    }

    impl RibbonHost for RecHost {
        fn icon_button(
            &self,
            ui: &mut egui::Ui,
            key: &str,
            _label: &str,
            _selected: bool,
            _enabled: bool,
            _disabled_hint: &str,
        ) -> egui::Response {
            let (rect, resp) = ui.allocate_exact_size(self.button_size(), egui::Sense::click());
            self.rects.borrow_mut().push((key.to_string(), rect));
            let holding = is_holding(ui.ctx(), "test_btn");
            self.holding_while_drawn
                .borrow_mut()
                .push((key.to_string(), holding));
            resp
        }
    }

    fn pulldown() -> RibbonFlyout<i32> {
        RibbonFlyout {
            kind: FlyoutKind::Alternatives,
            items: vec![
                FlyoutItem {
                    key: "item_a",
                    label: "Item A",
                    actions: vec![10],
                    enabled: true,
                    disabled_hint: "",
                },
                FlyoutItem {
                    key: "item_b",
                    label: "Item B",
                    actions: vec![20],
                    enabled: false,
                    disabled_hint: "Not available yet",
                },
            ],
        }
    }

    fn opening_button() -> RibbonButton<i32> {
        RibbonButton {
            key: "test_btn",
            label: "Test",
            action: 1,
            selected: false,
            enabled: true,
            disabled_hint: "",
            flyout: Some(pulldown()),
        }
    }

    /// One frame at time `t`. Returns the actions fired this frame, and whether
    /// Escape was still pressed after the button drew (i.e. not consumed).
    fn frame(ctx: &egui::Context, host: &RecHost, t: f64, events: Vec<Event>) -> (Vec<i32>, bool) {
        host.rects.borrow_mut().clear();
        let fired = std::cell::RefCell::new(Vec::new());
        let esc_left = std::cell::Cell::new(false);
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                egui::Area::new(egui::Id::unique("latched_flyout_test_area"))
                    .fixed_pos(Pos2::ZERO)
                    .show(ui.ctx(), |ui| {
                        let acts = button_with_flyout_joined(
                            ui,
                            host,
                            &opening_button(),
                            Join::Flare,
                            Join::Flare,
                        );
                        fired.borrow_mut().extend(acts);
                        esc_left.set(ui.input(|i| i.key_pressed(Key::Escape)));
                    });
            },
        );
        out.textures_delta.clear();
        (fired.into_inner(), esc_left.get())
    }

    fn centre(host: &RecHost, key: &str) -> Pos2 {
        host.rects
            .borrow()
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, r)| r.center())
            .expect("the key was drawn")
    }

    fn click_event(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn escape_event() -> Event {
        Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// Warm up, then hold the opening button past the threshold and release it on
    /// `release_at` (the button itself by default). Returns the actions fired.
    fn hold_and_release(
        ctx: &egui::Context,
        host: &RecHost,
        t0: f64,
        release_at: Pos2,
    ) -> Vec<i32> {
        let mut fired = Vec::new();
        let c = centre(host, "test_btn");
        frame(ctx, host, t0, vec![]);
        let press_t = t0 + 0.1;
        fired.extend(frame(ctx, host, press_t, vec![Event::PointerMoved(c), click_event(c, true)]).0);
        fired.extend(frame(ctx, host, press_t + 0.1, vec![]).0);
        fired.extend(frame(ctx, host, press_t + 0.6, vec![]).0);
        fired.extend(frame(ctx, host, press_t + 0.7, vec![Event::PointerMoved(release_at), click_event(release_at, false)]).0);
        fired
    }

    /// A press-and-release on `at`, as two frames (press, then release).
    fn click_at(ctx: &egui::Context, host: &RecHost, t: f64, at: Pos2) -> Vec<i32> {
        let mut fired = Vec::new();
        fired.extend(frame(ctx, host, t, vec![Event::PointerMoved(at), click_event(at, true)]).0);
        fired.extend(frame(ctx, host, t + 0.05, vec![Event::PointerMoved(at), click_event(at, false)]).0);
        fired
    }

    fn open_by_hold(ctx: &egui::Context, host: &RecHost) -> Vec<i32> {
        crate::motion::set_reduce_motion(ctx, true);
        let c = {
            frame(ctx, host, 0.0, vec![]);
            frame(ctx, host, 0.01, vec![]);
            centre(host, "test_btn")
        };
        let fired = hold_and_release(ctx, host, 0.1, c);
        assert!(fired.is_empty(), "a hold must not fire anything: {fired:?}");
        fired
    }

    /// The latch is per viewport: a pull-down latched in the main window, whose
    /// frame count runs far ahead, must not look latched in a second window.
    #[test]
    fn a_latched_pulldown_in_one_viewport_is_not_latched_in_another() {
        use egui::ViewportId;
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        assert!(flyout_latched(&ctx), "main window: the pull-down is latched");
        for i in 0..50 {
            frame(&ctx, &host, 1.0 + i as f64 * 0.01, vec![]);
        }
        assert!(flyout_latched(&ctx), "main window: still latched after many frames");

        let picker = ViewportId::from_hash_of("picker_window");
        let mut latched_in_picker = true;
        ctx.run_ui(
            egui::RawInput {
                viewport_id: picker,
                viewports: [(picker, Default::default())].into_iter().collect(),
                time: Some(5.0),
                ..Default::default()
            },
            |ui| latched_in_picker = flyout_latched(ui.ctx()),
        )
        .drop_without_applying_deltas();
        assert!(!latched_in_picker, "the main window's latch must not show in the picker window");
    }

    #[test]
    fn hold_then_release_keeps_the_pulldown_open() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        assert!(flyout_latched(&ctx), "released on the button: stays latched");
        assert!(is_holding(&ctx, "test_btn"), "the opening button still reads as holding");
        frame(&ctx, &host, 2.0, vec![]);
        assert!(flyout_latched(&ctx), "still latched after an idle frame");
    }

    #[test]
    fn release_over_a_disabled_item_also_keeps_it_open() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        crate::motion::set_reduce_motion(&ctx, true);
        frame(&ctx, &host, 0.0, vec![]);
        frame(&ctx, &host, 0.01, vec![]);
        let c = centre(&host, "test_btn");
        frame(&ctx, &host, 0.1, vec![Event::PointerMoved(c), click_event(c, true)]);
        frame(&ctx, &host, 0.2, vec![]);
        frame(&ctx, &host, 0.6, vec![]);
        let item_b = centre(&host, "item_b");
        let fired = frame(&ctx, &host, 0.7, vec![Event::PointerMoved(item_b), click_event(item_b, false)]).0;
        assert!(fired.is_empty(), "{fired:?}");
        assert!(flyout_latched(&ctx), "release over a disabled item stays open");
    }

    #[test]
    fn clicking_an_enabled_item_runs_its_actions_once_and_closes() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        let item_a = centre(&host, "item_a");
        let fired = click_at(&ctx, &host, 3.0, item_a);
        assert_eq!(fired, vec![10], "item A's actions, exactly once");
        assert!(!flyout_latched(&ctx), "picking an item closes it");
        frame(&ctx, &host, 3.5, vec![]);
        assert!(!is_holding(&ctx, "test_btn"));
    }

    #[test]
    fn clicking_a_disabled_item_does_nothing_and_stays_open() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        let item_b = centre(&host, "item_b");
        let fired = click_at(&ctx, &host, 3.0, item_b);
        assert!(fired.is_empty(), "{fired:?}");
        assert!(flyout_latched(&ctx), "a disabled item leaves it open");
    }

    #[test]
    fn a_press_outside_the_column_closes_it_and_runs_nothing() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        let far = Pos2::new(350.0, 380.0);
        let fired = click_at(&ctx, &host, 3.0, far);
        assert!(fired.is_empty(), "{fired:?}");
        assert!(!flyout_latched(&ctx), "a press outside closes it");
    }

    #[test]
    fn pressing_the_opening_button_again_closes_without_its_main_action() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        let c = centre(&host, "test_btn");
        let fired = click_at(&ctx, &host, 3.0, c);
        assert!(fired.is_empty(), "the main action must not fire: {fired:?}");
        assert!(!flyout_latched(&ctx), "closed");
        // Still held past the threshold after the close: it must not reopen.
        frame(&ctx, &host, 3.5, vec![Event::PointerMoved(c), click_event(c, true)]);
        frame(&ctx, &host, 4.0, vec![]);
        frame(&ctx, &host, 4.5, vec![]);
        assert!(!flyout_latched(&ctx), "a press that closed it never reopens it");
    }

    #[test]
    fn a_short_click_still_runs_the_main_action() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        crate::motion::set_reduce_motion(&ctx, true);
        frame(&ctx, &host, 0.0, vec![]);
        frame(&ctx, &host, 0.01, vec![]);
        let c = centre(&host, "test_btn");
        let fired = {
            let mut f = Vec::new();
            f.extend(frame(&ctx, &host, 1.0, vec![Event::PointerMoved(c), click_event(c, true)]).0);
            f.extend(frame(&ctx, &host, 1.05, vec![click_event(c, false)]).0);
            f
        };
        assert_eq!(fired, vec![1], "a short click fires the button's own action once");
        assert!(!flyout_latched(&ctx));
    }

    #[test]
    fn escape_closes_the_latched_pulldown_and_is_consumed() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        let (fired, esc_left) = frame(&ctx, &host, 3.0, vec![escape_event()]);
        assert!(fired.is_empty(), "{fired:?}");
        assert!(!esc_left, "Esc must be consumed, not left for the host's cancel");
        assert!(!flyout_latched(&ctx), "Esc closes it");
        assert!(
            crate::dropdown::dropdown_owns_escape(&ctx),
            "on the frame Esc closed it, the dropdown still owns Esc"
        );
        frame(&ctx, &host, 3.5, vec![]);
        frame(&ctx, &host, 3.6, vec![]);
        assert!(
            !crate::dropdown::dropdown_owns_escape(&ctx),
            "no longer owns Esc a couple of frames later"
        );
    }

    #[test]
    fn dropdown_owns_escape_while_latched() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        frame(&ctx, &host, 2.0, vec![]);
        assert!(crate::dropdown::dropdown_owns_escape(&ctx));
    }

    #[test]
    fn items_read_as_not_holding_even_under_the_openers_key() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        host.holding_while_drawn.borrow_mut().clear();
        frame(&ctx, &host, 2.0, vec![]);
        let seen = host.holding_while_drawn.borrow().clone();
        let items: Vec<_> = seen.iter().filter(|(k, _)| k.starts_with("item_")).collect();
        assert_eq!(items.len(), 2, "both items drawn: {seen:?}");
        assert!(items.iter().all(|(_, h)| !h), "items must not read as holding: {seen:?}");
        assert!(is_holding(&ctx, "test_btn"), "the opener reads as holding while latched");
    }

    #[test]
    fn a_latched_pulldown_whose_button_stops_drawing_is_dropped() {
        let ctx = egui::Context::default();
        let host = RecHost::default();
        open_by_hold(&ctx, &host);
        // Frames where nothing draws the button at all.
        for i in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
            let _ = i;
        }
        assert!(!flyout_latched(&ctx), "a stale latch must not survive");
    }
}