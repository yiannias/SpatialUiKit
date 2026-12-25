//! The sliding mode of the mini ribbon. Pods give up commands when the room is
//! short, open around a pointer that rests on them, and slide with the kit's
//! pod spring. The rules are in [`crate::sliding_pods`]; this file draws what
//! they say and feeds them input.
//!
//! At 100 percent with room to spare, every pod, command and outline is drawn
//! where [`super::show`] draws it.

use super::{
    apply_surface, kit_button, Entry, GlyphPainter, MiniHost, MiniRibbonGroup, MiniRibbonOutput,
    MiniRibbonStyle, MiniRibbonTheme,
};
use crate::motion::{MotionFamily, Spring};
use crate::pod_handle::{HandleResponse, PodHandle};
use crate::ribbon::{Join, RibbonHost, GAP};
use crate::sliding_pods::{self, Frame, Input, Measures, Motion, Pod, Row, Slide};
use egui::{Align, Color32, EventFilter, Key, Layout, Modifiers, Pos2, Rect, Sense, UiBuilder};
use std::time::Duration;

/// How one group gives up room. Groups not listed keep every command as long as they can.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlidingGroup {
    /// The group's label, as in [`MiniRibbonGroup::label`].
    pub label: &'static str,
    /// Commands this group keeps before others get spare room.
    pub keep: usize,
    /// Who gets spare room first: lower first.
    pub fill: u32,
}

/// What the host decides each frame for the sliding mode.
#[derive(Clone, Copy, Debug)]
pub struct SlidingOptions<'a> {
    /// How each group gives up room. Groups not listed keep every command as long as they can.
    pub groups: &'a [SlidingGroup],
    /// Pods do not open on their own now (a command is under way).
    pub quiet: bool,
    /// Nothing opens or closes (the host has a menu or dialog open).
    pub frozen: bool,
}

impl Default for SlidingOptions<'_> {
    fn default() -> Self {
        Self {
            groups: &[],
            quiet: false,
            frozen: false,
        }
    }
}

/// What the sliding mode keeps between frames, in egui temp data under the
/// caller's id.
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
    /// Clicks, taps and presses found last frame, applied at the start of this one.
    next: Next,
    /// The pod whose name strip had the keyboard focus at the last frame.
    focus_pod: Option<usize>,
    /// The pod the keyboard opened, until it closes or the focus leaves.
    kb_opened: bool,
    /// The keyboard cursor: a pod and one of its commands (by button index).
    cursor: Option<(usize, usize)>,
    /// Whether the keyboard ring is drawn: after a key was used, dropped by a press.
    ring: bool,
    /// Right edge of the pods in the target row, for the pointer's hit test.
    extent: Option<f32>,
}

/// Input the drawing found, handed to the rules one frame later.
#[derive(Clone, Debug, Default, PartialEq)]
struct Next {
    clicked: bool,
    open: Option<usize>,
    close: bool,
}

/// Takes `key` (no modifiers) from the input, so egui and the host do not see it.
fn take_key(ui: &egui::Ui, key: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

/// The cursor's default place in a pod: the armed command when it is shown and
/// enabled, else the first shown enabled command.
fn default_cursor<A>(group: &MiniRibbonGroup<A>, shown: &[usize]) -> Option<usize> {
    let enabled = |b: &usize| group.items.get(*b).is_some_and(|item| item.enabled);
    let armed = group.items.iter().position(|item| item.selected);
    armed
        .filter(|b| shown.contains(b) && enabled(b))
        .or_else(|| shown.iter().copied().find(enabled))
}

/// The fixed style with every length multiplied by the text scale `s`. The
/// caption font is left alone: the host already scales it.
fn scaled_style(style: &MiniRibbonStyle, s: f32) -> MiniRibbonStyle {
    MiniRibbonStyle {
        button_height: style.button_height * s,
        icon_size: style.icon_size * s,
        icon_top: style.icon_top * s,
        caption_pt: style.caption_pt,
        caption_gap: style.caption_gap * s,
        side_pad: style.side_pad * s,
    }
}

/// Draws `groups` in `ui`'s flow, sliding and compressing to fit the width
/// left. Takes the whole available width and its height once, so nothing laid
/// out under the ribbon moves.
#[allow(clippy::too_many_arguments)]
pub fn show_sliding<A: Clone>(
    ui: &mut egui::Ui,
    id: egui::Id,
    groups: &[MiniRibbonGroup<A>],
    style: &MiniRibbonStyle,
    theme: &MiniRibbonTheme,
    glyphs: GlyphPainter<'_>,
    options: &SlidingOptions<'_>,
) -> MiniRibbonOutput<A> {
    // Same scope as `show`: the capsules take the host's surface fill and ink.
    let mut theme = *theme;
    ui.scope(|ui| {
        apply_surface(ui, &mut theme);
        show_sliding_inner(ui, id, groups, style, &theme, glyphs, options)
    })
    .inner
}

/// [`show_sliding`] placed like [`super::show_floating`]: its top left at
/// `top_left`, no layout space taken, `max_width` wide.
#[allow(clippy::too_many_arguments)]
pub fn show_sliding_floating<A: Clone>(
    ui: &mut egui::Ui,
    id: egui::Id,
    top_left: Pos2,
    max_width: f32,
    groups: &[MiniRibbonGroup<A>],
    style: &MiniRibbonStyle,
    theme: &MiniRibbonTheme,
    glyphs: GlyphPainter<'_>,
    options: &SlidingOptions<'_>,
) -> MiniRibbonOutput<A> {
    let s = crate::theme::current_text_scale(ui);
    let row_h = (style.button_height + 2.0 * GAP) * s;
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(Rect::from_min_size(
                top_left,
                egui::vec2(max_width.max(0.0), row_h),
            ))
            .layout(Layout::left_to_right(Align::Min)),
    );
    show_sliding(&mut child, id, groups, style, theme, glyphs, options)
}

#[allow(clippy::too_many_arguments)]
fn show_sliding_inner<A: Clone>(
    ui: &mut egui::Ui,
    id: egui::Id,
    groups: &[MiniRibbonGroup<A>],
    style: &MiniRibbonStyle,
    theme: &MiniRibbonTheme,
    glyphs: GlyphPainter<'_>,
    options: &SlidingOptions<'_>,
) -> MiniRibbonOutput<A> {
    let ctx = ui.ctx().clone();
    // A latched click-and-hold pull-down freezes the pods too, as an open dropdown does.
    let frozen = options.frozen || crate::ribbon::flyout_latched(&ctx);
    let now = ui.input(|i| i.time);
    let s = crate::theme::current_text_scale(ui);
    let style = scaled_style(style, s);
    let gap = GAP * s;
    // `style` is already scaled, so only the gaps are multiplied here.
    let row_h = style.button_height + 2.0 * gap;
    let m = Measures::BASE.scaled(f64::from(s));
    let strip_w = crate::ribbon::LABEL_STRIP_W * s;

    let entries: Vec<Entry> = groups
        .iter()
        .flat_map(|group| group.items.iter())
        .map(|item| Entry {
            id: item.id,
            glyph: item.glyph,
            tooltip: item.tooltip,
        })
        .collect();
    let host = MiniHost {
        entries: &entries,
        style,
        theme: *theme,
        glyphs,
        sliding: true,
        listed: false,
        moving: false,
        aimed: false,
    };

    let pods: Vec<Pod> = groups
        .iter()
        .map(|group| {
            let (keep, fill) = options
                .groups
                .iter()
                .find(|g| g.label == group.label)
                .map_or((usize::MAX, 1), |g| (g.keep, g.fill));
            Pod {
                buttons: group
                    .items
                    .iter()
                    .map(|item| f64::from(host.button_width(ui, item.id, item.label)))
                    .collect(),
                armed: group.items.iter().position(|item| item.selected),
                keep,
                fill,
                whole: false,
                id: group.label,
            }
        })
        .collect();

    // The whole row's rectangle, allocated once: layout space stays the whole row.
    let avail = ui.available_width().max(0.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, row_h), Sense::hover());
    let origin = rect.left() + gap;
    let room = f64::from((rect.width() - gap).max(0.0));
    let mut st: SlidingState = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    // Right edge of the pods in a row: the ribbon's own area ends there.
    let edge_of = |row: &Row| {
        row.pods
            .last()
            .map_or(rect.left(), |p| origin + (p.x + p.width) as f32)
    };
    let extent = st
        .extent
        .unwrap_or_else(|| edge_of(&sliding_pods::rest(&pods, &m, room)));
    let pods_rect = Rect::from_min_max(rect.min, Pos2::new(extent, rect.bottom()));

    let over = ui.rect_contains_pointer(pods_rect);
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|_| over)
        .map(|p| (f64::from(p.x - origin), f64::from(p.y - rect.top())));
    let (pressed, primary_down, primary_released) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
        )
    });

    let next = std::mem::take(&mut st.next);
    if pressed {
        st.press_at_rest = !st.moving;
        // A press puts the keyboard ring and cursor away.
        st.ring = false;
        st.cursor = None;
    }
    let held = st.slide.is_held();
    let outside_press = pressed && !over;

    // Keyboard focus: which pod's name strip has it, and whether it arrived by a key.
    let name_ids: Vec<egui::Id> = groups
        .iter()
        .map(|group| id.with(("name", group.label)))
        .collect();
    let focus_id = ctx.memory(|m| m.focused());
    let focused: Option<usize> = focus_id.and_then(|f| name_ids.iter().position(|&n| n == f));
    let focus_moved = focused != st.focus_pod;
    let by_key = focus_moved && focused.is_some() && !pressed && !primary_down;
    let rest_row = sliding_pods::rest(&pods, &m, room);
    let rest_hides: Vec<bool> = (0..pods.len()).map(|p| rest_row.hides(&pods, p)).collect();
    if focused.is_none() {
        st.cursor = None;
        st.ring = false;
    }
    if let Some(p) = focused {
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(
                name_ids[p],
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    let mut open_req = next.open;
    let mut close_req = next.close;
    if focus_moved && st.kb_opened {
        // Focus left a pod the keyboard opened: it closes (or the next pod opens below).
        close_req = true;
        st.kb_opened = false;
    }
    if by_key && !frozen {
        if let Some(p) = focused {
            st.ring = true;
            if rest_hides[p] {
                open_req = Some(p);
                st.kb_opened = true;
            }
        }
    }
    // Esc closes the held pod and gives up a name strip's focus; the host's own Esc
    // still works when neither holds.
    if !frozen && (focused.is_some() || held) && take_key(ui, Key::Escape) {
        close_req = true;
        st.kb_opened = false;
        st.cursor = None;
        st.ring = false;
        if let Some(p) = focused {
            ctx.memory_mut(|m| m.surrender_focus(name_ids[p]));
        }
    }
    let input = Input {
        now,
        pointer,
        button_down: primary_down || frozen,
        moving: st.moving,
        open: if frozen { None } else { open_req },
        close: !frozen && (close_req || (outside_press && held)),
        quiet: options.quiet,
        clicked: next.clicked,
        pressed: pressed && over && !frozen,
    };
    let row: Row = st.slide.step(&pods, &m, room, &input).clone();
    if pressed {
        st.press_taken = st.slide.took_press();
    }
    // Only while the button is down or let go this frame, so hover looks normal after.
    let ignore_press = st.press_taken && (primary_down || primary_released);
    st.extent = Some(edge_of(&row));
    #[cfg(test)]
    {
        // Test only: each shown command's id and centre, for the pictures' pointer.
        let mut centres: Vec<(&'static str, Pos2)> = Vec::new();
        for (p, placed) in row.pods.iter().enumerate() {
            for (slot, &b) in placed.shown.iter().enumerate() {
                let left = origin + row.command_x(&pods, &m, p, slot) as f32;
                let width = pods[p].buttons[b] as f32;
                let centre = Pos2::new(
                    left + width / 2.0,
                    rect.top() + gap + style.button_height / 2.0,
                );
                if let Some(item) = groups[p].items.get(b) {
                    centres.push((item.id, centre));
                }
            }
        }
        for (p, placed) in row.pods.iter().enumerate() {
            if placed.shown.len() < pods[p].buttons.len() {
                let right = origin + (placed.x + placed.width) as f32;
                centres.push((
                    groups[p].label,
                    Pos2::new(right - 6.0, rect.top() + gap + style.button_height / 2.0),
                ));
            }
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("centres"), centres));
    }
    if st.slide.open_pod().is_none() {
        st.kb_opened = false;
    }

    let tuning = crate::motion::family_tuning(&ctx, MotionFamily::Pods);
    let spring = Spring::PODS_REBALANCE.tuned(tuning.bounce, tuning.speed);
    let reduce = crate::motion::reduce_motion(&ctx);
    let frame: Frame = st.motion.follow(now, &pods, &m, &row, spring, reduce);
    st.moving = frame.moving;
    #[cfg(test)]
    {
        // Test only: each pod's left edge and width this frame, for the pictures' checks.
        let edges: Vec<(&'static str, f32, f32)> = groups
            .iter()
            .zip(&frame.pods)
            .map(|(g, f)| (g.label, origin + f.x as f32, f.width as f32))
            .collect();
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("edges"), edges));
        // And the open pod: an open pod can be as wide as it is at rest.
        let open: Option<&'static str> = st.slide.open_pod().map(|p| groups[p].label);
        ui.ctx().data_mut(|d| d.insert_temp(id.with("open"), open));
    }
    if frame.moving || st.motion.fading(now) {
        ctx.request_repaint();
    } else if let Some(wait) = st.slide.wake_after(now) {
        ctx.request_repaint_after(Duration::from_secs_f64(wait));
    }

    let radius = crate::ribbon::pod_corner_radius(row_h);
    let open = st.slide.open_pod();
    let cue_w = m.cue as f32;
    let tail = m.tail as f32;
    // The command the pointer will be over once the pods stop: the target row's
    // command under it, when the pointer is inside the row's height.
    let aimed: Option<(usize, usize)> = pointer
        .filter(|&(_, y)| (0.0..f64::from(row_h)).contains(&y))
        .and_then(|(x, _)| match row.under(&pods, &m, x) {
            Some((p, Some(b), _)) => Some((p, b)),
            _ => None,
        });
    let mut actions: Vec<A> = Vec::new();
    let mut found = Next::default();
    for (i, (group, pod_frame)) in groups.iter().zip(&frame.pods).enumerate() {
        let width = pod_frame.width as f32;
        let pod_rect = Rect::from_min_size(
            Pos2::new(origin + pod_frame.x as f32, rect.top()),
            egui::vec2(width, row_h),
        );
        let visible = ui.is_rect_visible(pod_rect) && width > 0.5;
        let hides = row.hides(&pods, i);
        let bare = row.pods[i].shown.is_empty() && !pods[i].buttons.is_empty();

        // Fill, name strip, commands, arrow, then the outline last.
        if visible {
            ui.painter().rect_filled(pod_rect, radius, theme.surface);
            let label_w = strip_w.min(width.max(0.0));
            if label_w > 4.0 {
                let r = radius.round().clamp(0.0, u8::MAX as f32) as u8;
                let pill = egui::CornerRadius {
                    nw: r,
                    sw: r,
                    ne: 0,
                    se: 0,
                };
                crate::ribbon::vertical_label_pill(
                    ui,
                    Rect::from_min_size(pod_rect.min, egui::vec2(label_w, row_h)),
                    &group.label.to_uppercase(),
                    theme.label_foreground,
                    theme.label_background,
                    pill,
                    8.6 * s,
                );
            }
        }
        // Keys for the focused pod: the cursor moves among its shown, enabled commands,
        // and Enter or Space runs the one under it.
        let focus_here = focused == Some(i) && !frozen;
        if focus_here {
            let shown: Vec<usize> = row.pods[i]
                .shown
                .iter()
                .copied()
                .filter(|&b| group.items.get(b).is_some_and(|item| item.enabled))
                .collect();
            // The cursor starts only once a key is used: a press has put it away.
            let typed = ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
            });
            let cursor_ok = st.cursor.is_some_and(|(p, b)| p == i && shown.contains(&b));
            if !cursor_ok && (st.ring || typed) {
                st.cursor = default_cursor(group, &row.pods[i].shown).map(|b| (i, b));
            }
            if !shown.is_empty() && st.cursor.is_some() {
                let cur = st
                    .cursor
                    .and_then(|(_, b)| shown.iter().position(|&x| x == b))
                    .unwrap_or(0);
                let last_pos = shown.len() - 1;
                let left = take_key(ui, Key::ArrowLeft);
                let right = take_key(ui, Key::ArrowRight);
                let home = take_key(ui, Key::Home);
                let end = take_key(ui, Key::End);
                let mut pos = cur;
                if home {
                    pos = 0;
                } else if end {
                    pos = last_pos;
                } else if left {
                    pos = pos.saturating_sub(1);
                } else if right {
                    pos = (pos + 1).min(last_pos);
                }
                if left || right || home || end {
                    st.ring = true;
                }
                st.cursor = Some((i, shown[pos]));
            }
            // Enter or Space runs the command under the cursor, if there is one.
            let on_command = st.cursor.is_some_and(|(p, b)| p == i && shown.contains(&b));
            if on_command {
                let enter = take_key(ui, Key::Enter);
                let space = take_key(ui, Key::Space);
                if enter || space {
                    if let Some((_, b)) = st.cursor {
                        actions.push(group.items[b].action.clone());
                        found.clicked = true;
                        st.ring = true;
                    }
                }
            }
        }

        let clip = pod_rect.intersect(ui.clip_rect());
        let last = group.items.len().saturating_sub(1);
        for cmd in &pod_frame.commands {
            let Some(item) = group.items.get(cmd.button) else {
                continue;
            };
            let bw = pods[i].buttons.get(cmd.button).copied().unwrap_or(0.0) as f32;
            let slot = Rect::from_min_size(
                Pos2::new(pod_rect.left() + cmd.x as f32, rect.top()),
                egui::vec2(bw, row_h),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .scope_id(id.with(("command", group.label, cmd.button)))
                    .max_rect(slot)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(clip);
            child.set_opacity(cmd.opacity.clamp(0.0, 1.0));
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
            // Only a command the row lists (shown at rest or by the target) is
            // published to a screen reader; one leaving the row is not.
            let cmd_host = MiniHost {
                listed: row.pods[i].shown.contains(&cmd.button),
                moving: frame.moving || ignore_press,
                aimed: aimed == Some((i, cmd.button)),
                ..host
            };
            // A command the pointer will not reach while the pods move has no
            // flyout, so it neither holds open nor shows the hold hint. A press that
            // held the pod opens no flyout at all.
            let mut button = kit_button(item);
            if ignore_press || (frame.moving && aimed != Some((i, cmd.button))) {
                button.flyout = None;
            }
            let acts = crate::ribbon::button_with_flyout_joined(
                &mut child, &cmd_host, &button, left, right,
            );
            if !acts.is_empty() && st.press_at_rest && !frame.moving && !ignore_press {
                actions.extend(acts);
                found.clicked = true;
                if held && open != Some(i) {
                    found.close = true;
                }
            }
            if focus_here && st.ring && st.cursor == Some((i, cmd.button)) {
                let ring = ui.visuals().selection.stroke;
                child.painter().rect_stroke(
                    Rect::from_center_size(slot.center(), egui::vec2(bw, style.button_height))
                        .shrink(0.75 * s),
                    6.0 * s,
                    egui::Stroke::new(1.5 * s, ring.color),
                    egui::StrokeKind::Inside,
                );
            }
        }

        // Name strip and arrow: a click opens a pod that hides something, or
        // closes the held one.
        let handle = PodHandle {
            label: group.label,
            rect: pod_rect,
            name_id: name_ids[i],
            arrow_id: id.with(("arrow", group.label)),
            strip_w,
            tail,
            cue_w,
            scale: s,
            icon_mid_y: rect.top() + gap + style.icon_top + style.icon_size / 2.0,
            color: theme.label_foreground,
            hides,
            hides_at_rest: rest_hides[i],
            open: open == Some(i),
            bare,
        };
        let HandleResponse { hovered, clicked } = handle.interact(ui);
        if focus_here && st.ring && visible {
            ui.painter().rect_stroke(
                handle.strip().shrink(0.75 * s),
                6.0 * s,
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        if clicked && !frozen && !ignore_press {
            if held && open == Some(i) {
                found.close = true;
            } else if hides || open == Some(i) {
                found.open = Some(i);
            }
        }

        // The side arrow, then the outline.
        if visible && hides && pod_frame.cue > 0.0 {
            handle.paint_arrow(ui, hovered, pod_frame.cue);
        }
        if visible {
            crate::theme::paint_edge(
                ui.painter(),
                pod_rect,
                radius,
                (theme.border_width, theme.border),
                (0.0, Color32::TRANSPARENT),
            );
        }
    }

    // Only the press of a command that ran holds the next frame's click. What was
    // found is applied next frame, so that frame has to run.
    // egui moves the focus when a pass ends, so a Tab shows here one pass later:
    // ask for that pass now, or the pod would wait for the next input.
    if found != Next::default() || ctx.memory(|m| m.focused()) != focus_id {
        ctx.request_repaint();
    }
    st.focus_pod = focused;
    st.next = found;
    ui.data_mut(|d| d.insert_temp(id, st));
    let out_rect = Rect::from_min_max(rect.min, Pos2::new(edge_of(&row), rect.bottom()));
    MiniRibbonOutput {
        actions,
        rect: out_rect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mini_ribbon::MiniRibbonItem;
    use crate::theme::TextScale;

    /// A 100 percent row's height: the button's 40 plus two gaps of 8.
    const ROW_H: f32 = 56.0;

    /// A context at Text Size 100, the size the app starts at.
    fn new_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, TextScale::new(100));
        ctx
    }

    fn theme() -> MiniRibbonTheme {
        MiniRibbonTheme {
            surface: Color32::from_rgb(30, 30, 35),
            border: Color32::from_rgb(0x2B, 0x2C, 0x31),
            border_width: 1.0,
            label_foreground: Color32::from_rgb(0x7F, 0x80, 0x88),
            label_background: Color32::from_rgb(0x2B, 0x2C, 0x31),
            tool_accent: Color32::from_rgb(104, 222, 158),
        }
    }

    fn no_glyphs(_: &egui::Painter, _: &egui::Context, _: Rect, _: &str, _: Color32) -> bool {
        false
    }

    fn item(id: &'static str, label: &'static str, selected: bool) -> MiniRibbonItem<&'static str> {
        MiniRibbonItem {
            id,
            glyph: id,
            label,
            tooltip: "",
            action: id,
            selected,
            enabled: true,
            flyout: Vec::new(),
        }
    }

    /// The Symbol Editor's four groups, with `armed` selected.
    fn symbol_groups(armed: &str) -> Vec<MiniRibbonGroup<&'static str>> {
        let make = |label: &'static str, items: &[(&'static str, &'static str)]| MiniRibbonGroup {
            label,
            items: items
                .iter()
                .map(|&(id, text)| item(id, text, id == armed))
                .collect(),
        };
        vec![
            make(
                "Create",
                &[
                    ("c.line", "line"),
                    ("c.arc", "arc"),
                    ("c.circle", "circle"),
                    ("c.rect", "rectangle"),
                    ("c.spline", "spline"),
                    ("c.point", "point"),
                    ("c.polyline", "polyline"),
                    ("c.text", "text"),
                ],
            ),
            make(
                "Modify",
                &[
                    ("m.move", "move"),
                    ("m.copy", "copy"),
                    ("m.rotate", "rotate"),
                    ("m.mirror", "mirror"),
                    ("m.scale", "scale"),
                    ("m.trim", "trim"),
                    ("m.offset", "offset"),
                    ("m.fillet", "fillet"),
                ],
            ),
            make(
                "Symbol",
                &[("s.a", "pin"), ("s.b", "label"), ("s.c", "value")],
            ),
            make(
                "Edit",
                &[
                    ("e.a", "undo"),
                    ("e.b", "redo"),
                    ("e.c", "cut"),
                    ("e.d", "paste"),
                ],
            ),
        ]
    }

    /// One frame at `now` with `events`, the ribbon at the top left, `width` wide.
    fn frame(
        ctx: &egui::Context,
        now: f64,
        events: Vec<egui::Event>,
        width: f32,
        groups: &[MiniRibbonGroup<&'static str>],
        options: &SlidingOptions<'_>,
    ) -> (MiniRibbonOutput<&'static str>, Vec<egui::Shape>) {
        let mut out = None;
        let full = ctx.run_ui(
            egui::RawInput {
                time: Some(now),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                out = Some(show_sliding_floating(
                    ui,
                    egui::Id::unique("sliding_test"),
                    Pos2::ZERO,
                    width,
                    groups,
                    &MiniRibbonStyle::default(),
                    &theme(),
                    &no_glyphs,
                    options,
                ));
            },
        );
        let full = crate::layout_output(full);
        (out.unwrap(), flatten(&full.shapes))
    }

    fn flatten(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Shape> {
        fn push(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| push(s, out)),
                other => out.push(other.clone()),
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            push(&clipped.shape, &mut out);
        }
        out
    }

    /// Pod rectangles: the surface-filled rectangles one row tall, left to right.
    fn pod_rects(shapes: &[egui::Shape], height: f32) -> Vec<Rect> {
        let mut v: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r)
                    if r.fill == theme().surface && (r.rect.height() - height).abs() < 0.5 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
        v
    }

    /// Name strips: the label colour rectangles behind each vertical name.
    fn name_strips(shapes: &[egui::Shape]) -> Vec<Rect> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.fill == theme().label_background => Some(r.rect),
                _ => None,
            })
            .collect()
    }

    /// Every painted text: its string, its box, and its colour.
    fn texts(shapes: &[egui::Shape]) -> Vec<(String, Rect, Color32)> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    s.visual_bounding_rect(),
                    t.fallback_color,
                )),
                _ => None,
            })
            .collect()
    }

    fn caption_centre(shapes: &[egui::Shape], word: &str) -> Pos2 {
        texts(shapes)
            .into_iter()
            .find(|(t, _, _)| t == word)
            .map(|(_, r, _)| r.center())
            .unwrap_or_else(|| panic!("{word} is not painted"))
    }

    fn move_to(p: Pos2) -> egui::Event {
        egui::Event::PointerMoved(p)
    }

    fn press(p: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Runs frames every `step` seconds from `from` to `to` with the pointer at `at`.
    fn rest_at(
        ctx: &egui::Context,
        from: f64,
        to: f64,
        at: Option<Pos2>,
        width: f32,
        groups: &[MiniRibbonGroup<&'static str>],
        options: &SlidingOptions<'_>,
    ) -> Vec<Rect> {
        let mut pods = Vec::new();
        let mut now = from;
        let mut first = true;
        while now <= to + 1e-9 {
            let events = if first {
                at.map(move_to).into_iter().collect()
            } else {
                Vec::new()
            };
            first = false;
            let (_, shapes) = frame(ctx, now, events, width, groups, options);
            pods = pod_rects(&shapes, ROW_H);
            now += 0.02;
        }
        pods
    }

    #[test]
    fn at_900_the_sliding_mode_paints_what_show_paints() {
        let groups = symbol_groups("");
        let ctx = new_ctx();
        let (_, mine) = frame(
            &ctx,
            0.0,
            Vec::new(),
            900.0,
            &groups,
            &SlidingOptions::default(),
        );
        // Empty shapes (no area, nothing painted) are not compared.
        let painted = |shapes: Vec<egui::Shape>| -> Vec<egui::Shape> {
            shapes
                .into_iter()
                .filter(|s| s.visual_bounding_rect().min.x.is_finite())
                .collect()
        };
        let mine = painted(mine);
        let ctx2 = new_ctx();
        let full = ctx2.run_ui(
            egui::RawInput {
                time: Some(0.0),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                let _ = crate::mini_ribbon::show_floating(
                    ui,
                    egui::Id::unique("sliding_test"),
                    Pos2::ZERO,
                    900.0,
                    &groups,
                    &MiniRibbonStyle::default(),
                    &theme(),
                    &no_glyphs,
                );
            },
        );
        let theirs = painted(flatten(&crate::layout_output(full).shapes));
        assert_eq!(mine.len(), theirs.len(), "shape count");
        for (a, b) in mine.iter().zip(&theirs) {
            match (a, b) {
                (egui::Shape::Rect(x), egui::Shape::Rect(y)) => {
                    assert!(
                        x.rect.min.distance(y.rect.min) < 0.01,
                        "{:?} vs {:?}",
                        x.rect,
                        y.rect
                    );
                    assert!(
                        x.rect.max.distance(y.rect.max) < 0.01,
                        "{:?} vs {:?}",
                        x.rect,
                        y.rect
                    );
                    assert_eq!((x.fill, x.stroke), (y.fill, y.stroke));
                }
                (egui::Shape::Text(_), egui::Shape::Text(_)) => {
                    let (ta, tb) = (
                        texts(std::slice::from_ref(a)),
                        texts(std::slice::from_ref(b)),
                    );
                    assert_eq!(ta[0].0, tb[0].0);
                    assert!(
                        ta[0].1.min.distance(tb[0].1.min) < 0.01,
                        "{:?} vs {:?}",
                        ta[0].1,
                        tb[0].1
                    );
                    assert_eq!(ta[0].2, tb[0].2);
                }
                _ => assert_eq!(format!("{a:?}"), format!("{b:?}")),
            }
        }
        // Nothing hides at 900, so resting on a pod opens nothing.
        let rest = pod_rects(&mine, ROW_H);
        let after = rest_at(
            &ctx,
            0.02,
            0.6,
            Some(rest[0].center()),
            900.0,
            &groups,
            &SlidingOptions::default(),
        );
        assert_eq!(
            after.iter().map(|r| r.width()).collect::<Vec<_>>(),
            rest.iter().map(|r| r.width()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn at_510_create_and_modify_compress_and_every_name_stays_in_the_room() {
        let groups = symbol_groups("");
        let ctx = new_ctx();
        let (out, shapes) = frame(
            &ctx,
            0.0,
            Vec::new(),
            510.0,
            &groups,
            &SlidingOptions::default(),
        );
        let pods = pod_rects(&shapes, ROW_H);
        assert_eq!(pods.len(), 4);
        let painted: Vec<String> = texts(&shapes).into_iter().map(|t| t.0).collect();
        let captions = painted
            .iter()
            .filter(|t| t.chars().all(|c| c.is_lowercase() || c == ' '))
            .count();
        assert!(
            captions < 23,
            "all 23 commands show at 510; nothing compressed ({captions})"
        );
        assert!(painted.iter().any(|t| t == "line"));
        for name in ["CREATE", "MODIFY", "SYMBOL", "EDIT"] {
            assert!(painted.iter().any(|t| t == name), "{name} not painted");
        }
        for strip in name_strips(&shapes) {
            assert!(
                pods.iter().any(|p| p.contains_rect(strip)),
                "a name strip leaves its pod: {strip:?}"
            );
            assert!(strip.right() <= out.rect.right() + 0.5);
        }
    }

    #[test]
    fn resting_opens_a_compressed_pod_and_passing_does_not() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let rest_pods = rest_at(&ctx, 0.0, 0.0, None, 510.0, &groups, &opts);
        let create = rest_pods[0];
        // Resting on Create for half a second opens it.
        let ctx_rest = new_ctx();
        let rested = rest_at(
            &ctx_rest,
            0.0,
            0.5,
            Some(create.center()),
            510.0,
            &groups,
            &opts,
        );
        assert!(
            rested[0].width() > create.width() + 5.0,
            "Create should open"
        );
        // Passing over the ribbon quickly does not.
        let ctx_pass = new_ctx();
        let mut x = 0.0_f32;
        while x < 500.0 {
            let (_, shapes) = frame(
                &ctx_pass,
                f64::from(x) / 500.0 * 0.4,
                vec![move_to(Pos2::new(x, 28.0))],
                510.0,
                &groups,
                &opts,
            );
            let now_pods = pod_rects(&shapes, ROW_H);
            for (a, b) in now_pods.iter().zip(&rest_pods) {
                assert!(
                    (a.width() - b.width()).abs() < 0.5,
                    "a pod opened while passing"
                );
            }
            x += 13.0;
        }
    }

    #[test]
    fn a_quick_click_on_a_standing_ribbon_runs_its_command() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(&ctx, 0.01, vec![move_to(at)], 510.0, &groups, &opts);
        frame(&ctx, 0.02, vec![press(at, true)], 510.0, &groups, &opts);
        let (out, _) = frame(&ctx, 0.05, vec![press(at, false)], 510.0, &groups, &opts);
        assert_eq!(out.actions, vec!["c.line"]);
    }

    #[test]
    fn a_click_during_a_slide_runs_nothing() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&shapes, ROW_H)[0];
        frame(
            &ctx,
            0.01,
            vec![move_to(create.center())],
            510.0,
            &groups,
            &opts,
        );
        // Opening starts at about 0.16 s; press at 0.2 s, while it still moves.
        let mut t = 0.02;
        while t < 0.2 {
            frame(&ctx, t, Vec::new(), 510.0, &groups, &opts);
            t += 0.01;
        }
        let (_, shapes) = frame(&ctx, 0.2, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(&ctx, 0.21, vec![press(at, true)], 510.0, &groups, &opts);
        let (out, during) = frame(&ctx, 0.23, vec![press(at, false)], 510.0, &groups, &opts);
        assert!(
            out.actions.is_empty(),
            "a click during the slide ran {:?}",
            out.actions
        );
        // The pods were still on their way: Create is narrower now than once it settles.
        let (_, settled) = frame(&ctx, 0.8, Vec::new(), 510.0, &groups, &opts);
        assert!(
            pod_rects(&during, ROW_H)[0].width() + 1.0 < pod_rects(&settled, ROW_H)[0].width(),
            "the click should land mid-slide"
        );
    }

    #[test]
    fn a_click_on_a_name_opens_and_holds_until_a_press_outside() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let rest_pods = rest_at(&ctx, 0.0, 0.0, None, 510.0, &groups, &opts);
        let modify = rest_pods[1];
        let name_at = Pos2::new(modify.left() + 8.0, 28.0);
        let mut now = 0.0;
        for ev in [
            vec![move_to(name_at)],
            vec![press(name_at, true)],
            vec![press(name_at, false)],
        ] {
            now += 0.02;
            frame(&ctx, now, ev, 510.0, &groups, &opts);
        }
        // Open, and still open after the pointer leaves the ribbon.
        let mut opened = Vec::new();
        for _ in 0..80 {
            now += 0.02;
            let (_, shapes) = frame(&ctx, now, Vec::new(), 510.0, &groups, &opts);
            opened = pod_rects(&shapes, ROW_H);
        }
        assert!(
            opened[1].width() > modify.width() + 5.0,
            "Modify should open on its name"
        );
        let outside = Pos2::new(700.0, 300.0);
        frame(
            &ctx,
            now + 0.02,
            vec![move_to(outside)],
            510.0,
            &groups,
            &opts,
        );
        now += 2.0;
        let (_, shapes) = frame(&ctx, now, Vec::new(), 510.0, &groups, &opts);
        assert!(
            pod_rects(&shapes, ROW_H)[1].width() > modify.width() + 5.0,
            "held open after leaving"
        );
        // A press outside closes it.
        frame(
            &ctx,
            now + 0.02,
            vec![press(outside, true)],
            510.0,
            &groups,
            &opts,
        );
        let mut closed = Vec::new();
        for _ in 0..40 {
            now += 0.02;
            let (_, shapes) = frame(&ctx, now, Vec::new(), 510.0, &groups, &opts);
            closed = pod_rects(&shapes, ROW_H);
        }
        assert!(
            (closed[1].width() - modify.width()).abs() < 0.5,
            "a press outside should close it"
        );
    }

    #[test]
    fn the_armed_hidden_command_is_painted_and_highlighted() {
        let groups = symbol_groups("m.scale");
        let ctx = new_ctx();
        let (_, shapes) = frame(
            &ctx,
            0.0,
            Vec::new(),
            510.0,
            &groups,
            &SlidingOptions::default(),
        );
        let scale = texts(&shapes)
            .into_iter()
            .find(|(t, _, _)| t == "scale")
            .expect("the armed command is painted");
        assert_eq!(scale.2, theme().tool_accent);
    }

    #[test]
    fn each_pods_outline_is_its_last_shape() {
        let groups = symbol_groups("m.scale");
        let ctx = new_ctx();
        let (_, shapes) = frame(
            &ctx,
            0.0,
            Vec::new(),
            510.0,
            &groups,
            &SlidingOptions::default(),
        );
        for pod in pod_rects(&shapes, ROW_H) {
            let last_inside = shapes
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    pod.contains_rect(s.visual_bounding_rect())
                        && s.visual_bounding_rect().area() > 0.0
                })
                .map(|(i, _)| i)
                .last()
                .expect("something paints inside the pod");
            match &shapes[last_inside] {
                egui::Shape::Rect(r) => {
                    assert_eq!(r.rect, pod, "the outline is not the last shape")
                }
                other => panic!("last shape in pod is not its outline: {other:?}"),
            }
        }
    }

    #[test]
    fn at_150_percent_sizes_are_one_and_a_half_times_and_names_stay_inside() {
        let groups = symbol_groups("");
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, TextScale::new(150));
        let (out, shapes) = frame(
            &ctx,
            0.0,
            Vec::new(),
            900.0,
            &groups,
            &SlidingOptions::default(),
        );
        let pods = pod_rects(&shapes, ROW_H * 1.5);
        assert_eq!(pods.len(), 4, "pods are 1.5 times the row");
        for strip in name_strips(&shapes) {
            assert!(
                pods.iter().any(|p| p.contains_rect(strip)),
                "name outside its pod"
            );
        }
        assert!(out.rect.height() > ROW_H * 1.4);
    }

    #[test]
    fn quiet_and_frozen_stop_a_rest_from_opening() {
        let groups = symbol_groups("");
        let ctx_plain = new_ctx();
        let rest_pods = rest_at(
            &ctx_plain,
            0.0,
            0.0,
            None,
            510.0,
            &groups,
            &SlidingOptions::default(),
        );
        let create = rest_pods[0];
        for options in [
            SlidingOptions {
                quiet: true,
                ..SlidingOptions::default()
            },
            SlidingOptions {
                frozen: true,
                ..SlidingOptions::default()
            },
        ] {
            let ctx = new_ctx();
            let rested = rest_at(
                &ctx,
                0.0,
                0.5,
                Some(create.center()),
                510.0,
                &groups,
                &options,
            );
            assert!(
                (rested[0].width() - create.width()).abs() < 0.5,
                "opened while quiet or frozen"
            );
        }
    }

    // ---- Edge, repaint, keyboard, touch, and screen reader ----

    /// Everything one frame of the ribbon reports to these tests.
    struct Run {
        out: MiniRibbonOutput<&'static str>,
        shapes: Vec<egui::Shape>,
        /// The root viewport's repaint delay for this frame.
        delay: Duration,
        /// Whether Esc is still pressed after the ribbon drew (so it was not consumed).
        esc_left: bool,
        /// The accessibility tree, when accesskit is on.
        tree: Option<egui::accesskit::TreeUpdate>,
    }

    fn run(
        ctx: &egui::Context,
        now: f64,
        events: Vec<egui::Event>,
        width: f32,
        groups: &[MiniRibbonGroup<&'static str>],
        options: &SlidingOptions<'_>,
    ) -> Run {
        let mut out = None;
        let mut esc_left = false;
        let mut full = ctx.run_ui(
            egui::RawInput {
                time: Some(now),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                out = Some(show_sliding_floating(
                    ui,
                    egui::Id::unique("sliding_test"),
                    Pos2::ZERO,
                    width,
                    groups,
                    &MiniRibbonStyle::default(),
                    &theme(),
                    &no_glyphs,
                    options,
                ));
                esc_left = ui.input(|i| i.key_pressed(egui::Key::Escape));
            },
        );
        let delay = full.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        let tree = full.platform_output.accesskit_update.take();
        let shapes = flatten(&crate::layout_output(full).shapes);
        Run {
            out: out.expect("the ribbon drew"),
            shapes,
            delay,
            esc_left,
            tree,
        }
    }

    /// Runs empty frames every 0.02 s for `secs` from `now`; returns the last time.
    fn settle(
        ctx: &egui::Context,
        mut now: f64,
        secs: f64,
        width: f32,
        groups: &[MiniRibbonGroup<&'static str>],
        options: &SlidingOptions<'_>,
    ) -> (f64, Run) {
        let end = now + secs;
        let mut last = run(ctx, now, Vec::new(), width, groups, options);
        while now < end {
            now += 0.02;
            last = run(ctx, now, Vec::new(), width, groups, options);
        }
        (now, last)
    }

    fn key(k: egui::Key) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn touch(phase: egui::TouchPhase, p: Pos2) -> egui::Event {
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(7),
            id: egui::TouchId(1),
            phase,
            pos: p,
            force: None,
        }
    }

    /// The id of a pod's name strip, as the ribbon makes it.
    fn name_id(label: &str) -> egui::Id {
        egui::Id::unique("sliding_test").with(("name", label))
    }

    /// The label of the name strip that has the keyboard focus, if any.
    fn focused_label(ctx: &egui::Context) -> Option<&'static str> {
        let f = ctx.memory(|m| m.focused())?;
        ["Create", "Modify", "Symbol", "Edit"]
            .into_iter()
            .find(|l| name_id(l) == f)
    }

    fn state(ctx: &egui::Context) -> SlidingState {
        ctx.data(|d| d.get_temp(egui::Id::unique("sliding_test")))
            .unwrap_or_default()
    }

    /// The symbol groups with `armed`, and the commands in `disabled` greyed out.
    fn groups_with(armed: &str, disabled: &[&str]) -> Vec<MiniRibbonGroup<&'static str>> {
        let mut groups = symbol_groups(armed);
        for group in &mut groups {
            for it in &mut group.items {
                it.enabled = !disabled.contains(&it.id);
            }
        }
        groups
    }

    /// The symbol groups, but Create holds 40 commands: it cannot fit at 900.
    fn wide_groups() -> Vec<MiniRibbonGroup<&'static str>> {
        let mut groups = symbol_groups("");
        groups[0].items = (0..40)
            .map(|i| {
                let id: &'static str = Box::leak(format!("w.{i}").into_boxed_str());
                item(id, "x", false)
            })
            .collect();
        groups
    }

    /// One Tab: the key frame, then the frame egui asks for once the focus has
    /// moved (the ribbon asks for it too). Returns the time of the last frame.
    fn tab(
        ctx: &egui::Context,
        now: f64,
        groups: &[MiniRibbonGroup<&'static str>],
        width: f32,
    ) -> (f64, Run) {
        let opts = SlidingOptions::default();
        let now = now + 0.02;
        run(ctx, now, vec![key(egui::Key::Tab)], width, groups, &opts);
        let now = now + 0.01;
        let r = run(ctx, now, Vec::new(), width, groups, &opts);
        (now, r)
    }

    #[test]
    fn the_ribbon_ends_at_its_last_pod_not_at_the_row_end() {
        let groups = symbol_groups("");
        let ctx = new_ctx();
        let r = run(
            &ctx,
            0.0,
            Vec::new(),
            900.0,
            &groups,
            &SlidingOptions::default(),
        );
        let pods = pod_rects(&r.shapes, ROW_H);
        let last = pods.last().expect("four pods");
        assert!(
            (r.out.rect.right() - last.right()).abs() < 0.5,
            "the ribbon ends at {} but its last pod ends at {}",
            r.out.rect.right(),
            last.right()
        );
        // The 900 row has room to spare past the four pods (they end near 854).
        assert!(r.out.rect.right() < 880.0, "{:?}", r.out.rect);
        assert!(r.out.rect.left().abs() < 0.5, "{:?}", r.out.rect);
        assert!(
            (r.out.rect.height() - ROW_H).abs() < 0.5,
            "{:?}",
            r.out.rect
        );
    }

    #[test]
    fn a_press_right_of_the_last_pod_closes_a_held_pod() {
        let groups = wide_groups();
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let rest = run(&ctx, 0.0, Vec::new(), 900.0, &groups, &opts);
        let create = pod_rects(&rest.shapes, ROW_H)[0];
        // Hold Create open by a click on its name.
        let name_at = Pos2::new(create.left() + 8.0, 28.0);
        let mut now = 0.0;
        for ev in [
            vec![move_to(name_at)],
            vec![press(name_at, true)],
            vec![press(name_at, false)],
        ] {
            now += 0.02;
            run(&ctx, now, ev, 900.0, &groups, &opts);
        }
        let (t, open) = settle(&ctx, now, 1.0, 900.0, &groups, &opts);
        now = t;
        let opened = pod_rects(&open.shapes, ROW_H)[0];
        assert!(
            opened.width() > create.width() + 5.0,
            "Create should be held open"
        );
        let edge = open.out.rect.right();
        assert!(edge < 899.0, "no room right of the pods to test: {edge}");
        // Right of the last pod, but inside the row: the press is outside the ribbon.
        let beyond = Pos2::new((edge + 900.0) / 2.0, 28.0);
        assert!(beyond.x > edge);
        now += 0.02;
        run(&ctx, now, vec![move_to(beyond)], 900.0, &groups, &opts);
        now += 0.02;
        run(&ctx, now, vec![press(beyond, true)], 900.0, &groups, &opts);
        now += 0.02;
        run(&ctx, now, vec![press(beyond, false)], 900.0, &groups, &opts);
        let (_, closed) = settle(&ctx, now, 1.0, 900.0, &groups, &opts);
        assert!(
            (pod_rects(&closed.shapes, ROW_H)[0].width() - create.width()).abs() < 0.5,
            "a press right of the last pod should close the held pod"
        );
    }

    #[test]
    fn a_click_that_found_something_asks_for_a_repaint() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&r.shapes, "line");
        run(&ctx, 0.01, vec![move_to(at)], 510.0, &groups, &opts);
        run(&ctx, 0.02, vec![press(at, true)], 510.0, &groups, &opts);
        let up = run(&ctx, 0.05, vec![press(at, false)], 510.0, &groups, &opts);
        assert_eq!(up.out.actions, vec!["c.line"]);
        assert_eq!(
            up.delay,
            Duration::ZERO,
            "a command click must ask for the next frame"
        );
        // The same for a click on a name, which opens the pod next frame.
        let name_at = Pos2::new(pod_rects(&r.shapes, ROW_H)[1].left() + 8.0, 28.0);
        run(&ctx, 0.1, vec![move_to(name_at)], 510.0, &groups, &opts);
        run(
            &ctx,
            0.12,
            vec![press(name_at, true)],
            510.0,
            &groups,
            &opts,
        );
        let up = run(
            &ctx,
            0.14,
            vec![press(name_at, false)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(
            up.delay,
            Duration::ZERO,
            "a name click must ask for the next frame"
        );
    }

    #[test]
    fn tab_stops_are_the_name_strips_and_nothing_else() {
        let groups = symbol_groups("m.scale");
        let ctx = new_ctx();
        run(
            &ctx,
            0.0,
            Vec::new(),
            510.0,
            &groups,
            &SlidingOptions::default(),
        );
        let mut now = 0.0;
        let mut seen = Vec::new();
        for _ in 0..5 {
            let (t, _) = tab(&ctx, now, &groups, 510.0);
            now = t;
            seen.push(focused_label(&ctx));
        }
        assert_eq!(
            seen,
            vec![
                Some("Create"),
                Some("Modify"),
                Some("Symbol"),
                Some("Edit"),
                // Nothing else in this test can take the focus, so egui wraps it round.
                Some("Create"),
            ]
        );
    }

    #[test]
    fn tab_opens_each_pod_and_hands_over_at_once_with_the_cursor_on_the_armed_command() {
        let groups = symbol_groups("m.scale");
        let ctx = new_ctx();
        let rest = pod_rects(
            &run(
                &ctx,
                0.0,
                Vec::new(),
                510.0,
                &groups,
                &SlidingOptions::default(),
            )
            .shapes,
            ROW_H,
        );
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        assert_eq!(focused_label(&ctx), Some("Create"));
        assert_eq!(state(&ctx).slide.open_pod(), Some(0), "Create opens on Tab");
        assert_eq!(
            state(&ctx).cursor,
            Some((0, 0)),
            "no armed command: the first"
        );
        let (_, _) = tab(&ctx, t, &groups, 510.0);
        let st = state(&ctx);
        assert_eq!(
            st.slide.open_pod(),
            Some(1),
            "Modify opens in the same step"
        );
        assert!(st.kb_opened, "the keyboard opened Modify");
        assert_eq!(
            st.cursor,
            Some((1, 4)),
            "the cursor sits on the armed scale"
        );
        let (_, settled) = settle(&ctx, t, 1.0, 510.0, &groups, &SlidingOptions::default());
        let now_pods = pod_rects(&settled.shapes, ROW_H);
        assert!(
            now_pods[1].width() > rest[1].width() + 5.0,
            "Modify is open"
        );
        assert!(
            now_pods[0].width() <= rest[0].width() + 0.5,
            "Create is not held open once focus left it"
        );
    }

    #[test]
    fn arrows_skip_disabled_commands_and_stop_at_the_ends() {
        let groups = groups_with("m.move", &["m.copy"]);
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        let (t, _) = tab(&ctx, t, &groups, 510.0);
        assert_eq!(state(&ctx).cursor, Some((1, 0)), "the armed move");
        let mut now = t;
        let mut step = |ctx: &egui::Context, k: egui::Key| {
            now += 0.02;
            run(ctx, now, vec![key(k)], 510.0, &groups, &opts);
            state(ctx).cursor
        };
        assert_eq!(
            step(&ctx, egui::Key::ArrowRight),
            Some((1, 2)),
            "copy is disabled: skip it"
        );
        assert_eq!(step(&ctx, egui::Key::ArrowRight), Some((1, 3)));
        assert_eq!(step(&ctx, egui::Key::ArrowLeft), Some((1, 2)));
        assert_eq!(step(&ctx, egui::Key::ArrowLeft), Some((1, 0)));
        assert_eq!(
            step(&ctx, egui::Key::ArrowLeft),
            Some((1, 0)),
            "stops at the first"
        );
        assert_eq!(
            step(&ctx, egui::Key::End),
            Some((1, 7)),
            "End goes to the last"
        );
        assert_eq!(
            step(&ctx, egui::Key::ArrowRight),
            Some((1, 7)),
            "stops at the last"
        );
        assert_eq!(
            step(&ctx, egui::Key::Home),
            Some((1, 0)),
            "Home goes to the first"
        );
    }

    #[test]
    fn enter_and_space_return_the_cursor_command_and_leave_the_pod_open() {
        let groups = symbol_groups("m.scale");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        let (t, _) = tab(&ctx, t, &groups, 510.0);
        let enter = run(
            &ctx,
            t + 0.02,
            vec![key(egui::Key::Enter)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(enter.out.actions, vec!["m.scale"]);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(1),
            "Enter does not close the pod"
        );
        let space = run(
            &ctx,
            t + 0.04,
            vec![key(egui::Key::Space)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(space.out.actions, vec!["m.scale"]);
        run(
            &ctx,
            t + 0.06,
            vec![key(egui::Key::ArrowRight)],
            510.0,
            &groups,
            &opts,
        );
        let next = run(
            &ctx,
            t + 0.08,
            vec![key(egui::Key::Enter)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(next.out.actions, vec!["m.trim"], "the cursor moved to trim");
    }

    #[test]
    fn esc_closes_a_held_pod_and_gives_up_focus_and_is_only_consumed_then() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        assert_eq!(state(&ctx).slide.open_pod(), Some(0));
        let esc = run(
            &ctx,
            t + 0.02,
            vec![key(egui::Key::Escape)],
            510.0,
            &groups,
            &opts,
        );
        assert!(!esc.esc_left, "Esc is consumed while a name has the focus");
        assert_eq!(state(&ctx).slide.open_pod(), None, "the pod closed");
        assert_eq!(focused_label(&ctx), None, "the focus is given up");
        let idle = run(
            &ctx,
            t + 0.04,
            vec![key(egui::Key::Escape)],
            510.0,
            &groups,
            &opts,
        );
        assert!(
            idle.esc_left,
            "with nothing held or focused the host gets Esc"
        );
        // Held by a click, with no focus: Esc closes it too.
        let name_at = Pos2::new(pod_rects(&idle.shapes, ROW_H)[1].left() + 8.0, 28.0);
        let mut now = t + 0.04;
        for ev in [
            vec![move_to(name_at)],
            vec![press(name_at, true)],
            vec![press(name_at, false)],
        ] {
            now += 0.02;
            run(&ctx, now, ev, 510.0, &groups, &opts);
        }
        // The frame after the release applies the click's open.
        now += 0.02;
        run(&ctx, now, Vec::new(), 510.0, &groups, &opts);
        assert_eq!(state(&ctx).slide.open_pod(), Some(1));
        now += 0.02;
        let held_esc = run(
            &ctx,
            now,
            vec![key(egui::Key::Escape)],
            510.0,
            &groups,
            &opts,
        );
        assert!(!held_esc.esc_left, "Esc is consumed while a pod is held");
        assert_eq!(state(&ctx).slide.open_pod(), None);
    }

    #[test]
    fn leaving_the_ribbon_closes_a_pod_the_keyboard_opened() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        assert_eq!(state(&ctx).slide.open_pod(), Some(0));
        let (t, _) = tab(&ctx, t, &groups, 510.0);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(1),
            "Tab hands over to Modify"
        );
        assert_eq!(focused_label(&ctx), Some("Modify"));
        // Focus leaves the ribbon (here the host takes it): the keyboard's pod closes.
        ctx.memory_mut(|m| m.surrender_focus(name_id("Modify")));
        let idle = run(&ctx, t + 0.02, Vec::new(), 510.0, &groups, &opts);
        assert_eq!(focused_label(&ctx), None, "focus left the ribbon");
        assert_eq!(
            state(&ctx).slide.open_pod(),
            None,
            "the keyboard's pod closed"
        );
        assert!(!idle.esc_left);
    }

    #[test]
    fn a_mouse_press_drops_the_keyboard_ring_and_cursor() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        assert!(state(&ctx).ring, "Tab draws the ring");
        assert!(state(&ctx).cursor.is_some());
        let at = caption_centre(&r.shapes, "line");
        run(&ctx, t + 0.02, vec![move_to(at)], 510.0, &groups, &opts);
        run(&ctx, t + 0.04, vec![press(at, true)], 510.0, &groups, &opts);
        assert!(!state(&ctx).ring, "a press drops the ring");
        assert_eq!(state(&ctx).cursor, None, "a press drops the cursor");
        run(
            &ctx,
            t + 0.06,
            vec![press(at, false)],
            510.0,
            &groups,
            &opts,
        );
    }

    #[test]
    fn quiet_does_not_block_the_keyboard_and_frozen_does() {
        let groups = symbol_groups("");
        let ctx = new_ctx();
        let quiet = SlidingOptions {
            quiet: true,
            ..SlidingOptions::default()
        };
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &quiet);
        run(
            &ctx,
            0.02,
            vec![key(egui::Key::Tab)],
            510.0,
            &groups,
            &quiet,
        );
        // The frame egui asks for once the focus has moved.
        run(&ctx, 0.03, Vec::new(), 510.0, &groups, &quiet);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(0),
            "quiet keeps the keyboard"
        );
        let ctx = new_ctx();
        let frozen = SlidingOptions {
            frozen: true,
            ..SlidingOptions::default()
        };
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &frozen);
        run(
            &ctx,
            0.02,
            vec![key(egui::Key::Tab)],
            510.0,
            &groups,
            &frozen,
        );
        assert_eq!(
            state(&ctx).slide.open_pod(),
            None,
            "frozen blocks the keyboard"
        );
    }

    #[test]
    fn enter_runs_the_command_while_the_pods_are_still_sliding() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let (t, _) = tab(&ctx, 0.0, &groups, 510.0);
        assert!(state(&ctx).slide.open_pod().is_some());
        let enter = run(
            &ctx,
            t + 0.005,
            vec![key(egui::Key::Enter)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(
            enter.out.actions,
            vec!["c.line"],
            "the first command of Create"
        );
    }

    #[test]
    fn a_tap_on_a_visible_command_runs_it_on_the_first_tap() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&r.shapes, "line");
        // What egui makes from a finger: the touch, then pointer press at its place.
        run(
            &ctx,
            0.01,
            vec![
                touch(egui::TouchPhase::Start, at),
                move_to(at),
                press(at, true),
            ],
            510.0,
            &groups,
            &opts,
        );
        let up = run(
            &ctx,
            0.05,
            vec![
                press(at, false),
                touch(egui::TouchPhase::End, at),
                egui::Event::PointerGone,
            ],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(up.out.actions, vec!["c.line"], "one tap runs the command");
    }

    #[test]
    fn a_tap_on_a_name_opens_and_holds_and_a_tap_outside_closes() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&r.shapes, ROW_H)[0];
        let at = Pos2::new(create.left() + 8.0, 28.0);
        run(
            &ctx,
            0.01,
            vec![
                touch(egui::TouchPhase::Start, at),
                move_to(at),
                press(at, true),
            ],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            0.05,
            vec![
                press(at, false),
                touch(egui::TouchPhase::End, at),
                egui::Event::PointerGone,
            ],
            510.0,
            &groups,
            &opts,
        );
        let (t, held) = settle(&ctx, 0.05, 2.0, 510.0, &groups, &opts);
        assert!(
            pod_rects(&held.shapes, ROW_H)[0].width() > create.width() + 5.0,
            "the tap opens Create"
        );
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(0),
            "and holds it after the finger goes"
        );
        // A tap outside the ribbon closes it.
        let outside = Pos2::new(700.0, 300.0);
        run(
            &ctx,
            t + 0.01,
            vec![
                touch(egui::TouchPhase::Start, outside),
                move_to(outside),
                press(outside, true),
            ],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            t + 0.03,
            vec![
                press(outside, false),
                touch(egui::TouchPhase::End, outside),
                egui::Event::PointerGone,
            ],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(
            state(&ctx).slide.open_pod(),
            None,
            "a tap outside closes it"
        );
    }

    #[test]
    fn the_name_strips_and_commands_are_published_to_a_screen_reader() {
        let groups = groups_with("m.scale", &["m.copy"]);
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        ctx.enable_accesskit();
        let tree = |r: Run| r.tree.expect("accesskit is on");
        let node = |t: &egui::accesskit::TreeUpdate, label: &str| {
            t.nodes
                .iter()
                .map(|(_, n)| n)
                .find(|n| n.role() == egui::accesskit::Role::Button && n.label() == Some(label))
                // egui publishes `selected` as the toggled state.
                .map(|n| {
                    (
                        n.toggled() == Some(egui::accesskit::Toggled::True),
                        n.is_disabled(),
                    )
                })
        };
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let rest = tree(run(&ctx, 0.02, Vec::new(), 510.0, &groups, &opts));
        assert_eq!(
            node(&rest, "Create").map(|n| n.0),
            Some(false),
            "Create hides, closed"
        );
        assert!(
            node(&rest, "Show all Create commands").is_some(),
            "the side arrow"
        );
        let listed = rest
            .nodes
            .iter()
            .filter(|(_, n)| {
                n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l.len() > 0)
            })
            .count();
        assert!(listed < 25, "hidden commands are not listed ({listed})");
        assert!(node(&rest, "text").is_none() || node(&rest, "polyline").is_none());
        // Open Modify by Tab: its name is expanded, and the armed scale is selected.
        let (t, _) = tab(&ctx, 0.02, &groups, 510.0);
        let (t, _) = tab(&ctx, t, &groups, 510.0);
        let open = tree(run(&ctx, t + 0.02, Vec::new(), 510.0, &groups, &opts));
        assert_eq!(
            node(&open, "Modify").map(|n| n.0),
            Some(true),
            "Modify is open"
        );
        assert_eq!(
            node(&open, "scale").map(|n| n.0),
            Some(true),
            "the armed scale is selected"
        );
        assert_eq!(
            node(&open, "copy").map(|n| n.1),
            Some(true),
            "copy is disabled"
        );
        assert_eq!(
            node(&open, "trim").map(|n| n.1),
            Some(false),
            "trim is enabled"
        );
        assert!(
            node(&open, "Show all Modify commands").is_none(),
            "Modify shows all: no arrow"
        );
    }

    #[test]
    fn a_tap_on_the_arrow_opens_and_holds_the_pod() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&r.shapes, ROW_H)[0];
        // At 100 percent the side arrow's centre is 13 points in from the pod's right edge.
        let at = Pos2::new(create.right() - 13.0, 28.0);
        run(
            &ctx,
            0.01,
            vec![
                touch(egui::TouchPhase::Start, at),
                move_to(at),
                press(at, true),
            ],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            0.05,
            vec![
                press(at, false),
                touch(egui::TouchPhase::End, at),
                egui::Event::PointerGone,
            ],
            510.0,
            &groups,
            &opts,
        );
        let (_, held) = settle(&ctx, 0.05, 2.0, 510.0, &groups, &opts);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(0),
            "the arrow tap opens Create"
        );
        assert!(pod_rects(&held.shapes, ROW_H)[0].width() > create.width() + 5.0);
    }

    #[test]
    fn the_keyboard_ring_is_drawn_only_after_a_key_is_used() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let ring = ctx.global_style().visuals.selection.stroke.color;
        let rings = |shapes: &[egui::Shape]| {
            shapes
                .iter()
                .filter(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == ring && r.stroke.width > 0.0))
                .count()
        };
        let r0 = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        assert_eq!(rings(&r0.shapes), 0, "no ring before a key");
        let (t, r1) = tab(&ctx, 0.0, &groups, 510.0);
        assert!(
            rings(&r1.shapes) >= 2,
            "Tab draws the name ring and the command ring"
        );
        let at = caption_centre(&r1.shapes, "line");
        run(&ctx, t + 0.02, vec![press(at, true)], 510.0, &groups, &opts);
        let pressed = run(
            &ctx,
            t + 0.04,
            vec![press(at, false)],
            510.0,
            &groups,
            &opts,
        );
        assert_eq!(rings(&pressed.shapes), 0, "a click leaves no ring behind");
    }

    #[test]
    fn at_510_tab_walks_all_four_pods_and_every_enabled_command_runs() {
        let groups = groups_with("m.scale", &["c.arc", "s.b"]);
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let mut now = 0.0;
        for (p, group) in groups.iter().enumerate() {
            let (t, _) = tab(&ctx, now, &groups, 510.0);
            now = t;
            assert_eq!(
                focused_label(&ctx),
                Some(group.label),
                "Tab reaches {}",
                group.label
            );
            // At 510 Symbol fits at rest, so Tab has nothing to open there.
            let compresses = [true, true, false, true][p];
            let want = compresses.then_some(p);
            assert_eq!(
                state(&ctx).slide.open_pod(),
                want,
                "{} opens when it hides commands",
                group.label
            );
            // Home, then Enter and Right through every enabled command in order.
            now += 0.02;
            run(&ctx, now, vec![key(egui::Key::Home)], 510.0, &groups, &opts);
            let enabled: Vec<&MiniRibbonItem<&'static str>> =
                group.items.iter().filter(|it| it.enabled).collect();
            for item in enabled {
                now += 0.02;
                let r = run(
                    &ctx,
                    now,
                    vec![key(egui::Key::Enter)],
                    510.0,
                    &groups,
                    &opts,
                );
                assert_eq!(
                    r.out.actions,
                    vec![item.action],
                    "{} runs {}",
                    group.label,
                    item.label
                );
                now += 0.02;
                run(
                    &ctx,
                    now,
                    vec![key(egui::Key::ArrowRight)],
                    510.0,
                    &groups,
                    &opts,
                );
            }
        }
    }

    /// The commands whose hover highlight is painted in `shapes`, by label.
    fn hovered_labels(ctx: &egui::Context, shapes: &[egui::Shape]) -> Vec<String> {
        let hover = ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
        let highlights: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.fill == hover => Some(r.rect),
                _ => None,
            })
            .collect();
        let mut labels: Vec<String> = texts(shapes)
            .into_iter()
            .filter(|(_, b, _)| highlights.iter().any(|h| h.contains(b.center())))
            // Captions are lowercase; a letter stand-in for a missing glyph is not.
            .filter(|(t, _, _)| t.chars().any(char::is_lowercase))
            .map(|(t, _, _)| t)
            .collect();
        labels.sort();
        labels.dedup();
        labels
    }

    /// Whether the click flash is painted in `shapes`: its outline is 1.5 points wide.
    fn flash_painted(shapes: &[egui::Shape]) -> bool {
        shapes
            .iter()
            .any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.width == 1.5 && r.stroke.color.a() > 0))
    }

    #[test]
    fn while_the_pods_slide_only_the_command_the_pointer_will_reach_looks_hovered() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&shapes, ROW_H)[0];
        // Create opens on a rest over its name strip; then the pointer rests on Modify.
        let open = rest_at(
            &ctx,
            0.01,
            0.8,
            Some(create.center()),
            510.0,
            &groups,
            &opts,
        );
        assert!(
            open[0].width() > create.width() + 5.0,
            "Create should open first"
        );
        let modify = open[1].center();
        frame(&ctx, 0.82, vec![move_to(modify)], 510.0, &groups, &opts);
        let (_, shapes) = frame(&ctx, 0.822, Vec::new(), 510.0, &groups, &opts);
        let before = hovered_labels(&ctx, &shapes);
        let mut seen: Vec<String> = Vec::new();
        let mut moved = false;
        let mut now = 0.822;
        let mut last = shapes;
        while now < 1.8 {
            now += 0.004;
            let (_, shapes) = frame(&ctx, now, Vec::new(), 510.0, &groups, &opts);
            moved |= state(&ctx).moving;
            seen.extend(hovered_labels(&ctx, &shapes));
            last = shapes;
        }
        assert!(moved, "Modify never slid");
        let after = hovered_labels(&ctx, &last);
        seen.sort();
        seen.dedup();
        let allowed: Vec<String> = before.iter().chain(&after).cloned().collect();
        for label in &seen {
            assert!(
                allowed.contains(label),
                "{label} looked hovered during the slide (before {before:?}, after {after:?})"
            );
        }
        assert!(
            seen.len() <= 2,
            "more than two commands looked hovered: {seen:?}"
        );
    }

    #[test]
    fn opening_create_with_the_pointer_on_circle_keeps_circle_looking_hovered() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let circle = caption_centre(&shapes, "circle");
        let mut now = 0.01;
        frame(&ctx, now, vec![move_to(circle)], 510.0, &groups, &opts);
        let mut moved = false;
        while now < 0.9 {
            now += 0.004;
            let (_, shapes) = frame(&ctx, now, Vec::new(), 510.0, &groups, &opts);
            moved |= state(&ctx).moving;
            let hovered = hovered_labels(&ctx, &shapes);
            assert!(
                hovered.iter().any(|l| l == "circle"),
                "circle lost its hover at {now:.3} s: {hovered:?}"
            );
        }
        assert!(moved, "Create never slid");
    }

    #[test]
    fn a_normal_click_at_rest_flashes_and_runs() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(&ctx, 0.01, vec![move_to(at)], 510.0, &groups, &opts);
        frame(&ctx, 0.02, vec![press(at, true)], 510.0, &groups, &opts);
        let (out, shapes) = frame(&ctx, 0.05, vec![press(at, false)], 510.0, &groups, &opts);
        assert_eq!(out.actions, vec!["c.line"]);
        assert!(flash_painted(&shapes), "a normal click should flash");
    }

    #[test]
    fn a_click_during_a_slide_flashes_nothing() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&shapes, ROW_H)[0];
        frame(
            &ctx,
            0.01,
            vec![move_to(create.center())],
            510.0,
            &groups,
            &opts,
        );
        let mut t = 0.02;
        while t < 0.2 {
            frame(&ctx, t, Vec::new(), 510.0, &groups, &opts);
            t += 0.01;
        }
        let (_, shapes) = frame(&ctx, 0.2, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(&ctx, 0.21, vec![press(at, true)], 510.0, &groups, &opts);
        let (out, shapes) = frame(&ctx, 0.23, vec![press(at, false)], 510.0, &groups, &opts);
        assert!(out.actions.is_empty(), "ran {:?}", out.actions);
        assert!(!flash_painted(&shapes), "a click during the slide flashed");
        let mut t = 0.24;
        while t < 0.8 {
            let (_, shapes) = frame(&ctx, t, Vec::new(), 510.0, &groups, &opts);
            assert!(!flash_painted(&shapes), "a flash at {t:.2} s");
            t += 0.02;
        }
    }

    #[test]
    fn a_press_at_rest_released_mid_slide_runs_and_flashes_nothing() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(&ctx, 0.01, vec![move_to(at)], 510.0, &groups, &opts);
        frame(&ctx, 0.02, vec![press(at, true)], 510.0, &groups, &opts);
        // A held press keeps the pods still, so the room changes under it: the
        // ribbon widens, and the pods slide to the new rest while the button is down.
        frame(&ctx, 0.1, Vec::new(), 900.0, &groups, &opts);
        let mut t = 0.12;
        let mut slid = false;
        while t < 0.25 {
            frame(&ctx, t, Vec::new(), 900.0, &groups, &opts);
            slid |= state(&ctx).moving;
            t += 0.01;
        }
        assert!(slid, "the pods should slide while the press is held");
        let (out, shapes) = frame(&ctx, 0.25, vec![press(at, false)], 900.0, &groups, &opts);
        assert!(out.actions.is_empty(), "ran {:?}", out.actions);
        assert!(!flash_painted(&shapes), "a release mid-slide flashed");
    }

    #[test]
    fn a_press_begun_mid_slide_does_not_click_once_the_pods_settle() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (_, shapes) = frame(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let create = pod_rects(&shapes, ROW_H)[0];
        frame(
            &ctx,
            0.01,
            vec![move_to(create.center())],
            510.0,
            &groups,
            &opts,
        );
        let mut t = 0.02;
        while t < 0.2 {
            frame(&ctx, t, Vec::new(), 510.0, &groups, &opts);
            t += 0.01;
        }
        let (_, shapes) = frame(&ctx, 0.2, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&shapes, "line");
        frame(
            &ctx,
            0.21,
            vec![move_to(at), press(at, true)],
            510.0,
            &groups,
            &opts,
        );
        let mut t = 0.22;
        let mut flashed = false;
        let mut ran = Vec::new();
        while t < 0.9 {
            let (out, shapes) = frame(&ctx, t, Vec::new(), 510.0, &groups, &opts);
            flashed |= flash_painted(&shapes);
            ran.extend(out.actions);
            t += 0.02;
        }
        assert!(
            state(&ctx).slide.open_pod().is_some(),
            "Create should be open"
        );
        let (out, shapes) = frame(&ctx, 0.9, vec![press(at, false)], 510.0, &groups, &opts);
        flashed |= flash_painted(&shapes);
        ran.extend(out.actions);
        assert!(ran.is_empty(), "ran {ran:?} after the slide");
        assert!(!flashed, "a press begun mid-slide flashed");
    }

    /// Frames every 0.02 s from `now` until `done` holds for the state; returns that time.
    fn step_until(
        ctx: &egui::Context,
        mut now: f64,
        width: f32,
        groups: &[MiniRibbonGroup<&'static str>],
        options: &SlidingOptions<'_>,
        done: impl Fn(&SlidingState) -> bool,
    ) -> f64 {
        for _ in 0..500 {
            now += 0.02;
            run(ctx, now, Vec::new(), width, groups, options);
            if done(&state(ctx)) {
                return now;
            }
        }
        panic!("the state never settled");
    }

    /// Opens Create by a rest on its arrow at 510 (the pointer stays there). Returns the ribbon's
    /// time when the pod opened, and the arrow.
    fn open_create_by_rest(
        ctx: &egui::Context,
        groups: &[MiniRibbonGroup<&'static str>],
    ) -> (f64, Pos2) {
        let opts = SlidingOptions::default();
        let r = run(ctx, 0.0, Vec::new(), 510.0, groups, &opts);
        let create = pod_rects(&r.shapes, ROW_H)[0];
        let at = Pos2::new(create.right() - 13.0, 28.0);
        run(ctx, 0.01, vec![move_to(at)], 510.0, groups, &opts);
        let opened = step_until(ctx, 0.01, 510.0, groups, &opts, |s| {
            s.slide.open_pod() == Some(0)
        });
        (opened, at)
    }

    #[test]
    fn a_press_on_the_arrow_mid_slide_holds_the_pod_and_runs_nothing() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (opened, at) = open_create_by_rest(&ctx, &groups);
        let mut now = opened;
        assert!(state(&ctx).moving, "the slide should still be on");
        let mut ran = Vec::new();
        now += 0.02;
        ran.extend(
            run(&ctx, now, vec![press(at, true)], 510.0, &groups, &opts)
                .out
                .actions,
        );
        now += 0.02;
        ran.extend(
            run(&ctx, now, vec![press(at, false)], 510.0, &groups, &opts)
                .out
                .actions,
        );
        now += 0.02;
        run(
            &ctx,
            now,
            vec![move_to(Pos2::new(900.0, 300.0))],
            510.0,
            &groups,
            &opts,
        );
        let (_, _) = settle(&ctx, now, 1.0, 510.0, &groups, &opts);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(0),
            "held after the pointer left"
        );
        assert!(ran.is_empty(), "ran {ran:?}");
    }

    #[test]
    fn a_press_on_a_settled_pod_over_a_command_holds_it_and_runs_nothing() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (opened, at) = open_create_by_rest(&ctx, &groups);
        let settled = step_until(&ctx, opened, 510.0, &groups, &opts, |s| !s.moving);
        assert!(
            settled - opened < 0.55,
            "the slide took {}",
            settled - opened
        );
        let centres: Vec<(&'static str, Pos2)> = ctx
            .data(|d| d.get_temp(egui::Id::unique("sliding_test").with("centres")))
            .unwrap_or_default();
        assert!(
            centres.iter().any(|(_, c)| (c.x - at.x).abs() < 20.0),
            "a command should lie under the pointer"
        );
        let mut now = settled;
        let mut ran = Vec::new();
        now += 0.02;
        ran.extend(
            run(&ctx, now, vec![press(at, true)], 510.0, &groups, &opts)
                .out
                .actions,
        );
        now += 0.02;
        ran.extend(
            run(&ctx, now, vec![press(at, false)], 510.0, &groups, &opts)
                .out
                .actions,
        );
        now += 0.02;
        run(
            &ctx,
            now,
            vec![move_to(Pos2::new(900.0, 300.0))],
            510.0,
            &groups,
            &opts,
        );
        let (_, _) = settle(&ctx, now, 1.0, 510.0, &groups, &opts);
        assert_eq!(state(&ctx).slide.open_pod(), Some(0), "held");
        assert!(ran.is_empty(), "ran {ran:?}");
    }

    #[test]
    fn a_click_on_the_name_of_the_held_pod_closes_it() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (opened, at) = open_create_by_rest(&ctx, &groups);
        // Hold Create by a click on its arrow, then click its name.
        let mut now = opened + 0.02;
        run(&ctx, now, vec![press(at, true)], 510.0, &groups, &opts);
        now += 0.02;
        run(&ctx, now, vec![press(at, false)], 510.0, &groups, &opts);
        let (t, _) = settle(&ctx, now, 0.5, 510.0, &groups, &opts);
        assert_eq!(state(&ctx).slide.open_pod(), Some(0));
        let name = Pos2::new(
            pod_rects(
                &run(&ctx, t + 0.02, Vec::new(), 510.0, &groups, &opts).shapes,
                ROW_H,
            )[0]
            .left()
                + 8.0,
            28.0,
        );
        run(&ctx, t + 0.04, vec![move_to(name)], 510.0, &groups, &opts);
        run(
            &ctx,
            t + 0.06,
            vec![press(name, true)],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            t + 0.08,
            vec![press(name, false)],
            510.0,
            &groups,
            &opts,
        );
        let (_, _) = settle(&ctx, t + 0.08, 0.5, 510.0, &groups, &opts);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            None,
            "the name click closes it"
        );
    }

    #[test]
    fn a_command_paused_on_then_clicked_still_runs() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let r = run(&ctx, 0.0, Vec::new(), 510.0, &groups, &opts);
        let at = caption_centre(&r.shapes, "line");
        run(&ctx, 0.01, vec![move_to(at)], 510.0, &groups, &opts);
        // The rest opens Create under the pointer; the press comes once the slide has settled.
        let t = step_until(&ctx, 0.01, 510.0, &groups, &opts, |s| {
            s.slide.open_pod() == Some(0) && !s.moving
        });
        let mut ran = Vec::new();
        ran.extend(
            run(&ctx, t + 0.02, vec![press(at, true)], 510.0, &groups, &opts)
                .out
                .actions,
        );
        ran.extend(
            run(
                &ctx,
                t + 0.04,
                vec![press(at, false)],
                510.0,
                &groups,
                &opts,
            )
            .out
            .actions,
        );
        assert_eq!(ran, vec!["c.line"]);
    }

    #[test]
    fn a_click_on_the_name_of_a_pod_that_opened_by_itself_holds_it() {
        let groups = symbol_groups("");
        let opts = SlidingOptions::default();
        let ctx = new_ctx();
        let (opened, _) = open_create_by_rest(&ctx, &groups);
        let (t, shown) = settle(&ctx, opened, 0.5, 510.0, &groups, &opts);
        assert_eq!(state(&ctx).slide.open_pod(), Some(0), "opened by the rest");
        let name = Pos2::new(pod_rects(&shown.shapes, ROW_H)[0].left() + 8.0, 28.0);
        run(&ctx, t + 0.02, vec![move_to(name)], 510.0, &groups, &opts);
        run(
            &ctx,
            t + 0.04,
            vec![press(name, true)],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            t + 0.06,
            vec![press(name, false)],
            510.0,
            &groups,
            &opts,
        );
        run(
            &ctx,
            t + 0.08,
            vec![move_to(Pos2::new(900.0, 300.0))],
            510.0,
            &groups,
            &opts,
        );
        let (_, _) = settle(&ctx, t + 0.08, 1.0, 510.0, &groups, &opts);
        assert_eq!(
            state(&ctx).slide.open_pod(),
            Some(0),
            "held after the pointer left"
        );
    }
}
