//! Headless tests for the dock card shell. Each test drives pointer events
//! through `egui::Context::run_ui`, one event batch per frame, and feeds each
//! frame's outcome rectangle back in, the way the host's frame loop does.

use super::*;
use crate::dock_cards::layout::{resolve, window_free_rect, CardBox};
use crate::dock_cards::CardAnchor;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2, RawInput};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TestTab {
    Plain,
    Long,
}

impl CardTab for TestTab {
    fn saved_name(&self) -> String {
        match self {
            TestTab::Plain => "plain",
            TestTab::Long => "long",
        }
        .to_owned()
    }
    fn from_saved_name(name: &str) -> Option<Self> {
        match name {
            "plain" => Some(TestTab::Plain),
            "long" => Some(TestTab::Long),
            _ => None,
        }
    }
    fn title(&self) -> String {
        match self {
            TestTab::Plain => "Plain".to_owned(),
            TestTab::Long => "A very long card name for the fold title".to_owned(),
        }
    }
}

/// Every text the frame paints, with its rectangle.
fn painted_texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &egui::Shape, found: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|s| walk(s, found)),
            egui::Shape::Text(text) => found.push((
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

/// The whole window, in points.
fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 800.0))
}

/// The free region the card lives in: the window inset by the shared gap.
fn free() -> Rect {
    window_free_rect(screen(), 0.0)
}

/// Where the card starts: 300 wide, 200 tall, well clear of every edge.
fn start_rect() -> Rect {
    Rect::from_min_size(pos2(200.0, 200.0), vec2(300.0, 200.0))
}

fn colors() -> FloatingColors {
    FloatingColors {
        card_shadow: Color32::from_rgb(0, 0, 0),
        border_width: 1.0,
        border: Color32::from_rgb(90, 90, 90),
        rim_width: 0.0,
        rim_color: Color32::TRANSPARENT,
    }
}

fn card(rect: Rect) -> DockCard<TestTab> {
    DockCard {
        id: CardId(1),
        tabs: egui_dock::DockState::new(vec![TestTab::Plain]),
        anchor: CardAnchor {
            h: HAnchor::Left(rect.left() - free().left()),
            v: VAnchor::Top(rect.top() - free().top()),
        },
        width: rect.width(),
        manual_height: Some(rect.height()),
        collapsed: false,
        z: 1,
        width_group: None,
        natural_body_h: None,
        drag_origin: None,
        drag_pointer_origin: None,
        resize_origin: None,
        resize_pointer_origin: None,
        resize_edge: None,
        closed_panels: Vec::new(),
        detached: false,
        os_pos: None,
        os_place: false,
    }
}

/// A driver and a card that have run two empty frames. An Area is in egui's
/// sizing pass for its first frames and takes no pointer until it has run
/// them, as it does in the app after the first frame.
fn setup(rect: Rect) -> (Driver, DockCard<TestTab>) {
    let mut run = Driver::new(rect);
    let mut c = card(rect);
    run.frame(&mut c, Vec::new());
    run.frame(&mut c, Vec::new());
    run.bodies = 0;
    (run, c)
}

/// Drives one card through frames. `time` advances 0.05 s a frame, so two
/// clicks two frames apart count as a double click.
struct Driver {
    ctx: egui::Context,
    time: f64,
    rect: Rect,
    bodies: u32,
    /// When true, each frame draws the modal cover before the card, as a
    /// child window does over its parent.
    modal: bool,
    /// When true, the card body claims every right click it sees.
    claim_right_clicks: bool,
    /// When set, a clickable area in a higher layer covers this rectangle, as
    /// a menu or popup does over a card's edge.
    cover: Option<Rect>,
    /// The texts the last frame painted.
    texts: Vec<(String, Rect)>,
    /// When true, the card body holds a real vertical scroll area.
    scroll_body: bool,
}

impl Driver {
    fn new(rect: Rect) -> Self {
        Self {
            ctx: egui::Context::default(),
            time: 0.0,
            rect,
            bodies: 0,
            modal: false,
            claim_right_clicks: false,
            cover: None,
            texts: Vec::new(),
            scroll_body: false,
        }
    }

    fn frame(&mut self, card: &mut DockCard<TestTab>, events: Vec<Event>) -> CardOutcome {
        self.time += 0.05;
        let raw = RawInput {
            screen_rect: Some(screen()),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let rect = self.rect;
        let mut outcome = None;
        let mut bodies = 0;
        let modal = self.modal;
        let claim_right_clicks = self.claim_right_clicks;
        let cover = self.cover;
        let scroll_body = self.scroll_body;
        let output = crate::layout_output(ctx.run_ui(raw, |ui| {
            if modal {
                crate::modal::modal_cover(ui.ctx());
            }
            if let Some(cover) = cover {
                egui::Area::new(egui::Id::NULL.with("test_cover"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(cover.min)
                    .constrain(false)
                    .show(ui.ctx(), |ui| {
                        // Content that fills the cover, so the area's hit rectangle is the cover.
                        let (_, _) = ui.allocate_exact_size(cover.size(), egui::Sense::click());
                    });
            }
            let input = CardInput {
                free: free(),
                rect,
                others: &[],
                min_width: 200.0,
                surface: Color32::from_rgb(40, 40, 40),
                translucency: 0.0,
                blur: false,
                colors: colors(),
                accent: Color32::from_rgb(0, 120, 255),
                layer: Layer::Floating,
                next_z: 2,
                window: Some(screen()),
                secondary_claimed: false,
            };
            outcome = Some(show_card(
                ui.ctx(),
                &mut *card,
                &input,
                |ui, _| {
                    bodies += 1;
                    if claim_right_clicks
                        && ui.ctx().input(|i| i.pointer.button_clicked(PointerButton::Secondary))
                    {
                        claim_secondary_click(ui.ctx());
                    }
                    if scroll_body {
                        scroll_body_ui(ui);
                    } else {
                        ui.label("body");
                    }
                },
                |_, _| {},
            ));
        }));
        self.texts = painted_texts(&output);
        self.bodies += bodies;
        let outcome = outcome.expect("show_card ran");
        self.rect = outcome.rect;
        outcome
    }
}

/// Where the test scroll area's memory is kept for the test to read back.
fn scroll_probe_id() -> egui::Id {
    egui::Id::NULL.with("shell_test.scroll_probe")
}

/// A real scroll area with its bar always shown, as the app's solid bars.
/// It leaves its outer rectangle and its offset in memory for the test.
fn scroll_body_ui(ui: &mut egui::Ui) {
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
    // The scroll area fills this rectangle, and its bar lies at its right edge.
    let outer = ui.max_rect();
    let out = egui::ScrollArea::vertical()
        .id_salt("shell_test_scroll")
        .max_height(100.0)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            for row in 0..40 {
                ui.label(format!("row {row}"));
            }
        });
    let probe = (outer, out.state.unclamped_offset().y);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_probe_id(), probe));
}

/// The scroll area's rectangle (its bar is at the right of it) and its
/// vertical offset, as last drawn.
fn scroll_probe(ctx: &egui::Context) -> (Rect, f32) {
    ctx.data(|d| d.get_temp::<(Rect, f32)>(scroll_probe_id()))
        .expect("the body drew its scroll area")
}

fn hover(pos: Pos2) -> Event {
    Event::PointerMoved(pos)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// The strip is 8 points tall at the card's top edge; this is its middle.
fn strip_point(rect: Rect) -> Pos2 {
    pos2(rect.center().x, rect.top() + 4.0)
}

#[test]
fn the_card_area_is_in_memory_under_card_area_id_after_a_frame() {
    let rect = start_rect();
    let (run, c) = setup(rect);
    let area = run
        .ctx
        .memory(|m| m.area_rect(card_area_id(c.id)));
    assert!(
        area.is_some(),
        "the card's area must be in memory under card_area_id after a frame"
    );
}

#[test]
fn double_click_on_the_strip_folds_and_unfolds() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = strip_point(rect);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![button(at, true)]);
    run.frame(&mut c, vec![button(at, false)]);
    assert!(!c.collapsed, "one click must not fold the card");
    run.frame(&mut c, vec![button(at, true)]);
    run.frame(&mut c, vec![button(at, false)]);
    assert!(c.collapsed, "a double click on the strip folds the card");
}

#[test]
fn dragging_the_strip_moves_and_snaps_to_the_free_edge() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = strip_point(rect);
    // Land 5 points inside the free edge: inside the 48 point window magnet.
    let dx = free().left() + 5.0 - rect.left();
    let to = at + vec2(dx, 0.0);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![button(at, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(!c.detached);
    assert!(c.drag_origin.is_none(), "the drag ends on release");
    // The release stores the snapped anchor; the host lays the card out from it
    // on the next frame, so resolve the anchor the way the host does.
    let placed = resolve(
        &[CardBox {
            id: c.id,
            anchor: c.anchor,
            size: vec2(c.width, out.rect.height()),
        }],
        free(),
    );
    assert!(
        (placed[0].rect.left() - free().left()).abs() < 0.5,
        "snapped to the free edge: free left {}, placed left {}",
        free().left(),
        placed[0].rect.left()
    );
    assert!(
        (out.rect.top() - rect.top()).abs() < 0.5,
        "a sideways drag keeps its height"
    );
}

#[test]
fn dragging_the_right_handle_widens_the_card() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let grip = pos2(rect.right() - 4.0, rect.center().y);
    let to = grip + vec2(60.0, 0.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(
        (out.rect.width() - 360.0).abs() < 0.5,
        "60 points to the right makes it 60 wider, got {}",
        out.rect.width()
    );
    assert_eq!(out.width_update.map(|(id, _)| id), Some(CardId(1)));
    assert!((c.width - 360.0).abs() < 0.5);
}

#[test]
fn dragging_the_bottom_handle_never_goes_under_118() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let grip = pos2(rect.center().x, rect.bottom() - 4.0);
    let to = grip + vec2(0.0, -400.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert_eq!(c.manual_height, Some(MIN_HEIGHT));
    assert!((out.rect.height() - MIN_HEIGHT).abs() < 0.5);
}

/// A press on the scroll bar of a body whose bar lies in the right edge
/// zone must scroll the body, not widen the card.
#[test]
fn a_press_on_a_scroll_bar_in_the_edge_zone_does_not_resize_the_card() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    run.scroll_body = true;
    run.frame(&mut c, Vec::new());
    run.frame(&mut c, Vec::new());
    let (outer, before) = scroll_probe(&run.ctx);
    // The bar sits at the right of the scroll area, at its top: the handle.
    let grip = pos2(outer.right() - 2.0, outer.top() + 8.0);
    assert!(
        grip.x >= rect.right() - RESIZE_HANDLE && grip.x <= rect.right(),
        "the test press must lie in the right edge zone, got {grip:?} on {rect:?}"
    );
    let to = grip + vec2(60.0, 40.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    let (_, after) = scroll_probe(&run.ctx);
    assert!(after > before, "the press should drag the scroll bar: offset {before} -> {after}");
    assert!(
        (out.rect.width() - rect.width()).abs() < 0.5,
        "a press on a scroll bar must not resize the card: {} -> {}",
        rect.width(),
        out.rect.width()
    );
    assert!(c.resize_edge.is_none());
}

/// The plain card edge still resizes when a scroll area sits in the body.
#[test]
fn a_press_on_the_plain_edge_beside_a_scroll_area_still_resizes() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    run.scroll_body = true;
    run.frame(&mut c, Vec::new());
    run.frame(&mut c, Vec::new());
    let grip = pos2(rect.right() - 4.0, rect.center().y);
    let to = grip + vec2(60.0, 0.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(
        (out.rect.width() - 360.0).abs() < 0.5,
        "a press on the plain edge must widen the card, got {}",
        out.rect.width()
    );
}

#[test]
fn a_collapsed_card_does_not_call_the_body() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    c.collapsed = true;
    run.frame(&mut c, Vec::new());
    assert_eq!(run.bodies, 0, "a folded card shows no body");
    c.collapsed = false;
    run.frame(&mut c, Vec::new());
    assert!(run.bodies >= 1, "an open card shows its body");
}

#[test]
fn releasing_outside_the_window_marks_the_card_detached() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = strip_point(rect);
    // Pull the strip up past the top of the window.
    let to = at + vec2(0.0, -400.0);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![button(at, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(
        c.detached,
        "a card dropped outside the window becomes its own window"
    );
    assert!(out.detached_now);
    assert_eq!(
        c.os_pos,
        Some(out.rect.min),
        "the OS position is where the card sat"
    );
    assert!(out.stack_request.is_none());
}

#[test]
fn a_click_on_the_card_raises_its_z() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = pos2(rect.center().x, rect.center().y);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![button(at, true)]);
    let out = run.frame(&mut c, vec![button(at, false)]);
    assert_eq!(c.z, 2, "the click gives the card the input's next z");
    assert_eq!(out.next_z, 3, "the next card gets the value after it");
}

/// Presses the strip and drags it right, then widens the card by its right
/// handle. Checks that neither moved the card, changed its width, or left a
/// drag or resize running.
fn drags_do_nothing(run: &mut Driver, c: &mut DockCard<TestTab>, rect: Rect) {
    let at = strip_point(rect);
    let to = at + vec2(80.0, 0.0);
    run.frame(c, vec![hover(at)]);
    run.frame(c, vec![button(at, true)]);
    run.frame(c, vec![hover(to)]);
    let out = run.frame(c, vec![button(to, false)]);
    assert!(c.drag_origin.is_none(), "no strip drag may start");
    assert!(!c.detached);
    assert!(
        (out.rect.left() - rect.left()).abs() < 0.5 && (out.rect.top() - rect.top()).abs() < 0.5,
        "the strip drag must not move the card: was {rect:?}, now {:?}",
        out.rect
    );

    let grip = pos2(rect.right() - 4.0, rect.center().y);
    let grip_to = grip + vec2(60.0, 0.0);
    run.frame(c, vec![hover(grip)]);
    run.frame(c, vec![button(grip, true)]);
    run.frame(c, vec![hover(grip_to)]);
    let out = run.frame(c, vec![button(grip_to, false)]);
    assert!(c.resize_edge.is_none(), "no resize may start");
    assert!(
        (out.rect.width() - rect.width()).abs() < 0.5,
        "the right handle must not widen the card, got {}",
        out.rect.width()
    );
    assert!(out.width_update.is_none());
}

#[test]
fn a_modal_up_stops_drags_on_the_strip_and_the_right_handle() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    run.modal = true;
    run.frame(&mut c, Vec::new());
    drags_do_nothing(&mut run, &mut c, rect);
}

#[test]
fn set_cards_inert_stops_drags_on_the_strip_and_the_right_handle() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    set_cards_inert(&run.ctx, true);
    drags_do_nothing(&mut run, &mut c, rect);
}

#[test]
fn turning_inert_off_restores_dragging() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    set_cards_inert(&run.ctx, true);
    drags_do_nothing(&mut run, &mut c, rect);
    set_cards_inert(&run.ctx, false);
    let grip = pos2(rect.right() - 4.0, rect.center().y);
    let grip_to = grip + vec2(60.0, 0.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(grip_to)]);
    let out = run.frame(&mut c, vec![button(grip_to, false)]);
    assert!(
        (out.rect.width() - (rect.width() + 60.0)).abs() < 0.5,
        "with inert off the handle widens the card again, got {}",
        out.rect.width()
    );
}

#[test]
fn inert_turning_on_mid_drag_ends_the_drag_without_a_snap_or_detach() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = strip_point(rect);
    let to = at + vec2(80.0, 0.0);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![button(at, true)]);
    let moving = run.frame(&mut c, vec![hover(to)]);
    assert!(c.drag_origin.is_some(), "the drag is running before inert");

    set_cards_inert(&run.ctx, true);
    let ended = run.frame(&mut c, vec![hover(to)]);
    assert!(c.drag_origin.is_none(), "the inert frame ends the drag");
    assert!(!c.detached, "ending a drag inert never detaches");
    assert!(ended.stack_request.is_none(), "and never stacks");
    assert!(
        (ended.rect.left() - moving.rect.left()).abs() < 0.5
            && (ended.rect.top() - moving.rect.top()).abs() < 0.5,
        "the card stays where it was: was {:?}, now {:?}",
        moving.rect,
        ended.rect
    );

    let released = run.frame(&mut c, vec![button(to, false)]);
    assert!(!c.detached);
    assert!(released.stack_request.is_none());
}

#[test]
fn inert_stops_a_right_click_menu_from_opening() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = pos2(rect.center().x, rect.center().y);
    let secondary = |pressed: bool| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    set_cards_inert(&run.ctx, true);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![secondary(true)]);
    let out = run.frame(&mut c, vec![secondary(false)]);
    assert!(out.menu_response.is_none(), "no menu opens while inert");
}

/// Right clicks on the card, one press and one release per click.
fn right_click(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_body_claim_on_a_right_click_stops_the_card_menu() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    run.claim_right_clicks = true;
    let at = pos2(rect.center().x, rect.center().y);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![right_click(at, true)]);
    let out = run.frame(&mut c, vec![right_click(at, false)]);
    assert!(out.menu_response.is_none(), "a row claimed the click, so no card menu");
}

#[test]
fn without_a_claim_a_right_click_opens_the_card_menu() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = pos2(rect.center().x, rect.center().y);
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![right_click(at, true)]);
    let out = run.frame(&mut c, vec![right_click(at, false)]);
    assert!(out.menu_response.is_some(), "no claim, so the card menu opens");
}

#[test]
fn a_claim_lasts_only_for_its_own_frame() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    let at = pos2(rect.center().x, rect.center().y);
    run.claim_right_clicks = true;
    run.frame(&mut c, vec![hover(at)]);
    run.frame(&mut c, vec![right_click(at, true)]);
    let claimed = run.frame(&mut c, vec![right_click(at, false)]);
    assert!(claimed.menu_response.is_none(), "the first click is claimed");
    run.claim_right_clicks = false;
    run.frame(&mut c, vec![right_click(at, true)]);
    let next = run.frame(&mut c, vec![right_click(at, false)]);
    assert!(next.menu_response.is_some(), "the next click without a claim opens the menu");
}

/// A press or release with the given button, for the non-primary tests.
fn button_of(pos: Pos2, pressed: bool, which: PointerButton) -> Event {
    Event::PointerButton {
        pos,
        button: which,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// A press on `grip` covered by a menu in a higher layer, then a drag to
/// `to`. The card must not resize or move, and must not leave a resize running.
fn covered_grip_does_nothing(grip: Pos2, to: Pos2) {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    run.cover = Some(Rect::from_center_size(grip, vec2(40.0, 24.0)));
    run.frame(&mut c, Vec::new());
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(c.resize_edge.is_none(), "a press under a higher layer starts no resize");
    assert!(
        (out.rect.width() - rect.width()).abs() < 0.5
            && (out.rect.height() - rect.height()).abs() < 0.5,
        "a menu over the edge must not resize the card: was {rect:?}, now {:?}",
        out.rect
    );
    assert!(out.width_update.is_none());
}

#[test]
fn a_press_under_a_menu_on_the_bottom_edge_does_not_resize() {
    let rect = start_rect();
    let grip = pos2(rect.center().x, rect.bottom() - 4.0);
    covered_grip_does_nothing(grip, grip + vec2(0.0, -100.0));
}

#[test]
fn a_press_under_a_menu_on_the_right_edge_does_not_resize() {
    let rect = start_rect();
    let grip = pos2(rect.right() - 4.0, rect.center().y);
    covered_grip_does_nothing(grip, grip + vec2(60.0, 0.0));
}

#[test]
fn a_middle_or_right_drag_on_the_strip_does_not_move_the_card() {
    for which in [PointerButton::Middle, PointerButton::Secondary] {
        let rect = start_rect();
        let (mut run, mut c) = setup(rect);
        let at = strip_point(rect);
        let to = at + vec2(80.0, 0.0);
        run.frame(&mut c, vec![hover(at)]);
        run.frame(&mut c, vec![button_of(at, true, which)]);
        run.frame(&mut c, vec![hover(to)]);
        let out = run.frame(&mut c, vec![button_of(to, false, which)]);
        assert!(c.drag_origin.is_none(), "{which:?}: no strip drag may start");
        assert!(
            (out.rect.left() - rect.left()).abs() < 0.5,
            "{which:?}: the card must not move, was {rect:?}, now {:?}",
            out.rect
        );
        // Nothing is held now, so moving the pointer must not move the card.
        let later = run.frame(&mut c, vec![hover(to + vec2(40.0, 0.0))]);
        assert!(
            (later.rect.left() - out.rect.left()).abs() < 0.5,
            "{which:?}: the card must not follow the pointer afterwards"
        );
    }
}

#[test]
fn a_folded_card_does_not_resize_its_height_from_the_bottom() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    c.collapsed = true;
    run.frame(&mut c, Vec::new());
    let grips = [
        pos2(rect.center().x, rect.bottom() - 4.0),
        pos2(rect.left() + 4.0, rect.bottom() - 4.0),
        pos2(rect.right() - 4.0, rect.bottom() - 4.0),
    ];
    for grip in grips {
        let to = grip + vec2(0.0, -100.0);
        run.frame(&mut c, vec![hover(grip)]);
        run.frame(&mut c, vec![button(grip, true)]);
        run.frame(&mut c, vec![hover(to)]);
        let out = run.frame(&mut c, vec![button(to, false)]);
        assert_eq!(c.manual_height, Some(200.0), "grip {grip:?} changed the open height");
        assert!(
            (out.rect.height() - rect.height()).abs() < 0.5,
            "grip {grip:?} changed the folded height to {}",
            out.rect.height()
        );
    }
}

#[test]
fn a_folded_card_keeps_its_right_handle_for_width() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    c.collapsed = true;
    run.frame(&mut c, Vec::new());
    let grip = pos2(rect.right() - 4.0, rect.center().y);
    let to = grip + vec2(60.0, 0.0);
    run.frame(&mut c, vec![hover(grip)]);
    run.frame(&mut c, vec![button(grip, true)]);
    run.frame(&mut c, vec![hover(to)]);
    let out = run.frame(&mut c, vec![button(to, false)]);
    assert!(
        (out.rect.width() - 360.0).abs() < 0.5,
        "a folded card still widens from its right handle, got {}",
        out.rect.width()
    );
}

/// The text the frame paints at `rect`'s strip, by its text.
fn find_text(texts: &[(String, Rect)], text: &str) -> Option<Rect> {
    texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
}

#[test]
fn a_folded_card_shows_its_front_tab_name_left_and_centred() {
    let rect = start_rect();
    let (mut run, mut c) = setup(rect);
    c.collapsed = true;
    run.frame(&mut c, Vec::new());
    let shown = find_text(&run.texts, "Plain").expect("the folded card paints its tab name");
    assert!(
        (shown.left() - (rect.left() + 8.0)).abs() < 1.0,
        "the name starts 8 points in: card left {}, name left {}",
        rect.left(),
        shown.left()
    );
    assert!(
        (shown.center().y - rect.center().y).abs() < 1.5,
        "the name is vertically centred: card centre {}, name centre {}",
        rect.center().y,
        shown.center().y
    );
    assert!((run.rect.height() - rect.height()).abs() < 0.5, "the folded height is unchanged");
}

#[test]
fn a_long_folded_card_name_is_cut_with_an_ellipsis_on_one_line() {
    let rect = Rect::from_min_size(pos2(200.0, 200.0), vec2(150.0, 200.0));
    let mut run = Driver::new(rect);
    let mut c = card(rect);
    c.tabs = egui_dock::DockState::new(vec![TestTab::Long]);
    run.frame(&mut c, Vec::new());
    run.frame(&mut c, Vec::new());
    c.collapsed = true;
    run.frame(&mut c, Vec::new());
    let (text, shown) = run
        .texts
        .iter()
        .find(|(t, _)| t.starts_with("A very"))
        .cloned()
        .expect("the long name is painted");
    // The galley keeps the full text and elides it on screen, so the painted
    // width is what shows the cut: it must fit between the 8 point insets.
    assert!(
        shown.width() <= rect.width() - 16.0 + 0.5,
        "the name is cut to the card's inner width: {}",
        shown.width()
    );
    assert!(shown.right() <= rect.right() - 8.0 + 0.5, "the name stays inside the card");
    assert!(shown.height() < 30.0, "the name is one line");
    assert!(text.starts_with("A very"), "the name is the front tab's title: {text:?}");
}