//! The one place that decides which `egui::Order` a floating surface draws in.
//! Moved from SpatialDrawingBoard's `sdb_ui::layers` (SDB TASK-168, behaviour:
//! layering; moved in TASK-488 step 2). Panels used to pick
//! `Order::Foreground`, `Tooltip` or `Middle` ad hoc, so what sat above what
//! was an accident of each file. A surface now names its role and gets the
//! order for it.
//!
//! Roles, lowest to highest:
//! - [`Layer::Backdrop`]: a screen that covers the drawing but sits *under* the
//!   app's floating furniture (the grey "no drawing loaded" screen).
//! - [`Layer::Floating`]: cards, the ribbon, menus, option popups -- the
//!   app's own floating furniture.
//! - [`Layer::DragFeedback`]: what is painted while something is dragged; it
//!   must sit with the furniture it decorates, never above a dialog.
//! - [`Layer::Modal`]: dialogs that block the window under them.
//! - [`Layer::CursorOverlay`]: the prompt that follows the pointer; above
//!   everything, never interactive.
//! - [`Layer::GuideHighlight`]: the ring a guide puts round its target
//!   (TASK-373); above the target it marks, never interactive.

/// What a floating surface is, which decides how high it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Backdrop,
    Floating,
    DragFeedback,
    Modal,
    CursorOverlay,
    GuideHighlight,
}

/// The order an `egui::Window` draws in unless told otherwise (egui's
/// `Middle`). A surface painted into a plain window's layer (SDB's Command &
/// Status Panel backdrop, for one) names this order.
pub fn default_window_order() -> egui::Order {
    egui::Order::Middle
}

impl Layer {
    /// The egui order this role draws in.
    pub fn order(self) -> egui::Order {
        match self {
            Layer::Backdrop => egui::Order::Middle,
            Layer::Floating | Layer::DragFeedback => egui::Order::Foreground,
            Layer::Modal | Layer::CursorOverlay | Layer::GuideHighlight => egui::Order::Tooltip,
        }
    }
}

/// The order a popup (a dropdown's list, a context menu) opened from a
/// surface in layer `parent` draws in: [`Layer::Floating`]'s, or the parent's
/// own order when that is higher, so a list opened inside a dialog
/// ([`Layer::Modal`]) is not drawn and hit-tested under the dialog. Pair it
/// with [`keep_above`].
pub fn popup_order(parent: egui::LayerId) -> egui::Order {
    parent.order.max(Layer::Floating.order())
}

/// Keeps `popup` drawn, and hit-tested, directly above `parent` when the two
/// share an order (a list in a dialog, or in a floating card), however the
/// parent is clicked or raised. Call it every frame the popup shows. Does
/// nothing when the popup's order is already higher. egui nests sublayers
/// one level deep only.
pub fn keep_above(ctx: &egui::Context, parent: egui::LayerId, popup: egui::LayerId) {
    if parent.order == popup.order && parent != popup {
        ctx.set_sublayer(parent, popup);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_draws_at_least_at_the_floating_order_and_never_below_its_parent() {
        use egui::{Id, LayerId, Order};
        for parent in [Order::Background, Order::Middle, Order::Foreground] {
            assert_eq!(
                popup_order(LayerId::new(parent, Id::NULL)),
                Order::Foreground
            );
        }
        let modal = LayerId::new(Layer::Modal.order(), Id::NULL);
        assert_eq!(popup_order(modal), Layer::Modal.order());
    }

    /// Dialogs and the cursor prompt draw above furniture and drag feedback,
    /// so a card or popup can never cover a dialog.
    #[test]
    fn dialogs_and_the_cursor_prompt_draw_above_furniture() {
        assert!(Layer::Floating.order() > Layer::Backdrop.order());
        for low in [Layer::Floating, Layer::DragFeedback] {
            for high in [Layer::Modal, Layer::CursorOverlay, Layer::GuideHighlight] {
                assert!(high.order() > low.order(), "{high:?} must be above {low:?}");
            }
        }
    }

    /// A plain window's default order is the backdrop's, so a backdrop
    /// painted into it sits under the furniture.
    #[test]
    fn the_default_window_order_is_the_backdrop_order() {
        assert_eq!(default_window_order(), Layer::Backdrop.order());
    }
}
