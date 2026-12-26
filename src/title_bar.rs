//! The window's top row: an optional app icon, the host's menu titles, a drag
//! region that holds the document title, an optional secondary line, two
//! switches (menu auto-hide and a help level), an optional Help button, and
//! flat minimize, maximize, and close buttons. Ported from SDB's title bar
//! (Windows and Linux; macOS keeps its native title bar and menu).
//!
//! The host turns off its own window decorations and draws this row as the
//! whole top chrome. The row keeps the menus, the switches and the window
//! buttons clear of the title, and the title is never painted under them.
//!
//! Height for window resize zones: the row is exactly `style.height` tall when
//! it is shown. When auto-hide has collapsed it, the host should keep using the
//! same height for its top-edge resize zones (see [`row_height`]).

use crate::glyphs;
use crate::off_on_switch::{
    PositionGlyph, PositionLook, PositionStop as Stop, position_switch_scale, position_switch_size,
    position_switch_styled, position_switch_styled_with_unavailable,
};
use crate::tooltips::ResponseTooltipExt;

/// How close to the top edge the pointer reveals a hidden row.
const REVEAL_EDGE: f32 = 4.0;
/// The narrowest strip the secondary line will use. Below this it has room
/// only for an ellipsis, so it is left out rather than painted as a ghost.
const SECONDARY_MIN_STRIP: f32 = 40.0;
/// The gap before each switch group, in switch-scale units (SDB's 28 pt).
const SWITCH_GAP: f32 = 28.0;
/// The side of the close X, minimize line and maximize box.
const GLYPH_SIDE: f32 = 10.0;
/// The gap between the title and the right-hand strip, and after the menus.
const TITLE_GAP: f32 = 8.0;

/// Looks and sizes of the title row. [`Default`] is SDB's title bar today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarStyle {
    /// The row's height. Window resize zones should read this (see the module
    /// note).
    pub height: f32,
    /// The square side of the app icon.
    pub icon_size: f32,
    /// Space before the icon (0 when the app has none).
    pub icon_gap_before: f32,
    /// Space between the icon (or the row's start) and the menu titles.
    pub icon_gap_after: f32,
    /// The width of each window button (minimize, maximize, close).
    pub button_width: f32,
    /// Points added to the Button text style inside the menu area. 0 by
    /// default; a host with larger menu text sets it, and the switches keep
    /// their own size.
    pub menu_text_bump: f32,
    /// The row's fill. `None` uses the panel fill.
    pub background: Option<egui::Color32>,
}

impl Default for TitleBarStyle {
    fn default() -> Self {
        Self {
            height: 32.0,
            icon_size: 18.0,
            icon_gap_before: 0.0,
            icon_gap_after: 6.0,
            button_width: 44.0,
            menu_text_bump: 0.0,
            background: None,
        }
    }
}

/// The two switches at the right of the row, left of the window buttons.
#[derive(Clone, Copy, Debug)]
pub struct TitleSwitches<'a> {
    /// Whether the menu bar is hidden until the pointer reaches the top edge.
    pub menu_hidden: bool,
    /// `false` draws the menu switch dimmed; it cannot be changed.
    pub menu_hidden_enabled: bool,
    /// The help level: 0 Off, 1 Brief, 2 Guided.
    pub help_level: usize,
    /// `false` draws the help switch dimmed; it cannot be changed.
    pub help_enabled: bool,
    /// The hover hint on a dimmed switch, for example why it is off.
    pub disabled_hint: &'a str,
    /// The highlight for the help switch's tier fills. `None` uses the
    /// visuals' selection colour.
    pub help_highlight: Option<egui::Color32>,
}

/// One title row to paint.
#[derive(Clone, Copy)]
pub struct TitleBar<'a> {
    /// Keeps this row's egui ids apart from another row in the same app.
    pub id_salt: &'a str,
    /// The row's sizes and fill.
    pub style: TitleBarStyle,
    /// The app icon, if the app has one.
    pub icon: Option<&'a egui::TextureHandle>,
    /// The document title, already joined by the host (for example
    /// "Drawing 1 > Workspace 1"). Empty for none.
    pub title: &'a str,
    /// Adds a `*` right after the title when the document has unsaved changes.
    pub unsaved: bool,
    /// A small secondary line at the right of the drag region (a build
    /// string, for example). Empty for none.
    pub secondary: &'a str,
    /// Hides the whole row until the pointer reaches the top edge, Alt is held,
    /// or a menu is open.
    pub auto_hide: bool,
    /// The two switches, or `None` to leave them out.
    pub switches: Option<TitleSwitches<'a>>,
}

/// What the user chose on the row this frame. The host applies the change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TitleBarResponse {
    /// `Some(true)` when the user chose "menu bar hidden", `Some(false)` when
    /// they chose "shown".
    pub menu_hidden_chosen: Option<bool>,
    /// The help level the user chose (0 Off, 1 Brief, 2 Guided).
    pub help_chosen: Option<usize>,
    /// The row's rectangle, or `None` when auto-hide has collapsed it.
    pub row: Option<egui::Rect>,
}

/// What the user chose on a row drawn with [`title_bar_with_help`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TitleBarResponseWithHelp {
    /// The usual row and switch responses.
    pub title_bar: TitleBarResponse,
    /// The Help button was activated this frame. The host decides what to open.
    pub help_clicked: bool,
}

/// Where the document title sits in the free strip between the menus and the
/// switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleAlign {
    /// Centred on the window when the strip allows it, else at the strip's
    /// left edge (SDB's look, and what [`title_bar`] uses).
    Center,
    /// At the strip's left edge, right after the menus, with the same small
    /// gap the menus keep to the title.
    AfterMenus,
}

/// The height the row uses when shown: the style's height. Host code that
/// sizes resize zones can call this instead of keeping its own constant.
pub fn row_height(style: &TitleBarStyle) -> f32 {
    style.height
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Minimize,
    Maximize,
    Close,
    Help,
}

const MENU_STOPS: [Stop; 2] = [
    Stop {
        title: "Menu bar: shown",
        detail: "The menu stays visible",
    },
    Stop {
        title: "Menu bar: hidden",
        detail: "Point at the top edge or hold Alt to show it",
    },
];
const HELP_STOPS: [Stop; 3] = [
    Stop {
        title: "Help: Off",
        detail: "No hover hints",
    },
    Stop {
        title: "Help: Brief",
        detail: "Show brief tooltips",
    },
    Stop {
        title: "Help: Guided",
        detail: "Tooltips, Show me links and guide cards",
    },
];

/// Where the title goes in the free strip, if it is shown at all: `None` when
/// fewer than `min_letters` points fit. A title that fits is centred on the
/// window when the strip allows it, else it starts at the strip's left edge; a
/// title that does not fit starts at the strip's left and is cut to it.
fn identity_span(
    strip: egui::Rangef,
    row: egui::Rangef,
    natural: f32,
    min_letters: f32,
) -> Option<(f32, f32)> {
    let room = strip.span();
    if room < min_letters.max(1.0) {
        return None;
    }
    let width = natural.min(room);
    let left = if natural <= room {
        (row.center() - width * 0.5).clamp(strip.min, strip.max - width)
    } else {
        strip.min
    };
    Some((left, width))
}

/// Where a title goes when it starts at the strip's left edge: the same
/// rules as [`identity_span`] for the width, without the centring.
fn leading_span(strip: egui::Rangef, natural: f32, min_letters: f32) -> Option<(f32, f32)> {
    let room = strip.span();
    if room < min_letters.max(1.0) {
        return None;
    }
    Some((strip.min, natural.min(room)))
}

/// Whether the whole row is drawn when auto-hide is on: the pointer at the top
/// edge or Alt reveals it, an open menu keeps it, and once revealed it stays
/// while the pointer is on the row.
fn menus_shown(
    auto_hide: bool,
    was_shown: bool,
    pointer: Option<egui::Pos2>,
    row: egui::Rect,
    alt: bool,
    popup_open: bool,
) -> bool {
    if !auto_hide || alt || popup_open {
        return true;
    }
    pointer.is_some_and(|p| p.y <= row.top() + REVEAL_EDGE || (was_shown && row.contains(p)))
}

/// Paints the title row. `menus` paints the host's menu titles inside the
/// row's left part and returns the right end of the last menu title; the row
/// keeps the title, the switches and the window buttons clear of it.
/// The title is centred (see [`TitleAlign::Center`]).
pub fn title_bar(
    ui: &mut egui::Ui,
    bar: TitleBar<'_>,
    menus: impl FnOnce(&mut egui::Ui, egui::Rect) -> f32,
) -> TitleBarResponse {
    title_bar_aligned(ui, bar, TitleAlign::Center, menus)
}

/// [`title_bar`] with the title's place chosen by `align`. Everything else is
/// the same: the menus, the truncation, the unsaved star and the secondary
/// line keep their rules.
pub fn title_bar_aligned(
    ui: &mut egui::Ui,
    bar: TitleBar<'_>,
    align: TitleAlign,
    menus: impl FnOnce(&mut egui::Ui, egui::Rect) -> f32,
) -> TitleBarResponse {
    draw_title_bar(ui, bar, align, false, menus).title_bar
}

/// Draws an aligned title bar with a Help button immediately left of Minimize.
/// The host opens Help on a click and handles the F1 shortcut if it offers one.
pub fn title_bar_with_help(
    ui: &mut egui::Ui,
    bar: TitleBar<'_>,
    align: TitleAlign,
    menus: impl FnOnce(&mut egui::Ui, egui::Rect) -> f32,
) -> TitleBarResponseWithHelp {
    draw_title_bar(ui, bar, align, true, menus)
}

fn draw_title_bar(
    ui: &mut egui::Ui,
    bar: TitleBar<'_>,
    align: TitleAlign,
    show_help: bool,
    menus: impl FnOnce(&mut egui::Ui, egui::Rect) -> f32,
) -> TitleBarResponseWithHelp {
    let style = bar.style;
    let height = style.height;
    let base = ui.scope_id().with(("spatial_ui_kit_title_bar", bar.id_salt));
    let mut out = TitleBarResponseWithHelp::default();

    // The frame's inner margin is SDB's 4 points on each side, none vertical.
    let mut frame =
        egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(4, 0));
    if let Some(background) = style.background {
        frame = frame.fill(background);
    }

    // Decide before the panel is laid out: when auto-hide is on, the whole row
    // collapses toward the top edge. The rect here is where the expanded row
    // will sit, so "the pointer left the row" means the same thing whether the
    // row is fully shown or sliding away.
    let edge_rect =
        egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), height));
    let shown_id = base.with("menus_shown");
    let was_shown = ui.data(|d| d.get_temp(shown_id)).unwrap_or(false);
    let (pointer, alt) = ui.input(|i| (i.pointer.hover_pos(), i.modifiers.alt));
    let mut shown = menus_shown(
        bar.auto_hide,
        was_shown,
        pointer,
        edge_rect,
        alt,
        egui::Popup::is_any_open(ui.ctx()),
    );
    ui.data_mut(|d| d.insert_temp(shown_id, shown));

    // egui's own collapsible panel supplies the slide and keeps the ids
    // stable; it reserves only the visible part of the row.
    let _ = egui::Panel::top(base)
        .frame(frame)
        .show_collapsible(ui, &mut shown, |ui| {
            ui.set_min_height(height);
            // The row is exactly `height` tall. Each placed item would add a
            // vertical gap, so the row takes none; the menus keep their own.
            let menu_gap_y = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = 0.0;

            // The row's bounds are known up front. The menus, the drag zone and
            // the buttons are placed at absolute rects, because the menu bar
            // stretches to the full width and would starve what follows.
            let row = egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(ui.available_width(), height),
            );
            out.title_bar.row = Some(row);
            let switch_width = if bar.switches.is_some() {
                switches_width(ui)
            } else {
                0.0
            };
            // Keep all four hit targets in the row when the title and menus
            // have run out of space.
            let (button_width, buttons_width) = if show_help {
                let width = style.button_width.min(row.width() / 4.0);
                (width, width * 4.0)
            } else {
                (style.button_width, style.button_width * 3.0)
            };
            let button_area = buttons_width + switch_width;
            let drag_rect = egui::Rect::from_min_size(
                row.min,
                egui::vec2((row.width() - button_area).max(0.0), height),
            );

            // Added first, so the menus and buttons added later take the
            // clicks on their own rects; only the empty space falls through.
            let drag = ui.interact(drag_rect, base.with("drag"), egui::Sense::click_and_drag());
            if drag.drag_started() {
                // Routes through the OS move loop, so Aero Snap still works.
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                toggle_maximized(ui.ctx());
            }

            let mut titles_right = drag_rect.left();
            let mut menus_left = row.left();
            ui.horizontal_centered(|ui| {
                if show_help {
                    ui.set_clip_rect(ui.clip_rect().intersect(drag_rect));
                }
                if let Some(icon) = bar.icon {
                    ui.add_space(style.icon_gap_before);
                    let side = egui::vec2(style.icon_size, style.icon_size);
                    ui.add(egui::Image::new((icon.id(), side)).fit_to_exact_size(side));
                    ui.add_space(style.icon_gap_after);
                }
                menus_left = ui.cursor().left();
                titles_right = ui
                    .scope(|ui| {
                        ui.spacing_mut().item_spacing.y = menu_gap_y;
                        if style.menu_text_bump != 0.0 {
                            if let Some(font) =
                                ui.style_mut().text_styles.get_mut(&egui::TextStyle::Button)
                            {
                                font.size += style.menu_text_bump;
                            }
                        }
                        menus(ui, row)
                    })
                    .inner;
            });
            let menu_rect = egui::Rect::from_min_max(
                egui::pos2(menus_left, row.top()),
                egui::pos2(titles_right.max(menus_left), row.bottom()),
            );
            crate::tooltips::mark_anchor(ui.ctx(), "menu.bar", menu_rect);

            // The document title sits in the free strip: from just after the
            // menus to just before the switches, and never over them.
            let star_text = || egui::RichText::new("*").text_style(egui::TextStyle::Button);
            let title_gap = if show_help {
                TITLE_GAP.max(galley_width(ui, star_text()) + 2.0)
            } else {
                TITLE_GAP
            };
            let labels_right = drag_rect.right() - title_gap;
            let titles_left = (titles_right + 2.0).min(labels_right);
            let title = bar.title;
            let natural = if title.is_empty() {
                0.0
            } else {
                galley_width(ui, heading_text(title))
            };
            // Fewer than about eight letters fit: the title is left out
            // rather than shown as a lone ellipsis.
            let head: String = title.chars().take(8).collect();
            let eight_letters = galley_width(ui, heading_text(&head));
            let strip = egui::Rangef::new(titles_left, labels_right);
            let span = match align {
                TitleAlign::Center => {
                    let centered = identity_span(strip, row.x_range(), natural, eight_letters);
                    let clearance = title_menu_clearance(ui.ctx());
                    match centered {
                        // Too close to the menus or the switches: center it in the
                        // room that is left once the clearance is kept on both sides.
                        Some((left, width))
                            if clearance > 0.0
                                && (left - titles_right < clearance
                                    || drag_rect.right() - (left + width) < clearance) =>
                        {
                            let free = egui::Rangef::new(
                                (titles_right + clearance).max(titles_left),
                                (drag_rect.right() - clearance).min(labels_right),
                            );
                            identity_span(free, free, natural, eight_letters)
                        }
                        other => other,
                    }
                }
                TitleAlign::AfterMenus => leading_span(strip, natural, eight_letters),
            };
            let identity_right = if let Some((left, width)) = span {
                let title_rect = egui::Rect::from_min_size(
                    egui::pos2(left, drag_rect.top()),
                    egui::vec2(width, height),
                );
                let wrap = if width >= natural - 0.5 {
                    egui::TextWrapMode::Extend
                } else {
                    egui::TextWrapMode::Truncate
                };
                ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let label = ui.add(egui::Label::new(heading_text(title)).wrap_mode(wrap));
                        // The whole title, even when only part of it shows.
                        label.hover_hint(title.to_owned());
                    });
                });

                // The unsaved star goes after the title's own width, which is
                // measured without it, so the title never moves. The star is
                // never cut.
                if bar.unsaved {
                    let star_left = left + natural.min(width);
                    let star_width = galley_width(ui, star_text());
                    let star_rect = egui::Rect::from_min_size(
                        egui::pos2(star_left, drag_rect.top()),
                        egui::vec2(star_width, height),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(star_rect), |ui| {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(star_text()).wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    });
                }
                left + width
            } else {
                titles_left
            };

            // The secondary line takes the strip after the title, up to the
            // switches, right-aligned. It is left out when it has no room.
            if !bar.secondary.is_empty() {
                let secondary_left = (identity_right + TITLE_GAP).max(titles_left);
                if labels_right - secondary_left >= SECONDARY_MIN_STRIP {
                    let secondary_rect = egui::Rect::from_min_max(
                        egui::pos2(secondary_left, drag_rect.top()),
                        egui::pos2(labels_right, drag_rect.bottom()),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(secondary_rect), |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(bar.secondary).small().weak())
                                    .truncate(),
                            );
                        });
                    });
                }
            }

            if let Some(sw) = bar.switches {
                switches(ui, base, row, buttons_width, sw, &mut out.title_bar);
            }

            // Added last, so the window buttons always take their own clicks.
            let mut next_right = row.right();
            for kind in [
                ButtonKind::Close,
                ButtonKind::Maximize,
                ButtonKind::Minimize,
            ]
            .into_iter()
            .chain(show_help.then_some(ButtonKind::Help))
            {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(next_right - button_width, row.top()),
                    egui::vec2(button_width, height),
                );
                next_right -= button_width;
                out.help_clicked |= window_button(ui, base, rect, kind);
            }
        });
    out
}

/// The title's look: the heading text of the menu's size, in strong ink.
fn heading_text(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .strong()
        .text_style(egui::TextStyle::Button)
}

/// The width a text lays out to on one line, at the Button size.
fn galley_width(ui: &egui::Ui, text: egui::RichText) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        )
        .size()
        .x
}

/// The width the two switches and the gaps before them take at this UI's
/// text size.
fn switches_width(ui: &egui::Ui) -> f32 {
    let scale = position_switch_scale(ui);
    if help_switch_hidden(ui.ctx()) {
        // Only the menu switch, with the one gap before it.
        return (SWITCH_GAP * scale) + position_switch_size(ui, MENU_STOPS.len()).x;
    }
    2.0 * (SWITCH_GAP * scale) + position_switch_size(ui, 2).x + position_switch_size(ui, 3).x
}

/// The menu auto-hide and help switches, just left of the window buttons.
fn switches(
    ui: &mut egui::Ui,
    base: egui::Id,
    row: egui::Rect,
    buttons_width: f32,
    sw: TitleSwitches<'_>,
    out: &mut TitleBarResponse,
) {
    let gap = SWITCH_GAP * position_switch_scale(ui);
    let menu_size = position_switch_size(ui, MENU_STOPS.len());
    let help_size = position_switch_size(ui, HELP_STOPS.len());
    let help_hidden = help_switch_hidden(ui.ctx());
    // With the help switch hidden, the menu switch ends where the help switch
    // ended, next to the window buttons.
    let menu_left = if help_hidden {
        row.right() - buttons_width - menu_size.x
    } else {
        row.right() - buttons_width - switches_width(ui) + gap
    };
    let menu_pill = egui::Rect::from_min_size(
        egui::pos2(menu_left, row.center().y - menu_size.y / 2.0),
        menu_size,
    );
    let left = menu_pill.right() + gap;
    let help_pill = egui::Rect::from_min_size(
        egui::pos2(left, row.center().y - help_size.y / 2.0),
        help_size,
    );

    let menu_id = base.with("menu_hidden");
    if let Some(chosen) = stop_switch(
        ui,
        menu_pill,
        menu_id,
        usize::from(sw.menu_hidden),
        &MENU_STOPS,
        PositionGlyph::Lines,
        &PositionLook::default(),
        sw.menu_hidden_enabled,
        sw.disabled_hint,
        &[],
        "",
    ) {
        out.menu_hidden_chosen = Some(chosen == 1);
    }

    if help_hidden {
        return;
    }
    crate::tooltips::mark_anchor(ui.ctx(), "titlebar.help", help_pill);
    // Tier fills: the highlight mixed into the track at 0, 32 and 62 percent for
    // Off, Brief and Guided, with darker stop dots on the light theme. Both
    // ends are theme colours, so nothing here is a literal.
    let theme = crate::interface_tokens::theme_colors(ui);
    let track = theme.map_or(ui.visuals().widgets.inactive.bg_fill, |c| {
        c.switch_off_track
    });
    let highlight = sw.help_highlight.unwrap_or(ui.visuals().selection.bg_fill);
    let fills: [egui::Color32; 3] = [0.0, 0.32, 0.62].map(|t| track.lerp_to_gamma(highlight, t));
    let stop_dot = (!ui.visuals().dark_mode).then(|| match theme {
        Some(c) => c.switch_off_edge.lerp_to_gamma(c.text_strong, 0.45),
        None => ui
            .visuals()
            .weak_text_color()
            .lerp_to_gamma(ui.visuals().strong_text_color(), 0.45),
    });
    let look = PositionLook {
        fills: Some(&fills),
        stop_dot,
    };
    let guided_hint_text = guided_hint(ui.ctx());
    let guided_out = [false, false, guided_hint_text.is_some()];
    let guided_text = guided_hint_text.unwrap_or_default();
    if let Some(chosen) = stop_switch(
        ui,
        help_pill,
        base.with("help_level"),
        sw.help_level,
        &HELP_STOPS,
        PositionGlyph::Text("?"),
        &look,
        sw.help_enabled,
        sw.disabled_hint,
        &guided_out,
        &guided_text,
    ) {
        out.help_chosen = Some(chosen);
    }
}

/// One stop switch. A disabled one is drawn dimmed and takes no click; its
/// hover hint still names it. `unavailable` marks single stops out of reach
/// (see [`set_guided_help_unavailable`]). Returns the newly chosen stop, if any.
#[allow(clippy::too_many_arguments)]
fn stop_switch(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    current: usize,
    stops: &[Stop],
    glyph: PositionGlyph,
    look: &PositionLook<'_>,
    enabled: bool,
    disabled_hint: &str,
    unavailable: &[bool],
    unavailable_hint: &str,
) -> Option<usize> {
    if enabled {
        return position_switch_styled_with_unavailable(
            ui,
            rect,
            id,
            current,
            stops,
            glyph,
            look,
            unavailable,
            unavailable_hint,
        );
    }
    ui.scope(|ui| {
        ui.disable();
        let _ = position_switch_styled(ui, rect, id, current, stops, glyph, look);
    });
    // This response is made outside the disabled scope, so it is enabled and
    // needs a plain hover hint to show the reason.
    ui.interact(rect, id.with("disabled_hint"), egui::Sense::hover())
        .hover_hint(disabled_hint);
    None
}

/// The memory key for the hint that marks the Guided help stop out of reach.
fn guided_hint_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.title_bar.guided_help_hint")
}

/// Marks the Guided stop of the help switch as out of reach, or makes it
/// available again. While marked, the stop is drawn dimmed, choosing it (click,
/// drag or keys) reports nothing and the switch stays where it was, and hovering
/// it shows `hint`. `None` makes it available, which is the default. Off and
/// Brief are not affected.
pub fn set_guided_help_unavailable(ctx: &egui::Context, hint: Option<&str>) {
    ctx.memory_mut(|m| match hint {
        Some(text) => {
            m.data.insert_temp(guided_hint_id(), text.to_owned());
        }
        None => {
            m.data.remove::<String>(guided_hint_id());
        }
    });
}

fn help_switch_hidden_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.title_bar.help_switch_hidden")
}

/// Hides the help switch, so an app can show the Menu switch alone. The menu
/// switch then sits where the help switch ended, next to the window buttons,
/// and the title and menus use the room the help switch took. Nothing is
/// reported for the help level while it is hidden. `false` (the default)
/// shows both switches again.
pub fn set_help_switch_hidden(ctx: &egui::Context, hidden: bool) {
    ctx.memory_mut(|m| {
        if hidden {
            m.data.insert_temp(help_switch_hidden_id(), true);
        } else {
            m.data.remove::<bool>(help_switch_hidden_id());
        }
    });
}

/// Whether the help switch is hidden (see [`set_help_switch_hidden`]).
fn help_switch_hidden(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.data.get_temp::<bool>(help_switch_hidden_id()).unwrap_or(false))
}

fn title_menu_clearance_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.title_bar.title_menu_clearance")
}

/// Keeps a centered title at least `points` away from the menus and from the
/// switches. When the centered title would sit closer, it moves to the middle
/// of the room left between them, and is cut to fit when that room is short.
/// `0.0` (the default) keeps the title centered wherever the strip allows.
pub fn set_title_menu_clearance(ctx: &egui::Context, points: f32) {
    let points = if points.is_finite() { points.max(0.0) } else { 0.0 };
    ctx.memory_mut(|m| {
        if points > 0.0 {
            m.data.insert_temp(title_menu_clearance_id(), points);
        } else {
            m.data.remove::<f32>(title_menu_clearance_id());
        }
    });
}

/// The clearance set by [`set_title_menu_clearance`], or `0.0`.
fn title_menu_clearance(ctx: &egui::Context) -> f32 {
    ctx.memory(|m| m.data.get_temp::<f32>(title_menu_clearance_id()))
        .unwrap_or(0.0)
}

/// The hint while the Guided stop is out of reach, else `None`.
fn guided_hint(ctx: &egui::Context) -> Option<String> {
    ctx.memory(|m| m.data.get_temp::<String>(guided_hint_id()))
}

fn toggle_maximized(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
}

fn window_button(ui: &mut egui::Ui, base: egui::Id, rect: egui::Rect, kind: ButtonKind) -> bool {
    let response = ui.interact(
        rect,
        base.with(("window_button", kind as u8)),
        egui::Sense::click(),
    );
    // Close turns red on hover, as on native Windows 11. The other buttons
    // use the theme's own hover fill.
    if response.hovered() {
        let hover_background = if kind == ButtonKind::Close {
            crate::interface_tokens::interface_colors(ui.ctx()).close_hover
        } else {
            ui.visuals().widgets.hovered.weak_bg_fill
        };
        ui.painter().rect_filled(rect, 0, hover_background);
    }
    let stroke_color = if response.hovered() && kind == ButtonKind::Close {
        crate::interface_tokens::interface_colors(ui.ctx()).text_strong
    } else if response.hovered() && kind == ButtonKind::Help {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let stroke = egui::Stroke::new(
        glyphs::stroke::px(ui.painter(), glyphs::stroke::THIN),
        stroke_color,
    );
    // A centred square glyph, not a shrink of the button's rect: the button
    // is wider than it is tall.
    let icon = egui::Rect::from_center_size(rect.center(), egui::vec2(GLYPH_SIDE, GLYPH_SIDE));
    match kind {
        ButtonKind::Minimize => {
            let y = icon.bottom();
            ui.painter().line_segment(
                [egui::pos2(icon.left(), y), egui::pos2(icon.right(), y)],
                stroke,
            );
        }
        ButtonKind::Maximize => {
            ui.painter()
                .rect_stroke(icon, 0, stroke, egui::StrokeKind::Inside);
        }
        // The X sits on the middle 60% of the glyph box, as in the app it was ported from.
        ButtonKind::Close => glyphs::close_x(ui.painter(), icon.shrink(GLYPH_SIDE * 0.2), stroke_color),
        ButtonKind::Help => {
            // Match the ring and lowercase i in SpatialHatchKit's Hatch Angles.
            let scale = rect.width().min(rect.height()).clamp(0.0, 16.0) / 16.0;
            if scale > 0.0 {
                let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                painter.circle_stroke(rect.center(), 7.5 * scale, stroke);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "i",
                    egui::FontId::proportional(12.0 * scale),
                    stroke_color,
                );
            }
        }
    }
    let response = if kind == ButtonKind::Help {
        response.hover_hint("Help (F1)")
    } else {
        response
    };
    if !response.clicked() {
        return false;
    }
    match kind {
        ButtonKind::Minimize => ui
            .ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
        ButtonKind::Maximize => toggle_maximized(ui.ctx()),
        ButtonKind::Close => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
        ButtonKind::Help => return true,
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, RawInput, Rect, Shape, vec2};

    const MENUS: [&str; 9] = [
        "File", "Edit", "Create", "Annotate", "Modify", "Manage", "View", "Navigate", "Help",
    ];

    /// The host's menu titles: plain labels, so the tests can read their rects.
    fn menu_titles(ui: &mut egui::Ui, row: Rect) -> f32 {
        let mut right = row.left();
        for title in MENUS {
            right = ui.add(egui::Label::new(title)).rect.right();
        }
        right
    }

    #[derive(Clone)]
    struct Setup {
        title: String,
        unsaved: bool,
        style: TitleBarStyle,
        switches: bool,
        menu_enabled: bool,
        help_enabled: bool,
        auto_hide: bool,
        secondary: String,
    }

    impl Setup {
        fn new(title: &str) -> Self {
            Self {
                title: title.to_owned(),
                unsaved: false,
                secondary: String::new(),
                style: TitleBarStyle::default(),
                switches: true,
                menu_enabled: true,
                help_enabled: true,
                auto_hide: false,
            }
        }
    }

    fn bar_for(setup: &Setup) -> TitleBar<'_> {
        TitleBar {
            id_salt: "test",
            style: setup.style,
            icon: None,
            title: &setup.title,
            unsaved: setup.unsaved,
            secondary: &setup.secondary,
            auto_hide: setup.auto_hide,
            switches: setup.switches.then_some(TitleSwitches {
                menu_hidden: false,
                menu_hidden_enabled: setup.menu_enabled,
                help_level: 1,
                help_enabled: setup.help_enabled,
                disabled_hint: "Turned off for this test",
                help_highlight: None,
            }),
        }
    }

    fn frame(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        events: Vec<Event>,
    ) -> (egui::FullOutput, TitleBarResponse) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 300.0));
        let mut response = TitleBarResponse::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                response = title_bar(ui, bar_for(setup), menu_titles);
            },
        );
        (crate::layout_output(output), response)
    }

    /// Two settling frames, then the one that is measured.
    fn settled(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
    ) -> (egui::FullOutput, TitleBarResponse) {
        let _ = frame(ctx, setup, width, Vec::new());
        frame(ctx, setup, width, Vec::new())
    }

    /// Every text the frame paints, with its rectangle.
    fn texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
        fn walk(shape: &Shape, found: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Vec(list) => list.iter().for_each(|s| walk(s, found)),
                Shape::Text(text) => found.push((
                    text.galley.text().to_owned(),
                    Rect::from_min_size(text.pos, text.galley.size()),
                )),
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut found);
        }
        found
    }

    fn find(texts: &[(String, Rect)], text: &str) -> Option<Rect> {
        texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
    }

    /// One press and release at `pos`, with the pointer moved there first.
    fn click_at(ctx: &egui::Context, setup: &Setup, width: f32, pos: Pos2) -> TitleBarResponse {
        let press = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        };
        let release = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        };
        let _ = frame(ctx, setup, width, vec![Event::PointerMoved(pos)]);
        let _ = frame(ctx, setup, width, vec![Event::PointerMoved(pos), press]);
        frame(ctx, setup, width, vec![release]).1
    }

    /// The width the two switches take at the context's current text size.
    fn switches_width_at(ctx: &egui::Context) -> f32 {
        let mut width = 0.0;
        ctx.run_ui(Default::default(), |ui| width = switches_width(ui))
            .drop_without_applying_deltas();
        width
    }

    /// Hiding the help switch takes its room and its glyph, and leaves the menu
    /// switch in place. The help switch's own stops are never reported.
    #[test]
    fn hiding_the_help_switch_leaves_only_the_menu_switch_and_takes_its_room() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let setup = Setup::new("Untitled > Workspace 1");
        let width = 1200.0;

        let (shown, _) = settled(&ctx, &setup, width);
        let shown_width = switches_width_at(&ctx);
        let shown_texts = texts(&shown);
        assert!(find(&shown_texts, "?").is_some(), "help glyph should show first");

        set_help_switch_hidden(&ctx, true);
        let hidden_width = switches_width_at(&ctx);
        let (hidden, _) = settled(&ctx, &setup, width);
        let hidden_texts = texts(&hidden);
        assert!(hidden_width < shown_width, "the freed room should go to the title");
        assert!(find(&hidden_texts, "?").is_none(), "the help glyph should be gone");

        set_help_switch_hidden(&ctx, false);
        let back_width = switches_width_at(&ctx);
        assert_eq!(back_width, shown_width, "showing it again restores the room");
    }

    #[test]
    fn the_title_stays_in_its_strip_and_is_dropped_when_too_little_fits() {
        let strip = egui::Rangef::new(100.0, 300.0);
        let row = egui::Rangef::new(0.0, 400.0);
        // It fits: centred on the window, never outside the strip.
        assert_eq!(identity_span(strip, row, 80.0, 40.0), Some((160.0, 80.0)));
        // The window centre is left of the strip: it starts at the strip.
        assert_eq!(
            identity_span(strip, egui::Rangef::new(0.0, 150.0), 80.0, 40.0),
            Some((100.0, 80.0))
        );
        // Too wide: it starts at the strip and is cut to it.
        assert_eq!(identity_span(strip, row, 500.0, 40.0), Some((100.0, 200.0)));
        // Fewer than eight letters fit: it is left out.
        assert_eq!(identity_span(strip, row, 500.0, 250.0), None);
    }

    #[test]
    fn an_auto_hidden_menu_shows_at_the_top_edge_on_alt_and_while_open() {
        let row = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 32.0));
        let at = |y: f32| Some(Pos2::new(100.0, y));
        // Always shown when auto-hide is off.
        assert!(menus_shown(false, false, None, row, false, false));
        assert!(!menus_shown(true, false, None, row, false, false));
        assert!(!menus_shown(true, false, at(20.0), row, false, false));
        assert!(menus_shown(true, false, at(2.0), row, false, false));
        // Revealed: stays while the pointer is on the row, goes when it leaves.
        assert!(menus_shown(true, true, at(20.0), row, false, false));
        assert!(!menus_shown(true, true, at(80.0), row, false, false));
        assert!(menus_shown(true, false, at(300.0), row, true, false));
        assert!(menus_shown(true, false, at(300.0), row, false, true));
    }

    /// The title never runs under the menus, the switches or the window
    /// buttons: it is cut with an ellipsis in its own strip, and left out when
    /// that strip is too narrow for about eight letters.
    #[test]
    fn the_title_never_runs_under_the_switches_at_any_width_or_text_size() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        for file in ["Untitled", "A very long drawing name for the title bar"] {
            let setup = Setup::new(&format!("{file} > Workspace 1"));
            for width in [1024.0_f32, 1200.0, 1400.0] {
                for percent in [100_u16, 125, 150] {
                    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
                    let switches_left =
                        width - 3.0 * setup.style.button_width - switches_width_at(&ctx);
                    let (output, _) = settled(&ctx, &setup, width);
                    let painted = texts(&output);
                    let where_ = format!("{file:?} at {width} wide, {percent}% text");
                    if let Some(help) = find(&painted, "Help") {
                        assert!(
                            help.right() <= switches_left + 0.5,
                            "{where_}: the menus run under the switches: {help:?} vs {switches_left}"
                        );
                    }
                    for (text, rect) in painted
                        .iter()
                        .filter(|(t, _)| t.starts_with(file) || t.starts_with('\u{2026}'))
                    {
                        assert!(
                            rect.right() <= switches_left + 0.5,
                            "{where_}: the title runs under the switches: {rect:?} vs {switches_left}"
                        );
                        assert!(rect.left() >= 0.0, "{where_}: the title runs off the left");
                        let whole = *text == setup.title;
                        assert!(
                            whole || text.ends_with('\u{2026}'),
                            "{where_}: a shortened title ends with an ellipsis: {text:?}"
                        );
                    }
                }
            }
        }
    }

    /// One frame at a set time, so the tooltip delay can run.
    fn frame_at(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        events: Vec<Event>,
        time: f64,
    ) -> egui::FullOutput {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 300.0));
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                let _ = title_bar(ui, bar_for(setup), menu_titles);
            },
        );
        crate::layout_output(output)
    }

    /// The x of the middle of the Guided stop, found by clicking across the
    /// switch while Guided is available.
    fn guided_stop_x(ctx: &egui::Context, setup: &Setup, width: f32) -> f32 {
        let mut hits = Vec::new();
        let mut x = width - 3.0 * 44.0 - 260.0;
        while x < width - 3.0 * 44.0 - 2.0 {
            if click_at(ctx, setup, width, Pos2::new(x, 16.0)).help_chosen == Some(2) {
                hits.push(x);
            }
            x += 2.0;
        }
        let (first, last) = (hits.first(), hits.last());
        let (first, last) = first.zip(last).expect("Guided is a choice while available");
        (first + last) / 2.0
    }

    /// Hovering the dimmed Guided stop shows its hint after the tooltip delay.
    #[test]
    fn hovering_the_dimmed_guided_stop_shows_its_hint() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let width = 1200.0;
        let setup = Setup::new("Drawing 1 > Workspace 1");
        let guided_x = guided_stop_x(&ctx, &setup, width);
        set_guided_help_unavailable(&ctx, Some("Needs the Pro plan"));
        let point = Pos2::new(guided_x, 16.0);
        let mut shown = false;
        for frame_no in 0..30 {
            let events = if frame_no == 0 {
                vec![Event::PointerMoved(point)]
            } else {
                Vec::new()
            };
            let output = frame_at(&ctx, &setup, width, events, 100.0 + frame_no as f64 * 0.1);
            shown |= find(&texts(&output), "Needs the Pro plan").is_some();
        }
        assert!(shown, "hovering the dimmed Guided stop never showed its hint");
    }

    /// The x of the middle of the stops that `pick` reports, found by clicking
    /// across the switches while they are enabled.
    fn switch_x(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        pick: impl Fn(&TitleBarResponse) -> bool,
    ) -> f32 {
        let mut hits = Vec::new();
        let mut x = width - 3.0 * 44.0 - 260.0;
        while x < width - 3.0 * 44.0 - 2.0 {
            if pick(&click_at(ctx, setup, width, Pos2::new(x, 16.0))) {
                hits.push(x);
            }
            x += 2.0;
        }
        let (first, last) = hits.first().zip(hits.last()).expect("the switch is a choice while enabled");
        (first + last) / 2.0
    }

    /// True when hovering `point` for 30 frames shows `text`.
    fn hover_shows(setup: &Setup, width: f32, point: Pos2, text: &str) -> bool {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut shown = false;
        for frame_no in 0..30 {
            let events = if frame_no == 0 {
                vec![Event::PointerMoved(point)]
            } else {
                Vec::new()
            };
            let output = frame_at(&ctx, setup, width, events, 100.0 + frame_no as f64 * 0.1);
            shown |= find(&texts(&output), text).is_some();
        }
        shown
    }

    /// A fully disabled help or menu switch shows its disabled hint on hover.
    #[test]
    fn a_fully_disabled_help_or_menu_switch_shows_its_hint_on_hover() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let width = 1200.0;
        let enabled = Setup::new("Drawing 1 > Workspace 1");
        let menu_x = switch_x(&ctx, &enabled, width, |r| r.menu_hidden_chosen.is_some());
        let help_x = switch_x(&ctx, &enabled, width, |r| r.help_chosen.is_some());
        let mut disabled = enabled.clone();
        disabled.menu_enabled = false;
        disabled.help_enabled = false;
        let hint = "Turned off for this test";
        assert!(
            hover_shows(&disabled, width, Pos2::new(menu_x, 16.0), hint),
            "a disabled menu switch never showed its hint on hover"
        );
        assert!(
            hover_shows(&disabled, width, Pos2::new(help_x, 16.0), hint),
            "a disabled help switch never showed its hint on hover"
        );
    }

    /// The unsaved mark is a star after the title. The title keeps its place
    /// when the star appears, and the star sits right after the title.
    #[test]
    fn the_title_does_not_move_when_the_unsaved_mark_appears() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut setup = Setup::new("Drawing 1 > Workspace 1");
        let (saved, _) = settled(&ctx, &setup, 1200.0);
        setup.unsaved = true;
        let (dirty, _) = settled(&ctx, &setup, 1200.0);
        let before = find(&texts(&saved), &setup.title).expect("the title is painted");
        let dirty_texts = texts(&dirty);
        let after = find(&dirty_texts, &setup.title).expect("the title is painted");
        assert!(
            (before.left() - after.left()).abs() < 0.01,
            "the title moved from {before:?} to {after:?} when the mark appeared"
        );
        let star = find(&dirty_texts, "*").expect("the unsaved star is painted");
        assert!(
            (star.left() - after.right()).abs() <= 1.0,
            "the star {star:?} is not right after the title {after:?}"
        );
    }

    /// A dimmed switch names itself on hover and takes no click. The same
    /// sweep over an enabled row does report a choice, so the sweep is a real
    /// test.
    #[test]
    fn a_disabled_switch_does_not_report_a_choice_when_clicked() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let width = 1200.0;
        let row_centre_y = 16.0;
        let sweep = |setup: &Setup| {
            let mut chosen = false;
            let mut x = width - 3.0 * 44.0 - 260.0;
            while x < width - 3.0 * 44.0 - 2.0 {
                let reply = click_at(&ctx, setup, width, Pos2::new(x, row_centre_y));
                chosen |= reply.menu_hidden_chosen.is_some() || reply.help_chosen.is_some();
                x += 2.0;
            }
            chosen
        };
        let mut setup = Setup::new("Drawing 1 > Workspace 1");
        setup.menu_enabled = false;
        setup.help_enabled = false;
        assert!(!sweep(&setup), "a disabled switch reported a choice");
        setup.menu_enabled = true;
        setup.help_enabled = true;
        assert!(sweep(&setup), "the control sweep never reached a switch");
    }

    /// Clicks every 2 points along the switches and reports which help stops
    /// were chosen: `(Guided chosen, Off chosen)`.
    fn help_sweep(ctx: &egui::Context, setup: &Setup, width: f32) -> (bool, bool) {
        let mut guided = false;
        let mut off = false;
        let mut x = width - 3.0 * 44.0 - 260.0;
        while x < width - 3.0 * 44.0 - 2.0 {
            let reply = click_at(ctx, setup, width, Pos2::new(x, 16.0));
            guided |= reply.help_chosen == Some(2);
            off |= reply.help_chosen == Some(0);
            x += 2.0;
        }
        (guided, off)
    }

    /// Guided marked unavailable: a click sweep never chooses it, Off still
    /// can be chosen, and clearing the mark makes Guided a choice again.
    #[test]
    fn a_guided_stop_marked_unavailable_reports_no_help_choice() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let width = 1200.0;
        let setup = Setup::new("Drawing 1 > Workspace 1");

        set_guided_help_unavailable(&ctx, Some("Needs the Pro plan"));
        assert_eq!(guided_hint(&ctx).as_deref(), Some("Needs the Pro plan"));
        let (guided, off) = help_sweep(&ctx, &setup, width);
        assert!(!guided, "an unavailable Guided stop reported a choice");
        assert!(off, "Off must still be a choice while Guided is unavailable");

        set_guided_help_unavailable(&ctx, None);
        assert_eq!(guided_hint(&ctx), None, "None makes Guided available again");
        let (guided, _) = help_sweep(&ctx, &setup, width);
        assert!(guided, "with Guided available the sweep reaches it");
    }

    /// The y where a central panel's content starts, placed below the row.
    /// Four frames, because a panel takes its height from the frame before.
    fn content_top_below_row(ctx: &egui::Context, setup: &Setup) -> f32 {
        let mut top = f32::NAN;
        for _ in 0..4 {
            let output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 300.0))),
                    ..Default::default()
                },
                |ui| {
                    let _ = title_bar(ui, bar_for(setup), menu_titles);
                    egui::CentralPanel::default().show(ui, |ui| {
                        top = ui.max_rect().top();
                    });
                },
            );
            let _ = crate::layout_output(output);
        }
        top
    }

    /// The title, the unsaved star, the secondary line and the switches do not
    /// push the content below the row down. The style uses SDB's 4 pt vertical
    /// item spacing, which is where the extra gap came from.
    #[test]
    fn the_row_stays_style_height_with_any_title_star_secondary_or_switches() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.animation_time = 0.0;
            style.spacing.item_spacing.y = 4.0;
        });
        let mut bare = Setup::new("");
        bare.switches = false;
        let baseline = content_top_below_row(&ctx, &bare);
        for title in ["", "Drawing 1", "A very long drawing name for the title bar"] {
            for unsaved in [false, true] {
                for secondary in ["", "Saved 2 minutes ago"] {
                    for switches in [false, true] {
                        let mut setup = Setup::new(title);
                        setup.unsaved = unsaved;
                        setup.secondary = secondary.to_owned();
                        setup.switches = switches;
                        let top = content_top_below_row(&ctx, &setup);
                        assert!(
                            (top - baseline).abs() < 0.01,
                            "{title:?} unsaved={unsaved} secondary={secondary:?} \
                             switches={switches}: the content below starts at {top}, \
                             not {baseline}"
                        );
                    }
                }
            }
        }
    }

    /// One frame with the title alignment chosen.
    fn frame_aligned(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        align: TitleAlign,
        events: Vec<Event>,
    ) -> (egui::FullOutput, TitleBarResponse) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 300.0));
        let mut response = TitleBarResponse::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                response = title_bar_aligned(ui, bar_for(setup), align, menu_titles);
            },
        );
        (crate::layout_output(output), response)
    }

    /// Two settling frames with the alignment chosen, then the measured one.
    fn settled_aligned(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        align: TitleAlign,
    ) -> (egui::FullOutput, TitleBarResponse) {
        let _ = frame_aligned(ctx, setup, width, align, Vec::new());
        frame_aligned(ctx, setup, width, align, Vec::new())
    }

    fn help_frame(
        ctx: &egui::Context,
        setup: &Setup,
        width: f32,
        align: TitleAlign,
        events: Vec<Event>,
    ) -> (egui::FullOutput, TitleBarResponseWithHelp) {
        let mut response = TitleBarResponseWithHelp::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                response = title_bar_with_help(ui, bar_for(setup), align, menu_titles);
            },
        );
        (crate::layout_output(output), response)
    }

    fn pointer_button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn commands(output: &egui::FullOutput) -> &[egui::ViewportCommand] {
        output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(&[], |viewport| viewport.commands.as_slice())
    }

    #[test]
    fn the_default_bar_has_no_help_button() {
        let ctx = egui::Context::default();
        let setup = Setup::new("Drawing 1");
        let (output, response) = settled(&ctx, &setup, 1200.0);
        assert!(find(&texts(&output), "i").is_none());
        assert_eq!(
            response,
            TitleBarResponse {
                menu_hidden_chosen: None,
                help_chosen: None,
                row: response.row,
            }
        );
        let _ = help_frame(&ctx, &setup, 1200.0, TitleAlign::Center, Vec::new());
        let (output, _) = settled(&ctx, &setup, 1200.0);
        assert!(
            find(&texts(&output), "i").is_none(),
            "the opt-in is per draw"
        );
    }

    #[test]
    fn help_ring_is_one_window_button_width_left_of_minimize() {
        let ctx = egui::Context::default();
        let mut setup = Setup::new("Drawing 1");
        setup.switches = false;
        let align = TitleAlign::Center;
        let width = 1200.0;
        let _ = help_frame(&ctx, &setup, width, align, Vec::new());
        let (output, response) = help_frame(&ctx, &setup, width, align, Vec::new());
        let row = response.title_bar.row.expect("title row");
        let ring = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Circle(circle) if (circle.radius - 7.5).abs() < 0.01 => Some(circle.center),
                _ => None,
            })
            .expect("Help ring");
        let minimize = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::LineSegment { points: [a, b], .. }
                    if a.y == b.y && (b.x - a.x - GLYPH_SIDE).abs() < 0.01 =>
                {
                    Some((a.x + b.x) * 0.5)
                }
                _ => None,
            })
            .expect("Minimize line");
        assert!(find(&texts(&output), "i").unwrap().contains(ring));
        assert!((ring.y - row.center().y).abs() < 0.01);
        assert!((minimize - ring.x - setup.style.button_width).abs() < 0.01);
        assert!(!response.help_clicked);
    }

    #[test]
    fn clicking_help_reports_only_on_release_and_dragging_from_it_does_not_move_the_window() {
        let ctx = egui::Context::default();
        let mut setup = Setup::new("Drawing 1");
        setup.switches = false;
        let align = TitleAlign::Center;
        let width = 1200.0;
        let _ = help_frame(&ctx, &setup, width, align, Vec::new());
        let (output, _) = help_frame(&ctx, &setup, width, align, Vec::new());
        let help = find(&texts(&output), "i").expect("Help glyph").center();
        let into_title = help - vec2(100.0, 0.0);
        for (events, clicked) in [
            (vec![Event::PointerMoved(help)], false),
            (vec![pointer_button(help, true)], false),
            (vec![pointer_button(help, false)], true),
            (Vec::new(), false),
            (vec![pointer_button(help, true)], false),
            (vec![Event::PointerMoved(into_title)], false),
            (vec![pointer_button(into_title, false)], false),
        ] {
            let (output, response) = help_frame(&ctx, &setup, width, align, events);
            assert_eq!(response.help_clicked, clicked);
            assert!(commands(&output).iter().all(|command| !matches!(
                command,
                egui::ViewportCommand::StartDrag | egui::ViewportCommand::Minimized(_)
            )));
        }

        let (press, _) = help_frame(
            &ctx,
            &setup,
            width,
            align,
            vec![pointer_button(into_title, true)],
        );
        let (drag, _) = help_frame(
            &ctx,
            &setup,
            width,
            align,
            vec![Event::PointerMoved(into_title - vec2(30.0, 0.0))],
        );
        assert!(commands(&press)
            .iter()
            .chain(commands(&drag))
            .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
    }

    #[test]
    fn help_stays_inside_a_narrow_row_and_clear_of_either_title_alignment() {
        for align in [TitleAlign::Center, TitleAlign::AfterMenus] {
            let ctx = egui::Context::default();
            let mut setup = Setup::new("Drawing 1 With A Long Name");
            setup.unsaved = true;
            setup.secondary = "Saved 2 minutes ago".to_owned();
            for width in [1200.0, 560.0, 120.0] {
                let _ = help_frame(&ctx, &setup, width, align, Vec::new());
                let (output, response) = help_frame(&ctx, &setup, width, align, Vec::new());
                let row = response.title_bar.row.expect("title row");
                let slot = setup.style.button_width.min(row.width() / 4.0);
                let painted = texts(&output);
                if width == 1200.0 {
                    assert!(find(&painted, &setup.title).is_some());
                    assert!(find(&painted, "*").is_some());
                }
                let info = find(&painted, "i").expect("Help remains visible");
                assert!(row.contains_rect(info));
                assert!((info.center().x - (row.right() - 3.5 * slot)).abs() < 0.5);
                for (text, rect) in &painted {
                    if text.starts_with("Drawing") || text.starts_with("Saved") || text == "*" {
                        assert!(rect.right() <= row.right() - 4.0 * slot);
                    }
                }
            }
        }
    }

    #[test]
    fn help_names_f1_on_hover_and_leaves_the_key_to_the_host() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        let setup = Setup::new("Drawing 1");
        let width = 1200.0;
        let align = TitleAlign::Center;
        let _ = help_frame(&ctx, &setup, width, align, Vec::new());
        let (output, _) = help_frame(&ctx, &setup, width, align, Vec::new());
        let help = find(&texts(&output), "i").expect("Help glyph").center();
        let _ = help_frame(&ctx, &setup, width, align, vec![Event::PointerMoved(help)]);
        let shown = (0..30).any(|_| {
            let (output, _) = help_frame(&ctx, &setup, width, align, Vec::new());
            find(&texts(&output), "Help (F1)").is_some()
        });
        assert!(shown, "Help should show the kit hover hint");
        let f1 = Event::Key {
            key: egui::Key::F1,
            physical_key: Some(egui::Key::F1),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (_, response) = help_frame(&ctx, &setup, width, align, vec![f1]);
        assert!(!response.help_clicked);
    }

    #[test]
    fn the_title_starts_right_after_the_menus_when_aligned_after_them() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let setup = Setup::new("Drawing 1");
        let (output, _) = settled_aligned(&ctx, &setup, 1200.0, TitleAlign::AfterMenus);
        let painted = texts(&output);
        let help = find(&painted, "Help").expect("the last menu is painted");
        let title = find(&painted, "Drawing 1").expect("the title is painted");
        assert!(
            (title.left() - (help.right() + 2.0)).abs() < 0.5,
            "the title should start 2 points after the menus: menus end at {}, title starts at {}",
            help.right(),
            title.left()
        );
    }

    #[test]
    fn the_centred_title_is_unchanged_by_the_alignment_option() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let setup = Setup::new("Drawing 1");
        let (plain, _) = settled(&ctx, &setup, 1200.0);
        let (centred, _) = settled_aligned(&ctx, &setup, 1200.0, TitleAlign::Center);
        assert_eq!(texts(&plain), texts(&centred), "Center must paint exactly as title_bar does");
        let painted = texts(&plain);
        let help = find(&painted, "Help").expect("the last menu is painted");
        let title = find(&painted, "Drawing 1").expect("the title is painted");
        assert!(
            title.left() > help.right() + 20.0,
            "the centred title sits well right of the menus: menus end at {}, title starts at {}",
            help.right(),
            title.left()
        );
    }

    /// A centered title that would sit closer than the clearance to the menus
    /// moves to the middle of the free space, and keeps the clearance there.
    #[test]
    fn a_title_clearance_moves_a_crowded_centered_title_into_the_free_space() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let setup = Setup::new("Drawing 1");
        let clearance = 24.0;

        // The narrowest window where the centered title starts within the clearance.
        let mut crowded = None;
        for step in 0..=60 {
            let width = 420.0 + step as f32 * 10.0;
            let (output, _) = settled(&ctx, &setup, width);
            let painted = texts(&output);
            if let (Some(help), Some(title)) = (find(&painted, "Help"), find(&painted, "Drawing 1"))
            {
                if title.left() - help.right() < clearance {
                    crowded = Some(width);
                    break;
                }
            }
        }
        let width = crowded.expect("some width puts the centered title within 24 points of the menus");

        set_title_menu_clearance(&ctx, clearance);
        let (output, _) = settled(&ctx, &setup, width);
        let painted = texts(&output);
        let help = find(&painted, "Help").expect("the last menu is painted");
        if let Some(title) = find(&painted, "Drawing 1") {
            assert!(
                title.left() - help.right() >= clearance - 0.5,
                "the title starts {} points after the menus, under the {clearance} point clearance",
                title.left() - help.right()
            );
        }

        // Wide enough: nothing is crowded, so the title stays centered as before.
        set_title_menu_clearance(&ctx, 0.0);
        let (wide_default, _) = settled(&ctx, &setup, 1200.0);
        set_title_menu_clearance(&ctx, clearance);
        let (wide_clear, _) = settled(&ctx, &setup, 1200.0);
        assert_eq!(texts(&wide_default), texts(&wide_clear));
    }

    /// With no clearance set, the title keeps today's centering at every width.
    #[test]
    fn no_title_clearance_leaves_the_centered_title_where_it_was() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let setup = Setup::new("Drawing 1");
        let (before, _) = settled(&ctx, &setup, 500.0);
        set_title_menu_clearance(&ctx, 0.0);
        let (after, _) = settled(&ctx, &setup, 500.0);
        assert_eq!(texts(&before), texts(&after));
    }

    #[test]
    fn the_style_height_sets_the_height_of_the_row() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        for height in [32.0_f32, 40.0] {
            let mut setup = Setup::new("Drawing 1");
            setup.style.height = height;
            let (_, reply) = settled(&ctx, &setup, 1200.0);
            let row = reply.row.expect("the row is shown");
            assert!(
                (row.height() - height).abs() < 1e-3,
                "style height {height} gave a row {} tall",
                row.height()
            );
            assert!((row_height(&setup.style) - height).abs() < 1e-3);
        }
    }
}

#[cfg(test)]
mod close_glyph_tests {
    use super::*;
    use egui::{Pos2, RawInput, Rect, Shape, vec2};

    /// The two end-point pairs the close button paints.
    fn close_segments() -> Vec<[Pos2; 2]> {
        fn walk(shape: &Shape, found: &mut Vec<[Pos2; 2]>) {
            match shape {
                Shape::Vec(list) => list.iter().for_each(|s| walk(s, found)),
                Shape::LineSegment { points, .. } => found.push(*points),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let output = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                let button = Rect::from_min_size(Pos2::ZERO, vec2(46.0, 32.0));
                window_button(ui, egui::Id::NULL, button, ButtonKind::Close);
            },
        ));
        let mut found = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut found);
        }
        found
    }

    #[test]
    fn the_close_x_spans_six_points_not_the_full_ten() {
        let segments = close_segments();
        assert_eq!(segments.len(), 2, "two lines make the X");
        let points: Vec<Pos2> = segments.iter().flatten().copied().collect();
        let min_x = points.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let max_x = points.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let min_y = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let max_y = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((max_x - min_x - 6.0).abs() < 0.5, "x span {}", max_x - min_x);
        assert!((max_y - min_y - 6.0).abs() < 0.5, "y span {}", max_y - min_y);
    }
}
