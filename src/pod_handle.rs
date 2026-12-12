//! The parts of a sliding pod that open it, shared by both ribbons: the name
//! strip, which opens or closes the pod, and the side arrow that shows the
//! pod hides commands.

use crate::glyphs;
use egui::{Color32, Id, Pos2, Rect, Role, Sense, WidgetInfo};

/// What a pod's handle saw this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HandleResponse {
    /// The name strip or the arrow is under the pointer.
    pub hovered: bool,
    /// The name strip or the arrow was clicked.
    pub clicked: bool,
}

/// The name strip and arrow of one pod, drawn and read the same way by every ribbon.
pub(crate) struct PodHandle {
    /// The group's label, as read by a screen reader.
    pub label: &'static str,
    /// The pod's rectangle this frame.
    pub rect: Rect,
    /// The id of the name strip.
    pub name_id: Id,
    /// The id of the arrow.
    pub arrow_id: Id,
    /// The name strip's width, scaled.
    pub strip_w: f32,
    /// The space the arrow's zone sits in from the pod's right edge, scaled.
    pub tail: f32,
    /// The arrow's zone width, scaled.
    pub cue_w: f32,
    /// The text scale.
    pub scale: f32,
    /// The height where the arrow's ink is centred.
    pub icon_mid_y: f32,
    /// The arrow at rest: the name strip's text colour.
    pub color: Color32,
    /// The target row hides some of its commands.
    pub hides: bool,
    /// The name strip is a toggle for a screen reader.
    pub hides_at_rest: bool,
    /// The pod is open.
    pub open: bool,
    /// The pod shows only its name and arrow.
    pub bare: bool,
}

impl PodHandle {
    /// The name strip's rectangle.
    pub(crate) fn strip(&self) -> Rect {
        let width = self.rect.width();
        Rect::from_min_size(
            self.rect.min,
            egui::vec2(self.strip_w.min(width.max(0.0)), self.rect.height()),
        )
    }

    /// The arrow's click zone.
    fn zone(&self) -> Rect {
        let width = self.rect.width();
        let arrow_centre_x = if self.bare {
            self.rect.left() + self.strip_w + (width - self.strip_w).max(0.0) / 2.0
        } else {
            self.rect.right() - (self.tail + self.cue_w / 2.0)
        };
        Rect::from_center_size(
            Pos2::new(arrow_centre_x, self.rect.center().y),
            egui::vec2(self.cue_w, self.rect.height()),
        )
    }

    /// Registers the name strip and the arrow. Call after the pod's commands.
    pub(crate) fn interact(&self, ui: &egui::Ui) -> HandleResponse {
        let name = ui.interact(self.strip(), self.name_id, Sense::click());
        let open = self.open;
        let label = self.label;
        let hides_at_rest = self.hides_at_rest;
        name.widget_info(|| {
            if hides_at_rest {
                WidgetInfo::selected(Role::Button, true, open, label)
            } else {
                WidgetInfo::labeled(Role::Button, true, label)
            }
        });
        // The arrow is pointer and touch only: the name strip is the one Tab stop.
        let arrow = self.hides.then(|| {
            let a = ui.interact(self.zone(), self.arrow_id, Sense::CLICK);
            a.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Show all {} commands", label))
            });
            a
        });
        HandleResponse {
            hovered: name.hovered() || arrow.as_ref().is_some_and(|r| r.hovered()),
            clicked: name.clicked() || arrow.as_ref().is_some_and(|r| r.clicked()),
        }
    }

    /// Paints the arrow at `opacity`.
    pub(crate) fn paint_arrow(&self, ui: &egui::Ui, hovered: bool, opacity: f32) {
        // At rest the arrow is the name strip's text colour; hovered, the
        // theme's strong text. Its ink is 4.5 by 8.5 points at 100% text.
        let base = if hovered {
            ui.visuals().strong_text_color()
        } else {
            self.color
        };
        let zone = self.zone();
        let ink = Rect::from_center_size(
            Pos2::new(zone.center().x, self.icon_mid_y),
            egui::vec2(4.5 * self.scale, 8.5 * self.scale),
        );
        glyphs::side_arrow(
            ui.painter(),
            ink,
            glyphs::Dir::Right,
            base.gamma_multiply(opacity),
            1.2 * self.scale,
        );
    }
}
