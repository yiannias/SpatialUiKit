//! Menu rows for a shared right-click or pop-up menu: one row, one heading,
//! one submenu row, and the frame and hover look they sit in.
//!
//! Every row reserves the same leading cell (an optional glyph column) and the
//! same trailing cells (a shortcut, then a check mark for a toggle), so labels
//! line up down a menu and a toggle switching on never changes its width.
//!
//! Ported from the Spatial Drawing Board menu bar. The menu tree, its actions
//! and the app's icon set stay in the app: a submenu row that needs an icon
//! takes a painter closure from the host (see [`menu_submenu_button_with_icon`]).

use crate::glyphs::{self, Dir};
use crate::interface_tokens::interface_colors;
use egui::AtomExt as _;

/// The painted chevron is 14 pt wide and inset 12 pt from the row's right
/// edge, so a button that paints it must reserve 19 pt at the end or the
/// glyph lands on the last letters of the label.
const SUBMENU_CHEVRON_SIZE: f32 = 14.0;
const SUBMENU_CHEVRON_INSET: f32 = 12.0;
const SUBMENU_CHEVRON_RESERVE: f32 = SUBMENU_CHEVRON_INSET + SUBMENU_CHEVRON_SIZE / 2.0;

/// Reserve space for an icon by returning an empty atom of fixed size. The
/// icon is painted after the button's response is known, so the icon stays
/// part of the click target and the hover highlight.
pub fn icon_reserve_atom(side: f32) -> egui::Atom<'static> {
    "".atom_size(egui::vec2(side, side))
}

/// The empty cell that reserves room for a submenu chevron at a row's end.
pub fn chevron_reserve_atom(height: f32) -> egui::Atom<'static> {
    "".atom_size(egui::vec2(SUBMENU_CHEVRON_RESERVE, height))
}

/// The empty cell that follows a row's check. The check is the last ink in the
/// row, so without it the mark sits on the menu's edge. It is as wide as the
/// submenu chevron's inset, so a check and a chevron read as one column.
pub fn check_trailing_atom(height: f32) -> egui::Atom<'static> {
    "".atom_size(egui::vec2(SUBMENU_CHEVRON_INSET, height))
}

/// The submenu arrow at a menu row's right edge. A row in a vertical menu
/// stands its arrow at the menu's right edge (the width the rows reached in
/// the pass before); a row in a horizontal bar keeps the width of its word.
pub fn paint_submenu_chevron(ui: &egui::Ui, resp: &egui::Response, color: egui::Color32) {
    let right = if ui.layout().is_vertical() {
        resp.rect
            .right()
            .max(resp.rect.left() + remembered_menu_width(ui))
    } else {
        resp.rect.right()
    };
    glyphs::chevron(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(right - SUBMENU_CHEVRON_INSET, resp.rect.center().y),
            egui::Vec2::splat(SUBMENU_CHEVRON_SIZE),
        ),
        Dir::Right,
        color,
    );
}

/// Records how wide the menu in `ui`'s layer has grown so far this pass. Read
/// back next pass: the rows of one menu all end at its card's right edge.
pub fn remember_menu_width(ui: &egui::Ui) {
    let pass = ui.ctx().cumulative_pass_nr();
    let key = egui::Id::unique(("spatial_ui_kit_menu_width", ui.layer_id(), pass));
    let width = ui.min_rect().width();
    ui.ctx().data_mut(|data| {
        let old = data.get_temp::<f32>(key).unwrap_or(0.0);
        data.insert_temp(key, old.max(width));
    });
}

/// The width the same menu reached in the pass before, if it was drawn. A
/// submenu arrow uses it to stand at the menu's right edge.
pub fn remembered_menu_width(ui: &egui::Ui) -> f32 {
    let pass = ui.ctx().cumulative_pass_nr();
    let key = egui::Id::unique((
        "spatial_ui_kit_menu_width",
        ui.layer_id(),
        pass.saturating_sub(1),
    ));
    ui.ctx()
        .data(|data| data.get_temp::<f32>(key))
        .unwrap_or(0.0)
}

/// egui 0.37 scopes custom atom ids to the containing widget, so deriving this
/// from `ui.id()` is not only deprecated but the wrong scope: the salt must be
/// stable within one button without being globally unique.
pub fn row_check_salt(label: &str) -> egui::IdSalt {
    egui::IdSalt::new((label, "check"))
}

/// The ink colour for a menu row's label and check mark.
pub fn menu_row_ink(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().widgets.inactive.text_color()
}

/// Paint the kit's drawn check in a row's reserved cell.
///
/// A font check (U+2713) is missing from egui's default typeface and renders
/// as an empty box, which reads as an unchecked row. `glyphs::check` is a
/// drawn mark, so no typeface is involved and it looks the same in every menu.
pub fn paint_row_check(ui: &egui::Ui, id: egui::IdSalt, layout: &egui::WidgetAtomResponse) {
    if let Some(rect) = layout.rect(id) {
        glyphs::check(ui.painter(), rect.shrink(2.0), menu_row_ink(ui));
    }
}

/// One on/off row of a menu, drawn the way the menu rows draw: no pill, the
/// full row lights on hover, and a check mark at the right end when the
/// setting is on. A pill would read as "on", so an off row would look like a
/// plain label.
pub fn toggle_row(ui: &mut egui::Ui, on: bool, label: &str) -> egui::Response {
    let side = ui.spacing().interact_size.y;
    let check_id = row_check_salt(label);
    // The cell is always reserved, on or off, so neither the label nor the
    // menu's width shifts.
    let label = egui::RichText::new(label).color(menu_row_ink(ui));
    let button = egui::Button::new(label).frame(false).gap(0.0).right_text((
        egui::Atom::custom(check_id, egui::vec2(side, side)),
        check_trailing_atom(side),
    ));
    let layout = button.atom_ui(ui);
    if on {
        paint_row_check(ui, check_id, &layout);
    }
    remember_menu_width(ui);
    layout.response
}

/// One row of a menu: a leading icon column (reserved when the surrounding
/// menu sets a glyph column), the label, a shortcut column on the right, and a
/// full-width hover highlight.
///
/// `on` is `Some(true)` for a toggle that is on (check mark shown),
/// `Some(false)` for a toggle that is off (no check mark), and `None` for a
/// non-toggle row (no check mark either way).
///
/// `shortcut` is the key label for the row's action, or empty when there is
/// none. The shortcut column is only reserved when non-empty, so an unbound
/// row never leaves a blank strip on the right.
///
/// The glyph column is read from the scope set by [`with_menu_glyph_column`].
pub fn menu_row(
    ui: &mut egui::Ui,
    on: Option<bool>,
    label: &str,
    shortcut: &str,
) -> egui::Response {
    let glyph_column = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()))
        .unwrap_or(false);
    menu_row_with_column(ui, on, label, shortcut, glyph_column)
}

#[allow(deprecated)]
fn menu_glyph_column_scope_id() -> egui::Id {
    egui::Id::new("spatial_ui_kit_menu_glyph_column")
}

/// Runs `add` with the glyph column set on or off for every [`menu_row`],
/// [`menu_heading`] and submenu row it draws. The setting is restored after.
pub fn with_menu_glyph_column<R>(
    ui: &mut egui::Ui,
    glyph_column: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let previous = ctx.data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()));
    ctx.data_mut(|d| d.insert_temp(menu_glyph_column_scope_id(), glyph_column));
    let result = add(ui);
    ctx.data_mut(|d| {
        if let Some(previous) = previous {
            d.insert_temp(menu_glyph_column_scope_id(), previous);
        } else {
            d.remove::<bool>(menu_glyph_column_scope_id());
        }
    });
    result
}

/// [`menu_row`] with the glyph column passed in rather than read from the
/// scope. The shape of each row is described on [`menu_row`].
pub fn menu_row_with_column(
    ui: &mut egui::Ui,
    on: Option<bool>,
    label: &str,
    shortcut: &str,
    glyph_column: bool,
) -> egui::Response {
    let side = ui.spacing().interact_size.y;
    let check_id = row_check_salt(label);
    let label = egui::RichText::new(label).color(menu_row_ink(ui));
    let has_check = on.is_some();
    // The leading cell is one square. The button's own gap sets the space
    // after it, on a check row and on a plain row alike, so the names line up.
    let icon_slot = side;
    let button = if glyph_column {
        egui::Button::new((icon_reserve_atom(icon_slot), label))
    } else {
        egui::Button::new(label)
    };
    // Shortcut first, then the check, both at the right end; a trailing cell
    // after the check keeps the mark off the menu's edge. A toggle's cells are
    // reserved on or off, so the row (and the menu) keeps its width. The gaps
    // between the name, the key and the check use the button's normal gap, the
    // same one an unchecked row uses, so a long name never runs into the mark.
    let shortcut_atom =
        (!shortcut.is_empty()).then(|| egui::Atom::from(egui::RichText::new(shortcut).weak()));
    let check_atom = has_check.then(|| {
        (
            egui::Atom::custom(check_id, egui::vec2(side, side)),
            check_trailing_atom(side),
        )
    });
    let button = match (shortcut_atom, check_atom) {
        (Some(shortcut), Some((check, trailing))) => button.right_text((shortcut, check, trailing)),
        (Some(shortcut), None) => button.right_text(shortcut),
        (None, Some((check, trailing))) => button.right_text((check, trailing)),
        (None, None) => button,
    };
    let layout = button.atom_ui(ui);
    if on == Some(true) {
        paint_row_check(ui, check_id, &layout);
    }
    remember_menu_width(ui);
    layout.response
}

/// A selectable row for live menu contents, sharing the exact button padding,
/// icon column, and highlight geometry used by [`menu_row`].
pub fn menu_selectable_row(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let glyph_column = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()))
        .unwrap_or(false);
    menu_selectable_row_with_column(ui, selected, label, glyph_column)
}

fn menu_selectable_row_with_column(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    glyph_column: bool,
) -> egui::Response {
    if glyph_column {
        let side = ui.spacing().interact_size.y;
        let cell_id = row_check_salt(label);
        let response = ui.add(
            egui::Button::new((egui::Atom::custom(cell_id, egui::vec2(side, side)), label))
                .selected(selected),
        );
        remember_menu_width(ui);
        response
    } else {
        let response = ui.add(egui::Button::new(label).selected(selected));
        remember_menu_width(ui);
        response
    }
}

/// A non-interactive menu heading that reserves the same leading cell as
/// [`menu_row`], so all menu text begins in one column.
pub fn menu_heading(ui: &mut egui::Ui, label: impl Into<egui::WidgetText>) -> egui::Response {
    let glyph_column = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()))
        .unwrap_or(false);
    menu_heading_with_column(ui, label, glyph_column)
}

fn menu_heading_with_column(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    glyph_column: bool,
) -> egui::Response {
    // A heading is a name, not a control: as a button it would look pressable
    // and do nothing when clicked.
    let height = ui.spacing().interact_size.y;
    let cell = if glyph_column {
        ui.spacing().interact_size.y + ui.spacing().button_padding.x + ui.spacing().icon_spacing
    } else {
        0.0
    };
    let label = egui::Label::new(label).selectable(false);
    let response = ui
        .horizontal(|ui| {
            ui.set_min_height(height);
            // The rows draw inside a button, whose own padding moves their words
            // right; the heading has no button, so it adds that padding itself.
            let pad = if glyph_column {
                0.0
            } else {
                ui.spacing().button_padding.x
            };
            ui.add_space(cell + pad);
            ui.add(label)
        })
        .inner;
    remember_menu_width(ui);
    response
}

/// A submenu row with the same leading cell as [`menu_row`]. Use this instead
/// of `Ui::menu_button` inside a shared menu frame.
pub fn menu_submenu_button<R>(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    let reserve_icon = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()))
        .unwrap_or(false);
    menu_submenu_button_inner(ui, label, reserve_icon, |_, _, _| {}, add_contents)
}

/// [`menu_submenu_button`] with a leading icon the host paints itself. The kit
/// has no icon set, so `paint_icon` receives the leading cell's rectangle and
/// the text colour, and draws whatever mark the host uses there.
pub fn menu_submenu_button_with_icon<R>(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    paint_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    let reserve_icon = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(menu_glyph_column_scope_id()))
        .unwrap_or(false);
    menu_submenu_button_inner(ui, label, reserve_icon, paint_icon, add_contents)
}

fn menu_submenu_button_inner<R>(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    reserve_icon: bool,
    paint_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    let side = ui.spacing().interact_size.y;
    let label = label.into();
    let button = if reserve_icon {
        egui::Button::new((icon_reserve_atom(side), label, chevron_reserve_atom(side)))
    } else {
        egui::Button::new((label, chevron_reserve_atom(side)))
    };
    let (response, inner) =
        egui::containers::menu::SubMenuButton::from_button(button).ui(ui, add_contents);
    paint_icon(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(response.rect.min.x + side / 2.0, response.rect.center().y),
            egui::vec2(side, side),
        ),
        ui.visuals().text_color(),
    );
    paint_submenu_chevron(ui, &response, ui.visuals().text_color());
    remember_menu_width(ui);
    (response, inner)
}

/// The one style every menu card uses: egui's menu look, in which an inactive
/// row has no pill fill and no button stroke. Pass it to egui's menu bar and
/// menu config, and call it on a pop-up's own `Ui`, so every path styles rows
/// the same way.
pub fn menu_card_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    style.wrap_mode = Some(egui::TextWrapMode::Extend);
}

/// The frame a menu draws into: a hairline border, no backdrop blur. The fill
/// is solid. The context-menu token may be translucent, and a menu over other
/// text would let that text show through, so the token is laid over the popup
/// surface to keep its colour and make it opaque.
pub fn menu_frame(ctx: &egui::Context) -> egui::Frame {
    let colors = interface_colors(ctx);
    egui::Frame::popup(&ctx.global_style())
        .fill(solid_over(colors.context_menu, colors.popup_background))
        .stroke(egui::Stroke::new(1.0, colors.context_menu_border))
        .corner_radius(4.0)
}

/// `color` made opaque by laying it over `behind`: premultiplied-alpha
/// compositing in the linear space `Rgba` carries.
fn solid_over(color: egui::Color32, behind: egui::Color32) -> egui::Color32 {
    let front = egui::Rgba::from(color);
    let back = egui::Rgba::from(behind);
    egui::Color32::from(front + back * (1.0 - front.a()))
}

/// The hover look for a menu row: a soft glow around the row rather than a
/// solid fill, so the content behind the menu stays visible. Set it for the
/// duration of the menu, and restore the old style afterward.
pub fn menu_hover_style(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    menu_hover_style_on(ui.style_mut(), &ctx);
}

/// The same hover look as [`menu_hover_style`], as a style modifier. Hand it
/// to egui's menu config and egui carries it into the submenus a menu opens;
/// changing only the popup `Ui` would leave those on egui's default hover.
pub fn menu_hover_style_on(style: &mut egui::Style, ctx: &egui::Context) {
    let colors = interface_colors(ctx);
    let widgets = &mut style.visuals.widgets;
    widgets.hovered.bg_fill = colors.context_hover;
    widgets.hovered.bg_stroke = egui::Stroke::new(1.0, colors.context_hover_border);
    widgets.hovered.corner_radius = egui::CornerRadius::same(4);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ctx: &egui::Context, mut add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 300.0),
            )),
            ..Default::default()
        };
        crate::layout_output(ctx.run_ui(raw, |ui| add(ui)))
    }

    /// Every painted text run with its rectangle on screen.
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

    /// Shapes that are not text: fills, strokes and the drawn check mark.
    fn painted_marks(output: &egui::FullOutput) -> usize {
        fn walk(shape: &egui::Shape) -> usize {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().map(walk).sum(),
                egui::Shape::Text(_) => 0,
                _ => 1,
            }
        }
        output.shapes.iter().map(|c| walk(&c.shape)).sum()
    }

    #[test]
    fn a_row_with_a_check_paints_its_mark_and_an_unchecked_row_does_not() {
        let ctx = egui::Context::default();
        let off = run(&ctx, |ui| {
            let _ = menu_row(ui, Some(false), "Snap", "");
        });
        let on = run(&ctx, |ui| {
            let _ = menu_row(ui, Some(true), "Snap", "");
        });
        assert!(
            painted_marks(&on) > painted_marks(&off),
            "the check mark is painted only when the row is on"
        );
    }

    #[test]
    fn a_toggle_keeps_the_same_width_off_and_on() {
        let width = |on: Option<bool>| {
            let ctx = egui::Context::default();
            let mut width = 0.0;
            run(&ctx, |ui| {
                width = menu_row(ui, on, "Snap to grid", "Ctrl+G").rect.width();
            });
            width
        };
        let off = width(Some(false));
        let on = width(Some(true));
        assert_eq!(off, on, "switching a toggle on must not change the menu width");
        assert!(
            off > width(None),
            "a toggle reserves its check cell even when off, so it is wider than a plain row"
        );
    }

    #[test]
    fn a_shortcut_sits_at_the_right_end_of_its_row() {
        let ctx = egui::Context::default();
        let mut row = egui::Rect::NOTHING;
        let output = run(&ctx, |ui| {
            row = menu_row(ui, None, "Save", "Ctrl+S").rect;
        });
        let label = text_rect(&output, "Save");
        let shortcut = text_rect(&output, "Ctrl+S");
        assert!(
            shortcut.left() > label.right(),
            "the shortcut {shortcut:?} starts after the label {label:?}"
        );
        assert!(
            shortcut.right() <= row.right() && row.right() - shortcut.right() < 12.0,
            "the shortcut {shortcut:?} is flush with the row's right edge {row:?}"
        );
    }

    #[test]
    fn the_glyph_column_moves_rows_and_headings_together() {
        let left_of = |glyph: bool| {
            let ctx = egui::Context::default();
            let output = run(&ctx, |ui| {
                with_menu_glyph_column(ui, glyph, |ui| {
                    let _ = menu_heading(ui, "Line");
                    let _ = menu_row(ui, None, "Join", "");
                    let _ = menu_row(ui, Some(true), "Snap", "");
                });
            });
            (
                text_rect(&output, "Line").left(),
                text_rect(&output, "Join").left(),
                text_rect(&output, "Snap").left(),
            )
        };
        let (heading, plain, toggle) = left_of(true);
        assert_eq!(heading, plain, "a heading starts where a plain row's label starts");
        assert_eq!(heading, toggle, "a toggle row's label starts where a heading does");
        let (heading_plain, plain_plain, toggle_plain) = left_of(false);
        assert_eq!(heading_plain, plain_plain);
        assert_eq!(heading_plain, toggle_plain);
        assert!(
            heading > heading_plain,
            "the glyph column moves the text right ({heading} vs {heading_plain})"
        );
    }

    /// A checked row keeps the same gap before its key as an unchecked row
    /// does, and its key and its name stop short of the check mark.
    #[test]
    fn a_checked_row_keeps_normal_gaps_before_its_key_and_its_check() {
        let ctx = egui::Context::default();
        let spacing = ctx.global_style().spacing.clone();
        let side = spacing.interact_size.y;
        let pad = spacing.button_padding.x;
        let name = "Command & Status Panel";
        let key = "Ctrl+Shift+P";

        let mut plain_row = egui::Rect::NOTHING;
        let plain = run(&ctx, |ui| {
            plain_row = menu_row(ui, None, name, key).rect;
        });
        let plain_gap = text_rect(&plain, key).left() - text_rect(&plain, name).right();

        let mut checked_row = egui::Rect::NOTHING;
        let checked = run(&ctx, |ui| {
            checked_row = menu_row(ui, Some(true), name, key).rect;
        });
        let label = text_rect(&checked, name);
        let shortcut = text_rect(&checked, key);
        let checked_gap = shortcut.left() - label.right();
        assert!(
            checked_gap >= plain_gap - 0.5,
            "the name and key of a checked row sit {checked_gap} apart, an unchecked row {plain_gap}"
        );

        // The check cell is `side` wide, then 12 points of trailing cell, then the padding.
        let check_left = checked_row.right() - pad - side - 12.0;
        assert!(
            check_left - shortcut.right() >= plain_gap - 0.5,
            "the key {shortcut:?} touches the check cell at {check_left}"
        );
        assert!(
            plain_row.width() < checked_row.width(),
            "the check and its gaps add to the row"
        );

        // A long name with no key must not run into the check cell either.
        let mut long_row = egui::Rect::NOTHING;
        let long = run(&ctx, |ui| {
            long_row = menu_row(ui, Some(true), name, "").rect;
        });
        let long_label = text_rect(&long, name);
        let long_check_left = long_row.right() - pad - side - 12.0;
        assert!(
            long_check_left - long_label.right() >= plain_gap - 0.5,
            "the name {long_label:?} touches the check cell at {long_check_left}"
        );
    }

    #[test]
    fn the_menu_frame_is_opaque() {
        let ctx = egui::Context::default();
        let frame = menu_frame(&ctx);
        assert_eq!(frame.fill.a(), 255, "the menu frame fill is solid");
    }
}
