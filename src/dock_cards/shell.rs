//! The shell of one floating dock card: its drawing, its title strip, its
//! resize handles and its pointer handling. Ported from SDB's frame loop
//! (`sdb_app::frame`, the card loop) with the same geometry and the same
//! order of steps.
//!
//! The shell owns no app state. The host builds a [`CardInput`] for the card
//! this frame, passes two closures (the body and the right-click menu), and
//! applies the [`CardOutcome`] afterwards: the width group, the stack request
//! and the next z value. The shell changes only the card's own fields
//! (`collapsed`, `width`, `anchor`, `detached`, `os_pos` and so on).

use super::layout::{self, ResolvedCard};
use super::{CardAnchor, CardId, CardResizeEdge, CardTab, DockCard, HAnchor, VAnchor};
use crate::floating_surface::{self, FloatingColors};
use crate::layers::Layer;
use crate::{floating_backdrop, surface_snap};
use egui::{pos2, vec2, Color32, Pos2, Rect};

#[cfg(test)]
mod tests;

/// The grip above the tab strip: the drag strip and the double-click fold.
pub const TITLE_STRIP: f32 = 8.0;
/// The width of each resize handle, on the sides and at the bottom corners.
pub const RESIZE_HANDLE: f32 = 12.0;
/// The shortest a card may be when it is resized by its bottom edge.
pub const MIN_HEIGHT: f32 = 118.0;

/// The memory key for the host's inert switch.
fn inert_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.dock_cards.inert")
}

/// Turns the cards inert or back on. While inert, a card takes no new drag,
/// resize, double-click fold, click-to-raise or right-click menu, and shows no
/// resize cursor. A drag or resize already running ends where the card is
/// drawn, without a snap or a detach. A modal layer (see `crate::modal`) makes
/// the cards inert too, so the host only needs this for its own dialogs.
pub fn set_cards_inert(ctx: &egui::Context, inert: bool) {
    ctx.memory_mut(|m| m.data.insert_temp(inert_id(), inert));
}

/// The memory key for the frame a row claimed the right click in.
fn claim_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.dock_cards.secondary_claim")
}

/// Lets a row inside a card's body own this frame's right click, so the
/// card's own menu does not open over the row's menu. Call it from the body
/// while it draws. The claim lasts only for the frame it is made in.
pub fn claim_secondary_click(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(claim_id(), pass));
}

/// True when a row claimed this frame's right click. The shell asks this
/// after the body has drawn.
fn secondary_claimed_this_frame(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(claim_id())) == Some(pass)
}
/// The id of a card's own area. The area and its layer both use it, and
/// [`show_card`] gives each card's area exactly this id, so a host can look
/// the area up in egui's memory by it.
pub fn card_area_id(id: CardId) -> egui::Id {
    egui::Id::NULL.with(("spatial_ui_kit.dock_card", id.0))
}

/// True when something other than this card's own area is the top layer at
/// `at`, such as a menu, popup or scroll bar drawn over the card's edge.
fn covered_by_higher_layer(ctx: &egui::Context, card_layer: egui::LayerId, at: Pos2) -> bool {
    ctx.layer_id_at(at).is_some_and(|top| top != card_layer)
}

/// The title a folded card shows: the front tab of its first tab group that
/// has tabs, else the first tab, else "Panels".
fn front_tab_title<T: CardTab>(card: &DockCard<T>) -> String {
    card.tabs
        .main_surface()
        .iter()
        .filter_map(|node| node.get_leaf())
        .find(|leaf| !leaf.tabs.is_empty())
        .and_then(|leaf| leaf.tabs.get(leaf.active.0).or_else(|| leaf.tabs.first()))
        .map(|tab| tab.title())
        .unwrap_or_else(|| "Panels".to_owned())
}

/// True while the cards must ignore the pointer.
fn cards_inert(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.top_modal_layer().is_some())
        || ctx
            .memory(|m| m.data.get_temp::<bool>(inert_id()))
            .unwrap_or(false)
}

/// Everything the shell reads for one card this frame. The host fills it in.
#[derive(Clone, Copy, Debug)]
pub struct CardInput<'a> {
    /// The free region the card lives in (the window area, inset).
    pub free: Rect,
    /// The card's resolved rectangle before this frame's drag or resize.
    pub rect: Rect,
    /// Every resolved card, for the snap. The shell skips this card's own id.
    pub others: &'a [ResolvedCard],
    /// The narrowest the card may be: the host's minimum for its tabs.
    pub min_width: f32,
    /// The surface colour the card fills with, before translucency.
    pub surface: Color32,
    /// How see-through the fill is: 0 solid, 1 fully see-through. Clamped.
    pub translucency: f32,
    /// Whether the card asks for the blurred backdrop behind it.
    pub blur: bool,
    /// The theme's colours for the shared floating look.
    pub colors: FloatingColors,
    /// The accent colour for the snap guides.
    pub accent: Color32,
    /// Which layer the card draws in. The host picks it.
    pub layer: Layer,
    /// The z value a click on this card gives it. The outcome says what
    /// the next one is.
    pub next_z: u32,
    /// The window's inner rectangle in points. `None` falls back on the
    /// screen's content rectangle for the release test, and gives no OS position.
    pub window: Option<Rect>,
    /// True when another surface (a row's own menu) owns this frame's right
    /// click, so the card must not open its menu too.
    pub secondary_claimed: bool,
}

/// A request to stack this card beside another card. The host carries it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackRequest {
    pub card: CardId,
    pub target: CardId,
    pub above: bool,
}

/// What the host applies after a card is shown.
pub struct CardOutcome {
    /// The card's rectangle at the end of this frame.
    pub rect: Rect,
    /// A width change this frame, for the width group to follow.
    pub width_update: Option<(CardId, f32)>,
    /// A snap that landed the card beside another card, to stack.
    pub stack_request: Option<StackRequest>,
    /// True on the frame the card became its own OS window.
    pub detached_now: bool,
    /// The next free z value. The host keeps it for the next card.
    pub next_z: u32,
    /// The right-click menu's response, when the menu was open this frame.
    pub menu_response: Option<egui::InnerResponse<()>>,
}

/// Shows one dock card and handles its pointer. See the module docs.
///
/// `body` runs inside the card while it is open (not while it is folded).
/// `menu` runs inside the right-click menu. Both get the card, so the host
/// can change its tabs and fields.
pub fn show_card<T: CardTab>(
    ctx: &egui::Context,
    card: &mut DockCard<T>,
    input: &CardInput<'_>,
    body: impl FnOnce(&mut egui::Ui, &mut DockCard<T>),
    menu: impl FnOnce(&mut egui::Ui, &mut DockCard<T>),
) -> CardOutcome {
    let free = input.free;
    let min_width = input.min_width;
    let accent = input.accent;
    let colors = input.colors;
    let radius = floating_surface::corner_radius();
    let translucency = input.translucency.clamp(0.0, 1.0);
    let card_id = card.id;
    let others: Vec<ResolvedCard> = input
        .others
        .iter()
        .copied()
        .filter(|other| other.id != card_id)
        .collect();

    let mut rect = input.rect;
    let mut width_update = None;
    let mut stack_request = None;
    let mut detached_now = false;
    let mut next_z = input.next_z;

    let pointer = ctx.input(|i| i.pointer.latest_pos().or(i.pointer.hover_pos()));
    let pointer_pressed = ctx.input(|i| i.pointer.primary_pressed());
    let press_origin = ctx.input(|i| i.pointer.press_origin());
    let pointer_released = ctx.input(|i| i.pointer.primary_released());
    let secondary_clicked = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary));

    // A drag in progress keeps the card under the pointer.
    if let (Some(origin), Some(start), Some(at)) =
        (card.drag_origin, card.drag_pointer_origin, pointer)
    {
        rect = origin.translate(at - start);
    }

    // Inert: a drag or resize already running ends here, where the card is
    // drawn. Its anchor becomes a free one at that spot, so nothing snaps.
    let inert = cards_inert(ctx);
    if inert {
        if card.drag_origin.is_some() {
            card.anchor = CardAnchor {
                h: HAnchor::Left(rect.left() - free.left()),
                v: VAnchor::Top(rect.top() - free.top()),
            };
        }
        card.drag_origin = None;
        card.drag_pointer_origin = None;
        card.resize_origin = None;
        card.resize_edge = None;
        card.resize_pointer_origin = None;
    }

    let docked_left = (rect.left() - free.left()).abs() <= 1.0;
    let docked_right = (rect.right() - free.right()).abs() <= 1.0;
    let folded = card.collapsed;
    let pointer_resize_edge =
        pointer.and_then(|at| resize_edge_at(rect, docked_left, docked_right, folded, at));
    // A press under a menu or popup that sits above this card belongs to that
    // surface, so it starts no resize.
    let card_layer = egui::LayerId::new(input.layer.order(), card_area_id(card_id));
    let press_covered = press_origin
        .or(pointer)
        .is_some_and(|at| covered_by_higher_layer(ctx, card_layer, at));
    // The card's state before a resize starts this frame, so a press that a
    // widget in the body takes can undo the start (see below).
    let mut started_resize = None;
    if pointer_pressed && !inert && !press_covered && card.resize_edge.is_none() {
        if let Some(edge) = pointer_resize_edge {
            started_resize = Some((rect, card.width, card.anchor, card.manual_height));
            card.resize_origin = Some(rect);
            card.resize_pointer_origin = press_origin.or(pointer);
            card.resize_edge = Some(edge);
        }
    }

    // The resize itself: width anchored to the side it does not move, and
    // the bottom edge held at the minimum height.
    if let (Some(edge), Some(origin), Some(at), Some(press)) = (
        card.resize_edge,
        card.resize_origin,
        pointer,
        card.resize_pointer_origin,
    ) {
        let delta = at - press;
        match edge {
            CardResizeEdge::Left | CardResizeEdge::BottomLeft => {
                card.width =
                    (origin.width() - delta.x).clamp(min_width, free.width().max(min_width));
                if !docked_right && card.width_group.is_none() {
                    card.anchor.h = HAnchor::Left(
                        (origin.left() + delta.x - free.left())
                            .clamp(0.0, (free.width() - card.width).max(0.0)),
                    );
                }
            }
            CardResizeEdge::Right | CardResizeEdge::BottomRight => {
                card.width =
                    (origin.width() + delta.x).clamp(min_width, free.width().max(min_width));
                if !docked_left && card.width_group.is_none() {
                    card.anchor.h = HAnchor::Left(
                        (origin.left() - free.left())
                            .clamp(0.0, (free.width() - card.width).max(0.0)),
                    );
                }
            }
            CardResizeEdge::Bottom => {}
        }
        if !card.collapsed
            && matches!(
                edge,
                CardResizeEdge::Bottom | CardResizeEdge::BottomLeft | CardResizeEdge::BottomRight
            )
        {
            card.manual_height =
                Some((origin.height() + delta.y).clamp(MIN_HEIGHT, free.height().max(MIN_HEIGHT)));
        }
        let left = match edge {
            CardResizeEdge::Left | CardResizeEdge::BottomLeft => origin.left() + delta.x,
            _ => origin.left(),
        };
        rect = Rect::from_min_size(
            pos2(left, origin.top()),
            vec2(card.width, card.manual_height.unwrap_or(origin.height())),
        );
        if matches!(
            edge,
            CardResizeEdge::Left
                | CardResizeEdge::Right
                | CardResizeEdge::BottomLeft
                | CardResizeEdge::BottomRight
        ) {
            width_update = Some((card.id, card.width));
        }
    }
    // Only an edge that is already resizing sets the cursor here. A hovered
    // handle sets its own cursor inside the area, so a scroll bar in the edge
    // zone does not show a resize cursor.
    if let (false, Some(edge)) = (inert, card.resize_edge) {
        ctx.set_cursor_icon(cursor_for(edge));
    }

    let shown = egui::Area::new(card_area_id(card_id))
        .order(input.layer.order())
        .fixed_pos(rect.min)
        // The card owns exactly its resolved rectangle: Area's default
        // screen clamp would fight an edge resize.
        .constrain(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            let shadow_painter = ui.painter().with_clip_rect(ctx.content_rect());
            shadow_painter.add(floating_surface::shadow(&colors).as_shape(rect, radius));
            floating_backdrop::request(ui, input.blur, rect);
            let fill = floating_surface::fill(input.surface, translucency);
            ui.painter().rect_filled(rect, radius, fill);
            floating_surface::paint_edge(ui.painter(), rect, &colors);

            let strip = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE_STRIP));
            let drag = ui.interact(
                strip,
                ui.scope_id().with("title_drag"),
                egui::Sense::click_and_drag(),
            );
            if !inert && drag.double_clicked_by(egui::PointerButton::Primary) {
                card.collapsed = !card.collapsed;
            }

            let h = RESIZE_HANDLE;
            let left_width = ui.interact(
                Rect::from_min_max(
                    pos2(rect.left(), rect.top() + h),
                    pos2(rect.left() + h, rect.bottom() - h),
                ),
                ui.scope_id().with("resize_width_left"),
                egui::Sense::drag(),
            );
            let right_width = ui.interact(
                Rect::from_min_max(
                    rect.right_top() + vec2(-h, h),
                    rect.right_bottom() - vec2(0.0, h),
                ),
                ui.scope_id().with("resize_width_right"),
                egui::Sense::drag(),
            );
            if !inert
                && (left_width.hovered()
                    || left_width.dragged()
                    || right_width.hovered()
                    || right_width.dragged())
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            }
            let resize_height = ui.interact(
                Rect::from_min_max(
                    pos2(rect.left() + h, rect.bottom() - h),
                    rect.right_bottom() - vec2(h, 0.0),
                ),
                ui.scope_id().with("resize_height"),
                egui::Sense::drag(),
            );
            if !inert && (resize_height.hovered() || resize_height.dragged()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeRow);
            }
            let left_corner = ui.interact(
                Rect::from_min_size(rect.left_bottom() - vec2(0.0, h), vec2(h, h)),
                ui.scope_id().with("resize_corner_left"),
                egui::Sense::drag(),
            );
            let right_corner = ui.interact(
                Rect::from_min_size(rect.right_bottom() - vec2(h, h), vec2(h, h)),
                ui.scope_id().with("resize_corner_right"),
                egui::Sense::drag(),
            );
            if !inert && (left_corner.hovered() || left_corner.dragged()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeSouthWest);
            }
            if !inert && (right_corner.hovered() || right_corner.dragged()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeSouthEast);
            }
            // The handle that took this frame's press, if any. A widget in the
            // body above the handles (a scroll bar) takes the press instead,
            // and then no handle reports it.
            let handle_pressed = if left_corner.is_pointer_button_down_on() {
                Some(CardResizeEdge::BottomLeft)
            } else if right_corner.is_pointer_button_down_on() {
                Some(CardResizeEdge::BottomRight)
            } else if resize_height.is_pointer_button_down_on() {
                Some(CardResizeEdge::Bottom)
            } else if left_width.is_pointer_button_down_on() {
                Some(CardResizeEdge::Left)
            } else if right_width.is_pointer_button_down_on() {
                Some(CardResizeEdge::Right)
            } else {
                None
            };

            if card.collapsed {
                // A folded card shows its front tab's name, left after 8 points
                // and centred up and down in the card, cut with an ellipsis.
                let name_rect = Rect::from_min_max(
                    pos2(rect.left() + 8.0, rect.top()),
                    pos2(rect.right() - 8.0, rect.bottom()),
                );
                let mut name_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(name_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let ink = name_ui.visuals().text_color();
                name_ui.add(
                    egui::Label::new(egui::RichText::new(front_tab_title(card)).color(ink))
                        .truncate(),
                );
            }

            if !card.collapsed {
                let inner = rect.shrink2(vec2(8.0, 14.0));
                let body_rect = Rect::from_min_max(
                    pos2(inner.left(), strip.bottom() + 2.0),
                    pos2(inner.right(), rect.bottom() - 8.0),
                );
                let mut content = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                content.set_min_size(body_rect.size());
                content.set_max_size(body_rect.size());
                body(&mut content, &mut *card);
            }

            if !inert && drag.drag_started_by(egui::PointerButton::Primary) {
                card.drag_origin = Some(rect);
                card.drag_pointer_origin = press_origin.or(pointer);
            }
            (drag, handle_pressed)
        });
    let (title_drag, handle_pressed) = shown.inner;
    let area_response = shown.response;
    // A resize starts only when a card handle took the press. When a widget in
    // the body took it, the card goes back to how it was before this frame.
    // The press frame moves nothing, so the card looks the same either way.
    if let Some((start_rect, width, anchor, manual_height)) = started_resize {
        if handle_pressed.is_none() {
            card.resize_origin = None;
            card.resize_edge = None;
            card.resize_pointer_origin = None;
            card.width = width;
            card.anchor = anchor;
            card.manual_height = manual_height;
            rect = start_rect;
            width_update = None;
        }
    }

    let pointer = ctx.input(|i| i.pointer.latest_pos());
    // The body has drawn by now, so a row's claim in this frame is in place.
    let claimed_in_body = secondary_claimed_this_frame(ctx);
    let secondary_on_card = secondary_clicked
        && !inert
        && !input.secondary_claimed
        && !claimed_in_body
        && pointer.is_some_and(|at| rect.contains(at));
    let menu_response = if inert {
        None
    } else {
        card_menu(ctx, &area_response, secondary_on_card, |ui| {
            menu(ui, &mut *card)
        })
    };

    if !inert && area_response.clicked() {
        card.z = next_z;
        next_z = next_z.saturating_add(1);
    }

    if !inert && title_drag.dragged_by(egui::PointerButton::Primary) {
        if card.drag_origin.is_none() {
            card.drag_origin = Some(rect);
            card.drag_pointer_origin = press_origin.or(pointer);
        }
        if let (Some(origin), Some(start), Some(at)) =
            (card.drag_origin, card.drag_pointer_origin, pointer)
        {
            rect = origin.translate(at - start);
        }
        // The guides show which edges the drop would catch.
        let preview = layout::snap(rect, &others, free);
        surface_snap::paint_snap_guides(ctx, &layout::snap_guides(&preview, &others, free), accent);
    }

    if pointer_released {
        card.resize_origin = None;
        card.resize_edge = None;
        card.resize_pointer_origin = None;
        if card.drag_origin.take().is_some() {
            let window = input.window.unwrap_or_else(|| ctx.content_rect());
            let release_pointer = pointer.unwrap_or_else(|| rect.center());
            if layout::classify_card_release(rect, window, release_pointer) {
                card.detached = true;
                // Popped out at the size it had docked: a fixed height was
                // too short for a tall card and left empty space under a
                // short one's last row.
                card.manual_height = Some(rect.height());
                card.os_pos = input.window.map(|w| w.min + rect.min.to_vec2());
                card.os_place = card.os_pos.is_some();
                detached_now = true;
            } else {
                let snapped = layout::snap(rect, &others, free);
                card.anchor = snapped.anchor;
                stack_request = match (snapped.anchor.h, snapped.anchor.v) {
                    (
                        HAnchor::AlignLeft(horizontal) | HAnchor::AlignRight(horizontal),
                        VAnchor::Below(vertical) | VAnchor::Above(vertical),
                    ) if horizontal == vertical => Some(StackRequest {
                        card: card_id,
                        target: horizontal,
                        above: matches!(snapped.anchor.v, VAnchor::Above(_)),
                    }),
                    _ => None,
                };
            }
            card.drag_pointer_origin = None;
        }
    }

    CardOutcome {
        rect,
        width_update,
        stack_request,
        detached_now,
        next_z,
        menu_response,
    }
}

/// Which edge a pointer on this card's rectangle is over, if any. The
/// corners win over the sides; a docked side has no handle.
fn resize_edge_at(
    rect: Rect,
    docked_left: bool,
    docked_right: bool,
    folded: bool,
    at: Pos2,
) -> Option<CardResizeEdge> {
    let h = RESIZE_HANDLE;
    if folded {
        // A folded card has no bottom edge: its side handles run the full
        // height below the strip, so a corner still widens it and nothing
        // changes its height.
        let left = Rect::from_min_max(
            pos2(rect.left(), rect.top() + h),
            pos2(rect.left() + h, rect.bottom()),
        );
        let right = Rect::from_min_max(
            pos2(rect.right() - h, rect.top() + h),
            pos2(rect.right(), rect.bottom()),
        );
        return if !docked_left && left.contains(at) {
            Some(CardResizeEdge::Left)
        } else if !docked_right && right.contains(at) {
            Some(CardResizeEdge::Right)
        } else {
            None
        };
    }
    let left = Rect::from_min_max(
        pos2(rect.left(), rect.top() + h),
        pos2(rect.left() + h, rect.bottom() - h),
    );
    let right = Rect::from_min_max(
        rect.right_top() + vec2(-h, h),
        rect.right_bottom() - vec2(0.0, h),
    );
    let bottom = Rect::from_min_max(
        pos2(rect.left() + h, rect.bottom() - h),
        rect.right_bottom() - vec2(h, 0.0),
    );
    let bottom_left = Rect::from_min_size(rect.left_bottom() - vec2(0.0, h), vec2(h, h));
    let bottom_right = Rect::from_min_size(rect.right_bottom() - vec2(h, h), vec2(h, h));
    if !docked_left && bottom_left.contains(at) {
        Some(CardResizeEdge::BottomLeft)
    } else if !docked_right && bottom_right.contains(at) {
        Some(CardResizeEdge::BottomRight)
    } else if !docked_left && left.contains(at) {
        Some(CardResizeEdge::Left)
    } else if !docked_right && right.contains(at) {
        Some(CardResizeEdge::Right)
    } else if bottom.contains(at) {
        Some(CardResizeEdge::Bottom)
    } else {
        None
    }
}

fn cursor_for(edge: CardResizeEdge) -> egui::CursorIcon {
    match edge {
        CardResizeEdge::Left | CardResizeEdge::Right => egui::CursorIcon::ResizeColumn,
        CardResizeEdge::Bottom => egui::CursorIcon::ResizeRow,
        CardResizeEdge::BottomLeft => egui::CursorIcon::ResizeSouthWest,
        CardResizeEdge::BottomRight => egui::CursorIcon::ResizeSouthEast,
    }
}

/// The right-click menu of a card: opened by a secondary click on the card,
/// in the shared menu frame and rows. It stays open while its contents are
/// used, and closes when the pointer leaves it.
fn card_menu(
    ctx: &egui::Context,
    response: &egui::Response,
    open_now: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> Option<egui::InnerResponse<()>> {
    let parent_layer = response.layer_id;
    let shown = egui::Popup::context_menu(response)
        .open_memory(open_now.then_some(egui::SetOpenCommand::Bool(true)))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(crate::menu_rows::menu_frame(ctx))
        .style(crate::menu_rows::menu_card_style)
        .show(add_contents);
    if let Some(shown) = &shown {
        // A menu opened from a card is in the same layer as the card: keep
        // it directly above, so the card cannot paint over the menu.
        crate::layers::keep_above(ctx, parent_layer, shown.response.layer_id);
    }
    shown
}
