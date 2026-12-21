//! The sliding version of the main ribbon. Pods that do not fit give up
//! commands, and a pod opens around a pointer that rests on it. The rules are
//! in [`crate::sliding_pods`]; this file draws what they say and feeds them
//! input. With room for everything, every pod, button and frame lands where
//! [`super::ribbon_panel_modules`] puts them.

#[cfg(test)]
mod tests;

use super::{
    button_with_flyout_joined, is_holding, module_frame_at, paint_pod_outline, Join,
    ModuleFrameStyle, PodOutline, PodStyle, RibbonButton, RibbonHost, RibbonModule, GAP,
    LABEL_STRIP_W,
};
use crate::motion::{MotionFamily, Spring};
use crate::pod_handle::{HandleResponse, PodHandle};
use crate::sliding_pods::{
    self, Frame, FrameCommand, FramePod, Input, LeavingPod, Measures, Motion, Pod, Row, Slide, Swap,
};
use egui::{Align, Key, Layout, Modifiers, Pos2, Rect, Sense, UiBuilder};
use std::time::Duration;

/// One command of a sliding pod.
pub enum SlidingItem<'a, A> {
    /// A button, with its fly-out if it has one.
    Button(RibbonButton<A>),
    /// A caller-drawn control `width` points wide. Its actions run only at rest.
    Control {
        width: f32,
        render: Box<dyn FnOnce(&mut egui::Ui) -> Vec<A> + 'a>,
    },
}

/// One pod of the sliding ribbon: a name strip and its commands.
pub struct SlidingPod<'a, A> {
    pub label: &'static str,
    pub items: Vec<SlidingItem<'a, A>>,
    /// Commands this pod keeps before others get spare room.
    pub keep: usize,
    /// Who gets spare room first: lower first.
    pub fill: u32,
    /// Holds controls only: it never gives up room and never opens.
    pub whole: bool,
}

impl<'a, A> From<RibbonModule<'a, A>> for SlidingPod<'a, A> {
    fn from(module: RibbonModule<'a, A>) -> Self {
        match module {
            RibbonModule::Buttons(group) => SlidingPod {
                label: group.label,
                items: group.buttons.into_iter().map(SlidingItem::Button).collect(),
                keep: usize::MAX,
                fill: 1,
                whole: false,
            },
            RibbonModule::Custom {
                label,
                width,
                render,
            } => SlidingPod {
                label,
                items: vec![SlidingItem::Control { width, render }],
                keep: usize::MAX,
                fill: 1,
                whole: true,
            },
        }
    }
}

/// What the host decides each frame for the sliding ribbon.
pub struct SlidingRibbonOptions<'a> {
    /// Room for the whole row, end gaps included.
    pub width: f32,
    /// Pairs of (new pod label, the pod it takes over from).
    pub morphs: &'a [(&'static str, &'static str)],
    /// Per-pod looks, keyed by pod label.
    pub pod_styles: &'a [(&'static str, PodStyle)],
    /// Pods do not open on their own now (a command is under way).
    pub quiet: bool,
    /// Nothing opens or closes (the host has a menu or dialog open).
    pub frozen: bool,
    /// Height of a button's icon centre below its top. `None` is the button's middle.
    pub icon_mid: Option<f32>,
}

/// What the sliding ribbon reports back after drawing.
pub struct SlidingRibbonOutput<A> {
    pub actions: Vec<A>,
    /// The rectangle the pods cover.
    pub rect: egui::Rect,
    /// The pod that is open now, by label.
    pub open: Option<&'static str>,
}

/// The row's sizes at 100 percent: the name strip and tail as the main ribbon
/// lays them out, every gap the row's item spacing.
fn measures(spacing: f32, button_gap: Option<f32>) -> Measures {
    let gap = f64::from(spacing);
    Measures {
        lead: f64::from(LABEL_STRIP_W + GAP),
        tail: f64::from(GAP),
        cue: 10.0,
        bare: 28.0,
        gaps: [gap; 3],
        button_gap: button_gap.map(f64::from),
    }
}

fn item_width<A>(ui: &egui::Ui, item: &SlidingItem<'_, A>, host: &impl RibbonHost) -> f32 {
    match item {
        SlidingItem::Button(button) => host.button_width(ui, button.key, button.label),
        SlidingItem::Control { width, .. } => *width,
    }
}

fn model_of<A>(ui: &egui::Ui, pods: &[SlidingPod<'_, A>], host: &impl RibbonHost) -> Vec<Pod> {
    pods.iter()
        .map(|pod| Pod {
            buttons: pod
                .items
                .iter()
                .map(|item| f64::from(item_width(ui, item, host)))
                .collect(),
            armed: pod
                .items
                .iter()
                .position(|item| matches!(item, SlidingItem::Button(b) if b.selected)),
            keep: pod.keep,
            fill: pod.fill,
            whole: pod.whole,
            id: pod.label,
        })
        .collect()
}

/// The narrowest row the sliding ribbon can open at, end gaps included. Below
/// it the host should move pods to a menu.
pub fn sliding_width_needed<A>(
    ui: &egui::Ui,
    pods: &[SlidingPod<'_, A>],
    host: &impl RibbonHost,
) -> f32 {
    let model = model_of(ui, pods, host);
    let needed = sliding_pods::narrowest_to_open(&model, &measures(ui.spacing().item_spacing.x, host.button_gap()));
    needed as f32 + 2.0 * host.row_end_gap()
}

/// What the sliding ribbon keeps between frames, in egui temp data under the row's id.
#[derive(Clone, Debug, Default)]
struct SlidingState {
    slide: Slide,
    motion: Motion,
    /// Whether the pods stood still when the primary button last went down.
    press_at_rest: bool,
    /// Whether the pods were moving at the last frame.
    moving: bool,
    /// Whether the last press held the open pod. Its commands and name strip then ignore it.
    press_taken: bool,
    /// Clicks, opens and closes found last frame, applied at the start of this one.
    next: Next,
    /// The pod whose name strip had keyboard focus at the last frame.
    focus_pod: Option<usize>,
    /// Whether the keyboard focus ring is drawn.
    ring: bool,
    /// Right edge of the pods in the target row, for the pointer's hit test.
    extent: Option<f32>,
    /// Each pod's look, present pods and leaving ones alike.
    styles: Vec<(&'static str, PodStyle)>,
}

/// Input the drawing found, handed to the rules one frame later.
#[derive(Clone, Debug, Default, PartialEq)]
struct Next {
    clicked: bool,
    /// The pod to open, by label: a pod that is gone by the next frame is ignored.
    open: Option<&'static str>,
    close: bool,
}

/// What one frame's drawing produced: the actions that ran, and what the rules hear next frame.
struct Found<A> {
    actions: Vec<A>,
    next: Next,
}

/// Everything the pod and command drawing reads, fixed for one frame.
struct Cx<'c> {
    ctx: &'c egui::Context,
    host: &'c dyn RibbonHost,
    model: &'c [Pod],
    row: &'c Row,
    rest: &'c Row,
    styles: &'c [(&'static str, PodStyle)],
    row_id: egui::Id,
    m: Measures,
    style: ModuleFrameStyle,
    origin: f32,
    top: f32,
    row_h: f32,
    icon_mid_y: f32,
    moving: bool,
    press_mid_slide: bool,
    press_at_rest: bool,
    /// The press held the open pod: no command, name or arrow takes it.
    press_taken: bool,
    held: bool,
    open: Option<usize>,
    frozen: bool,
    focused: Option<usize>,
    ring: bool,
}

impl Cx<'_> {
    fn style_of(&self, label: &str) -> PodStyle {
        self.styles
            .iter()
            .find(|(l, _)| *l == label)
            .map_or(PodStyle::default(), |(_, s)| *s)
    }
}

/// Takes `key` (no modifiers) from the input, so egui and the host do not see it.
fn take_key(ui: &egui::Ui, key: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

/// Right edge of the target row, absolute.
fn edge_x(origin: f32, row: &Row) -> f32 {
    row.pods
        .last()
        .map_or(origin, |p| origin + (p.x + p.width) as f32)
}

/// The pod's content width: its outer width less the name strip and both gaps.
fn content_w(outer_w: f32) -> f32 {
    (outer_w - LABEL_STRIP_W - 2.0 * GAP).max(0.0)
}

/// Finds which name strip has keyboard focus, and whether its ring shows.
fn focus_pod(
    ctx: &egui::Context,
    names: &[egui::Id],
    st: &mut SlidingState,
    pressed: bool,
    primary_down: bool,
) -> Option<usize> {
    let focused = ctx
        .memory(|m| m.focused())
        .and_then(|f| names.iter().position(|&n| n == f));
    let moved = focused != st.focus_pod;
    if pressed {
        st.ring = false;
    } else if moved && focused.is_some() && !primary_down {
        st.ring = true;
    }
    if focused.is_none() {
        st.ring = false;
    }
    st.focus_pod = focused;
    focused
}

/// The command the pointer will land on once the pods stop: a button of the
/// target row under the pointer, when the pointer is inside the row's height.
fn aimed_command<A>(
    row: &Row,
    model: &[Pod],
    pods: &[SlidingPod<'_, A>],
    m: &Measures,
    pointer: Option<(f64, f64)>,
    row_h: f32,
) -> Option<(usize, usize)> {
    let (x, y) = pointer?;
    if !(0.0..f64::from(row_h)).contains(&y) {
        return None;
    }
    match row.under(model, m, x) {
        Some((p, Some(b), _))
            if matches!(
                pods.get(p).and_then(|pod| pod.items.get(b)),
                Some(SlidingItem::Button(_))
            ) =>
        {
            Some((p, b))
        }
        _ => None,
    }
}

/// The look of every pod drawn this frame: present pods from the options, and
/// leaving pods as they last were.
fn style_table(
    options: &SlidingRibbonOptions<'_>,
    model: &[Pod],
    leaving: &[LeavingPod],
    last: &[(&'static str, PodStyle)],
) -> Vec<(&'static str, PodStyle)> {
    let mut table: Vec<(&'static str, PodStyle)> = model
        .iter()
        .map(|p| {
            let style = options
                .pod_styles
                .iter()
                .find(|(l, _)| *l == p.id)
                .map_or(PodStyle::default(), |(_, s)| *s);
            (p.id, style)
        })
        .collect();
    for l in leaving {
        let style = last
            .iter()
            .find(|(id, _)| *id == l.id)
            .map_or(PodStyle::default(), |(_, s)| *s);
        table.push((l.id, style));
    }
    table
}

/// Draws `groups` as one sliding row. Takes `options.width` of room, and
/// allocates the row's own width (right edge plus end gap) in `ui`.
pub fn ribbon_panel_sliding<A: Clone>(
    ui: &mut egui::Ui,
    row_id: egui::Id,
    mut pods: Vec<SlidingPod<'_, A>>,
    options: &SlidingRibbonOptions<'_>,
    host: &impl RibbonHost,
) -> SlidingRibbonOutput<A> {
    let ctx = ui.ctx().clone();
    // An open kit dropdown freezes the pods too: it is not an egui popup.
    // An open kit dropdown, or a latched click-and-hold pull-down, freezes the pods too.
    let frozen = options.frozen
        || crate::dropdown::dropdown_owns_escape(&ctx)
        || crate::ribbon::flyout_latched(&ctx);
    let now = ui.input(|i| i.time);
    let m = measures(ui.spacing().item_spacing.x, host.button_gap());
    let end_gap = host.row_end_gap();
    let button_h = host.button_size().y;
    let row_h = button_h + 2.0 * GAP;
    let model = model_of(ui, &pods, host);
    let room = f64::from((options.width - 2.0 * end_gap).max(0.0));
    let cursor_left = ui.cursor().left();
    let origin = cursor_left + end_gap;
    let top = ui.cursor().top();

    let mut st: SlidingState = ui.data(|d| d.get_temp(row_id)).unwrap_or_default();
    let rest_row = sliding_pods::rest(&model, &m, room);
    let extent = st.extent.unwrap_or_else(|| edge_x(origin, &rest_row));
    let pods_rect = Rect::from_min_max(Pos2::new(origin, top), Pos2::new(extent, top + row_h));
    let over = ui.rect_contains_pointer(pods_rect);
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|_| over)
        .map(|p| (f64::from(p.x - origin), f64::from(p.y - top)));
    let (pressed, primary_down, primary_released) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
        )
    });
    let focus_before = ctx.memory(|m| m.focused());

    let next = std::mem::take(&mut st.next);
    if pressed {
        st.press_at_rest = !st.moving;
    }
    // A press begun while the pods slid, still down or just let go.
    let press_mid_slide = (primary_down || primary_released) && !st.press_at_rest;
    let names: Vec<egui::Id> = model.iter().map(|p| row_id.with(("name", p.id))).collect();
    let focused = focus_pod(&ctx, &names, &mut st, pressed, primary_down);
    let held = st.slide.is_held();
    let outside_press = pressed && !over;
    let esc_closes = !frozen && held && take_key(ui, Key::Escape);
    let input = Input {
        now,
        pointer,
        button_down: primary_down || frozen || egui::Popup::is_any_open(&ctx),
        moving: st.moving,
        open: if frozen {
            None
        } else {
            next.open
                .and_then(|label| model.iter().position(|p| p.id == label))
        },
        close: !frozen && (next.close || esc_closes || (outside_press && held)),
        quiet: options.quiet,
        clicked: next.clicked,
        pressed: pressed && over && !frozen,
    };
    let row: Row = st.slide.step(&model, &m, room, &input).clone();
    if pressed {
        st.press_taken = st.slide.took_press();
    }
    // Only while the button is down or let go this frame, so hover looks normal after.
    let press_taken = st.press_taken && (primary_down || primary_released);
    // egui gives a press to a widget of the frame before, so the cover has to be there
    // ahead of a press that would hold the pod.
    let late_press = st.slide.may_take_press(now);

    let tuning = crate::motion::family_tuning(&ctx, MotionFamily::Pods);
    let spring = Spring::PODS_REBALANCE.tuned(tuning.bounce, tuning.speed);
    let exit = Spring::SMOOTH.tuned(tuning.bounce, tuning.speed);
    let reduce = crate::motion::reduce_motion(&ctx);
    let swap = Swap {
        morphs: options.morphs,
        exit,
    };
    let frame: Frame = st
        .motion
        .follow_swapping(now, &model, &m, &row, spring, reduce, &swap);
    st.moving = frame.moving;
    if frame.moving || st.motion.fading(now) {
        ctx.request_repaint();
    } else if let Some(wait) = st.slide.wake_after(now) {
        ctx.request_repaint_after(Duration::from_secs_f64(wait));
    }

    let edge = edge_x(origin, &row);
    let width = edge - cursor_left + end_gap;
    let _ = ui.allocate_exact_size(egui::vec2(width.max(1.0), row_h), Sense::hover());

    // A command already held keeps its own pod's outline, so it is not aimed.
    let aimed = if frame.moving || late_press {
        aimed_command(&row, &model, &pods, &m, pointer, row_h).filter(|&(p, b)| {
            !matches!(
                pods.get(p).and_then(|pod| pod.items.get(b)),
                Some(SlidingItem::Button(btn)) if is_holding(&ctx, btn.key)
            )
        })
    } else {
        None
    };
    let styles = style_table(options, &model, &frame.leaving, &st.styles);
    let cx = Cx {
        ctx: &ctx,
        host,
        model: &model,
        row: &row,
        rest: &rest_row,
        styles: &styles,
        row_id,
        m,
        style: host.module_frame_style(),
        origin,
        top,
        row_h,
        icon_mid_y: top + GAP + options.icon_mid.unwrap_or(button_h / 2.0),
        moving: frame.moving,
        press_mid_slide,
        press_at_rest: st.press_at_rest,
        press_taken,
        held,
        open: st.slide.open_pod(),
        frozen: frozen,
        focused,
        ring: st.ring,
    };

    let mut found = Found {
        actions: Vec::new(),
        next: Next::default(),
    };
    let mut slots: Vec<Vec<Option<SlidingItem<'_, A>>>> = pods
        .iter_mut()
        .map(|pod| {
            std::mem::take(&mut pod.items)
                .into_iter()
                .map(Some)
                .collect()
        })
        .collect();

    draw_leaving(ui, &cx, &frame.leaving);
    let mut deferred: Option<PodOutline> = None;
    for (i, fp) in frame.pods.iter().enumerate() {
        let skip = aimed.and_then(|(p, b)| (p == i).then_some(b));
        let outline = draw_pod(ui, &cx, &mut found, i, fp, &mut slots[i], skip);
        if skip.is_some() {
            deferred = Some(outline);
        } else {
            paint_pod_outline(ui, outline);
        }
    }
    if frame.moving || press_taken || late_press {
        let right = origin
            + frame
                .pods
                .iter()
                .map(|p| (p.x + p.width) as f32)
                .fold(0.0, f32::max);
        let cover_h = options
            .pod_styles
            .iter()
            .fold(row_h, |h, (_, s)| h.max(s.outer_height(row_h)));
        let cover = Rect::from_min_max(Pos2::new(origin, top), Pos2::new(right, top + cover_h));
        let _ = ui.interact(cover, row_id.with("cover"), Sense::click_and_drag());
    }
    if let Some((p, b)) = aimed {
        draw_aimed(ui, &cx, &mut found, &frame, p, b, &mut slots[p]);
    }
    if let Some(outline) = deferred {
        paint_pod_outline(ui, outline);
    }

    if found.next != Next::default() || ctx.memory(|m| m.focused()) != focus_before {
        ctx.request_repaint();
    }
    let open = st.slide.open_pod().map(|p| model[p].id);
    st.next = found.next;
    st.extent = Some(edge);
    st.styles = styles;
    ui.data_mut(|d| d.insert_temp(row_id, st));
    SlidingRibbonOutput {
        actions: found.actions,
        rect: Rect::from_min_max(Pos2::new(origin, top), Pos2::new(edge, top + row_h)),
        open,
    }
}

/// Draws the pods that left the row, as empty frames shrinking where they stand.
fn draw_leaving(ui: &mut egui::Ui, cx: &Cx<'_>, leaving: &[LeavingPod]) {
    for l in leaving {
        let w = l.width as f32;
        if w < 0.5 {
            continue;
        }
        let style = cx.style_of(l.id);
        let outer = Rect::from_min_size(
            Pos2::new(cx.origin + l.x as f32, cx.top),
            egui::vec2(w, style.outer_height(cx.row_h)),
        );
        let (_, outline) = module_frame_at(
            ui,
            outer,
            l.id,
            content_w(w),
            cx.row_h,
            cx.style,
            style,
            1.0,
        );
        paint_pod_outline(ui, outline);
    }
}

/// A pod's outer rectangle this frame.
fn pod_outer(cx: &Cx<'_>, fp: &FramePod, style: PodStyle) -> Rect {
    Rect::from_min_size(
        Pos2::new(cx.origin + fp.x as f32, cx.top),
        egui::vec2(fp.width as f32, style.outer_height(cx.row_h)),
    )
}

/// The name strip and arrow of pod `i`, as the mini ribbon reads them.
fn handle_for(cx: &Cx<'_>, i: usize, outer: Rect, hides: bool, bare: bool) -> PodHandle {
    let id = cx.model[i].id;
    let style = cx.style_of(id);
    PodHandle {
        label: id,
        rect: outer,
        name_id: cx.row_id.with(("name", id)),
        arrow_id: cx.row_id.with(("arrow", id)),
        strip_w: LABEL_STRIP_W,
        tail: cx.m.tail as f32,
        cue_w: cx.m.cue as f32,
        scale: 1.0,
        icon_mid_y: cx.icon_mid_y,
        color: style.label_foreground.unwrap_or(cx.style.label_foreground),
        hides,
        hides_at_rest: cx.rest.hides(cx.model, i),
        open: cx.open == Some(i),
        bare,
    }
}

/// Draws pod `i`: its frame, its commands (all but `skip`), then its name strip and
/// arrow. Returns the outline for the caller to paint last.
fn draw_pod<A: Clone>(
    ui: &mut egui::Ui,
    cx: &Cx<'_>,
    found: &mut Found<A>,
    i: usize,
    fp: &FramePod,
    slots: &mut [Option<SlidingItem<'_, A>>],
    skip: Option<usize>,
) -> PodOutline {
    let id = cx.model[i].id;
    let style = cx.style_of(id);
    let outer = pod_outer(cx, fp, style);
    let (_, outline) = module_frame_at(
        ui,
        outer,
        id,
        content_w(outer.width()),
        cx.row_h,
        cx.style,
        style,
        fp.content,
    );
    let visible = ui.is_rect_visible(outer) && outer.width() > 0.5;
    for cmd in &fp.commands {
        if skip == Some(cmd.button) {
            continue;
        }
        if let Some(item) = slots.get_mut(cmd.button).and_then(|s| s.take()) {
            draw_command(ui, cx, found, i, outer, cmd, fp.content, item);
        }
    }
    let hides = cx.row.hides(cx.model, i);
    let bare = cx.row.pods[i].shown.is_empty() && !cx.model[i].buttons.is_empty();
    let handle = handle_for(cx, i, outer, hides, bare);
    // A pod that hides nothing, now or at rest, gets no name strip or arrow.
    let response: HandleResponse = if hides || cx.rest.hides(cx.model, i) {
        handle.interact(ui)
    } else {
        HandleResponse::default()
    };
    if response.clicked && !cx.frozen && !cx.press_taken {
        if cx.held && cx.open == Some(i) {
            found.next.close = true;
        } else if hides || cx.open == Some(i) {
            found.next.open = Some(cx.model[i].id);
        }
    }
    if visible && hides && fp.cue > 0.0 {
        handle.paint_arrow(ui, response.hovered, fp.cue);
    }
    if visible && cx.focused == Some(i) && cx.ring {
        ui.painter().rect_stroke(
            handle.strip().shrink(0.75),
            6.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    outline
}

/// Draws the aimed command last of all, after the cover, so it alone can be hovered.
fn draw_aimed<A: Clone>(
    ui: &mut egui::Ui,
    cx: &Cx<'_>,
    found: &mut Found<A>,
    frame: &Frame,
    pod: usize,
    button: usize,
    slots: &mut [Option<SlidingItem<'_, A>>],
) {
    let Some(fp) = frame.pods.get(pod) else {
        return;
    };
    let Some(cmd) = fp.commands.iter().find(|c| c.button == button) else {
        return;
    };
    let Some(item) = slots.get_mut(button).and_then(|s| s.take()) else {
        return;
    };
    let outer = pod_outer(cx, fp, cx.style_of(cx.model[pod].id));
    draw_command(ui, cx, found, pod, outer, cmd, fp.content, item);
}

/// Counts `acts` as a click of `pod`: they ran, and a held pod that is not this one closes.
fn count<A>(found: &mut Found<A>, cx: &Cx<'_>, pod: usize, acts: Vec<A>) {
    if acts.is_empty() {
        return;
    }
    found.actions.extend(acts);
    found.next.clicked = true;
    if cx.held && cx.open != Some(pod) {
        found.next.close = true;
    }
}

/// Draws one command in its own child `Ui` at its slot, clipped to its pod.
#[allow(clippy::too_many_arguments)]
fn draw_command<A: Clone>(
    ui: &mut egui::Ui,
    cx: &Cx<'_>,
    found: &mut Found<A>,
    pod: usize,
    outer: Rect,
    cmd: &FrameCommand,
    content: f32,
    item: SlidingItem<'_, A>,
) {
    let width = cx.model[pod]
        .buttons
        .get(cmd.button)
        .copied()
        .unwrap_or(0.0) as f32;
    let slot = Rect::from_min_size(
        Pos2::new(outer.left() + cmd.x as f32, outer.top()),
        egui::vec2(width, outer.height()),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .scope_id(cx.row_id.with(("command", cx.model[pod].id, cmd.button)))
            .max_rect(slot)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(outer.intersect(ui.clip_rect()));
    child.set_opacity((cmd.opacity * content).clamp(0.0, 1.0));
    match item {
        SlidingItem::Button(button) => {
            let last = cx.model[pod].buttons.len().saturating_sub(1);
            let left = if cmd.button == 0 {
                Join::Flush
            } else {
                Join::Flare
            };
            let right = if cmd.button == last {
                Join::Flush
            } else {
                Join::Flare
            };
            let acts = draw_button(&mut child, cx, &button, left, right);
            if (cx.moving || cx.press_at_rest) && !cx.press_taken {
                count(found, cx, pod, acts);
            }
        }
        SlidingItem::Control { render, .. } => {
            let acts = render(&mut child);
            if !cx.moving && !cx.press_taken {
                count(found, cx, pod, acts);
            }
        }
    }
}

/// Draws one button. While the pods move, a button only shows (its response is
/// ignored) unless its hold is already running.
fn draw_button<A: Clone>(
    child: &mut egui::Ui,
    cx: &Cx<'_>,
    button: &RibbonButton<A>,
    left: Join,
    right: Join,
) -> Vec<A> {
    let fly = button.flyout.is_some();
    if fly {
        cx.host.set_has_flyout(true);
    }
    if (cx.moving || cx.press_mid_slide || cx.press_taken) && !is_holding(cx.ctx, button.key) {
        let _ = cx.host.icon_button(
            child,
            button.key,
            button.label,
            button.selected,
            button.enabled,
            button.disabled_hint,
        );
        if fly {
            cx.host.set_has_flyout(false);
        }
        return Vec::new();
    }
    let acts = button_with_flyout_joined(child, cx.host, button, left, right);
    if fly {
        cx.host.set_has_flyout(false);
    }
    acts
}
