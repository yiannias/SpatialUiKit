//! Connected dock tabs: the tab row, the pane frame and the scroll controls of
//! a dock leaf, drawn as one shape (SDB's dock look). Moved from SDB's
//! `frame::dock_chrome` and `frame::resize_borders` (SDB TASK-494, TASK-294).
//! Generic over the app's tab type, so any app's dock gets the same look.
//!
//! The geometry and colours are SDB's, unchanged. The colours are computed
//! from the caller's surface colour, so the caller passes that colour in.

use std::collections::HashMap;

use crate::dock::{tab_rect, TabId};
use crate::tooltips::ResponseTooltipExt;

#[cfg(test)]
mod tests;

/// Gap between a dock card's outer frame and the panes inside it.
pub const DOCK_CONTENT_INSET: f32 = 4.0;
/// Radius of a content pane's rounded corners: the card's radius less the gap,
/// so the pane's frame and the card's are concentric (equal spacing all round
/// the corner) instead of two unrelated curves.
pub const PANE_RADIUS: f32 = crate::ribbon::FRAME_RADIUS - DOCK_CONTENT_INSET;
/// Width of a content pane's border.
pub const PANE_BORDER: f32 = 2.0;
/// Upper-corner radius of a dock tab. Only the top corners round; the foot
/// meets the content panel square so the active tab reads as connected to it.
pub const TAB_CORNER_RADIUS: egui::CornerRadius = egui::CornerRadius {
    nw: PANE_RADIUS as u8,
    ne: PANE_RADIUS as u8,
    sw: 0,
    se: 0,
};

/// Scroll delta that brings a tab into its pane. A tab wider than the pane is
/// aligned to the left; it cannot be wholly visible at that width.
pub fn dock_tab_reveal_delta(tab: egui::Rect, pane: egui::Rect) -> f32 {
    if tab.width() > pane.width() || tab.left() < pane.left() {
        pane.left() - tab.left()
    } else if tab.right() > pane.right() {
        pane.right() - tab.right()
    } else {
        0.0
    }
}

/// Shows a dock's tabs with the connected style. The app's in-window card and
/// its detached window can both go through this one function, so an offscreen
/// test renders the real production path.
///
/// `surface` is the card's fill: the tabs and the body are coloured from it.
/// This function also paints the pane frame ([`draw_pane_corners`]), so the
/// caller does not call it.
pub fn show_connected_dock_tabs<T>(
    ui: &mut egui::Ui,
    tabs: &mut egui_dock::DockState<T>,
    id: egui::Id,
    viewer: &mut impl egui_dock::TabViewer<Tab = T>,
    surface: egui::Color32,
) where
    T: TabId + Send + Sync + 'static,
{
    show_connected_dock_tabs_styled(
        ui,
        tabs,
        id,
        viewer,
        surface,
        &ConnectedTabsStyle::default(),
        &mut (),
    );
}

/// Widest a tab may be, in points, when a style sets one (the app's design).
pub const WIDEST_TAB_WIDTH: f32 = 212.0;

/// Room egui_dock adds either side of a tab's title (its `x_spacing`).
const TAB_TEXT_PADDING: f32 = 16.0;

/// How a connected dock looks. The default is the look `show_connected_dock_tabs`
/// has always drawn. Each builder changes one thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectedTabsStyle {
    /// Whether the user may split the window into more views.
    pub allow_splits: bool,
    /// Colour and width of the outline around the active view, when the window
    /// is split. `None` uses the pane's own edge colour and width.
    pub active_outline: Option<egui::Stroke>,
    /// Corner radius of the pane and its tabs. The default is the pane radius
    /// (inside an outer card); without a card, use eight points.
    pub corner_radius: f32,
    /// Frame a lone tab too, when the window is split. Off, a lone tab has no
    /// frame of its own.
    pub frame_lone_tab_when_split: bool,
    /// Widest a tab may be, in points. `None` leaves tabs as wide as their names.
    pub widest_tab: Option<f32>,
    /// Square tab tops, so neighbouring tabs meet with no notch between them.
    /// Off, the tops are rounded as before.
    pub touching_tabs: bool,
    /// Keep room for the close X after every name, with or without a picture,
    /// and draw the X 3 points further left. Off, the room is only reserved
    /// when a tab has a picture.
    pub reserve_close_room: bool,
}

impl Default for ConnectedTabsStyle {
    fn default() -> Self {
        Self {
            allow_splits: false,
            active_outline: None,
            corner_radius: PANE_RADIUS,
            frame_lone_tab_when_split: false,
            widest_tab: None,
            touching_tabs: false,
            reserve_close_room: false,
        }
    }
}

impl ConnectedTabsStyle {
    /// Lets the user split the window into more views.
    pub fn allow_splits(mut self, allow: bool) -> Self {
        self.allow_splits = allow;
        self
    }

    /// Outline colour and width for the active view.
    pub fn active_outline(mut self, stroke: egui::Stroke) -> Self {
        self.active_outline = Some(stroke);
        self
    }

    /// For a dock with no outer card: the corners use eight points.
    pub fn without_outer_card(mut self) -> Self {
        self.corner_radius = crate::ribbon::FRAME_RADIUS;
        self
    }

    /// Frames a lone tab when the window is split.
    pub fn frame_lone_tab_when_split(mut self) -> Self {
        self.frame_lone_tab_when_split = true;
        self
    }

    /// Caps each tab at `width` points; longer names are cut.
    pub fn widest_tab(mut self, width: f32) -> Self {
        self.widest_tab = Some(width);
        self
    }

    /// Square tab tops, so tabs touch with no notch between them.
    pub fn touching_tabs(mut self) -> Self {
        self.touching_tabs = true;
        self
    }

    /// Room for the close X after every name, and the X 3 points further left.
    pub fn reserve_close_room(mut self) -> Self {
        self.reserve_close_room = true;
        self
    }
}

/// How far left, in points, the close X sits when the style reserves its room.
pub const CLOSE_X_LEFT_SHIFT: f32 = 3.0;

/// The X's left shift for a style: [`CLOSE_X_LEFT_SHIFT`] when the room is
/// reserved, otherwise none.
pub fn close_x_shift(reserve_close_room: bool) -> f32 {
    if reserve_close_room {
        CLOSE_X_LEFT_SHIFT
    } else {
        0.0
    }
}

/// Whether a tab keeps room for its close X: always when reserved, and when it
/// has a picture (as before).
pub fn reserves_close_room(picture: f32, reserve_close_room: bool) -> bool {
    reserve_close_room || picture > 0.0
}

/// Squares the top corners of every tab state, so neighbouring tabs meet
/// without the rounded notch between them.
pub fn square_tab_tops(dock_style: &mut egui_dock::Style) {
    for interaction in [
        &mut dock_style.tab.active,
        &mut dock_style.tab.inactive,
        &mut dock_style.tab.focused,
        &mut dock_style.tab.hovered,
        &mut dock_style.tab.active_with_kb_focus,
        &mut dock_style.tab.inactive_with_kb_focus,
        &mut dock_style.tab.focused_with_kb_focus,
    ] {
        interaction.corner_radius = egui::CornerRadius::ZERO;
    }
}

/// A tab name with a suffix that is never cut, such as a sheet number. Only
/// the name is cut, with an ellipsis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabName {
    pub name: String,
    pub suffix: String,
}

impl TabName {
    pub fn new(name: impl Into<String>, suffix: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            suffix: suffix.into(),
        }
    }
}

/// Shortens `name` with an ellipsis until `name + ellipsis + suffix` fits in
/// `max_width` (as `measure` reports it). The suffix is never cut.
pub fn cut_tab_name(
    name: &str,
    suffix: &str,
    max_width: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    let whole = format!("{name}{suffix}");
    if measure(&whole) <= max_width {
        return whole;
    }
    let chars: Vec<char> = name.chars().collect();
    for keep in (0..chars.len()).rev() {
        let kept: String = chars[..keep].iter().collect();
        // No separator (hyphen, dash, space, underscore) may end the cut name.
        let trimmed = kept.trim_end_matches(|c: char| !c.is_alphanumeric());
        let candidate = format!("{trimmed}\u{2026}{suffix}");
        if measure(&candidate) <= max_width {
            return candidate;
        }
    }
    format!("\u{2026}{suffix}")
}

/// Room the hover close X takes at a tab's right end, beyond the text padding:
/// the X's 18 point slot less the 8 point padding.
const CLOSE_X_ROOM: f32 = 10.0;

/// Width left for the name, once the picture and the close X's room are taken
/// out of a tab's widest width.
pub fn title_budget(widest: f32, picture_room: f32, close_room: f32) -> f32 {
    widest - TAB_TEXT_PADDING - picture_room - close_room
}

/// Where the picture is painted: just left of the close X's slot, right after
/// the name. The X's slot at the tab's right end stays free.
pub fn picture_slot(tab: egui::Rect, picture_room: f32, close_room: f32) -> egui::Rect {
    let right = tab.right() - TAB_TEXT_PADDING / 2.0 - close_room;
    egui::Rect::from_min_max(
        egui::pos2(right - picture_room, tab.top()),
        egui::pos2(right, tab.bottom()),
    )
}

/// Per-tab hooks for a styled connected dock. Every method has a default that
/// changes nothing, so an app overrides only what it needs. `()` takes all the
/// defaults.
pub trait ConnectedTabsContent<T> {
    /// The tab's name and never-cut suffix. `None` uses the viewer's title.
    fn tab_name(&self, _tab: T) -> Option<TabName> {
        None
    }

    /// Room after the name for a small picture, in points. `0` leaves none.
    fn picture_width(&self, _tab: T) -> f32 {
        0.0
    }

    /// Paints the picture into `rect`, the room `picture_width` reserved.
    fn paint_picture(&self, _painter: &egui::Painter, _rect: egui::Rect, _tab: T) {}

    /// The right-click rows for a tab. `None` keeps the viewer's own menu (the
    /// kit's two rows, when the viewer is the kit's adapter).
    fn menu_rows(&self, _tab: T) -> Option<Vec<String>> {
        None
    }

    /// Called with the index of the row the user chose.
    fn menu_chosen(&mut self, _tab: T, _row: usize) {}
}

impl<T> ConnectedTabsContent<T> for () {}

/// Shows a dock's tabs with a [`ConnectedTabsStyle`] and per-tab
/// [`ConnectedTabsContent`]. The default style and `()` content paint exactly
/// what [`show_connected_dock_tabs`] paints.
pub fn show_connected_dock_tabs_styled<T>(
    ui: &mut egui::Ui,
    tabs: &mut egui_dock::DockState<T>,
    id: egui::Id,
    viewer: &mut impl egui_dock::TabViewer<Tab = T>,
    surface: egui::Color32,
    style: &ConnectedTabsStyle,
    content: &mut impl ConnectedTabsContent<T>,
) where
    T: TabId + Send + Sync + 'static,
{
    show_connected_dock_tabs_with(ui, tabs, id, viewer, surface, style, content, None);
}

/// What the app says about one pane when it splits the window itself, with one
/// dock per pane. A dock cannot see the app's other panes, so the app passes
/// this in. The default is one view, not active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaneState {
    /// The window is split into more views. A lone tab then gets its frame
    /// (when the style asks for one).
    pub split: bool,
    /// This pane is the active view. It takes the style's outline, and only
    /// when `split` is also true.
    pub active: bool,
}

/// Shows one dock as one pane of a window the app splits itself. Same as
/// [`show_connected_dock_tabs_styled`], except the split and active state come
/// from `pane`, not from this dock's own splits.
pub fn show_connected_dock_tabs_in_pane<T>(
    ui: &mut egui::Ui,
    tabs: &mut egui_dock::DockState<T>,
    id: egui::Id,
    viewer: &mut impl egui_dock::TabViewer<Tab = T>,
    surface: egui::Color32,
    style: &ConnectedTabsStyle,
    pane: PaneState,
    content: &mut impl ConnectedTabsContent<T>,
) where
    T: TabId + Send + Sync + 'static,
{
    show_connected_dock_tabs_with(ui, tabs, id, viewer, surface, style, content, Some(pane));
}

/// The shared body. `pane` is `None` for a dock that reads its own splits.
#[allow(clippy::too_many_arguments)]
fn show_connected_dock_tabs_with<T>(
    ui: &mut egui::Ui,
    tabs: &mut egui_dock::DockState<T>,
    id: egui::Id,
    viewer: &mut impl egui_dock::TabViewer<Tab = T>,
    surface: egui::Color32,
    style: &ConnectedTabsStyle,
    content: &mut impl ConnectedTabsContent<T>,
    pane: Option<PaneState>,
) where
    T: TabId + Send + Sync + 'static,
{
    let mut dock_style = egui_dock::Style::from_egui(ui.style());
    apply_connected_tab_style_with_radius(&mut dock_style, surface, style.corner_radius);
    if style.touching_tabs {
        square_tab_tops(&mut dock_style);
    }
    dock_style.tab.tab_body.bg_fill = egui::Color32::TRANSPARENT;
    let bar_height = dock_style.tab_bar.height;
    let edge = dock_style.tab.tab_body.stroke.color;
    let gap = dock_style.separator.color_idle;
    let splits = if style.allow_splits {
        egui_dock::AllowedSplits::All
    } else {
        egui_dock::AllowedSplits::None
    };
    let font = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(14.0));
    let mut wrapped = StyledTabs {
        viewer,
        content,
        widest: style.widest_tab,
        full_names: HashMap::new(),
        painter: ui.painter().clone(),
        font,
        color: ui.visuals().text_color(),
        reserve_close: style.reserve_close_room,
    };
    egui_dock::DockArea::new(tabs)
        .id(id)
        .style(dock_style)
        .show_leaf_collapse_buttons(false)
        .show_leaf_close_all_buttons(false)
        .show_close_buttons(false)
        .allowed_splits(splits)
        .show_inside(ui, &mut wrapped);
    let frame = PaneFrame {
        radius: style.corner_radius,
        active_stroke: style.active_outline,
        frame_lone: style.frame_lone_tab_when_split,
        pane,
    };
    // `apply_connected_tab_style` makes egui_dock's active-tab outline
    // transparent so the tab and pane share one shape. That shape is painted
    // here, in the one function every connected dock goes through (TASK-494).
    draw_pane_corners_styled(
        ui,
        tabs.main_surface_mut(),
        bar_height,
        edge,
        gap,
        false,
        frame,
    );
}

/// Wraps the app's viewer. It adds the cut names, picture room, hover hint,
/// picture painting and custom menu rows, and passes everything else through.
struct StyledTabs<'a, V, C, T> {
    viewer: &'a mut V,
    content: &'a mut C,
    widest: Option<f32>,
    full_names: HashMap<T, String>,
    painter: egui::Painter,
    font: egui::FontId,
    color: egui::Color32,
    reserve_close: bool,
}

impl<V, C, T> StyledTabs<'_, V, C, T> {
    fn measure(&self, text: &str) -> f32 {
        self.painter
            .layout_no_wrap(text.to_owned(), self.font.clone(), self.color)
            .size()
            .x
    }

    /// Widths reserved for a picture and for the close X after it. Both are zero
    /// without a picture, so such a tab is laid out as before.
    fn picture_rooms(&self, picture: f32) -> (f32, f32) {
        if !reserves_close_room(picture, self.reserve_close) {
            return (0.0, 0.0);
        }
        let space = self.measure("\u{a0}");
        (
            self.spaces_for(picture) as f32 * space,
            self.spaces_for(CLOSE_X_ROOM) as f32 * space,
        )
    }

    /// Number of no-break spaces that give at least `width` points.
    fn spaces_for(&self, width: f32) -> usize {
        let space = self.measure("\u{a0}");
        if width <= 0.0 || space <= 0.0 {
            0
        } else {
            (width / space).ceil() as usize
        }
    }
}

impl<V, C, T> egui_dock::TabViewer for StyledTabs<'_, V, C, T>
where
    V: egui_dock::TabViewer<Tab = T>,
    C: ConnectedTabsContent<T>,
    T: TabId,
{
    type Tab = T;

    fn id(&mut self, tab: &mut T) -> egui::Id {
        self.viewer.id(tab)
    }

    fn title(&mut self, tab: &mut T) -> egui::WidgetText {
        let name = self.content.tab_name(*tab);
        let picture = self.content.picture_width(*tab).max(0.0);
        if name.is_none() && self.widest.is_none() && !reserves_close_room(picture, self.reserve_close) {
            self.full_names.remove(tab);
            return self.viewer.title(tab);
        }
        let (body, suffix) = match name {
            Some(n) => (n.name, n.suffix),
            None => (self.viewer.title(tab).text().to_owned(), String::new()),
        };
        let whole = format!("{body}{suffix}");
        let (room, close) = self.picture_rooms(picture);
        let shown = match self.widest {
            Some(widest) => {
                let budget = title_budget(widest, room, close);
                cut_tab_name(&body, &suffix, budget, |s| self.measure(s))
            }
            None => whole.clone(),
        };
        if shown != whole {
            self.full_names.insert(*tab, whole);
        } else {
            self.full_names.remove(tab);
        }
        // The picture's room, then the close X's room, after the name.
        let close_spaces = if reserves_close_room(picture, self.reserve_close) {
            self.spaces_for(CLOSE_X_ROOM)
        } else {
            0
        };
        let spaces = self.spaces_for(picture) + close_spaces;
        format!("{shown}{}", "\u{a0}".repeat(spaces)).into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut T) {
        self.viewer.ui(ui, tab);
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut T, path: egui_dock::NodePath) {
        match self.content.menu_rows(*tab) {
            Some(rows) => {
                for (row, label) in rows.iter().enumerate() {
                    if ui.button(label).clicked() {
                        self.content.menu_chosen(*tab, row);
                        ui.close();
                    }
                }
            }
            None => self.viewer.context_menu(ui, tab, path),
        }
    }

    fn on_tab_button(&mut self, tab: &mut T, response: &egui::Response) {
        // The X's left shift, read by the adapter's close X (`crate::dock`).
        let shift = close_x_shift(self.reserve_close);
        response
            .ctx
            .data_mut(|d| d.insert_temp(crate::dock::close_x_shift_id(), shift));
        self.viewer.on_tab_button(tab, response);
        if let Some(full) = self.full_names.get(tab) {
            // Pointing at a cut tab shows its whole name.
            let _ = response.clone().hover_hint(full.clone());
        }
        let picture = self.content.picture_width(*tab).max(0.0);
        if picture > 0.0 {
            let (room, close) = self.picture_rooms(picture);
            let slot = picture_slot(response.rect, room, close);
            let painter = response
                .ctx
                .layer_painter(response.layer_id)
                .with_clip_rect(response.rect);
            self.content.paint_picture(&painter, slot, *tab);
        }
    }

    fn on_close(&mut self, tab: &mut T) -> egui_dock::widgets::tab_viewer::OnCloseResponse {
        self.viewer.on_close(tab)
    }

    fn is_closeable(&self, tab: &T) -> bool {
        self.viewer.is_closeable(tab)
    }

    #[allow(deprecated)]
    fn closeable(&mut self, tab: &mut T) -> bool {
        self.viewer.closeable(tab)
    }

    fn force_close(&mut self, tab: &mut T) -> bool {
        self.viewer.force_close(tab)
    }

    fn on_add(&mut self, path: egui_dock::NodePath) {
        self.viewer.on_add(path);
    }

    fn on_rect_changed(&mut self, tab: &mut T) {
        self.viewer.on_rect_changed(tab);
    }

    fn add_popup(&mut self, ui: &mut egui::Ui, path: egui_dock::NodePath) {
        self.viewer.add_popup(ui, path);
    }

    fn tab_style_override(
        &self,
        tab: &T,
        global_style: &egui_dock::TabStyle,
    ) -> Option<egui_dock::TabStyle> {
        self.viewer.tab_style_override(tab, global_style)
    }

    fn allowed_in_windows(&self, tab: &mut T) -> bool {
        self.viewer.allowed_in_windows(tab)
    }

    fn clear_background(&self, tab: &T) -> bool {
        self.viewer.clear_background(tab)
    }

    fn scroll_bars(&self, tab: &T) -> [bool; 2] {
        self.viewer.scroll_bars(tab)
    }
}

/// Whether a leaf gets a pane frame: more than one tab, or a lone tab when the
/// window is split and the style asks for it.
pub fn frames_leaf(tab_count: usize, leaf_count: usize, frame_lone_when_split: bool) -> bool {
    frames_pane(tab_count, leaf_count > 1, frame_lone_when_split)
}

/// [`frames_leaf`] with the split as a flag, so a pane the app splits itself
/// can pass its own split state.
fn frames_pane(tab_count: usize, split: bool, frame_lone_when_split: bool) -> bool {
    tab_count > 1 || (frame_lone_when_split && split)
}

/// How a pane frame is drawn.
#[derive(Clone, Copy, Debug)]
struct PaneFrame {
    radius: f32,
    active_stroke: Option<egui::Stroke>,
    frame_lone: bool,
    /// The app's pane state, or `None` to read the splits from the dock.
    pane: Option<PaneState>,
}

/// The outline of one pane. The active view takes the style's outline, and only
/// when the window is split.
fn pane_stroke(
    is_active: bool,
    split: bool,
    edge: egui::Color32,
    frame: &PaneFrame,
) -> egui::Stroke {
    match frame.active_stroke {
        Some(stroke) if is_active && split => stroke,
        _ => egui::Stroke::new(PANE_BORDER, edge),
    }
}

/// The dock's tab appearance: square tab bar and body, symmetric tabs with
/// rounded upper corners, one flat surface fill, active tab joined to its
/// content. A free function so a test can check the real styling.
pub fn apply_connected_tab_style(
    dock_style: &mut egui_dock::Style,
    surface_background: egui::Color32,
) {
    apply_connected_tab_style_with_radius(dock_style, surface_background, PANE_RADIUS);
}

/// [`apply_connected_tab_style`] with the tabs' upper-corner radius given.
pub fn apply_connected_tab_style_with_radius(
    dock_style: &mut egui_dock::Style,
    surface_background: egui::Color32,
    radius: f32,
) {
    let tab_corners = egui::CornerRadius {
        nw: radius as u8,
        ne: radius as u8,
        sw: 0,
        se: 0,
    };
    // TASK-294: the tab row is one compact row of the kit's spacing scale.
    dock_style.tab_bar.height = crate::spacing::ROW_HEIGHT_COMPACT;
    dock_style.tab_bar.corner_radius = egui::CornerRadius::ZERO;
    dock_style.tab.tab_body.corner_radius = egui::CornerRadius::ZERO;
    for interaction in [
        &mut dock_style.tab.active,
        &mut dock_style.tab.inactive,
        &mut dock_style.tab.focused,
        &mut dock_style.tab.hovered,
        &mut dock_style.tab.active_with_kb_focus,
        &mut dock_style.tab.inactive_with_kb_focus,
        &mut dock_style.tab.focused_with_kb_focus,
    ] {
        // Symmetric refined tabs (UI brief, 2026-10-25): upright sides
        // and rounded upper corners only. The tab bar and tab body
        // stay square above, so the card's outer frame is still the
        // only curve at a leaf's corners.
        interaction.corner_radius = tab_corners;
        // One leaf reads as one solid surface -- tab pill and its whole
        // content body together. egui_dock renders through one of these
        // seven states depending on focus, so all of them get the fill.
        interaction.bg_fill = surface_background;
    }
    dock_style.tab.tab_body.bg_fill = surface_background;
    // The active tab joins its content: no divider under it.
    dock_style.tab.hline_below_active_tab_name = false;
    // A narrow leaf whose tabs overflow would get egui_dock's scroll bar
    // between the tab row and the body, which breaks the join. The tab row
    // still scrolls; it just draws no bar (the scroll controls below do).
    dock_style.tab_bar.show_scroll_bar_on_overflow = false;
    // egui_dock strokes a tab's outline on all four sides, which draws a
    // line across the foot and breaks the join. The active tab is told apart
    // by its fill (the surface, against the darker bar) instead; the keyboard
    // -focus variants keep their outline so focus stays distinct from selection.
    // On a light surface the bar goes a little darker so the active tab shows.
    let shade = |c: egui::Color32, f: f32| {
        let s = |v: u8| (f32::from(v) * f) as u8;
        egui::Color32::from_rgb(s(c.r()), s(c.g()), s(c.b()))
    };
    let bar = shade(
        surface_background,
        if surface_background.r() > 200 {
            0.94
        } else {
            // Close enough to the surface that the 1 px of bar egui_dock leaves
            // outside the body's border line does not read as a strip bleeding
            // past it; the tab outlines carry the distinction.
            0.86
        },
    );
    // The strip behind the tabs is the card itself; only the tabs are darker.
    dock_style.tab_bar.bg_fill = egui::Color32::TRANSPARENT;
    // Articulated edges: every tab gets a thin outline, the selected one
    // strongest, the content body gets its own border, and the bar's bottom
    // rule runs under the unselected tabs.
    let edge = |t: f32| tab_edge_color(surface_background, t);
    dock_style.tab_bar.hline_color = egui::Color32::TRANSPARENT;
    // egui_dock's own body border is switched off (width 0, colour kept for
    // `draw_pane_corners`, which paints a rounded one).
    dock_style.tab.tab_body.stroke = egui::Stroke::new(0.0, edge(0.22));
    // The selected tab's outline is part of the pane's outline
    // (`draw_pane_corners`); egui_dock's own stroke would leave a line across
    // its foot and a different line width.
    dock_style.tab.active.outline_color = egui::Color32::TRANSPARENT;
    dock_style.tab.focused.outline_color = egui::Color32::TRANSPARENT;
    // Tabs sit side by side; no gap between them.
    dock_style.tab.spacing = 0.0;
    for unselected in [
        &mut dock_style.tab.inactive,
        &mut dock_style.tab.inactive_with_kb_focus,
    ] {
        unselected.bg_fill = bar;
        unselected.outline_color = edge(0.2);
    }
    dock_style.tab.hovered.bg_fill = egui::Color32::from_rgb(
        ((u16::from(bar.r()) + u16::from(surface_background.r())) / 2) as u8,
        ((u16::from(bar.g()) + u16::from(surface_background.g())) / 2) as u8,
        ((u16::from(bar.b()) + u16::from(surface_background.b())) / 2) as u8,
    );
    dock_style.tab.hovered.outline_color = edge(0.32);
    // The close X is drawn by the kit adapter, only while a tab is hovered
    // (`crate::dock`); egui_dock's own glyph is hidden.
    dock_style.buttons.close_tab_color = egui::Color32::TRANSPARENT;
    dock_style.buttons.close_tab_active_color = egui::Color32::TRANSPARENT;
    dock_style.buttons.close_tab_bg_fill = egui::Color32::TRANSPARENT;
}

/// Paints each content pane's border as one rounded outline, replacing
/// egui_dock's own (a plain rectangle whose top edge is hidden behind a clip,
/// so it cannot round its corners). The outline runs from the right end of the
/// selected tab's foot, around the top-right, right, bottom and left edges and
/// ends under the tab's left end, so the selected tab still opens into its
/// pane. Where a pane's bottom corners meet the gap between stacked panes,
/// the square corner of the pane's fill is covered in the gap colour.
///
/// The top-left corner rounds too when no tab sits over it. Runs after
/// `DockArea::show_inside`. `collapse_chips` leaves room at the right end of
/// the tab row for the host's collapse chips.
pub fn draw_pane_corners<T>(
    ui: &mut egui::Ui,
    tree: &mut egui_dock::Tree<T>,
    bar_height: f32,
    edge: egui::Color32,
    gap: egui::Color32,
    collapse_chips: bool,
) where
    T: TabId + Send + Sync + 'static,
{
    let frame = PaneFrame {
        radius: PANE_RADIUS,
        active_stroke: None,
        frame_lone: false,
        pane: None,
    };
    draw_pane_corners_styled(ui, tree, bar_height, edge, gap, collapse_chips, frame);
}

fn draw_pane_corners_styled<T>(
    ui: &mut egui::Ui,
    tree: &mut egui_dock::Tree<T>,
    bar_height: f32,
    edge: egui::Color32,
    gap: egui::Color32,
    collapse_chips: bool,
    frame: PaneFrame,
) where
    T: TabId + Send + Sync + 'static,
{
    let r = frame.radius;
    let leaf_count = tree.iter().filter(|n| n.is_leaf()).count();
    let split = frame.pane.map_or(leaf_count > 1, |pane| pane.split);
    let focused = tree.focused_leaf();
    let half = PANE_BORDER / 2.0;
    let dock_bottom = ui.max_rect().bottom();
    let ctx = ui.ctx().clone();
    let arc = |centre: egui::Pos2, from_deg: f32, out: &mut Vec<egui::Pos2>| {
        for i in 0..=20 {
            let t = (from_deg + 90.0 * i as f32 / 20.0).to_radians();
            out.push(centre + egui::vec2(t.cos(), t.sin()) * (r - half));
        }
    };
    for (index, node) in tree.iter_mut().enumerate() {
        let is_active = match frame.pane {
            Some(pane) => pane.active,
            None => focused == Some(egui_dock::NodeIndex(index)),
        };
        if !node.is_leaf() {
            continue;
        }
        let Some(leaf_rect) = node.rect() else {
            continue;
        };
        let Some(leaf) = node.get_leaf_mut() else {
            continue;
        };
        // A lone tab needs no pane frame of its own: the card already frames it,
        // unless the window is split and the style asks for one.
        if !frames_pane(leaf.tabs.len(), split, frame.frame_lone) {
            continue;
        }
        let stroke = pane_stroke(is_active, split, edge, &frame);
        let active = leaf.tabs.get(leaf.active.0).copied();
        let active_rect = active.and_then(|t| tab_rect(&ctx, t));
        if let (Some(active), Some(tab)) = (active, active_rect) {
            // Respond to selection or a resize, but not ordinary wheel scrolling:
            // the user must be able to scroll away from the selected tab to reach
            // another one. egui_dock applies `scroll` on the next frame.
            let id = ui
                .scope_id()
                .with(("spatial_ui_kit.connected_tabs.reveal", index));
            let previous = ctx.data(|data| data.get_temp::<(T, f32)>(id));
            if previous
                .is_none_or(|(old, width)| old != active || (width - leaf_rect.width()).abs() > 0.5)
            {
                let delta = dock_tab_reveal_delta(tab, leaf_rect);
                if delta.abs() > 0.5 {
                    leaf.scroll += delta;
                    ctx.request_repaint();
                }
            }
            ctx.data_mut(|data| data.insert_temp(id, (active, leaf_rect.width())));
        }
        // The dock library accepts wheel scrolling but, with its scrollbar
        // hidden to preserve the joined outline, gives no indication that
        // other tabs exist. Show small scroll controls only at clipped ends.
        let first_rect = leaf.tabs.first().and_then(|t| tab_rect(&ctx, *t));
        let last_rect = leaf.tabs.last().and_then(|t| tab_rect(&ctx, *t));
        for (left, clipped) in [
            (
                true,
                first_rect.is_some_and(|r| r.left() < leaf_rect.left() - 1.0),
            ),
            (
                false,
                last_rect.is_some_and(|r| r.right() > leaf_rect.right() + 1.0),
            ),
        ] {
            if !clipped {
                continue;
            }
            let width = 15.0;
            let x = if left {
                leaf_rect.left()
            } else {
                leaf_rect.right() - width - if collapse_chips { 27.0 } else { 0.0 }
            };
            let button = egui::Rect::from_min_size(
                egui::pos2(x, leaf_rect.top()),
                egui::vec2(width, bar_height),
            );
            let response = ui.interact(
                button,
                ui.scope_id()
                    .with(("spatial_ui_kit.connected_tabs.scroll", index, left)),
                egui::Sense::click(),
            );
            let fill = if response.hovered() {
                ui.visuals().widgets.hovered.weak_bg_fill
            } else {
                ui.visuals().panel_fill
            };
            ui.painter().rect_filled(button, 0.0, fill);
            let center = button.center();
            let direction = if left { -1.0 } else { 1.0 };
            ui.painter().add(egui::Shape::line(
                vec![
                    center + egui::vec2(-direction * 2.0, -4.0),
                    center + egui::vec2(direction * 2.0, 0.0),
                    center + egui::vec2(-direction * 2.0, 4.0),
                ],
                egui::Stroke::new(1.5, ui.visuals().text_color()),
            ));
            if response.clicked() {
                leaf.scroll += if left { 100.0 } else { -100.0 };
                ctx.request_repaint();
            }
            response.hover_hint(if left {
                "Scroll to earlier tabs"
            } else {
                "Scroll to later tabs"
            });
        }
        let (x0, x1) = (leaf_rect.left(), leaf_rect.right());
        let top = active_rect.map_or(leaf_rect.top() + bar_height, |t| t.bottom());
        let bottom = leaf_rect.bottom();

        // Bottom corners next to another pane: cover the fill's square corner
        // in the gap colour (the outside of a quarter circle).
        if (bottom - dock_bottom).abs() >= 2.0 {
            for (corner, centre, from) in [
                (
                    egui::pos2(x1, bottom),
                    egui::pos2(x1 - r, bottom - r),
                    0.0_f32,
                ),
                (egui::pos2(x0, bottom), egui::pos2(x0 + r, bottom - r), 90.0),
            ] {
                let mut pts = Vec::new();
                let c = centre;
                for i in 0..=8 {
                    let t = (from + 90.0 * i as f32 / 8.0).to_radians();
                    pts.push(c + egui::vec2(t.cos(), t.sin()) * r);
                }
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(corner, gap);
                for p in &pts {
                    mesh.colored_vertex(*p, gap);
                }
                for i in 0..pts.len() - 1 {
                    mesh.add_triangle(0, i as u32 + 1, i as u32 + 2);
                }
                ui.painter().add(egui::Shape::mesh(mesh));
            }
        }

        // The outline, as one loop (line centre half a width inside): from the
        // selected tab's right foot along the pane's top edge, round the pane
        // clockwise, back up the left edge, then up and over the selected tab
        // and down its right side to where it began. The selected tab and its
        // pane are one shape, open between them.
        let (tl, tr) = (x0 + half, x1 - half);
        let (ty, by) = (top, bottom - half);
        let mut path: Vec<egui::Pos2> = Vec::new();
        match active_rect {
            Some(tab) => {
                let tab_top = tab.top();
                let covers_corner = tab.left() <= x0 + r + 2.0;
                let a0 = if covers_corner { x0 } else { tab.left() };
                let a1 = tab.right();
                path.push(egui::pos2(a1 - half, ty));
                path.push(egui::pos2(tr - r, ty));
                arc(egui::pos2(x1 - r, ty + r - half), 270.0, &mut path);
                path.push(egui::pos2(tr, bottom - r));
                arc(egui::pos2(x1 - r, bottom - r), 0.0, &mut path);
                path.push(egui::pos2(x0 + r, by));
                arc(egui::pos2(x0 + r, bottom - r), 90.0, &mut path);
                if !covers_corner {
                    // The pane's own top-left corner is squared off: a tab
                    // sits over it, and a curve under the tab leaves a notch.
                    path.push(egui::pos2(tl, ty));
                    path.push(egui::pos2(a0 + half, ty));
                }
                path.push(egui::pos2(a0 + half, tab_top + r));
                arc(egui::pos2(a0 + r, tab_top + r), 180.0, &mut path);
                path.push(egui::pos2(a1 - r, tab_top + half));
                arc(egui::pos2(a1 - r, tab_top + r), 270.0, &mut path);
                path.push(egui::pos2(a1 - half, ty));
            }
            None => {
                path.push(egui::pos2(tl + r, ty));
                path.push(egui::pos2(tr - r, ty));
                arc(egui::pos2(x1 - r, ty + r - half), 270.0, &mut path);
                path.push(egui::pos2(tr, bottom - r));
                arc(egui::pos2(x1 - r, bottom - r), 0.0, &mut path);
                path.push(egui::pos2(x0 + r, by));
                arc(egui::pos2(x0 + r, bottom - r), 90.0, &mut path);
                path.push(egui::pos2(tl, ty + r - half));
                arc(egui::pos2(x0 + r, ty + r - half), 180.0, &mut path);
            }
        }
        ui.painter()
            .with_clip_rect(ui.clip_rect().intersect(leaf_rect))
            .add(egui::Shape::line(path, stroke));
    }
}

/// The tab outline colour: `t` of the way from `surface` toward black (on a
/// light surface) or white (on a dark one). Shared by the tabs and the drag ghost.
pub fn tab_edge_color(surface: egui::Color32, t: f32) -> egui::Color32 {
    let toward = if surface.r() > 128 {
        egui::Color32::BLACK
    } else {
        egui::Color32::WHITE
    };
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    egui::Color32::from_rgb(
        mix(surface.r(), toward.r()),
        mix(surface.g(), toward.g()),
        mix(surface.b(), toward.b()),
    )
}
