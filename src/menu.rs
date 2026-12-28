//! Declarative menu tree, generic over an app-supplied action type `A` and
//! context type `Ctx`.
//!
//! Ported from the host application's `ssp-ui::menu_tree` + `chrome::menu_bar`
//! (the two apps' menu trees were already structurally identical — same
//! `Heading`/`Separator`/`Row`/`Item`/`Submenu` shape, same builder-style
//! construction — just independently typed to each app's own `Action`/
//! `UiContext`). Genericizing over `A`/`Ctx` here lets both apps walk one
//! tree implementation instead of two.
//!
//! What stays app-specific: icon rendering and command-registry-based
//! shortcut-label lookup. Those need each app's own icon atlas / key-binding
//! override machinery, so [`render_menu_bar`] takes a [`MenuHost`]
//! implementation supplied by the caller rather than importing either app's
//! icon/command-registry crate.

pub use crate::menu_rows::{
    menu_card_style, menu_frame, menu_heading, menu_hover_style, menu_hover_style_on, menu_row,
    menu_row_with_column, menu_selectable_row, menu_submenu_button, menu_submenu_button_with_icon,
    remembered_menu_width, toggle_row, with_menu_glyph_column,
};
pub use crate::menu_rows::{
    check_trailing_atom, chevron_reserve_atom, icon_reserve_atom, menu_row_ink, paint_row_check,
    paint_submenu_chevron, remember_menu_width, row_check_salt,
};

use crate::tooltips::ResponseTooltipExt as _;

pub type CheckedFn<Ctx> = Box<dyn Fn(&Ctx) -> bool + Send + Sync>;

/// Cosmetic label color for a top-level or nested submenu button.
pub enum MenuColor {
    Default,
    Yellow,
    Blue,
}

pub enum MenuNode<A, Ctx> {
    /// Non-interactive label row (section heading, or a whole-menu
    /// placeholder like "(Placeholder)").
    Heading(&'static str),
    Separator,
    /// A handful of items render side by side in one row rather than
    /// stacked -- native menus have no such concept, so a native menu
    /// builder just flattens a `Row`'s children into ordinary sequential
    /// items.
    Row(Vec<MenuNode<A, Ctx>>),
    Item {
        /// Stable id, unique across the tree. Reuses a command-registry id
        /// where one exists so shortcut labels stay in sync automatically;
        /// otherwise a made-up dotted id.
        id: &'static str,
        label: &'static str,
        action: A,
        /// Looked up via the app's own command registry (through
        /// [`MenuHost::shortcut_label`]) for a live, override-aware shortcut
        /// label.
        command_id: Option<&'static str>,
        /// A literal "Ctrl+Shift+X"-style placeholder shortcut, reformatted
        /// per-platform by [`MenuHost::shortcut_label`] -- used only by
        /// not-yet-implemented commands with no real registry entry.
        literal_shortcut: Option<&'static str>,
        icon: Option<&'static str>,
        hover: Option<&'static str>,
        enabled: bool,
        disabled_hint: Option<&'static str>,
        /// Present for toggle/radio-style items -- both renderers evaluate
        /// this fresh every frame against the real `Ctx` to show a live
        /// checkmark.
        checked: Option<CheckedFn<Ctx>>,
        /// When true (only meaningful alongside `checked`), a click only
        /// fires `action` if the item is *not* currently checked -- for
        /// items where two labels drive one shared flip action and clicking
        /// the already-active label must be a no-op rather than toggling
        /// away.
        guard_unchecked: bool,
        /// Cosmetic right-aligned glyph for a disabled row that looks like
        /// it opens a submenu but doesn't.
        right_text: Option<&'static str>,
        /// Force-close the whole open submenu chain after this item is
        /// clicked (egui-only; native menus close on click regardless).
        close_menu: bool,
    },
    Submenu {
        label: &'static str,
        color: MenuColor,
        children: Vec<MenuNode<A, Ctx>>,
    },
}

impl<A, Ctx> MenuNode<A, Ctx> {
    /// Convenience constructor for the common case: a plain enabled item
    /// with no icon, hover text, shortcut, or checkmark.
    pub fn item(id: &'static str, label: &'static str, action: A) -> MenuNode<A, Ctx> {
        MenuNode::Item {
            id,
            label,
            action,
            command_id: None,
            literal_shortcut: None,
            icon: None,
            hover: None,
            enabled: true,
            disabled_hint: None,
            checked: None,
            guard_unchecked: false,
            right_text: None,
            close_menu: false,
        }
    }

    pub fn icon(mut self, icon: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item { icon: slot, .. } = &mut self {
            *slot = Some(icon);
        }
        self
    }

    pub fn command(mut self, cmd_id: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item { command_id, .. } = &mut self {
            *command_id = Some(cmd_id);
        }
        self
    }

    pub fn shortcut(mut self, literal: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item {
            literal_shortcut, ..
        } = &mut self
        {
            *literal_shortcut = Some(literal);
        }
        self
    }

    pub fn hover(mut self, text: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item { hover: slot, .. } = &mut self {
            *slot = Some(text);
        }
        self
    }

    pub fn disabled(mut self, hint: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item {
            enabled,
            disabled_hint,
            ..
        } = &mut self
        {
            *enabled = false;
            *disabled_hint = Some(hint);
        }
        self
    }

    pub fn checked(mut self, f: impl Fn(&Ctx) -> bool + Send + Sync + 'static) -> MenuNode<A, Ctx> {
        if let MenuNode::Item { checked, .. } = &mut self {
            *checked = Some(Box::new(f));
        }
        self
    }

    pub fn guard_unchecked(mut self) -> MenuNode<A, Ctx> {
        if let MenuNode::Item {
            guard_unchecked, ..
        } = &mut self
        {
            *guard_unchecked = true;
        }
        self
    }

    pub fn right_text(mut self, text: &'static str) -> MenuNode<A, Ctx> {
        if let MenuNode::Item {
            right_text: slot, ..
        } = &mut self
        {
            *slot = Some(text);
        }
        self
    }

    pub fn close_menu(mut self) -> MenuNode<A, Ctx> {
        if let MenuNode::Item { close_menu, .. } = &mut self {
            *close_menu = true;
        }
        self
    }
}

/// App-specific rendering hooks a [`MenuNode`] tree needs but that this crate
/// can't provide generically: icon lookup/drawing and shortcut-label
/// resolution (command-registry override lookups, platform-specific
/// reformatting like macOS's ⌘/⌥/⇧ glyphs).
///
/// Deliberately **not** generic over `Ctx`: a `MenuHost` is built fresh each
/// frame by the caller (so it can freely borrow that frame's icon atlas /
/// key-override table), whereas `Ctx` itself must stay an owned, lifetime-free
/// type so a `Vec<MenuNode<A, Ctx>>` can be cached once (e.g. behind a
/// `LazyLock`) across frames -- see each consuming app's `menu_tree` module
/// for why that caching matters (id/label leaking happens once, not per
/// frame).
pub trait MenuHost {
    /// Resolve the display string for an item's shortcut, given its
    /// `command_id` (registry-backed, override-aware) or `literal_shortcut`
    /// (placeholder string) -- exactly one is normally `Some`.
    fn shortcut_label(&self, command_id: Option<&str>, literal_shortcut: Option<&str>) -> String;

    /// Draw one menu item's row (icon + label + shortcut, left-to-right) and
    /// return its `Response`, respecting `enabled`.
    fn item_button(
        &self,
        ui: &mut egui::Ui,
        enabled: bool,
        icon: Option<&str>,
        label: &str,
        shortcut: &str,
    ) -> egui::Response;

    /// Whether [`render_menu_bar`] draws its rows with the shared menu rows
    /// (a check mark for a toggle, no check box, a leading icon column).
    /// Default `false`: the bar keeps the check boxes it has always drawn.
    fn uses_menu_rows(&self) -> bool {
        false
    }

    /// Paints a submenu's icon in its leading cell, when the bar uses the
    /// shared rows. `label` is the submenu's label. Default: no icon.
    fn paint_submenu_icon(
        &self,
        _label: &str,
        _painter: &egui::Painter,
        _cell: egui::Rect,
        _color: egui::Color32,
    ) {
    }

    /// Paints an item's icon in its leading cell, when the bar uses the
    /// shared rows. Default: no icon.
    fn paint_item_icon(
        &self,
        _icon: &str,
        _painter: &egui::Painter,
        _cell: egui::Rect,
        _color: egui::Color32,
    ) {
    }
}

const MENU_BAR_USED_ID: &str = "spatial_ui_kit_menu_bar_used_until_leave";
const MENU_BAR_NOTICE_ID: &str = "spatial_ui_kit_menu_bar_hide_notice_sent";
const MENU_BAR_REVEAL_EDGE: f32 = 4.0;

/// Whether a menu bar should be drawn and whether this is the first frame it
/// became hidden in this egui session. Hosts that combine the menu with
/// other chrome can use the same policy without adopting [`render_menu_bar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuBarVisibility {
    pub visible: bool,
    pub first_hidden_notice: bool,
}

/// Shared hide/reveal policy for menu bars. Full-screen status comes from the
/// native viewport, so this does not invent an application full-screen mode.
/// The menu returns when Alt is held or the pointer reaches the top edge; a
/// selected menu item hides it until the pointer leaves that edge.
pub fn menu_bar_visibility(ctx: &egui::Context, hide_in_full_screen: bool) -> MenuBarVisibility {
    let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    if !fullscreen || !hide_in_full_screen {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_BAR_USED_ID), false));
        return MenuBarVisibility {
            visible: true,
            first_hidden_notice: false,
        };
    }

    let (edge_top, alt_down) = ctx.input(|i| {
        let pointer = i.pointer.hover_pos();
        let top = i.viewport().inner_rect.map_or(0.0, |rect| rect.top());
        (
            pointer.is_some_and(|p| p.y <= top + MENU_BAR_REVEAL_EDGE),
            i.modifiers.alt,
        )
    });
    let popup_open = egui::Popup::is_any_open(ctx);
    let used_id = egui::Id::unique(MENU_BAR_USED_ID);
    let used: bool = ctx.data(|d| d.get_temp(used_id)).unwrap_or(false);
    let used = if !edge_top && !alt_down && !popup_open {
        false
    } else {
        used
    };
    ctx.data_mut(|d| d.insert_temp(used_id, used));
    let visible = !used && (edge_top || alt_down) || popup_open;
    let notice_id = egui::Id::unique(MENU_BAR_NOTICE_ID);
    let notified: bool = ctx.data(|d| d.get_temp(notice_id)).unwrap_or(false);
    let first_hidden_notice = !visible && !notified;
    if first_hidden_notice {
        ctx.data_mut(|d| d.insert_temp(notice_id, true));
    }
    MenuBarVisibility {
        visible,
        first_hidden_notice,
    }
}

/// Call after a menu selection to hide a revealed bar until the pointer
/// leaves the top edge (or the user reveals it again with Alt).
pub fn note_menu_bar_item_used(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_BAR_USED_ID), true));
}

fn colorize(label: &str, color: &MenuColor) -> egui::RichText {
    match color {
        MenuColor::Default => egui::RichText::new(label),
        MenuColor::Yellow => egui::RichText::new(label).color(egui::Color32::from_rgb(255, 255, 0)),
        MenuColor::Blue => egui::RichText::new(label).color(egui::Color32::from_rgb(100, 150, 255)),
    }
}

fn render_node<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl MenuHost,
    node: &MenuNode<A, Ctx>,
    actions: &mut Vec<A>,
    rows: bool,
) {
    match node {
        MenuNode::Heading(text) => {
            if rows {
                let _ = menu_heading(ui, *text);
            } else {
                ui.label(*text);
            }
        }
        MenuNode::Separator => {
            ui.separator();
        }
        MenuNode::Row(children) => {
            ui.horizontal(|ui| {
                for child in children {
                    render_node(ui, ctx, host, child, actions, rows);
                }
            });
        }
        MenuNode::Submenu {
            label,
            color,
            children,
        } if rows => {
            let _ = menu_submenu_button_with_icon(
                ui,
                colorize(label, color),
                |painter, cell, ink| host.paint_submenu_icon(label, painter, cell, ink),
                |ui| {
                    for child in children {
                        render_node(ui, ctx, host, child, actions, rows);
                    }
                },
            );
        }
        MenuNode::Submenu {
            label,
            color,
            children,
        } => {
            ui.menu_button(colorize(label, color), |ui| {
                for child in children {
                    render_node(ui, ctx, host, child, actions, rows);
                }
            });
        }
        MenuNode::Item {
            label,
            action,
            command_id,
            literal_shortcut,
            icon,
            hover,
            enabled,
            disabled_hint,
            checked,
            guard_unchecked,
            right_text,
            close_menu,
            ..
        } if rows && right_text.is_none() => {
            let shortcut = host.shortcut_label(*command_id, *literal_shortcut);
            let on = checked.as_ref().map(|is_checked| is_checked(ctx));
            let resp = ui
                .add_enabled_ui(*enabled, |ui| {
                    menu_row_with_column(ui, on, label, &shortcut, true)
                })
                .inner;
            if let Some(icon) = icon {
                let side = ui.spacing().interact_size.y;
                let cell = egui::Rect::from_center_size(
                    egui::pos2(resp.rect.min.x + side / 2.0, resp.rect.center().y),
                    egui::vec2(side, side),
                );
                host.paint_item_icon(icon, ui.painter(), cell, menu_row_ink(ui));
            }
            let resp = if let Some(hint) = disabled_hint {
                resp.disabled_hover_hint(*hint)
            } else if let Some(text) = hover {
                resp.hover_hint(*text)
            } else {
                resp
            };
            // A checked item with the guard is a no-op when it is already on.
            let guarded = *guard_unchecked && on == Some(true);
            if resp.clicked() && !guarded {
                actions.push(action.clone());
                if *close_menu {
                    ui.close();
                }
            }
        }
        MenuNode::Item {
            label,
            action,
            command_id,
            literal_shortcut,
            icon,
            hover,
            enabled,
            disabled_hint,
            checked,
            guard_unchecked,
            right_text,
            close_menu,
            ..
        } => {
            if let Some(rt) = right_text {
                // Cosmetic disabled row that looks like it opens a submenu
                // (e.g. an "Undo History" placeholder) -- not expressible
                // via `MenuHost::item_button`.
                let resp = ui.add_enabled(*enabled, egui::Button::new(*label).right_text(*rt));
                if let Some(hint) = disabled_hint {
                    resp.on_disabled_hover_text(*hint);
                }
                return;
            }

            if let Some(is_checked) = checked {
                let mut val = is_checked(ctx);
                let resp = ui.checkbox(&mut val, *label);
                if resp.clicked() && (!*guard_unchecked || !is_checked(ctx)) {
                    actions.push(action.clone());
                }
                return;
            }

            let shortcut = host.shortcut_label(*command_id, *literal_shortcut);
            let resp = host.item_button(ui, *enabled, *icon, label, &shortcut);
            let resp = if let Some(hint) = disabled_hint {
                resp.on_disabled_hover_text(*hint)
            } else if let Some(text) = hover {
                resp.on_hover_text(*text)
            } else {
                resp
            };
            if resp.clicked() {
                actions.push(action.clone());
                if *close_menu {
                    ui.close();
                }
            }
        }
    }
}

// ---- Open menu joins its menu-bar title (TASK-224) --------------------------

/// Corner radius of the title tab's top corners.
const TAB_RADIUS: f32 = 6.0;
/// Radius of the small inverse curve where the tab meets the wider card.
const TAB_FILLET: f32 = 5.0;

/// Options for customizing the title menu tab appearance (TASK-237).
#[derive(Clone, Copy, Debug)]
pub struct TitleMenuOptions {
    /// Vertical gap between the menu bar top and the tab top.
    /// Default: 3.0 (TASK-224 original). Increase for more breathing room.
    pub tab_vertical_gap: f32,
    /// Horizontal padding inside the tab (added to both left and right of the text).
    /// Default: 0.0. Increase so the title doesn't hug the tab edges.
    pub tab_horizontal_padding: f32,
    /// Minimum tab width. Default: 8.0.
    pub min_tab_width: f32,
}

impl Default for TitleMenuOptions {
    fn default() -> Self {
        Self {
            tab_vertical_gap: 3.0,
            tab_horizontal_padding: 0.0,
            min_tab_width: 8.0,
        }
    }
}

/// The outline of an open menu's tab, from the card's left edge up round the
/// tab and down to the card's top edge, with the inverse curve where it meets
/// the wider card: bottom-left, up, rounded top-left, across, rounded
/// top-right, down, then the fillet out onto the card top. `card_top` is the
/// y of the card's top edge (the bottom of the bar).
pub fn tab_outline(tab: egui::Rect, card_top: f32) -> Vec<egui::Pos2> {
    let mut points = vec![egui::pos2(tab.left(), card_top)];
    let r = TAB_RADIUS
        .min(tab.width() / 2.0)
        .min((card_top - tab.top()).max(0.0));
    let arc = |center: egui::Pos2, from: f32, to: f32, out: &mut Vec<egui::Pos2>| {
        const STEPS: usize = 6;
        for i in 0..=STEPS {
            let a = from + (to - from) * i as f32 / STEPS as f32;
            out.push(center + egui::vec2(a.cos(), a.sin()) * r);
        }
    };
    // Up the left edge, then round the top-left corner.
    points.push(egui::pos2(tab.left(), tab.top() + r));
    arc(
        egui::pos2(tab.left() + r, tab.top() + r),
        std::f32::consts::PI,
        std::f32::consts::PI * 1.5,
        &mut points,
    );
    points.push(egui::pos2(tab.right() - r, tab.top()));
    arc(
        egui::pos2(tab.right() - r, tab.top() + r),
        std::f32::consts::PI * 1.5,
        std::f32::consts::TAU,
        &mut points,
    );
    // Down the right edge to the fillet, then out onto the card's top edge.
    let f = TAB_FILLET.min((card_top - tab.top()).max(0.0));
    points.push(egui::pos2(tab.right(), card_top - f));
    let center = egui::pos2(tab.right() + f, card_top - f);
    for i in 0..=6 {
        let a = std::f32::consts::PI - std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
        points.push(center + egui::vec2(a.cos(), a.sin()) * f);
    }
    points
}

/// Draw the joined-tab trim for a pop-up whose card sits below `tab`.
///
/// `card_right` is the card's own right edge when known. When it coincides
/// with `tab.right()` (a pop-up right-aligned to the foot it joins), the
/// inverse fillet and outward stretch are omitted and the card's rounded
/// corner is squared so both right edges form one straight line. Passing
/// `None` keeps the menu-bar look where the card extends past the tab.
#[allow(clippy::too_many_arguments)]
pub fn tab_trim_with(
    ui: &mut egui::Ui,
    tab: egui::Rect,
    card_top: f32,
    bar_fill: egui::Color32,
    card_fill: egui::Color32,
    stroke: egui::Stroke,
    card_right: Option<f32>,
) {
    let painter = ui.painter();
    let flush = card_right.is_some_and(|right| (right - tab.right()).abs() < 1.0);
    let card_right = card_right.unwrap_or(tab.right());
    // Open the seam: hide the card's top stroke under the tab...
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(tab.left() + stroke.width, card_top - 1.0),
            egui::pos2(
                card_right.min(tab.right()) - stroke.width,
                card_top + stroke.width + 0.5,
            ),
        ),
        0.0,
        card_fill,
    );
    if flush {
        // Square the card's rounded corner under the tab so no notch remains.
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(card_right - TAB_FILLET, card_top - TAB_FILLET),
                egui::pos2(card_right, card_top + stroke.width + 0.5),
            ),
            0.0,
            card_fill,
        );
    } else {
        // ...and the stretch the inverse curve replaces, with the bar's color.
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(tab.right() + stroke.width, card_top - 1.0),
                egui::pos2(tab.right() + TAB_FILLET, card_top + stroke.width * 0.5),
            ),
            0.0,
            bar_fill,
        );
    }
    let mut points = tab_outline(tab, card_top);
    if flush {
        if let Some(first) = points.iter().position(|p| p.x > tab.right() + 0.01) {
            points.truncate(first);
        }
        points.push(egui::pos2(tab.right(), card_top));
    }
    painter.add(egui::Shape::line(points, stroke));
}

/// [`tab_trim_with`] mirrored vertically for a pop-up that opens above `tab`.
#[allow(clippy::too_many_arguments)]
pub fn tab_trim_above_with(
    ui: &mut egui::Ui,
    tab: egui::Rect,
    card_bottom: f32,
    bar_fill: egui::Color32,
    card_fill: egui::Color32,
    stroke: egui::Stroke,
    card_right: Option<f32>,
) {
    let painter = ui.painter();
    let flush = card_right.is_some_and(|right| (right - tab.right()).abs() < 1.0);
    let card_right = card_right.unwrap_or(tab.right());
    // Open the seam: hide the card's bottom stroke over the tab...
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(tab.left() + stroke.width, card_bottom - stroke.width - 0.5),
            egui::pos2(
                card_right.min(tab.right()) - stroke.width,
                card_bottom + 1.0,
            ),
        ),
        0.0,
        card_fill,
    );
    if flush {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(card_right - TAB_FILLET, card_bottom - stroke.width - 0.5),
                egui::pos2(card_right, card_bottom + TAB_FILLET),
            ),
            0.0,
            card_fill,
        );
    } else {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(tab.right() + stroke.width, card_bottom - stroke.width * 0.5),
                egui::pos2(tab.right() + TAB_FILLET, card_bottom + 1.0),
            ),
            0.0,
            bar_fill,
        );
    }
    // Reflect `tab_outline` across the card's bottom edge.
    let mirrored_tab = egui::Rect::from_min_max(
        egui::pos2(tab.left(), card_bottom - tab.height()),
        egui::pos2(tab.right(), card_bottom),
    );
    let mut points: Vec<egui::Pos2> = tab_outline(mirrored_tab, card_bottom)
        .into_iter()
        .map(|point| egui::pos2(point.x, 2.0 * card_bottom - point.y))
        .collect();
    if flush {
        if let Some(first) = points.iter().position(|p| p.x > tab.right() + 0.01) {
            points.truncate(first);
        }
        points.push(egui::pos2(tab.right(), card_bottom));
    }
    painter.add(egui::Shape::line(points, stroke));
}

/// A top-level menu-bar title whose open card joins it as one outline (TASK-224):
/// the open title becomes the card's tab (bold, drawn in the card's fill), the
/// card's top-left corner is square under the tab, and the card starts at the
/// bottom of the bar, never overlapping it. `bar` is the menu bar's rectangle
/// (the title spans its full height so the card has no gap); `bar_fill` is the
/// bar's background. Closed, it hovers like any title. Behaves as
/// `egui::containers::menu::MenuButton` otherwise (hover switches between
/// open titles, same close rules).
pub fn title_menu<R>(
    ui: &mut egui::Ui,
    label: &str,
    bar: egui::Rect,
    bar_fill: egui::Color32,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    title_menu_with_options(
        ui,
        label,
        bar,
        bar_fill,
        content,
        TitleMenuOptions::default(),
    )
}

/// Same as [`title_menu`] but with customizable tab padding (TASK-237).
pub fn title_menu_with_options<R>(
    ui: &mut egui::Ui,
    label: &str,
    bar: egui::Rect,
    bar_fill: egui::Color32,
    content: impl FnOnce(&mut egui::Ui) -> R,
    options: TitleMenuOptions,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    // The title is as tall as the bar, so the card opens at the bar's bottom edge.
    // Placed on the bar explicitly (not wherever the row's layout would centre
    // it), so it is exactly as tall as the bar whatever hosts it.
    let slot = egui::Rect::from_min_max(
        egui::pos2(ui.cursor().min.x, bar.top()),
        egui::pos2(ui.max_rect().right().max(ui.cursor().min.x), bar.bottom()),
    );
    let (open, response, inner) = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(slot)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                // The title sits inside its tab with equal padding left and right (TASK-326): the
                // padding is part of the title button, so the card (which opens at the button's
                // left edge) and the tab share one left edge and the text is inset from it.
                // A frameless button has no padding of its own, so the width is set explicitly.
                let text_width = ui
                    .painter()
                    .layout_no_wrap(
                        label.to_owned(),
                        egui::TextStyle::Button.resolve(ui.style()),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x;
                let title_width = text_width + 2.0 * options.tab_horizontal_padding.max(0.0);
                let id = ui.next_auto_id();
                let open = egui::Popup::is_id_open(ui.ctx(), id.with("popup"));
                let rich = if open {
                    egui::RichText::new(label).strong()
                } else {
                    egui::RichText::new(label)
                };
                let button = egui::Button::new(rich)
                    .frame(false)
                    .min_size(egui::vec2(title_width, bar.height()));
                let (response, inner) =
                    egui::containers::menu::MenuButton::from_button(button).ui(ui, content);
                (open, response, inner)
            },
        )
        .inner;

    let visuals = ui.visuals().clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    if !open && response.hovered() {
        // The ordinary hover pill, inset from the bar's top and bottom.
        let pill = response.rect.shrink2(egui::vec2(0.0, 5.0));
        ui.painter()
            .rect_filled(pill, 5.0, visuals.widgets.hovered.weak_bg_fill);
        ui.painter().text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            visuals.widgets.hovered.fg_stroke.color,
        );
    }
    if let Some(inner) = &inner {
        let card = inner.response.rect;
        let fill = visuals.window_fill();
        let stroke = visuals.window_stroke();
        let painter = ui.ctx().layer_painter(inner.response.layer_id);
        let card_top = card.top();
        let tab = tab_rect(
            card.left(),
            response.rect,
            bar.top(),
            card_top,
            ui.spacing().item_spacing.x,
            &options,
        );
        // Square the card's top-left corner under the tab.
        let corner = egui::Rect::from_min_size(card.left_top(), egui::vec2(10.0, 10.0));
        painter.rect_filled(corner, 0.0, fill);
        // The card's left edge, straight from the tab down.
        painter.line_segment(
            [card.left_top(), card.left_bottom() - egui::vec2(0.0, 8.0)],
            stroke,
        );
        // The tab itself, in the card's fill.
        painter.rect_filled(
            tab,
            egui::CornerRadius {
                nw: TAB_RADIUS as u8,
                ne: TAB_RADIUS as u8,
                sw: 0,
                se: 0,
            },
            fill,
        );
        // Open the seam: cover the card's top stroke under the tab...
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(tab.left() + stroke.width, card_top - 1.0),
                egui::pos2(tab.right() - stroke.width, card_top + stroke.width + 0.5),
            ),
            0.0,
            fill,
        );
        // ...and the stretch the inverse curve replaces, with the bar's own colour.
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(tab.right() + stroke.width, card_top - 1.0),
                egui::pos2(tab.right() + TAB_FILLET, card_top + stroke.width * 0.5),
            ),
            0.0,
            bar_fill,
        );
        painter.add(egui::Shape::line(tab_outline(tab, card_top), stroke));
        // The title is drawn ONCE, where the bar draws it (the title button's own
        // centre), over the bar's copy, which the tab's fill covers. Drawn at the
        // tab's own centre it landed beside the bar's text and read "FFile".
        painter.text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            visuals.strong_text_color(),
        );
    }
    (response, inner)
}

/// What a viewport-hosted menu title reports (TASK-286).
#[derive(Clone, Debug)]
pub struct ViewportTitle {
    /// The title's own response (click toggles, hover switches an open menu).
    pub response: egui::Response,
}

/// A menu-bar title whose card is NOT an egui popup in this window: the caller opens the card
/// in a child OS window (`open` says it is showing), so the card can sit above other floating
/// windows, which are separate OS windows that always draw above this one. This draws only the
/// title: hovering like any title, and, while `open`, the card-coloured tab (bold) that the
/// card window below joins. Additive next to [`title_menu_with_options`]; the egui-popup path
/// stays the default for every other menu.
pub fn viewport_title(
    ui: &mut egui::Ui,
    label: &str,
    bar: egui::Rect,
    open: bool,
    options: TitleMenuOptions,
) -> ViewportTitle {
    let slot = egui::Rect::from_min_max(
        egui::pos2(ui.cursor().min.x, bar.top()),
        egui::pos2(ui.max_rect().right().max(ui.cursor().min.x), bar.bottom()),
    );
    let response = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(slot)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                let button = egui::Button::new(egui::RichText::new(label))
                    .frame(false)
                    .min_size(egui::vec2(0.0, bar.height()));
                ui.add(button)
            },
        )
        .inner;
    let visuals = ui.visuals().clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    if open {
        let tab = egui::Rect::from_min_max(
            egui::pos2(
                response.rect.left() - options.tab_horizontal_padding,
                bar.top() + options.tab_vertical_gap,
            ),
            egui::pos2(
                response.rect.right() + options.tab_horizontal_padding,
                bar.bottom(),
            ),
        );
        ui.painter().rect_filled(
            tab,
            egui::CornerRadius {
                nw: TAB_RADIUS as u8,
                ne: TAB_RADIUS as u8,
                sw: 0,
                se: 0,
            },
            visuals.window_fill(),
        );
        ui.painter().text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            visuals.strong_text_color(),
        );
    } else if response.hovered() {
        let pill = response.rect.shrink2(egui::vec2(0.0, 5.0));
        ui.painter()
            .rect_filled(pill, 5.0, visuals.widgets.hovered.weak_bg_fill);
        ui.painter().text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            visuals.widgets.hovered.fg_stroke.color,
        );
    }
    ViewportTitle { response }
}

/// The open tab's rectangle. Its left edge IS the card's left edge (one
/// continuous frame), it covers the whole title button so the bar's copy of the
/// title is hidden underneath, and it extends right of the title by at most the
/// gap to the next title, so it never overlaps its neighbour.
fn tab_rect(
    card_left: f32,
    title: egui::Rect,
    bar_top: f32,
    card_top: f32,
    title_gap: f32,
    options: &TitleMenuOptions,
) -> egui::Rect {
    // The title button already carries the padding on both sides, so the tab ends where it does.
    let _ = title_gap;
    let right = title.right().max(card_left + options.min_tab_width);
    egui::Rect::from_min_max(
        egui::pos2(card_left, bar_top + options.tab_vertical_gap),
        egui::pos2(right, card_top),
    )
}

/// Render an in-window egui menu bar from a `MenuNode` tree's top-level
/// entries (each expected to be a `Submenu`, matching how both apps build
/// their trees today) and return the actions triggered this frame.
pub fn render_menu_bar<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    tree: &[MenuNode<A, Ctx>],
    ctx: &Ctx,
    host: &impl MenuHost,
) -> Vec<A> {
    let mut actions: Vec<A> = Vec::new();
    let rows = host.uses_menu_rows();

    egui::Panel::top("menu_bar").show(ui, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            for node in tree {
                if let MenuNode::Submenu {
                    label,
                    color,
                    children,
                } = node
                {
                    ui.menu_button(colorize(label, color), |ui| {
                        // The shared rows reserve a leading icon column, so every
                        // row's name starts in one place.
                        if rows {
                            with_menu_glyph_column(ui, true, |ui| {
                                for child in children {
                                    render_node(ui, ctx, host, child, &mut actions, rows);
                                }
                            });
                        } else {
                            for child in children {
                                render_node(ui, ctx, host, child, &mut actions, rows);
                            }
                        }
                    });
                }
            }
        });
    });

    actions
}

#[cfg(test)]
mod visibility_tests {
    use super::*;
    use egui::{Event, Modifiers, Pos2, Rect, Vec2, ViewportId};

    fn frame(
        ctx: &egui::Context,
        pointer: Option<Pos2>,
        alt_down: bool,
        mut draw: impl FnMut(&egui::Context),
    ) -> MenuBarVisibility {
        let mut input = egui::RawInput::default();
        let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        viewport.fullscreen = Some(true);
        viewport.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)));
        input.screen_rect = viewport.inner_rect;
        input.events.push(Event::ModifiersChanged(Modifiers {
            alt: alt_down,
            ..Default::default()
        }));
        if let Some(pos) = pointer {
            input.events.push(Event::PointerMoved(pos));
        } else {
            input.events.push(Event::PointerGone);
        }
        let mut visibility = MenuBarVisibility {
            visible: false,
            first_hidden_notice: false,
        };
        ctx.run_ui(input, |ui| {
            visibility = menu_bar_visibility(ui.ctx(), true);
            draw(ui.ctx());
        })
        .drop_without_applying_deltas();
        visibility
    }

    #[test]
    fn menu_bar_hides_once_reveals_and_hides_after_selection_until_leave() {
        let ctx = egui::Context::default();
        let first = frame(&ctx, Some(Pos2::new(100.0, 20.0)), false, |_| {});
        assert!(!first.visible);
        assert!(first.first_hidden_notice);

        let revealed = frame(&ctx, Some(Pos2::new(100.0, 1.0)), false, |_| {});
        assert!(revealed.visible);
        assert!(!revealed.first_hidden_notice);

        let used = frame(
            &ctx,
            Some(Pos2::new(100.0, 1.0)),
            false,
            note_menu_bar_item_used,
        );
        assert!(used.visible);
        let hidden = frame(&ctx, Some(Pos2::new(100.0, 20.0)), false, |_| {});
        assert!(!hidden.visible);

        let alt_revealed = frame(&ctx, Some(Pos2::new(100.0, 20.0)), true, |_| {});
        assert!(alt_revealed.visible);
    }

    #[test]
    fn menu_bar_is_always_visible_when_setting_is_off_or_view_is_not_fullscreen() {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .fullscreen = Some(false);
        let mut state = MenuBarVisibility {
            visible: false,
            first_hidden_notice: false,
        };
        ctx.run_ui(input, |ui| state = menu_bar_visibility(ui.ctx(), true))
            .drop_without_applying_deltas();
        assert_eq!(
            state,
            MenuBarVisibility {
                visible: true,
                first_hidden_notice: false,
            }
        );

        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .fullscreen = Some(true);
        ctx.run_ui(input, |ui| {
            assert!(menu_bar_visibility(ui.ctx(), false).visible)
        })
        .drop_without_applying_deltas();
    }
}

#[cfg(test)]
mod title_menu_tests {
    use super::*;

    /// The tab outline starts on the card's left edge at the card top, rises
    /// along the tab's left edge, runs across and down its right edge, and ends
    /// on the card top just past the tab (the inverse curve).
    #[test]
    fn the_tab_outline_runs_round_the_tab_and_onto_the_card_top() {
        let tab = egui::Rect::from_min_max(egui::pos2(100.0, 3.0), egui::pos2(160.0, 32.0));
        let points = tab_outline(tab, 32.0);
        assert_eq!(points[0], egui::pos2(100.0, 32.0));
        let top = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((top - 3.0).abs() < 1e-3, "reaches the tab top: {top}");
        let last = *points.last().unwrap();
        assert!(
            (last.y - 32.0).abs() < 1e-3,
            "ends on the card top: {last:?}"
        );
        assert!(last.x > 160.0, "and past the tab's right edge");
        assert!(
            points.iter().all(|p| p.x >= 100.0 - 1e-3),
            "never left of the card edge"
        );
    }

    /// The tab hides the bar's copy of the title and stays clear of the next one:
    /// flush with the card edge, covering the whole title button, never reaching
    /// into the gap before the next title.
    #[test]
    fn the_tab_covers_its_own_title_and_stops_before_the_next_one() {
        let title = egui::Rect::from_min_max(egui::pos2(100.0, 0.0), egui::pos2(140.0, 32.0));
        let options = TitleMenuOptions {
            tab_vertical_gap: 6.0,
            tab_horizontal_padding: 10.0,
            min_tab_width: 8.0,
        };
        // Items sit 8 px apart, so the next title starts at x = 148. The title button carries
        // the padding itself, so the tab ends exactly where the button does.
        let tab = tab_rect(100.0, title, 0.0, 32.0, 8.0, &options);
        assert_eq!(tab.left(), 100.0, "left edge on the card edge");
        assert_eq!(
            tab.right(),
            title.right(),
            "covers exactly the title button"
        );
        assert!(tab.right() < 148.0, "clear of the next title: {tab:?}");
        assert_eq!(tab.top(), 6.0);
        assert_eq!(tab.bottom(), 32.0);
        // No padding: exactly the title's width.
        let plain = tab_rect(100.0, title, 0.0, 32.0, 8.0, &TitleMenuOptions::default());
        assert_eq!(plain.right(), 140.0);
    }

    /// TASK-326: the title sits inside its tab with equal padding on the left and the right, and
    /// that padding is the option's value (the title button carries it, so the card edge, which
    /// is the button's left edge, is the tab's left edge).
    #[test]
    fn the_title_has_equal_padding_left_and_right_inside_its_tab() {
        let ctx = egui::Context::default();
        let bar = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 32.0));
        let mut measured = None;
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                ..Default::default()
            },
            |ui| {
                ui.horizontal(|ui| {
                    let (response, _) = title_menu_with_options(
                        ui,
                        "Modify",
                        bar,
                        egui::Color32::BLACK,
                        |ui| ui.label("row"),
                        TitleMenuOptions {
                            tab_vertical_gap: 6.0,
                            tab_horizontal_padding: 8.0,
                            min_tab_width: 8.0,
                        },
                    );
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let text = ui
                        .painter()
                        .layout_no_wrap("Modify".to_owned(), font, egui::Color32::WHITE)
                        .size()
                        .x;
                    measured = Some((response.rect.width(), text));
                });
            },
        )
        .drop_without_applying_deltas();
        let (button, text) = measured.expect("the title was drawn");
        let padding = (button - text) / 2.0;
        assert!(
            (padding - 8.0).abs() < 0.6,
            "padding left = right = 8 (button {button}, text {text}, each side {padding})"
        );
    }

    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), button(true), button(false)]
    }

    /// The open menu's title is the same text in the same place twice over (the
    /// bar's own and the tab's, one covering the other), never two offset copies
    /// ("FFile").
    #[test]
    fn the_open_title_is_drawn_in_one_place() {
        fn texts(shape: &egui::Shape, label: &str, out: &mut Vec<egui::Pos2>) {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    out.push(t.pos + t.galley.size() * 0.5)
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, label, out)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let bar = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 32.0));
        let options = TitleMenuOptions {
            tab_vertical_gap: 6.0,
            tab_horizontal_padding: 10.0,
            min_tab_width: 8.0,
        };
        let mut found = Vec::new();
        let frames = [
            (1.0, vec![]),
            (2.0, click(egui::pos2(14.0, 16.0))),
            (3.0, vec![]),
            (4.0, vec![]),
        ];
        for (t, events) in frames {
            let output = crate::layout_output(ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 300.0),
                    )),
                    time: Some(t),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        title_menu_with_options(
                            ui,
                            "File",
                            bar,
                            egui::Color32::BLACK,
                            |ui| ui.label("Open"),
                            options,
                        );
                        ui.label("Edit");
                    });
                },
            ));
            found.clear();
            for clipped in &output.shapes {
                texts(&clipped.shape, "File", &mut found);
            }
        }
        assert!(found.len() >= 2, "bar copy and tab copy: {found:?}");
        let (first, rest) = found.split_first().unwrap();
        for other in rest {
            assert!(
                (other.x - first.x).abs() < 0.6 && (other.y - first.y).abs() < 0.6,
                "two offset copies of the title: {found:?}"
            );
        }
    }

    /// The open card starts at the bottom of the bar, not below a gap.
    #[test]
    fn the_open_card_starts_at_the_bottom_of_the_bar() {
        let ctx = egui::Context::default();
        let bar = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 32.0));
        let mut card_top = None;
        let frames = [
            (1.0, vec![]),
            (2.0, click(egui::pos2(14.0, 16.0))),
            (3.0, vec![]),
            (4.0, vec![]),
        ];
        for (t, events) in frames {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 300.0),
                    )),
                    time: Some(t),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        let (_, inner) = title_menu(ui, "File", bar, egui::Color32::BLACK, |ui| {
                            ui.label("Open")
                        });
                        if let Some(inner) = inner {
                            card_top = Some(inner.response.rect.top());
                        }
                    });
                },
            )
            .drop_without_applying_deltas();
        }
        let top = card_top.expect("the menu opened");
        assert!(
            (top - bar.bottom()).abs() < 1.5,
            "card top {top} vs bar bottom {}",
            bar.bottom()
        );
    }
}

#[cfg(test)]
mod menu_rows_tests {
    use super::*;
    use std::cell::RefCell;

    /// A host that opts in to the shared rows and records the submenu icons it paints.
    struct Host {
        rows: bool,
        icons: RefCell<Vec<String>>,
    }

    impl MenuHost for Host {
        fn shortcut_label(&self, _command: Option<&str>, literal: Option<&str>) -> String {
            literal.unwrap_or("").to_owned()
        }

        fn item_button(
            &self,
            ui: &mut egui::Ui,
            enabled: bool,
            _icon: Option<&str>,
            label: &str,
            _shortcut: &str,
        ) -> egui::Response {
            ui.add_enabled(enabled, egui::Button::new(label))
        }

        fn uses_menu_rows(&self) -> bool {
            self.rows
        }

        fn paint_submenu_icon(
            &self,
            label: &str,
            painter: &egui::Painter,
            cell: egui::Rect,
            color: egui::Color32,
        ) {
            self.icons.borrow_mut().push(label.to_owned());
            painter.circle_filled(cell.center(), 2.0, color);
        }
    }

    fn tree() -> Vec<MenuNode<u8, bool>> {
        vec![MenuNode::Submenu {
            label: "File",
            color: MenuColor::Default,
            children: vec![
                MenuNode::item("snap", "Snap", 1).checked(|on: &bool| *on),
                MenuNode::item("join", "Join", 2),
                MenuNode::Submenu {
                    label: "Tools",
                    color: MenuColor::Default,
                    children: vec![MenuNode::item("nested", "Nested", 3)],
                },
            ],
        }]
    }

    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), button(true), button(false)]
    }

    fn frame(
        ctx: &egui::Context,
        time: f64,
        events: Vec<egui::Event>,
        tree: &[MenuNode<u8, bool>],
        host: &Host,
    ) -> egui::FullOutput {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 300.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        crate::layout_output(ctx.run_ui(raw, |ui| {
            let _ = render_menu_bar(ui, tree, &true, host);
        }))
    }

    /// Opens the File menu and returns the frame where it is drawn.
    fn open_file(host: &Host) -> egui::FullOutput {
        let tree = tree();
        let ctx = egui::Context::default();
        let closed = frame(&ctx, 1.0, vec![], &tree, host);
        let file = text_rect(&closed, "File").center();
        frame(&ctx, 2.0, click(file), &tree, host);
        frame(&ctx, 3.0, vec![], &tree, host);
        frame(&ctx, 4.0, vec![], &tree, host)
    }

    fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => out.push((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    fn text_rect(output: &egui::FullOutput, needle: &str) -> egui::Rect {
        texts(output)
            .into_iter()
            .find_map(|(text, rect)| (text == needle).then_some(rect))
            .unwrap_or_else(|| panic!("the text {needle:?} is painted"))
    }

    #[test]
    fn the_rows_option_lines_a_checked_row_up_with_a_plain_row() {
        let host = Host {
            rows: true,
            icons: RefCell::new(Vec::new()),
        };
        let open = open_file(&host);
        assert_eq!(
            text_rect(&open, "Snap").left(),
            text_rect(&open, "Join").left(),
            "a checked row and a plain row start their names in one column"
        );
    }

    #[test]
    fn the_rows_option_gives_a_submenu_its_icon() {
        let host = Host {
            rows: true,
            icons: RefCell::new(Vec::new()),
        };
        open_file(&host);
        assert!(
            host.icons.borrow().iter().any(|label| label == "Tools"),
            "the Tools submenu asked its host for an icon"
        );
    }

    #[test]
    fn without_the_rows_option_the_menu_bar_is_unchanged() {
        let host = Host {
            rows: false,
            icons: RefCell::new(Vec::new()),
        };
        open_file(&host);
        assert!(host.icons.borrow().is_empty(), "no icon is painted by default");
    }
}
