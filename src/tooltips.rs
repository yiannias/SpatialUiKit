//! The one place a hover hint is attached (SDB TASK-168, behaviour: tooltips).
//!
//! Panels used to call `on_hover_text` directly, so there was no single point
//! where an app-wide "tooltips on/off" switch could act. A hint now goes through
//! [`ResponseTooltipExt::hover_hint`], which does nothing while the app has
//! tooltips switched off with [`set_enabled`]. Hints are on by default, so an
//! app that never calls [`set_enabled`] behaves exactly as before.
//!
//! The same module holds **stable anchors** (SDB TASK-373, guided onboarding):
//! a widget that a guide may point at records its rectangle under an English
//! key such as `"ribbon.line"` with [`mark_anchor`] (or [`ResponseTooltipExt::
//! anchored_hint`], which also attaches its hint). egui's own widget ids are
//! hashes of where a widget is built, stable between frames but not readable
//! and not stable across releases, so a guide names keys instead. The app can
//! ask for one key to be ringed ([`set_anchor_highlight`]); the ring is painted
//! where the widget is drawn, so it follows the widget into any window. And a
//! hint whose key a guide covers gains a "Show me" link ([`set_show_me_keys`],
//! [`take_show_me`]).

use std::collections::HashMap;

use egui::{
    Color32, Context, Id, Order, Popup, PopupKind, Rect, RectAlign, Response, Sense, Tooltip,
    ViewportId, WidgetText,
};

/// Where a [`hover_hint_beside`](ResponseTooltipExt::hover_hint_beside) hint
/// opens, first to fit wins: right of the menu, left of it, then below it.
const BESIDE_ALIGNS: [RectAlign; 3] = [
    RectAlign::RIGHT_START,
    RectAlign::LEFT_START,
    RectAlign::BOTTOM_START,
];

mod help_bubble;
pub use help_bubble::{
    bubble_ink, close_help_bubble, help_bubble_fill, help_bubbles_enabled, request_help_bubble,
    set_help_bubble_fill, set_help_bubbles, show_help_bubble, show_help_bubble_animated, Clock,
    HelpInk, Motion, Placement, Side, DIAGRAM_HIGHLIGHT, FILL_OPACITY, GLIDE_SECONDS,
    MAX_REACH_UNITS, MIN_APEX_DEGREES, MIN_REACH_UNITS, ONIONSKIN,
};

fn enabled_id() -> Id {
    Id::unique("spatial_ui_kit_tooltips_enabled")
}

/// Switches hover hints on or off for the whole app. Held in egui's temporary
/// memory, so the app sets it from its own saved setting each frame (or when it
/// changes); a fresh context starts with hints on.
pub fn set_enabled(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(enabled_id(), on));
}

/// Whether hover hints are currently shown. `true` until [`set_enabled`] says
/// otherwise.
pub fn enabled(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(enabled_id()))
        .unwrap_or(true)
}

/// Hover hints that respect the app-wide switch. Implemented for [`Response`];
/// each method is the same as the egui method of the matching name when hints
/// are on, and returns the response untouched when they are off.
pub trait ResponseTooltipExt: Sized {
    /// `on_hover_text`, subject to the switch.
    fn hover_hint(self, text: impl Into<WidgetText>) -> Self;
    /// `on_disabled_hover_text`, subject to the switch.
    fn disabled_hover_hint(self, text: impl Into<WidgetText>) -> Self;
    /// [`hover_hint`](Self::hover_hint) for a hint about a menu: it opens beside
    /// `menu_rect` (right side first, then left, else below) and never covers
    /// it. Same look and delay as `hover_hint`; hovering this widget shows it.
    fn hover_hint_beside(self, text: impl Into<WidgetText>, menu_rect: Rect) -> Self;
    /// [`hover_hint_beside`](Self::hover_hint_beside) for a disabled widget, as
    /// [`disabled_hover_hint`](Self::disabled_hover_hint) is to `hover_hint`.
    fn disabled_hover_hint_beside(self, text: impl Into<WidgetText>, menu_rect: Rect) -> Self;
    /// [`hover_hint`](Self::hover_hint) for a widget with a stable anchor key:
    /// records the anchor ([`mark_anchor`]) and, when the app has listed the
    /// key with [`set_show_me_keys`], adds a "Show me" link under the text.
    fn anchored_hint(self, key: &str, text: impl Into<WidgetText>) -> Self;
    /// [`hover_hint`](Self::hover_hint) with a help bubble: when the app has
    /// turned bubbles on ([`set_help_bubbles`]), hovering this widget draws a
    /// bubble beside it that holds `text` and a diagram `paint` draws into a
    /// fixed box `diagram` text heights big; when bubbles are off, the plain
    /// `text` shows as `hover_hint` does. Subject to the app-wide switch.
    fn hover_hint_with_diagram(
        self,
        text: impl Into<String>,
        diagram: egui::Vec2,
        paint: impl FnOnce(&egui::Painter, Rect, &HelpInk),
    ) -> Self;
    /// [`hover_hint_with_diagram`](Self::hover_hint_with_diagram) for a diagram
    /// that may animate: `paint` is given the [`Clock`] (seconds since the
    /// bubble opened, and whether motion is reduced) and returns whether it is
    /// [`Motion::Animated`]. The bubble starts over each time it opens. Still
    /// diagrams cost nothing extra. Subject to the same switches.
    fn hover_hint_with_animation(
        self,
        text: impl Into<String>,
        diagram: egui::Vec2,
        paint: impl FnOnce(&egui::Painter, Rect, &HelpInk, Clock) -> Motion,
    ) -> Self;
}

impl ResponseTooltipExt for Response {
    fn hover_hint(self, text: impl Into<WidgetText>) -> Self {
        if enabled(&self.ctx) {
            self.on_hover_text(text)
        } else {
            self
        }
    }

    fn disabled_hover_hint(self, text: impl Into<WidgetText>) -> Self {
        if enabled(&self.ctx) {
            self.on_disabled_hover_text(text)
        } else {
            self
        }
    }

    fn hover_hint_beside(self, text: impl Into<WidgetText>, menu_rect: Rect) -> Self {
        if enabled(&self.ctx) {
            let open = self.enabled() && Tooltip::should_show_tooltip(&self, true);
            beside_hint(&self, menu_rect, text.into(), open);
        }
        self
    }

    fn disabled_hover_hint_beside(self, text: impl Into<WidgetText>, menu_rect: Rect) -> Self {
        if enabled(&self.ctx) {
            let open = !self.enabled() && Tooltip::should_show_tooltip(&self, true);
            beside_hint(&self, menu_rect, text.into(), open);
        }
        self
    }

    fn anchored_hint(self, key: &str, text: impl Into<WidgetText>) -> Self {
        mark_anchor(&self.ctx, key, self.rect);
        if !enabled(&self.ctx) {
            return self;
        }
        if !show_me_covers(&self.ctx, key) {
            return self.on_hover_text(text);
        }
        let ctx = self.ctx.clone();
        let key = key.to_owned();
        let text = text.into();
        // A tooltip holding a link is interactive in egui: it stays open while
        // the pointer travels into it.
        self.on_hover_ui(move |ui| {
            ui.label(text);
            if ui.link("Show me").clicked() {
                ctx.data_mut(|d| d.insert_temp(show_me_request_id(), key.clone()));
            }
        })
    }

    fn hover_hint_with_diagram(
        self,
        text: impl Into<String>,
        diagram: egui::Vec2,
        paint: impl FnOnce(&egui::Painter, Rect, &HelpInk),
    ) -> Self {
        self.hover_hint_with_animation(text, diagram, move |painter, rect, ink, _clock| {
            paint(painter, rect, ink);
            Motion::Still
        })
    }

    fn hover_hint_with_animation(
        self,
        text: impl Into<String>,
        diagram: egui::Vec2,
        paint: impl FnOnce(&egui::Painter, Rect, &HelpInk, Clock) -> Motion,
    ) -> Self {
        if !enabled(&self.ctx) {
            return self;
        }
        let text: String = text.into();
        if !help_bubbles_enabled(&self.ctx) {
            return self.on_hover_text(text);
        }
        if self.hovered() {
            help_bubble::draw_hover(&self.ctx, self.rect, self.id, &text, diagram, paint);
        } else {
            help_bubble::forget_hover_opened(&self.ctx, self.id);
        }
        self
    }
}

/// Paints a hint beside `menu_rect` while `open`, with the tooltip's look and
/// gap. Returns the hint's rectangle when it was drawn.
fn beside_hint(response: &Response, menu_rect: Rect, text: WidgetText, open: bool) -> Option<Rect> {
    Popup::from_response(response)
        .kind(PopupKind::Tooltip)
        .anchor(menu_rect)
        .align(RectAlign::RIGHT_START)
        .align_alternatives(&BESIDE_ALIGNS)
        .gap(4.0)
        .width(response.ctx.global_style().spacing.tooltip_width)
        .sense(Sense::hover())
        .open(open)
        .show(|ui| {
            ui.style_mut().interaction.selectable_labels = false;
            ui.add(egui::Label::new(text));
        })
        .map(|inner| inner.response.rect)
}

/// Where a stable anchor was last drawn, and in which window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub rect: Rect,
    pub viewport: ViewportId,
}

/// Every anchor recorded so far: key -> (rect, window, that window's frame).
#[derive(Clone, Default)]
struct Anchors(HashMap<String, (Rect, ViewportId, u64)>);

fn anchors_id() -> Id {
    Id::unique("spatial_ui_kit_anchors")
}

fn highlight_id() -> Id {
    Id::unique("spatial_ui_kit_anchor_highlight")
}

fn show_me_keys_id() -> Id {
    Id::unique("spatial_ui_kit_show_me_keys")
}

fn show_me_request_id() -> Id {
    Id::unique("spatial_ui_kit_show_me_request")
}

/// Records that the widget known by `key` is drawn at `rect` in the window
/// being drawn now. Call it every frame the widget is drawn. If the app has
/// asked for this key to be ringed, the ring is painted here.
pub fn mark_anchor(ctx: &Context, key: &str, rect: Rect) {
    let viewport = ctx.viewport_id();
    let frame = ctx.cumulative_frame_nr_for(viewport);
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Anchors>(anchors_id())
            .0
            .insert(key.to_owned(), (rect, viewport, frame));
    });
    let highlight = ctx.data(|d| d.get_temp::<Option<AnchorHighlight>>(highlight_id()));
    if let Some(h) = highlight.flatten().filter(|h| h.key == key) {
        paint_ring(ctx, rect, &h);
    }
}

/// Where `key` was drawn this frame or the one before, if it was. An anchor
/// its window stopped drawing goes stale after one frame of that window.
pub fn anchor(ctx: &Context, key: &str) -> Option<Anchor> {
    let (rect, viewport, frame) = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Anchors>(anchors_id())
            .0
            .get(key)
            .copied()
    })?;
    (ctx.cumulative_frame_nr_for(viewport) <= frame + 1).then_some(Anchor { rect, viewport })
}

/// The ring a guide puts round its target: a stroke of `color` with a small
/// numbered badge, so the target reads by outline and number, not colour.
#[derive(Clone, Debug, PartialEq)]
pub struct AnchorHighlight {
    pub key: String,
    /// The badge text (the step number); empty for no badge.
    pub badge: String,
    pub color: Color32,
    /// The badge text colour on `color`.
    pub on_color: Color32,
    /// The layer order the ring draws in; the app decides (above its target).
    pub order: Order,
}

/// Rings the anchor named in `highlight` wherever it is drawn; `None` clears.
pub fn set_anchor_highlight(ctx: &Context, highlight: Option<AnchorHighlight>) {
    ctx.data_mut(|d| d.insert_temp(highlight_id(), highlight));
}

fn paint_ring(ctx: &Context, rect: Rect, h: &AnchorHighlight) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        h.order,
        Id::unique("spatial_ui_kit_anchor_ring"),
    ));
    let ring = rect.expand(2.0);
    painter.rect_stroke(
        ring,
        4.0,
        egui::Stroke::new(2.0, h.color),
        egui::StrokeKind::Outside,
    );
    if !h.badge.is_empty() {
        let center = ring.left_top();
        painter.circle_filled(center, 8.0, h.color);
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            &h.badge,
            egui::FontId::proportional(10.0),
            h.on_color,
        );
    }
}

/// The anchor keys whose hints carry a "Show me" link (empty: none). The app
/// sets this every frame from its guides, and empties it when guides are off.
pub fn set_show_me_keys(ctx: &Context, keys: Vec<String>) {
    ctx.data_mut(|d| d.insert_temp(show_me_keys_id(), keys));
}

fn show_me_covers(ctx: &Context, key: &str) -> bool {
    ctx.data(|d| {
        d.get_temp::<Vec<String>>(show_me_keys_id())
            .is_some_and(|keys| keys.iter().any(|k| k == key))
    })
}

/// The anchor key whose "Show me" link was clicked since the last call.
pub fn take_show_me(ctx: &Context) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp::<String>(show_me_request_id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_are_on_until_switched_off_and_back_on() {
        let ctx = Context::default();
        assert!(enabled(&ctx));
        set_enabled(&ctx, false);
        assert!(!enabled(&ctx));
        set_enabled(&ctx, true);
        assert!(enabled(&ctx));
    }

    /// A hint can be attached with the switch on or off without panicking, and
    /// the response it returns is the same widget's.
    #[test]
    fn the_response_is_returned_either_way() {
        let ctx = Context::default();
        for on in [true, false] {
            set_enabled(&ctx, on);
            ctx.run_ui(Default::default(), |ui| {
                let plain = ui.label("x");
                let id = plain.id;
                let hinted = plain.hover_hint("tip");
                assert_eq!(hinted.id, id);
            })
            .drop_without_applying_deltas();
        }
    }

    /// An anchor is found while its widget is drawn and goes stale once it
    /// is not, and an anchored hint records its widget's rectangle.
    #[test]
    fn anchors_are_fresh_while_drawn_and_stale_after() {
        let ctx = Context::default();
        let mut rect = Rect::NOTHING;
        ctx.run_ui(Default::default(), |ui| {
            let r = ui.button("Line").anchored_hint("ribbon.line", "Line");
            rect = r.rect;
        })
        .drop_without_applying_deltas();
        // Read inside later frames, as an app does.
        let mut seen = Vec::new();
        for _ in 0..2 {
            ctx.run_ui(Default::default(), |ui| {
                seen.push((
                    anchor(ui.ctx(), "ribbon.line"),
                    anchor(ui.ctx(), "ribbon.arc"),
                ));
            })
            .drop_without_applying_deltas();
        }
        // The next frame still knows the last place; one more and it is stale.
        let found = seen[0].0.expect("recorded");
        assert_eq!(found.rect, rect);
        assert_eq!(found.viewport, ViewportId::ROOT);
        assert!(seen[0].1.is_none());
        assert!(seen[1].0.is_none());
    }

    /// The highlight paints a ring and badge only for its own key.
    #[test]
    fn the_highlight_rings_only_its_own_key() {
        let ctx = Context::default();
        let ring_shapes = |key: &str| {
            set_anchor_highlight(
                &ctx,
                Some(AnchorHighlight {
                    key: key.into(),
                    badge: "1".into(),
                    color: Color32::LIGHT_BLUE,
                    on_color: Color32::BLACK,
                    order: Order::Tooltip,
                }),
            );
            let out = crate::layout_output(ctx.run_ui(Default::default(), |ui| {
                let r = ui.button("Line");
                mark_anchor(ui.ctx(), "ribbon.line", r.rect);
            }));
            out.shapes
                .iter()
                .filter(
                    |s| matches!(&s.shape, egui::Shape::Circle(c) if c.fill == Color32::LIGHT_BLUE),
                )
                .count()
        };
        assert!(ring_shapes("ribbon.line") > 0);
        assert_eq!(ring_shapes("ribbon.arc"), 0);
        set_anchor_highlight(&ctx, None);
    }

    /// Paints a beside-hint for `menu` on a screen `screen` big, and returns the
    /// hint's rectangle once the popup has settled over a few frames.
    fn beside_rect(screen: Rect, menu: Rect) -> Option<Rect> {
        let ctx = Context::default();
        let mut out = None;
        for _ in 0..3 {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    let r = ui.put(menu, egui::Label::new("Menu").sense(Sense::hover()));
                    out = beside_hint(&r, menu, "Tip".into(), true);
                },
            )
            .drop_without_applying_deltas();
        }
        out
    }

    fn screen() -> Rect {
        Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))
    }

    /// Near the right edge there is no room on the right, so the hint opens on
    /// the left and clears the menu.
    #[test]
    fn at_the_right_edge_the_hint_opens_left_of_the_menu() {
        let menu = Rect::from_min_size(egui::pos2(700.0, 100.0), egui::vec2(80.0, 200.0));
        let hint = beside_rect(screen(), menu).expect("hint drawn");
        assert!(hint.right() <= menu.left(), "hint {hint:?} covers {menu:?}");
        assert!(screen().contains_rect(hint), "hint {hint:?} off screen");
    }

    /// Near the left edge the hint opens on the right and clears the menu.
    #[test]
    fn at_the_left_edge_the_hint_opens_right_of_the_menu() {
        let menu = Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(80.0, 200.0));
        let hint = beside_rect(screen(), menu).expect("hint drawn");
        assert!(hint.left() >= menu.right(), "hint {hint:?} covers {menu:?}");
        assert!(screen().contains_rect(hint), "hint {hint:?} off screen");
    }

    /// A menu near the bottom of the screen with room on its right keeps the
    /// hint on screen and off the menu.
    #[test]
    fn at_the_bottom_edge_the_hint_stays_on_screen_and_off_the_menu() {
        let menu = Rect::from_min_size(egui::pos2(380.0, 540.0), egui::vec2(40.0, 40.0));
        let hint = beside_rect(screen(), menu).expect("hint drawn");
        assert!(screen().contains_rect(hint), "hint {hint:?} off screen");
        assert!(!hint.intersects(menu), "hint {hint:?} covers {menu:?}");
    }

    /// A full-width menu bar at the top leaves no room on either side, so the
    /// hint opens below it.
    #[test]
    fn with_no_room_beside_the_hint_opens_below() {
        let menu = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 30.0));
        let hint = beside_rect(screen(), menu).expect("hint drawn");
        assert!(hint.top() >= menu.bottom(), "hint {hint:?} covers {menu:?}");
        assert!(screen().contains_rect(hint), "hint {hint:?} off screen");
    }

    /// The disabled variant follows the same rule when its widget is disabled,
    /// and draws nothing while the hint is closed.
    #[test]
    fn a_closed_beside_hint_draws_nothing() {
        let ctx = Context::default();
        let menu = Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(80.0, 200.0));
        let mut drawn = Some(Rect::NOTHING);
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen()),
                ..Default::default()
            },
            |ui| {
                let r = ui.put(menu, egui::Label::new("Menu").sense(Sense::hover()));
                drawn = beside_hint(&r, menu, "Tip".into(), false);
            },
        )
        .drop_without_applying_deltas();
        assert!(drawn.is_none());
    }

    /// Show me keys and the request round-trip; the request is taken once.
    #[test]
    fn show_me_keys_and_request_round_trip() {
        let ctx = Context::default();
        assert!(!show_me_covers(&ctx, "ribbon.line"));
        set_show_me_keys(&ctx, vec!["ribbon.line".into()]);
        assert!(show_me_covers(&ctx, "ribbon.line"));
        assert!(!show_me_covers(&ctx, "ribbon.arc"));
        ctx.data_mut(|d| d.insert_temp(show_me_request_id(), "ribbon.line".to_string()));
        assert_eq!(take_show_me(&ctx).as_deref(), Some("ribbon.line"));
        assert_eq!(take_show_me(&ctx), None);
    }
}
