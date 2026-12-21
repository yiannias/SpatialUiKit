//! Layout and timing for a row of pods. Each pod is a vertical name strip
//! and a row of command buttons. With room, every command shows. Without it,
//! pods give up commands (and then whole commands, never names). Resting the
//! pointer on a compressed pod opens it around the pointer while the others
//! shrink.
//!
//! This module is pure logic: it takes widths and times and returns positions
//! and counts. It draws nothing and holds no `egui::Ui`. The rules come from the
//! Python model `2026-12-12_ribbon-slide-sim.py` and the written rules in
//! `2026-12-12_second-look.md` ("The Sliding Ribbon").

use crate::motion::{Spring, SpringTween};

/// Seconds the pointer must rest on a pod before it opens.
pub const REST_SECONDS: f64 = 0.15;
/// Seconds after the pointer leaves the ribbon before an open pod closes.
pub const LEAVE_SECONDS: f64 = 0.3;
/// Points the pointer may drift during a rest before the rest starts over.
const REST_MOVE: f64 = 4.0;
/// Seconds after a rest opens a pod in which a press on its name or arrow holds it open.
pub const LATE_CLICK_SECONDS: f64 = 0.6;

/// One pod: its buttons' widths, and how it gives up room.
#[derive(Clone, Debug, PartialEq)]
pub struct Pod {
    /// Width of each button, already scaled by the caller.
    pub buttons: Vec<f64>,
    /// Index of the armed (active) button. A hidden armed button takes the last shown place.
    pub armed: Option<usize>,
    /// Commands this pod keeps before others get spare room (usize::MAX: all of them).
    pub keep: usize,
    /// Who gets spare room: lower first. Pods with the same number share it evenly, the one showing fewest first.
    pub fill: u32,
    /// Holds controls of its own: never compresses, never opens.
    pub whole: bool,
    /// Stable name. When the ids change between steps, the ribbon starts over.
    pub id: &'static str,
}

/// Widths at the current size, already scaled by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// Name strip plus its margin, at the pod's left edge.
    pub lead: f64,
    /// Space after the last shown command.
    pub tail: f64,
    /// Width of the small arrow on a compressed pod.
    pub cue: f64,
    /// Width of a pod showing only its name and arrow (used when it shows 0 commands).
    pub bare: f64,
    /// Gaps to try, widest first. The last one is the tight gap used once pods compress.
    pub gaps: [f64; 3],
    /// Gap between commands inside one pod. `None` uses the row's gap, as before.
    pub button_gap: Option<f64>,
}

impl Measures {
    /// The sizes at 100 percent: lead 24, tail 8, cue 10, bare 28, gaps 8, 5, 3.
    pub const BASE: Measures = Measures {
        lead: 24.0,
        tail: 8.0,
        cue: 10.0,
        bare: 28.0,
        gaps: [8.0, 5.0, 3.0],
        button_gap: None,
    };

    /// Every width and gap multiplied by `by`.
    pub fn scaled(self, by: f64) -> Measures {
        Measures {
            lead: self.lead * by,
            tail: self.tail * by,
            cue: self.cue * by,
            bare: self.bare * by,
            gaps: self.gaps.map(|g| g * by),
            button_gap: self.button_gap.map(|g| g * by),
        }
    }

    /// The gap between commands inside one pod, given the row's gap.
    fn inner_gap(&self, row_gap: f64) -> f64 {
        self.button_gap.unwrap_or(row_gap)
    }

    fn tight_gap(&self) -> f64 {
        self.gaps[2]
    }
}

/// Where one pod goes: left edge, width, and the commands it shows, by button index.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub x: f64,
    pub width: f64,
    /// Button indices in display order.
    pub shown: Vec<usize>,
}

/// A laid-out row. `gap` is the space between pods and between commands.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub pods: Vec<Placed>,
    pub gap: f64,
}

impl Row {
    /// The pod under `x`, the command under `x` (if any, by button index), and
    /// the offset of `x` inside that command (or inside the pod when no command).
    /// `None` when `x` is outside every pod.
    pub fn under(&self, pods: &[Pod], m: &Measures, x: f64) -> Option<(usize, Option<usize>, f64)> {
        for (i, placed) in self.pods.iter().enumerate() {
            if x < placed.x || x >= placed.x + placed.width {
                continue;
            }
            let Some(pod) = pods.get(i) else {
                return Some((i, None, x - placed.x));
            };
            for (slot, &b) in placed.shown.iter().enumerate() {
                let inner = m.inner_gap(self.gap);
                let c = placed.x + slot_offset(pod, &placed.shown, slot, m.lead, inner);
                let bw = pod.buttons.get(b).copied().unwrap_or(0.0);
                if x >= c - inner / 2.0 && x < c + bw + inner / 2.0 {
                    return Some((i, Some(b), x - c));
                }
            }
            return Some((i, None, x - placed.x));
        }
        None
    }

    /// Left edge of the command in `slot` (its position in that pod's shown list) of `pod`.
    pub fn command_x(&self, pods: &[Pod], m: &Measures, pod: usize, slot: usize) -> f64 {
        match (self.pods.get(pod), pods.get(pod)) {
            (Some(placed), Some(p)) => {
                placed.x + slot_offset(p, &placed.shown, slot, m.lead, m.inner_gap(self.gap))
            }
            _ => 0.0,
        }
    }

    /// True when `pod` shows fewer commands than it has.
    pub fn hides(&self, pods: &[Pod], pod: usize) -> bool {
        match (self.pods.get(pod), pods.get(pod)) {
            (Some(placed), Some(p)) => placed.shown.len() < p.buttons.len(),
            _ => false,
        }
    }
}

/// Sum of floats in the same order and with the same compensation as CPython's
/// `sum()` (Neumaier), which the model uses. Plain addition rounds exact ties
/// the other way, and a tie decides whether a command shows.
fn fsum(values: impl Iterator<Item = f64>) -> f64 {
    let mut f = 0.0_f64;
    let mut c = 0.0_f64;
    for x in values {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f + c
    } else {
        f
    }
}

/// Commands shown by a pod: the first `n`, with each pin (a command the caller
/// must keep in view) taking the last slot that is not itself a pin.
fn shown_for(pod: &Pod, n: usize, pins: &[usize]) -> Vec<usize> {
    let len = pod.buttons.len();
    let mut s: Vec<usize> = (0..n.min(len)).collect();
    for &p in pins {
        if p >= len || s.contains(&p) {
            continue;
        }
        if let Some(slot) = (0..s.len()).rev().find(|&k| !pins.contains(&s[k])) {
            s[slot] = p;
        }
    }
    s
}

fn armed_pins(pod: &Pod) -> Vec<usize> {
    pod.armed.into_iter().collect()
}

/// Width of a pod showing `shown`: lead, tail, the buttons, the gaps between them,
/// and the arrow when some command is hidden.
fn width_of(pod: &Pod, m: &Measures, shown: &[usize], gap: f64) -> f64 {
    if shown.is_empty() && !pod.buttons.is_empty() {
        return m.bare;
    }
    let buttons = fsum(
        shown
            .iter()
            .map(|&b| pod.buttons.get(b).copied().unwrap_or(0.0)),
    );
    let inner = m.inner_gap(gap);
    let gaps = if shown.is_empty() {
        0.0
    } else {
        inner * (shown.len() - 1) as f64
    };
    let cue = if shown.len() < pod.buttons.len() {
        m.cue
    } else {
        0.0
    };
    m.lead + m.tail + buttons + gaps + cue
}

/// Offset of the command in `slot` from the pod's left edge.
fn slot_offset(pod: &Pod, shown: &[usize], slot: usize, lead: f64, gap: f64) -> f64 {
    // Same order as the model: lead + sum(width + gap), so ties round the same way.
    let before = fsum(
        shown
            .iter()
            .take(slot)
            .map(|&b| pod.buttons.get(b).copied().unwrap_or(0.0) + gap),
    );
    lead + before
}

fn plan_of(pods: &[Pod], counts: &[usize]) -> Vec<Vec<usize>> {
    pods.iter()
        .zip(counts)
        .map(|(pod, &n)| shown_for(pod, n, &armed_pins(pod)))
        .collect()
}

fn plan_total(pods: &[Pod], m: &Measures, shown: &[Vec<usize>], gap: f64) -> f64 {
    if pods.is_empty() {
        return 0.0;
    }
    let widths = fsum(
        pods.iter()
            .zip(shown)
            .map(|(pod, s)| width_of(pod, m, s, gap)),
    );
    widths + gap * (pods.len() - 1) as f64
}

fn plan_row(
    pods: &[Pod],
    m: &Measures,
    shown: &[Vec<usize>],
    gap: f64,
    lead: Option<(usize, f64)>,
) -> Row {
    let mut x = 0.0_f64;
    let mut out = Vec::with_capacity(pods.len());
    for (i, (pod, s)) in pods.iter().zip(shown).enumerate() {
        if let Some((p, l)) = lead {
            if i == p {
                x = x.max(l);
            }
        }
        let width = width_of(pod, m, s, gap);
        out.push(Placed {
            x,
            width,
            shown: s.clone(),
        });
        x += width + gap;
    }
    Row { pods: out, gap }
}

/// The layout with nothing open. Everything shows if it fits (gaps 8, 5, 3).
/// Otherwise the shrinking pods compress first, then all pods, then they go
/// down to none. Spare room goes back one command at a time.
pub fn rest(pods: &[Pod], m: &Measures, room: f64) -> Row {
    let full: Vec<usize> = pods.iter().map(|p| p.buttons.len()).collect();
    let full_shown = plan_of(pods, &full);
    for &gap in &m.gaps {
        if plan_total(pods, m, &full_shown, gap) <= room {
            return plan_row(pods, m, &full_shown, gap, None);
        }
    }
    let gap = m.tight_gap();
    // Stages: each pod at its keep; each at most 2; the lowest fill at most 2
    // and the rest at most 1; each at most 1; each none. Whole pods always show all.
    let lowest = pods.iter().filter(|p| !p.whole).map(|p| p.fill).min();
    let stage = |s: usize| -> Vec<usize> {
        pods.iter()
            .map(|pod| {
                let len = pod.buttons.len();
                if pod.whole {
                    return len;
                }
                let cap = match s {
                    0 => usize::MAX,
                    1 => 2,
                    2 => {
                        if Some(pod.fill) == lowest {
                            2
                        } else {
                            1
                        }
                    }
                    3 => 1,
                    _ => 0,
                };
                pod.keep.min(cap).min(len)
            })
            .collect()
    };
    let mut counts = stage(4);
    for s in 0..4 {
        let c = stage(s);
        if plan_total(pods, m, &plan_of(pods, &c), gap) <= room {
            counts = c;
            break;
        }
    }
    loop {
        let mut order: Vec<usize> = (0..pods.len()).collect();
        order.sort_by_key(|&i| (pods[i].fill, counts[i]));
        let mut grew = false;
        for i in order {
            if counts[i] < full[i] {
                let mut t = counts.clone();
                t[i] += 1;
                if plan_total(pods, m, &plan_of(pods, &t), gap) <= room {
                    counts = t;
                    grew = true;
                    break;
                }
            }
        }
        if !grew {
            break;
        }
    }
    plan_row(pods, m, &plan_of(pods, &counts), gap, None)
}

/// The row's width with every pod at none (whole pods whole), at the tight gap.
/// Callers use it to decide when pods must leave the row.
pub fn narrowest(pods: &[Pod], m: &Measures) -> f64 {
    let shown: Vec<Vec<usize>> = pods
        .iter()
        .map(|p| {
            if p.whole {
                (0..p.buttons.len()).collect()
            } else {
                Vec::new()
            }
        })
        .collect();
    plan_total(pods, m, &shown, m.tight_gap())
}

/// The narrowest row the sliding ribbon can open at: the widest row over every
/// choice of one non-whole pod fully shown, the others bare, whole pods whole, at
/// the tight gap. With no non-whole pod this is [`narrowest`].
pub fn narrowest_to_open(pods: &[Pod], m: &Measures) -> f64 {
    let base: Vec<Vec<usize>> = pods
        .iter()
        .map(|p| {
            if p.whole {
                (0..p.buttons.len()).collect()
            } else {
                Vec::new()
            }
        })
        .collect();
    let gap = m.tight_gap();
    let mut widest = plan_total(pods, m, &base, gap);
    for (k, pod) in pods.iter().enumerate().filter(|(_, p)| !p.whole) {
        let mut shown = base.clone();
        shown[k] = (0..pod.buttons.len()).collect();
        widest = widest.max(plan_total(pods, m, &shown, gap));
    }
    widest
}

/// State while one pod is open: neighbours and the open pod's widths.
struct Open<'a> {
    pods: &'a [Pod],
    m: &'a Measures,
    room: f64,
    pod: usize,
    pin: Option<usize>,
    gap: f64,
}

impl Open<'_> {
    fn shown(&self, i: usize, n: usize) -> Vec<usize> {
        let mut pins = armed_pins(&self.pods[i]);
        if i == self.pod {
            if let Some(k) = self.pin {
                pins.insert(0, k);
            }
        }
        shown_for(&self.pods[i], n, &pins)
    }

    fn width(&self, i: usize, n: usize) -> f64 {
        width_of(&self.pods[i], self.m, &self.shown(i, n), self.gap)
    }

    /// Width of the pods in `range` plus a gap after each.
    fn side(&self, range: std::ops::Range<usize>, counts: &[usize]) -> f64 {
        fsum(range.map(|i| self.width(i, counts[i]) + self.gap))
    }

    fn fits(&self, counts: &[usize]) -> bool {
        let n = self.pods.len();
        self.side(0..self.pod, counts)
            + self.width(self.pod, counts[self.pod])
            + self.side(self.pod + 1..n, counts)
            <= self.room
    }
}

fn regrow(plan: &Open, counts: &mut [usize], side: &[usize], budget: &mut f64) {
    let mut grew = true;
    while grew {
        grew = false;
        for &i in side {
            if counts[i] < plan.pods[i].buttons.len() {
                let d = plan.width(i, counts[i] + 1) - plan.width(i, counts[i]);
                if d <= *budget {
                    counts[i] += 1;
                    *budget -= d;
                    grew = true;
                }
            }
        }
    }
}

/// Where the pointer is and which command it is over in `from`, if that
/// command is in `pod`: (pointer x, offset inside the command, command index).
fn anchor_for(
    from: &Row,
    pods: &[Pod],
    m: &Measures,
    pod: usize,
    pointer: f64,
) -> Option<(f64, f64, usize)> {
    match from.under(pods, m, pointer) {
        Some((q, Some(k), off)) if q == pod => Some((pointer, off, k)),
        _ => None,
    }
}

fn open_core(
    pods: &[Pod],
    m: &Measures,
    room: f64,
    pod: usize,
    old_left: f64,
    anchor: Option<(f64, f64, usize)>,
) -> Row {
    if pod >= pods.len() {
        return rest(pods, m, room);
    }
    let gap = m.tight_gap();
    let n = pods.len();
    let plan = Open {
        pods,
        m,
        room,
        pod,
        pin: anchor.map(|a| a.2),
        gap,
    };
    let mut counts: Vec<usize> = (0..n)
        .map(|i| {
            if i == pod || pods[i].whole {
                pods[i].buttons.len()
            } else {
                pods[i].buttons.len().min(1)
            }
        })
        .collect();
    // Stage 1: the other pods at one command each. If the open pod and that do
    // not fit, every other pod (but the whole ones) goes to none at once.
    if !plan.fits(&counts) {
        for i in (0..n).filter(|&i| i != pod && !pods[i].whole) {
            counts[i] = 0;
        }
    }
    // Stage 2: still too narrow with every neighbour at none. The open pod
    // shows as many commands as fit (its pinned command and armed command first).
    if !plan.fits(&counts) {
        let len = pods[pod].buttons.len();
        let mut chosen = 0;
        for c in (0..len).rev() {
            counts[pod] = c;
            if plan.fits(&counts) {
                chosen = c;
                break;
            }
        }
        counts[pod] = chosen;
    }
    let shown_p = plan.shown(pod, counts[pod]);
    let w = plan.width(pod, counts[pod]);
    let left = plan.side(0..pod, &counts);
    let right = plan.side(pod + 1..n, &counts);
    let want = match anchor {
        Some((px, off, k)) => match shown_p.iter().position(|&b| b == k) {
            Some(slot) => {
                px - off - slot_offset(&pods[pod], &shown_p, slot, m.lead, m.inner_gap(gap))
            }
            None => old_left,
        },
        None => old_left,
    };
    let hi = room - w - right;
    let l = if hi < left {
        left
    } else {
        want.clamp(left, hi)
    };
    let mut budget_left = l - left;
    let mut budget_right = room - right - w - l;
    let left_side: Vec<usize> = (0..pod).rev().collect();
    let right_side: Vec<usize> = (pod + 1..n).collect();
    regrow(&plan, &mut counts, &left_side, &mut budget_left);
    regrow(&plan, &mut counts, &right_side, &mut budget_right);
    let shown: Vec<Vec<usize>> = (0..n).map(|i| plan.shown(i, counts[i])).collect();
    plan_row(pods, m, &shown, gap, Some((pod, l)))
}

/// Opens `pod` around `pointer`, keeping the command under the pointer under it
/// when it can. `from` is the layout the pointer is over now.
pub fn open(pods: &[Pod], m: &Measures, room: f64, pod: usize, pointer: f64, from: &Row) -> Row {
    let old_left = from.pods.get(pod).map_or(0.0, |p| p.x);
    let anchor = anchor_for(from, pods, m, pod, pointer);
    open_core(pods, m, room, pod, old_left, anchor)
}

/// One step of input: the time in seconds, and what the pointer and buttons are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub now: f64,
    /// Pointer (x in the row, y in the same units) while it is over the ribbon.
    pub pointer: Option<(f64, f64)>,
    /// Freezes opening and closing. The caller also passes true while a fly-out or menu that belongs to the ribbon is open.
    pub button_down: bool,
    /// Pods are still sliding. A rest may be counted, but no other pod opens until the slide ends.
    pub moving: bool,
    /// A tapped name or arrow, or keyboard focus entering this pod. Opens it at once.
    pub open: Option<usize>,
    /// Esc, a tap elsewhere, or focus leaving the ribbon.
    pub close: bool,
    /// Pods do not open on their own now (a command is under way, or the user chose to open only by clicking).
    pub quiet: bool,
    /// A command on the ribbon was clicked this frame.
    pub clicked: bool,
    /// The primary button went down this frame, on the ribbon.
    pub pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rest {
    pod: usize,
    anchor: (f64, f64),
    since: f64,
}

/// Straight-line distance between two pointer positions.
fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[derive(Clone, Debug, PartialEq)]
struct Seen {
    pods: Vec<Pod>,
    m: Measures,
    room: f64,
}

/// A command was clicked on `pod`, with the pointer at `anchor`. Until the pointer
/// leaves that pod, no rest opens a pod. `needs_move` is set when the pods changed
/// under the pointer: then the pointer must also move `REST_MOVE` points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Click {
    pod: usize,
    anchor: (f64, f64),
    needs_move: bool,
}

/// A pod that a rest opened with the pointer on its name or arrow. A press there
/// soon after holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Late {
    pod: usize,
    anchor: (f64, f64),
    since: f64,
}

/// Open or closed state of the ribbon, with its timers.
#[derive(Clone, Debug, Default)]
pub struct Slide {
    open: Option<usize>,
    /// Opened by a click, tap or keyboard focus. Holds until `close`, another open,
    /// or a change of pod ids. The pointer is ignored while it holds.
    held: bool,
    /// A rest-opened pod that a press may still hold.
    late: Option<Late>,
    /// Whether the last step's press held the pod open.
    took: bool,
    /// Where the pointer was at Esc, while it is still on the ribbon. Ignored until
    /// the pointer moves `REST_MOVE` points or leaves.
    ignore: Option<(f64, f64)>,
    click: Option<Click>,
    rest: Option<Rest>,
    /// When the pointer left the ribbon while a pod was open.
    left_at: Option<f64>,
    row: Option<Row>,
    seen: Option<Seen>,
    last_open: Option<usize>,
    /// The pod ids seen at the last step.
    ids: Vec<&'static str>,
    /// Whether each pod hides something in the current row.
    hidden: Vec<bool>,
    /// Whether every command shows at rest (then no pod opens).
    all_fit: bool,
    button_down: bool,
    moving: bool,
}

fn row_fits(row: &Row, pods: &[Pod]) -> bool {
    row.pods.len() == pods.len()
        && row
            .pods
            .iter()
            .zip(pods)
            .all(|(placed, pod)| placed.shown.iter().all(|&b| b < pod.buttons.len()))
}

impl Slide {
    /// Applies one step of input and returns the target layout.
    pub fn step(&mut self, pods: &[Pod], m: &Measures, room: f64, input: &Input) -> &Row {
        self.took = false;
        let rest_row = rest(pods, m, room);
        let all_fit = !rest_row
            .pods
            .iter()
            .zip(pods)
            .any(|(placed, pod)| placed.shown.len() < pod.buttons.len());
        let ids: Vec<&'static str> = pods.iter().map(|p| p.id).collect();
        let ids_changed = ids != self.ids;
        if ids_changed {
            // Different pods now: nothing carries over.
            self.ids = ids;
            self.open = None;
            self.held = false;
            self.late = None;
            self.rest = None;
            self.left_at = None;
            self.ignore = None;
            if let Some(c) = self.click.as_mut() {
                c.needs_move = true;
            }
        }
        if self.open.is_some_and(|p| p >= pods.len()) {
            self.open = None;
            self.held = false;
            self.left_at = None;
        }
        // The pod a press may hold ends when the pointer moves on or the pod changes.
        if let Some(l) = self.late {
            let moved = input
                .pointer
                .is_some_and(|q| dist(q, l.anchor) >= REST_MOVE);
            if moved || self.open != Some(l.pod) {
                self.late = None;
            }
        }
        let from = self
            .row
            .clone()
            .filter(|r| row_fits(r, pods))
            .unwrap_or_else(|| rest_row.clone());
        self.button_down = input.button_down;
        self.moving = input.moving;
        let mut open_x: Option<f64> = None;

        // A click holds off rests on its pod until the pointer leaves it.
        if let Some(c) = self.click {
            // Once the pods changed, only a move of REST_MOVE points (or leaving) ends the hold,
            // whichever pod is under the pointer. Before that, moving to another pod ends it.
            let still = input.pointer.is_some_and(|q| {
                if c.needs_move {
                    dist(q, c.anchor) < REST_MOVE
                } else {
                    from.under(pods, m, q.0).map(|h| h.0) == Some(c.pod)
                }
            });
            if !still {
                self.click = None;
            }
        }
        if input.clicked {
            if let Some(q) = input.pointer {
                let under = from.under(pods, m, q.0);
                if ids_changed {
                    // The pods swap under the pointer: hold until it moves.
                    self.click = Some(Click {
                        pod: under.map_or(usize::MAX, |h| h.0),
                        anchor: q,
                        needs_move: true,
                    });
                } else if let Some((p, Some(_), _)) = under {
                    self.click = Some(Click {
                        pod: p,
                        anchor: q,
                        needs_move: false,
                    });
                }
            }
        }

        if input.close {
            self.open = None;
            self.held = false;
            self.late = None;
            self.left_at = None;
            self.rest = None;
            self.ignore = input.pointer;
        }
        if let Some(p) = input.open {
            if p < pods.len() {
                let x = from.pods.get(p).map_or(0.0, |pl| pl.x) + m.lead;
                self.open = Some(p);
                self.held = true;
                self.late = None;
                self.ignore = None;
                self.left_at = None;
                self.rest = None;
                open_x = Some(x);
            }
        }

        let ignored = match (self.ignore, input.pointer) {
            (Some(ig), Some(q)) => dist(ig, q) < REST_MOVE,
            _ => false,
        };
        if !ignored {
            self.ignore = None;
        }
        if self.held {
            // A held pod ignores the pointer completely.
            self.rest = None;
        } else {
            match input.pointer {
                Some(_) if ignored => self.rest = None,
                Some(q) => {
                    let x = q.0;
                    self.left_at = None;
                    match from.under(pods, m, x).map(|h| h.0) {
                        Some(p)
                            if !input.button_down
                                && !input.quiet
                                && self.click.map(|c| c.pod) != Some(p) =>
                        {
                            let keep = self
                                .rest
                                .is_some_and(|r| r.pod == p && dist(q, r.anchor) < REST_MOVE);
                            if !keep {
                                self.rest = Some(Rest {
                                    pod: p,
                                    anchor: q,
                                    since: input.now,
                                });
                            }
                        }
                        _ => self.rest = None,
                    }
                }
                None => {
                    self.rest = None;
                    if self.open.is_some() && self.left_at.is_none() {
                        self.left_at = Some(input.now);
                    }
                }
            }
        }
        if input.quiet {
            self.rest = None;
        }

        if !input.button_down && !input.moving && !all_fit && self.click.is_none() {
            if let (Some(r), Some(q)) = (self.rest, input.pointer) {
                let x = q.0;
                if input.now - r.since >= REST_SECONDS
                    && self.open != Some(r.pod)
                    && from.hides(pods, r.pod)
                {
                    // A rest on a name or arrow (not a command) leaves a press a way to hold it.
                    let bare = matches!(from.under(pods, m, x), Some((_, None, _)));
                    self.open = Some(r.pod);
                    self.held = false;
                    self.left_at = None;
                    self.late = bare.then_some(Late {
                        pod: r.pod,
                        anchor: q,
                        since: input.now,
                    });
                    open_x = Some(x);
                }
            }
        }
        if input.pressed && !self.held {
            if let (Some(l), Some(q)) = (self.late, input.pointer) {
                if self.open == Some(l.pod)
                    && input.now - l.since < LATE_CLICK_SECONDS
                    && dist(q, l.anchor) < REST_MOVE
                {
                    self.held = true;
                    self.took = true;
                    self.late = None;
                    self.rest = None;
                    self.left_at = None;
                }
            }
        }

        if let Some(t) = self.left_at {
            if input.pointer.is_none() && !input.button_down && input.now - t >= LEAVE_SECONDS {
                self.open = None;
                self.left_at = None;
            }
        }

        if all_fit {
            self.open = None;
            self.held = false;
            self.left_at = None;
        }

        let seen = Seen {
            pods: pods.to_vec(),
            m: *m,
            room,
        };
        let layout_changed = self.seen.as_ref() != Some(&seen);
        let open_changed = self.open != self.last_open;
        if layout_changed || open_changed || self.row.is_none() {
            let target = match self.open {
                None => rest_row.clone(),
                Some(p) => {
                    let old_left = from.pods.get(p).map_or(0.0, |pl| pl.x);
                    let pointer = if open_changed {
                        open_x
                    } else {
                        input.pointer.map(|q| q.0)
                    };
                    let anchor = pointer.and_then(|x| anchor_for(&from, pods, m, p, x));
                    open_core(pods, m, room, p, old_left, anchor)
                }
            };
            self.row = Some(target);
        }
        self.seen = Some(seen);
        self.last_open = self.open;
        self.all_fit = all_fit;
        let row = self.row.get_or_insert(rest_row);
        self.hidden = (0..pods.len()).map(|p| row.hides(pods, p)).collect();
        row
    }

    /// The pod that is open now, if any.
    pub fn open_pod(&self) -> Option<usize> {
        self.open
    }

    /// True while a click, tap or keyboard focus holds the open pod open.
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// True for the one step in which a press held the open pod (see `LATE_CLICK_SECONDS`).
    pub fn took_press(&self) -> bool {
        self.took
    }

    /// True while a press where the pointer stands would hold the open pod
    /// (see `LATE_CLICK_SECONDS`), so nothing under the pointer should take it.
    pub fn may_take_press(&self, now: f64) -> bool {
        self.late
            .is_some_and(|l| now - l.since < LATE_CLICK_SECONDS)
    }

    /// Seconds from `now` until a timer could change the layout, for a repaint.
    /// `None` when no timer is running (or one is held by a button or a slide).
    pub fn wake_after(&self, now: f64) -> Option<f64> {
        if self.button_down {
            return None;
        }
        let mut due: Vec<f64> = Vec::new();
        if let Some(r) = self.rest {
            if !self.moving
                && !self.all_fit
                && self.open != Some(r.pod)
                && self.hidden.get(r.pod) == Some(&true)
            {
                due.push(r.since + REST_SECONDS);
            }
        }
        if let Some(t) = self.left_at {
            due.push(t + LEAVE_SECONDS);
        }
        if let Some(l) = self.late {
            due.push(l.since + LATE_CLICK_SECONDS);
        }
        due.into_iter()
            .filter(|&t| t > now)
            .map(|t| t - now)
            .fold(None, |best: Option<f64>, w| {
                Some(best.map_or(w, |b| b.min(w)))
            })
    }
}

/// Seconds a command or the cue takes to fade in or out.
pub const FADE_SECS: f64 = 0.12;
/// Seconds a new pod's content takes to fade in.
pub const CONTENT_FADE_SECS: f64 = 0.22;
/// Points an edge or a staying command may be from its target and still count as settled.
const SETTLED: f64 = 0.5;

/// Speed in units a second above which a moving pod still counts as moving.
const SWING_SPEED: f32 = 15.0;

/// One frame of the moving row, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// One per pod, in the order the pods were passed to [`Motion::follow`].
    pub pods: Vec<FramePod>,
    /// True while any pod edge or staying command is more than `SETTLED` from its target.
    pub moving: bool,
    /// Pods that left the row and are shrinking away. Empty from [`Motion::follow`].
    pub leaving: Vec<LeavingPod>,
}

/// A pod that left the row and is shrinking to nothing where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct LeavingPod {
    pub id: &'static str,
    /// Left edge, held where the pod was when it left.
    pub x: f64,
    pub width: f64,
}

/// One pod's place in a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct FramePod {
    /// Left edge, in the row's own units (the row starts at 0).
    pub x: f64,
    pub width: f64,
    /// Opacity of the side arrow, 0..1.
    pub cue: f32,
    /// Opacity of the pod's content, 0..1. Fades in for a new pod.
    pub content: f32,
    /// Commands drawn now, staying, appearing, or leaving.
    pub commands: Vec<FrameCommand>,
}

/// Which earlier pod a new pod takes over from, and how a leaving pod shrinks.
#[derive(Clone, Copy, Debug)]
pub struct Swap<'a> {
    /// Each pair is (new pod id, old pod id it replaces).
    pub morphs: &'a [(&'static str, &'static str)],
    /// Spring that shrinks a leaving pod's width to nothing.
    pub exit: Spring,
}

/// One command's place in a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameCommand {
    /// Button index within its pod.
    pub button: usize,
    /// Left edge, from the pod's left edge (the name strip's lead included, as `Row::command_x`).
    pub x: f64,
    /// Opacity, 0..1.
    pub opacity: f32,
}

/// A value that moves from `from` to `to` over `FADE_SECS` from `start`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fade {
    from: f32,
    to: f32,
    start: f64,
}

impl Fade {
    fn steady(value: f32, now: f64) -> Fade {
        Fade {
            from: value,
            to: value,
            start: now,
        }
    }

    fn value(&self, now: f64) -> f32 {
        let t = ((now - self.start) / FADE_SECS).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * t
    }

    /// Heads for `to` from wherever the fade is now (no-op when already heading there).
    fn aim(&mut self, now: f64, to: f32) {
        if self.to != to {
            *self = Fade {
                from: self.value(now),
                to,
                start: now,
            };
        }
    }

    fn done(&self, now: f64) -> bool {
        now - self.start >= FADE_SECS
    }
}

#[derive(Clone, Debug)]
struct TrackedCommand {
    button: usize,
    x: SpringTween,
    opacity: Fade,
    leaving: bool,
}

#[derive(Clone, Debug)]
struct TrackedPod {
    id: &'static str,
    x: SpringTween,
    width: SpringTween,
    cue: Fade,
    /// When the content fade-in began, if one is running or was started.
    content: Option<f64>,
    commands: Vec<TrackedCommand>,
}

#[derive(Clone, Debug)]
struct TrackedLeaving {
    id: &'static str,
    x: SpringTween,
    width: SpringTween,
}

/// Content opacity for a fade-in that began at `start` (None: fully shown).
fn content_at(start: Option<f64>, now: f64) -> f32 {
    match start {
        None => 1.0,
        Some(s) => ((now - s) / CONTENT_FADE_SECS).clamp(0.0, 1.0) as f32,
    }
}

fn content_fading(start: Option<f64>, now: f64) -> bool {
    start.is_some_and(|s| now - s < CONTENT_FADE_SECS)
}

/// Carries each pod and command from frame to frame, following the target
/// row with springs. Pods match by `id`, commands by button index.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    pods: Vec<TrackedPod>,
    leaving: Vec<TrackedLeaving>,
    started: bool,
    moving: bool,
}

fn cue_for(pod: &Pod, placed: &Placed) -> f32 {
    if placed.shown.len() < pod.buttons.len() {
        1.0
    } else {
        0.0
    }
}

/// A command's left edge in its pod, from the target row.
fn offset_in(target: &Row, pods: &[Pod], m: &Measures, pod: usize, slot: usize) -> f64 {
    target.command_x(pods, m, pod, slot) - target.pods[pod].x
}

/// A pod placed at its target with nothing moving, all commands shown at full opacity.
fn settled_pod(now: f64, pods: &[Pod], m: &Measures, target: &Row, i: usize) -> TrackedPod {
    let placed = &target.pods[i];
    TrackedPod {
        id: pods[i].id,
        x: SpringTween::new(placed.x as f32),
        width: SpringTween::new(placed.width as f32),
        cue: Fade::steady(cue_for(&pods[i], placed), now),
        content: None,
        commands: placed
            .shown
            .iter()
            .enumerate()
            .map(|(slot, &b)| TrackedCommand {
                button: b,
                x: SpringTween::new(offset_in(target, pods, m, i, slot) as f32),
                opacity: Fade::steady(1.0, now),
                leaving: false,
            })
            .collect(),
    }
}

impl Motion {
    /// Moves toward `target` and returns this frame's places. `spring` drives
    /// every pod edge and staying command. The first call, a change of ids with
    /// no pod in common, and `reduce` all jump to `target`.
    pub fn follow(
        &mut self,
        now: f64,
        pods: &[Pod],
        m: &Measures,
        target: &Row,
        spring: Spring,
        reduce: bool,
    ) -> Frame {
        let shares = pods.iter().any(|p| self.pods.iter().any(|t| t.id == p.id));
        if reduce || !self.started || !shares {
            self.jump(now, pods, m, target);
        } else {
            self.advance(now, pods, m, target, spring, None);
        }
        self.frame(now)
    }

    /// Like [`Motion::follow`], but a new pod can take over from a pod named in
    /// `swap`, and a pod that goes away shrinks instead of vanishing. A change
    /// with no pod in common animates; it does not jump.
    #[allow(clippy::too_many_arguments)]
    pub fn follow_swapping(
        &mut self,
        now: f64,
        pods: &[Pod],
        m: &Measures,
        target: &Row,
        spring: Spring,
        reduce: bool,
        swap: &Swap<'_>,
    ) -> Frame {
        if reduce || !self.started {
            self.jump(now, pods, m, target);
        } else {
            self.advance(now, pods, m, target, spring, Some(swap));
        }
        self.frame(now)
    }

    /// True while a command, the cue, or a pod's content is still fading (fades do not count as moving).
    pub fn fading(&self, now: f64) -> bool {
        self.pods.iter().any(|t| {
            !t.cue.done(now)
                || t.commands.iter().any(|c| !c.opacity.done(now))
                || content_fading(t.content, now)
        })
    }

    /// Places every pod at its target with nothing moving or leaving.
    fn jump(&mut self, now: f64, pods: &[Pod], m: &Measures, target: &Row) {
        self.pods = (0..pods.len())
            .map(|i| settled_pod(now, pods, m, target, i))
            .collect();
        self.leaving.clear();
        self.started = true;
        self.moving = false;
    }

    /// One step of motion. With `swap` None, pods that go away are dropped and
    /// new pods are placed at once. With `swap`, see [`Motion::follow_swapping`].
    fn advance(
        &mut self,
        now: f64,
        pods: &[Pod],
        m: &Measures,
        target: &Row,
        spring: Spring,
        swap: Option<&Swap<'_>>,
    ) {
        let mut old = std::mem::take(&mut self.pods);
        let mut gone = std::mem::take(&mut self.leaving);
        let mut next = Vec::with_capacity(pods.len());
        for (i, pod) in pods.iter().enumerate() {
            let placed = &target.pods[i];
            let tracked = if let Some(k) = old.iter().position(|t| t.id == pod.id) {
                let t = old.swap_remove(k);
                let mut t = follow_pod(t, now, pods, m, target, i, spring);
                if swap.is_none() {
                    t.content = None;
                }
                t
            } else if let Some(k) = gone.iter().position(|l| l.id == pod.id) {
                // Came back while leaving: resumes from where it is.
                let l = gone.swap_remove(k);
                let t = carried(l, now, cue_for(pod, placed));
                follow_pod(t, now, pods, m, target, i, spring)
            } else if let Some((x, width)) =
                swap.and_then(|s| claim(s, pods, &mut old, &mut gone, pod.id))
            {
                // Takes over the old pod's x and width, springs included. The rest is its own.
                let mut t = settled_pod(now, pods, m, target, i);
                t.x = x;
                t.x.retarget(now, placed.x as f32, spring);
                t.width = width;
                t.width.retarget(now, placed.width as f32, spring);
                t.content = Some(now);
                t
            } else if swap.is_some() {
                // Nothing to take over from: the width grows from 0 at the target x.
                let mut t = settled_pod(now, pods, m, target, i);
                t.width = SpringTween::new(0.0);
                t.width.retarget(now, placed.width as f32, spring);
                t.content = Some(now);
                t
            } else {
                settled_pod(now, pods, m, target, i)
            };
            next.push(tracked);
        }
        self.pods = next;
        match swap {
            Some(s) => {
                // Old pods nobody took over start leaving where they are.
                for t in old.drain(..) {
                    gone.push(TrackedLeaving {
                        id: t.id,
                        x: t.x,
                        width: t.width,
                    });
                }
                self.leaving = gone
                    .into_iter()
                    .filter_map(|mut l| {
                        let here = l.x.value(now);
                        l.x.snap(here);
                        l.width.retarget(now, 0.0, s.exit);
                        (l.width.value(now) > 0.5 || l.width.is_animating(now)).then_some(l)
                    })
                    .collect();
            }
            None => self.leaving.clear(),
        }
        self.moving = self.is_moving(now);
    }

    /// True while a pod edge, a staying command, or a shrinking pod is still moving.
    fn is_moving(&self, now: f64) -> bool {
        // A spring can cross its target at speed, so a pod is also moving while fast.
        let fast = |v: f32| v.abs() > SWING_SPEED;
        let staying = self.pods.iter().any(|t| {
            let edge_off = (t.x.value(now) - t.x.target()).abs() > SETTLED as f32
                || ((t.x.value(now) + t.width.value(now)) - (t.x.target() + t.width.target()))
                    .abs()
                    > SETTLED as f32;
            edge_off
                || fast(t.x.velocity(now))
                || fast(t.width.velocity(now))
                || t.commands.iter().any(|c| {
                    !c.leaving
                        && ((c.x.value(now) - c.x.target()).abs() > SETTLED as f32
                            || fast(c.x.velocity(now)))
                })
        });
        staying || self.leaving.iter().any(|l| l.width.value(now) > 0.5)
    }

    fn frame(&self, now: f64) -> Frame {
        Frame {
            pods: self
                .pods
                .iter()
                .map(|t| FramePod {
                    x: t.x.value(now) as f64,
                    width: t.width.value(now) as f64,
                    cue: t.cue.value(now),
                    content: content_at(t.content, now),
                    commands: t
                        .commands
                        .iter()
                        .map(|c| FrameCommand {
                            button: c.button,
                            x: c.x.value(now) as f64,
                            opacity: c.opacity.value(now),
                        })
                        .collect(),
                })
                .collect(),
            moving: self.moving,
            leaving: self
                .leaving
                .iter()
                .map(|l| LeavingPod {
                    id: l.id,
                    x: l.x.value(now) as f64,
                    width: l.width.value(now) as f64,
                })
                .collect(),
        }
    }
}

/// A pod that picks up a leaving pod's place, with no commands yet.
fn carried(l: TrackedLeaving, now: f64, cue: f32) -> TrackedPod {
    TrackedPod {
        id: l.id,
        x: l.x,
        width: l.width,
        cue: Fade::steady(cue, now),
        content: None,
        commands: Vec::new(),
    }
}

/// Takes over the place of the old pod that `new_id` replaces, if the swap
/// names one and it is gone from `pods` this frame. Removes it from its list.
fn claim(
    swap: &Swap<'_>,
    pods: &[Pod],
    old: &mut Vec<TrackedPod>,
    gone: &mut Vec<TrackedLeaving>,
    new_id: &str,
) -> Option<(SpringTween, SpringTween)> {
    let (_, old_id) = swap.morphs.iter().find(|(new, _)| *new == new_id)?;
    if pods.iter().any(|p| p.id == *old_id) {
        return None;
    }
    if let Some(k) = old.iter().position(|t| t.id == *old_id) {
        let t = old.swap_remove(k);
        return Some((t.x, t.width));
    }
    let k = gone.iter().position(|l| l.id == *old_id)?;
    let l = gone.swap_remove(k);
    Some((l.x, l.width))
}

/// Retargets a pod that stays, and fades its commands. A command that leaves
/// stops where it is, fades to nothing, and is dropped once faded.
fn follow_pod(
    mut t: TrackedPod,
    now: f64,
    pods: &[Pod],
    m: &Measures,
    target: &Row,
    i: usize,
    spring: Spring,
) -> TrackedPod {
    let placed = &target.pods[i];
    t.x.retarget(now, placed.x as f32, spring);
    t.width.retarget(now, placed.width as f32, spring);
    t.cue.aim(now, cue_for(&pods[i], placed));
    let mut commands = Vec::with_capacity(placed.shown.len());
    for (slot, &b) in placed.shown.iter().enumerate() {
        let x = offset_in(target, pods, m, i, slot) as f32;
        match t.commands.iter().position(|c| c.button == b) {
            Some(k) => {
                let mut c = t.commands.swap_remove(k);
                c.x.retarget(now, x, spring);
                c.opacity.aim(now, 1.0);
                c.leaving = false;
                commands.push(c);
            }
            None => commands.push(TrackedCommand {
                button: b,
                x: SpringTween::new(x),
                opacity: Fade {
                    from: 0.0,
                    to: 1.0,
                    start: now,
                },
                leaving: false,
            }),
        }
    }
    for mut c in t.commands.drain(..) {
        if !c.leaving {
            let here = c.x.value(now);
            c.x.snap(here);
            c.leaving = true;
        }
        c.opacity.aim(now, 0.0);
        if !(c.opacity.to == 0.0 && c.opacity.done(now)) {
            commands.push(c);
        }
    }
    t.commands = commands;
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATE: [f64; 8] = [24.0, 24.0, 24.3625, 34.5625, 26.8625, 24.0, 24.0, 24.5625];
    const MODIFY: [f64; 8] = [25.575, 24.0, 28.3125, 28.45, 24.0, 24.0, 31.35, 29.05];
    const SYMBOL: [f64; 3] = [38.2875, 28.6, 24.0];
    const EDIT: [f64; 4] = [24.0875, 24.0, 24.0, 25.425];
    const M: Measures = Measures::BASE;

    /// The four model pods. `spline` arms CREATE index 4; `scale` arms MODIFY index 4.
    fn model(spline: bool, scale: bool) -> Vec<Pod> {
        vec![
            Pod {
                buttons: CREATE.to_vec(),
                armed: spline.then_some(4),
                keep: 2,
                fill: 0,
                whole: false,
                id: "create",
            },
            Pod {
                buttons: MODIFY.to_vec(),
                armed: scale.then_some(4),
                keep: 2,
                fill: 0,
                whole: false,
                id: "modify",
            },
            Pod {
                buttons: SYMBOL.to_vec(),
                armed: None,
                keep: usize::MAX,
                fill: 1,
                whole: false,
                id: "symbol",
            },
            Pod {
                buttons: EDIT.to_vec(),
                armed: None,
                keep: usize::MAX,
                fill: 1,
                whole: false,
                id: "edit",
            },
        ]
    }

    fn counts(row: &Row) -> Vec<usize> {
        row.pods.iter().map(|p| p.shown.len()).collect()
    }

    /// Row end: where the last pod stops.
    fn row_end(row: &Row) -> f64 {
        row.pods.last().map_or(0.0, |p| p.x + p.width)
    }

    /// Every state the sweep visits: rest, then each pod opened from rest.
    fn states(pods: &[Pod], m: &Measures, room: f64, r: &Row) -> Vec<(Row, Option<usize>)> {
        let mut out = vec![(r.clone(), None)];
        for p in 0..pods.len() {
            let a = r.pods[p].x;
            out.push((open(pods, m, room, p, a + m.lead + 5.0, r), Some(p)));
        }
        out
    }

    #[derive(Debug, Default, PartialEq)]
    struct Tally {
        rest: Vec<usize>,
        tries: u32,
        moved: u32,
        lost: u32,
        off: u32,
        flips: u32,
    }

    /// Port of the model's `check`: from rest and from each open pod, with the
    /// pointer at every fourth point starting at 0.5.
    fn sweep(pods: &[Pod], m: &Measures, room: f64) -> Tally {
        let r = rest(pods, m, room);
        let mut t = Tally {
            rest: counts(&r),
            ..Tally::default()
        };
        if !r
            .pods
            .iter()
            .zip(pods)
            .any(|(p, pod)| p.shown.len() < pod.buttons.len())
        {
            return t;
        }
        for (state, was) in states(pods, m, room, &r) {
            let mut x = 0.5_f64;
            while x < room {
                if let Some((p, cmd, _)) = state.under(pods, m, x) {
                    let shown_less = state.pods[p].shown.len() < pods[p].buttons.len();
                    if Some(p) != was && (was.is_none() || shown_less) {
                        let n = open(pods, m, room, p, x, &state);
                        t.tries += 1;
                        let q = n.under(pods, m, x);
                        if q.map(|h| h.0) != Some(p) {
                            t.lost += 1;
                        }
                        let cmd2 = q.and_then(|h| h.1);
                        if cmd.is_some() && cmd2 != cmd {
                            t.moved += 1;
                        }
                        if row_end(&n) > room + 0.5 {
                            t.off += 1;
                        }
                        if q.map(|h| h.0) == Some(p) {
                            let n2 = open(pods, m, room, p, x, &n);
                            if n.pods
                                .iter()
                                .zip(&n2.pods)
                                .any(|(a, b)| (a.x - b.x).abs() > 0.6)
                            {
                                t.flips += 1;
                            }
                        }
                    }
                }
                x += 4.0;
            }
        }
        t
    }

    #[test]
    fn conformance_with_python_model() {
        // rest counts, tries, moved (from the model's own run; lost, off, flips are 0)
        let cases: [(f64, bool, bool, [usize; 4], u32, u32); 18] = [
            (494.0, false, false, [3, 2, 3, 4], 330, 80),
            (510.0, false, false, [3, 2, 3, 4], 337, 78),
            (560.0, false, false, [3, 4, 3, 4], 377, 35),
            (600.0, false, false, [4, 4, 3, 4], 462, 48),
            (700.0, false, false, [6, 5, 3, 4], 509, 13),
            (800.0, false, false, [8, 7, 3, 4], 528, 3),
            (494.0, true, false, [3, 2, 3, 4], 338, 114),
            (510.0, true, false, [3, 2, 3, 4], 345, 120),
            (560.0, true, false, [4, 3, 3, 4], 368, 78),
            (600.0, true, false, [4, 4, 3, 4], 454, 78),
            (700.0, true, false, [6, 5, 3, 4], 509, 13),
            (800.0, true, false, [8, 7, 3, 4], 528, 3),
            (494.0, false, true, [3, 2, 3, 4], 337, 88),
            (510.0, false, true, [3, 2, 3, 4], 345, 81),
            (560.0, false, true, [4, 3, 3, 4], 379, 47),
            (600.0, false, true, [4, 4, 3, 4], 458, 46),
            (700.0, false, true, [6, 5, 3, 4], 508, 13),
            (800.0, false, true, [8, 7, 3, 4], 528, 3),
        ];
        for (room, spline, scale, rest_counts, tries, moved) in cases {
            let pods = model(spline, scale);
            let t = sweep(&pods, &M, room);
            assert_eq!(
                t.rest,
                rest_counts.to_vec(),
                "rest at {room} spline={spline} scale={scale}"
            );
            assert_eq!(
                t.tries, tries,
                "tries at {room} spline={spline} scale={scale}"
            );
            assert_eq!(
                t.moved, moved,
                "moved at {room} spline={spline} scale={scale}"
            );
            assert_eq!(
                (t.lost, t.off, t.flips),
                (0, 0, 0),
                "at {room} spline={spline} scale={scale}"
            );
        }
    }

    #[test]
    fn move_between_pods_at_494_ends_on_the_pod_under_pointer() {
        for (spline, scale) in [(false, false), (true, false), (false, true)] {
            let t = sweep(&model(spline, scale), &M, 494.0);
            assert_eq!((t.lost, t.off), (0, 0));
        }
    }

    #[test]
    fn names_stay_in_view_below_494_and_scaled() {
        let names_fit =
            |pods: &[Pod], m: &Measures, room: f64| row_end(&rest(pods, m, 0.0)) <= room;
        let check = |pods: &[Pod], m: &Measures, room: f64| {
            let r = rest(pods, m, room);
            for (state, was) in states(pods, m, room, &r) {
                let mut x = 0.5_f64;
                while x < room {
                    if let Some((p, cmd, _)) = state.under(pods, m, x) {
                        if Some(p) != was {
                            let n = open(pods, m, room, p, x, &state);
                            assert!(row_end(&n) <= room + 0.5, "row ends past {room} at x {x}");
                            for placed in &n.pods {
                                assert!(placed.x >= -0.5 && placed.x <= room, "name off at {room}");
                            }
                            if let Some(k) = cmd {
                                let bw = pods[p].buttons[k];
                                let needs = row_end(&rest(pods, m, 0.0)) + bw;
                                if needs <= room {
                                    assert!(
                                        n.pods[p].shown.contains(&k),
                                        "command {k} not on open pod {p} at {room}, x {x}"
                                    );
                                }
                            }
                        }
                    }
                    x += 4.0;
                }
            }
        };
        let pods = model(false, false);
        let mut room = 180.0_f64;
        while room <= 490.0 {
            assert!(names_fit(&pods, &M, room), "names should fit at {room}");
            check(&pods, &M, room);
            room += 10.0;
        }
        let scaled = M.scaled(1.5);
        let big: Vec<Pod> = model(false, false)
            .into_iter()
            .map(|p| Pod {
                buttons: p.buttons.iter().map(|w| w * 1.5).collect(),
                ..p
            })
            .collect();
        let mut room = 494.0_f64;
        while room <= 740.0 {
            assert!(
                names_fit(&big, &scaled, room),
                "scaled names should fit at {room}"
            );
            check(&big, &scaled, room);
            room += 10.0;
        }
    }

    /// A ribbon under test: its Slide, pods and room. Each call steps the Slide
    /// once and returns the target row.
    struct Rig {
        s: Slide,
        pods: Vec<Pod>,
        room: f64,
        m: Measures,
    }

    /// Height of the ribbon's middle: where the tests keep the pointer when only x matters.
    const RIBBON_Y: f64 = 70.0;

    impl Rig {
        fn new(pods: Vec<Pod>, room: f64) -> Rig {
            Rig::with(pods, room, M)
        }

        fn with(pods: Vec<Pod>, room: f64, m: Measures) -> Rig {
            Rig {
                s: Slide::default(),
                pods,
                room,
                m,
            }
        }

        /// One step at `now` with the pointer at x `pointer` (y on the ribbon's middle) and no button down.
        fn at(&mut self, now: f64, pointer: Option<f64>) -> &Row {
            self.step(&Input {
                now,
                pointer: pointer.map(|x| (x, RIBBON_Y)),
                ..Input::default()
            })
        }

        /// One step with the whole `Input`.
        fn step(&mut self, input: &Input) -> &Row {
            self.s.step(&self.pods, &self.m, self.room, input)
        }

        fn open_pod(&self) -> Option<usize> {
            self.s.open_pod()
        }
    }

    #[test]
    fn everything_shows_and_nothing_opens_from_804() {
        for room in [804.0_f64, 900.0, 1200.0] {
            let pods = model(true, true);
            let r0 = rest(&pods, &M, room);
            assert_eq!(counts(&r0), vec![8, 8, 3, 4], "room {room}");
            let x = r0.pods[0].x + 29.0;
            let mut r = Rig::new(pods, room);
            r.at(0.0, Some(x));
            r.at(5.0, Some(x));
            assert_eq!(r.open_pod(), None, "room {room}");
        }
    }

    #[test]
    fn quick_pass_does_not_open() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.1, None);
        r.at(0.5, None);
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn a_click_that_swaps_the_pods_holds_off_rests_until_the_pointer_moves() {
        let pods = model(false, false);
        let r0 = rest(&pods, &M, 494.0);
        let p = (0..pods.len())
            .find(|&p| r0.hides(&pods, p))
            .expect("a pod hides something");
        let x = r0.pods[p].x + 2.0;
        let names = ["a", "b", "c", "d"];
        let swapped: Vec<Pod> = pods
            .iter()
            .enumerate()
            .map(|(i, pod)| Pod {
                id: names[i],
                ..pod.clone()
            })
            .collect();
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x));
        r.pods = swapped;
        r.step(&Input {
            now: 0.05,
            pointer: Some((x, RIBBON_Y)),
            clicked: true,
            ..Input::default()
        });
        for k in 1..=50 {
            r.at(0.05 + f64::from(k) * 0.02, Some(x));
        }
        assert_eq!(r.open_pod(), None, "a rest after a click opens nothing");
        r.at(1.1, Some(x + 5.0));
        r.at(1.3, Some(x + 5.0));
        assert_eq!(r.open_pod(), Some(p), "moving 5 points and resting opens");
    }

    #[test]
    fn rest_opens_after_0_15_seconds() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.14, Some(x0));
        assert_eq!(r.open_pod(), None);
        assert!((r.s.wake_after(0.14).unwrap() - 0.01).abs() < 1e-9);
        r.at(0.15, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
        assert_eq!(r.s.wake_after(0.2), None);
    }

    /// A pod that hides something at rest, and a pointer x on its name strip.
    fn name_point(pods: &[Pod], room: f64) -> (usize, f64) {
        let r0 = rest(pods, &M, room);
        let p = (0..pods.len())
            .find(|&p| r0.hides(pods, p))
            .expect("a pod hides something");
        let x = r0.pods[p].x + 2.0;
        assert!(matches!(r0.under(pods, &M, x), Some((q, None, _)) if q == p));
        (p, x)
    }

    /// One step with the primary button just pressed at `x`. Returns `took_press`.
    fn press_at(r: &mut Rig, now: f64, x: f64) -> bool {
        r.step(&Input {
            now,
            pointer: Some((x, RIBBON_Y)),
            button_down: true,
            pressed: true,
            ..Input::default()
        });
        r.s.took_press()
    }

    /// One step with the button released at `x`.
    fn release_at(r: &mut Rig, now: f64, x: f64) {
        r.at(now, Some(x));
    }

    #[test]
    fn a_press_soon_after_a_rest_on_the_arrow_holds_the_pod() {
        for dt in [0.1, 0.5] {
            let pods = model(false, false);
            let (p, x) = name_point(&pods, 494.0);
            let mut r = Rig::new(pods, 494.0);
            r.at(0.0, Some(x));
            r.at(0.15, Some(x));
            assert_eq!(r.open_pod(), Some(p), "the rest opens the pod");
            assert!(press_at(&mut r, 0.15 + dt, x), "dt {dt}: press taken");
            assert!(r.s.is_held(), "dt {dt}: held");
            release_at(&mut r, 0.15 + dt + 0.05, x);
            r.at(3.0, Some(x));
            assert_eq!(r.open_pod(), Some(p), "dt {dt}: still open after release");
        }
    }

    #[test]
    fn a_press_later_than_0_6_seconds_after_the_open_does_not_hold() {
        let pods = model(false, false);
        let (p, x) = name_point(&pods, 494.0);
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x));
        r.at(0.15, Some(x));
        assert!(!press_at(&mut r, 0.85, x));
        assert!(!r.s.is_held());
        assert_eq!(r.open_pod(), Some(p));
    }

    #[test]
    fn a_press_after_the_pointer_moved_5_points_does_not_hold() {
        let pods = model(false, false);
        let (_, x) = name_point(&pods, 494.0);
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x));
        r.at(0.15, Some(x));
        assert!(!press_at(&mut r, 0.25, x + 5.0));
        assert!(!r.s.is_held());
    }

    #[test]
    fn a_press_after_a_rest_on_a_command_does_not_hold() {
        let pods = model(false, false);
        let r0 = rest(&pods, &M, 494.0);
        let p = (0..pods.len())
            .find(|&p| r0.hides(&pods, p) && !r0.pods[p].shown.is_empty())
            .expect("a pod hides and shows a command");
        let x = r0.command_x(&pods, &M, p, 0) + 2.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x));
        r.at(0.15, Some(x));
        assert_eq!(r.open_pod(), Some(p), "the rest opens the pod");
        assert!(!press_at(&mut r, 0.25, x));
        assert!(!r.s.is_held());
        assert_eq!(r.open_pod(), Some(p));
    }

    #[test]
    fn took_press_is_true_for_the_one_step_of_the_press() {
        let pods = model(false, false);
        let (_, x) = name_point(&pods, 494.0);
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x));
        r.at(0.15, Some(x));
        assert!(press_at(&mut r, 0.2, x));
        r.at(0.22, Some(x));
        assert!(!r.s.took_press(), "the step after the press");
        r.step(&Input {
            now: 0.24,
            pointer: Some((x, RIBBON_Y)),
            button_down: true,
            ..Input::default()
        });
        assert!(!r.s.took_press(), "a held button without a new press");
    }

    #[test]
    fn held_button_never_opens_and_rest_starts_on_release() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        for k in 0..11 {
            let now = k as f64 * 0.1;
            r.step(&Input {
                now,
                pointer: Some((x0, RIBBON_Y)),
                button_down: true,
                ..Input::default()
            });
        }
        assert_eq!(r.open_pod(), None);
        r.at(1.0, Some(x0));
        assert_eq!(r.open_pod(), None);
        r.at(1.16, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn leave_and_return_cancels_the_close() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
        r.at(1.0, None);
        r.at(1.2, Some(x0));
        r.at(1.5, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
        r.at(2.0, None);
        r.at(2.29, None);
        assert_eq!(r.open_pod(), Some(0));
        r.at(2.31, None);
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn drag_out_closes_on_release() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        r.step(&Input {
            now: 1.0,
            pointer: None,
            button_down: true,
            ..Input::default()
        });
        r.step(&Input {
            now: 1.5,
            pointer: None,
            button_down: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(0));
        r.step(&Input {
            now: 1.6,
            pointer: None,
            button_down: false,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn moving_to_a_second_pod_opens_it_after_its_own_rest() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        let row = r.at(0.2, Some(x0)).clone();
        assert_eq!(r.open_pod(), Some(0));
        let x1 = row.pods[1].x + 5.0;
        r.at(1.0, Some(x1));
        r.at(1.1, Some(x1));
        assert_eq!(r.open_pod(), Some(0));
        r.at(1.16, Some(x1));
        assert_eq!(r.open_pod(), Some(1));
    }

    #[test]
    fn moving_blocks_opening_until_the_slide_ends() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        let moving = |now| Input {
            now,
            pointer: Some((x0, RIBBON_Y)),
            moving: true,
            ..Input::default()
        };
        r.step(&moving(0.0));
        r.step(&moving(0.3));
        assert_eq!(r.open_pod(), None);
        r.at(0.4, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn explicit_open_holds_without_pointer_until_close() {
        let pods = model(false, false);
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            open: Some(1),
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(1));
        r.at(5.0, None);
        assert_eq!(r.open_pod(), Some(1));
        r.step(&Input {
            now: 5.1,
            close: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn resize_while_open_keeps_the_open_pod_and_its_left_edge() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        let before = r.at(0.2, Some(x0)).pods[0].x;
        r.room = 520.0;
        let after = r.at(0.25, Some(x0)).pods[0].x;
        assert_eq!(r.open_pod(), Some(0));
        assert!((before - after).abs() < 0.01);
    }

    #[test]
    fn resting_on_a_shrunk_pod_opens_it_from_each_open_pod() {
        // Open each pod that hides commands at rest, then rest on each other pod.
        for a in 0..4 {
            for b in 0..4 {
                let pods = model(false, false);
                let rest_row = rest(&pods, &M, 494.0);
                if a == b || !rest_row.hides(&pods, a) {
                    continue;
                }
                let x_a = rest_row.pods[a].x + 29.0;
                let mut r = Rig::new(pods.clone(), 494.0);
                r.at(0.0, Some(x_a));
                let open_row = r.at(0.2, Some(x_a)).clone();
                assert_eq!(r.open_pod(), Some(a));
                let x_b = open_row.pods[b].x + 5.0;
                r.at(1.0, Some(x_b));
                if !open_row.hides(&pods, b) {
                    r.at(1.5, Some(x_b));
                    assert_eq!(r.open_pod(), Some(a), "pod {b} hides nothing, from {a}");
                    continue;
                }
                let wake = r.s.wake_after(1.0);
                assert!(
                    wake.is_some_and(|w| (w - REST_SECONDS).abs() < 1e-9),
                    "timer from {a} to {b}: {wake:?}"
                );
                let row = r.at(1.16, Some(x_b)).clone();
                assert_eq!(r.open_pod(), Some(b), "from {a} to {b}");
                assert_eq!(
                    row.under(&pods, &M, x_b).map(|h| h.0),
                    Some(b),
                    "pointer {x_b} not over pod {b} after {a} to {b}: {:?}",
                    row.pods.iter().map(|p| (p.x, p.width)).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn resting_on_pod_three_shows_its_four_commands() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods.clone(), 494.0);
        r.at(0.0, Some(x0));
        let open_row = r.at(0.2, Some(x0)).clone();
        assert_eq!(open_row.pods[3].shown.len(), 1);
        let x3 = open_row.pods[3].x + 5.0;
        r.at(1.0, Some(x3));
        let row = r.at(1.16, Some(x3)).clone();
        assert_eq!(r.open_pod(), Some(3));
        assert_eq!(row.pods[3].shown, vec![0, 1, 2, 3]);
        assert_eq!(row.under(&pods, &M, x3).map(|h| h.0), Some(3));
    }

    #[test]
    fn esc_keeps_the_pod_shut_until_the_pointer_moves_four_points() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
        r.step(&Input {
            now: 0.3,
            pointer: Some((x0, RIBBON_Y)),
            close: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
        r.at(0.5, Some(x0));
        r.at(1.0, Some(x0));
        assert_eq!(r.open_pod(), None, "still resting after Esc");
        r.at(1.2, Some(x0 + 3.0));
        r.at(1.5, Some(x0 + 3.0));
        assert_eq!(r.open_pod(), None, "moved 3 points");
        r.at(1.6, Some(x0 + 4.0));
        r.at(1.76, Some(x0 + 4.0));
        assert_eq!(r.open_pod(), Some(0), "moved 4 points, rest counts again");
    }

    #[test]
    fn esc_then_leaving_and_returning_reopens_on_rest() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        r.step(&Input {
            now: 0.3,
            pointer: Some((x0, RIBBON_Y)),
            close: true,
            ..Input::default()
        });
        r.at(0.4, None);
        r.at(0.5, Some(x0));
        r.at(0.66, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn wake_after_counts_only_timers_that_change_the_layout() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        // A held pod has no leave timer.
        let mut r = Rig::new(pods.clone(), 494.0);
        r.step(&Input {
            now: 0.0,
            open: Some(0),
            ..Input::default()
        });
        assert_eq!(r.s.wake_after(0.0), None);
        // Esc with the pointer still on the ribbon: no rest timer.
        let mut r = Rig::new(pods.clone(), 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        r.step(&Input {
            now: 0.3,
            pointer: Some((x0, RIBBON_Y)),
            close: true,
            ..Input::default()
        });
        assert_eq!(r.s.wake_after(0.3), None);
        // Keyboard open with the pointer lying still over pod 0: no rest timer.
        let mut r = Rig::new(pods.clone(), 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            open: Some(1),
            ..Input::default()
        });
        assert_eq!(r.s.wake_after(0.0), None);
        // Moving: no rest timer either.
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            moving: true,
            ..Input::default()
        });
        assert_eq!(r.s.wake_after(0.0), None);
    }

    #[test]
    fn explicit_open_holds_against_rest_and_leave() {
        let pods = model(false, false);
        let x_other = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x_other, RIBBON_Y)),
            open: Some(1),
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(1));
        r.at(0.2, Some(x_other));
        r.at(1.0, Some(x_other + 4.0));
        r.at(1.5, Some(x_other + 4.0));
        assert_eq!(r.open_pod(), Some(1), "a held pod ignores resting on pod 0");
        r.at(2.0, None);
        r.at(5.0, None);
        assert_eq!(r.open_pod(), Some(1), "a held pod does not close on leave");
        r.step(&Input {
            now: 5.1,
            close: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn explicit_click_on_a_name_holds_after_the_pointer_leaves() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            open: Some(0),
            ..Input::default()
        });
        r.at(1.0, None);
        r.at(5.0, None);
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn explicit_open_replaces_a_held_pod_and_close_ends_it() {
        let pods = model(false, false);
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            open: Some(1),
            ..Input::default()
        });
        r.step(&Input {
            now: 1.0,
            open: Some(2),
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(2));
        r.step(&Input {
            now: 2.0,
            close: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn quiet_blocks_rest_opens_but_not_explicit_opens() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        for now in [0.0, 1.0] {
            r.step(&Input {
                now,
                pointer: Some((x0, RIBBON_Y)),
                quiet: true,
                ..Input::default()
            });
        }
        assert_eq!(r.open_pod(), None, "quiet: resting does not open");
        r.step(&Input {
            now: 1.1,
            open: Some(1),
            quiet: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(1));
    }

    #[test]
    fn a_pod_opened_before_quiet_closes_by_the_leave_rule() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.at(0.0, Some(x0));
        r.at(0.2, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
        r.step(&Input {
            now: 1.0,
            quiet: true,
            ..Input::default()
        });
        r.step(&Input {
            now: 1.29,
            quiet: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), Some(0));
        r.step(&Input {
            now: 1.31,
            quiet: true,
            ..Input::default()
        });
        assert_eq!(r.open_pod(), None);
    }

    #[test]
    fn leaving_quiet_starts_the_rest_over() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 1.0,
            pointer: Some((x0, RIBBON_Y)),
            quiet: true,
            ..Input::default()
        });
        r.at(1.1, Some(x0));
        r.at(1.2, Some(x0));
        assert_eq!(r.open_pod(), None, "the rest counts from 1.1, not 1.0");
        r.at(1.26, Some(x0));
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn a_click_on_a_command_holds_off_rest_opens_until_the_pointer_leaves_its_pod() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x0 = rest_row.pods[0].x + 29.0;
        let x1 = rest_row.pods[1].x + 5.0;
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            clicked: true,
            ..Input::default()
        });
        r.at(0.5, Some(x0));
        assert_eq!(
            r.open_pod(),
            None,
            "a click holds off the rest on its own pod"
        );
        r.at(0.6, Some(x1));
        r.at(0.76, Some(x1));
        assert_eq!(r.open_pod(), Some(1));
    }

    #[test]
    fn a_click_survives_a_pod_change_until_the_pointer_moves_four_points() {
        let pods = model(false, false);
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 29.0;
        let mut renamed = pods.clone();
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            clicked: true,
            ..Input::default()
        });
        renamed[3].id = "edit2";
        r.pods = renamed;
        r.at(0.1, Some(x0));
        r.at(0.5, Some(x0));
        assert_eq!(
            r.open_pod(),
            None,
            "pods changed under a click: no rest yet"
        );
        r.at(0.6, Some(x0 + 2.0));
        r.at(0.8, Some(x0 + 2.0));
        assert_eq!(r.open_pod(), None, "moved only 2 points");
        r.at(0.9, Some(x0 + 4.0));
        r.at(1.06, Some(x0 + 4.0));
        assert_eq!(r.open_pod(), Some(0));
    }

    #[test]
    fn changed_ids_close_a_held_pod_but_new_widths_keep_it() {
        let pods = model(false, false);
        let mut r = Rig::new(pods, 494.0);
        r.step(&Input {
            now: 0.0,
            open: Some(1),
            ..Input::default()
        });
        r.room = 520.0;
        r.at(0.6, None);
        assert_eq!(r.open_pod(), Some(1), "same ids: the open pod stays open");
        r.pods[0].id = "renamed";
        let row = r.at(0.7, None).clone();
        assert_eq!(r.open_pod(), None);
        assert_eq!(row, rest(&r.pods, &M, 520.0));
    }

    #[test]
    fn a_pointer_crossing_the_row_steadily_opens_nothing() {
        for speed in [60.0_f64, 100.0, 200.0] {
            let mut r = Rig::new(model(false, false), 494.0);
            let mut t = 0.0_f64;
            while speed * t < 494.0 {
                r.at(t, Some(speed * t));
                assert_eq!(r.open_pod(), None, "speed {speed} at x {}", speed * t);
                t += 0.008;
            }
        }
    }

    #[test]
    fn armed_hidden_command_takes_the_last_place() {
        let pods = model(true, false);
        let r = rest(&pods, &M, 494.0);
        assert_eq!(r.pods[0].shown, vec![0, 1, 4]);
    }

    #[test]
    fn no_panic_at_edge_sizes() {
        let pods = model(true, true);
        for room in [0.0_f64, 1.0, 40.0, 180.0] {
            let r = rest(&pods, &M, room);
            assert_eq!(r.pods.len(), 4);
            let mut s = Slide::default();
            s.step(
                &pods,
                &M,
                room,
                &Input {
                    now: 0.0,
                    pointer: Some((30.0, RIBBON_Y)),
                    ..Input::default()
                },
            );
            s.step(
                &pods,
                &M,
                room,
                &Input {
                    now: 1.0,
                    pointer: Some((30.0, RIBBON_Y)),
                    open: Some(0),
                    ..Input::default()
                },
            );
            s.step(
                &pods,
                &M,
                room,
                &Input {
                    now: 2.0,
                    close: true,
                    ..Input::default()
                },
            );
            open(&pods, &M, room, 0, 10.0, &r);
        }
        let none: Vec<Pod> = Vec::new();
        assert!(rest(&none, &M, 100.0).pods.is_empty());
        let mut s = Slide::default();
        s.step(
            &none,
            &M,
            100.0,
            &Input {
                now: 1.0,
                pointer: Some((3.0, RIBBON_Y)),
                open: Some(2),
                ..Input::default()
            },
        );
        assert_eq!(s.open_pod(), None);
        let bare = vec![Pod {
            buttons: vec![],
            armed: None,
            keep: 2,
            fill: 0,
            whole: false,
            id: "bare",
        }];
        for room in [0.0_f64, 100.0] {
            let r = rest(&bare, &M, room);
            assert!(!r.hides(&bare, 0));
            open(&bare, &M, room, 0, 5.0, &r);
        }
        let one = vec![Pod {
            buttons: vec![24.0, 24.0],
            armed: Some(1),
            keep: usize::MAX,
            fill: 1,
            whole: false,
            id: "one",
        }];
        for room in [0.0_f64, 30.0, 200.0] {
            let r = rest(&one, &M, room);
            open(&one, &M, room, 0, 30.0, &r);
            assert!(row_end(&rest(&one, &M, 0.0)) >= 0.0);
        }
    }

    /// Xorshift64 with a fixed seed, so the random walk repeats exactly.
    struct Rng(u64);

    impl Rng {
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        /// Uniform in [0, 1).
        fn unit(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
        }

        fn between(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.unit()
        }

        fn chance(&mut self, p: f64) -> bool {
            self.unit() < p
        }

        fn index(&mut self, n: usize) -> usize {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// A pointer somewhere in the row, on the ribbon.
    fn random_point(rng: &mut Rng, room: f64) -> (f64, f64) {
        (rng.between(0.0, room), rng.between(40.0, 100.0))
    }

    #[test]
    fn random_walk_keeps_the_invariants() {
        const IDS: [&str; 5] = ["create", "modify", "symbol", "edit", "alt"];
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut rig = Rig::new(model(false, false), 494.0);
        let mut seen_ids: Vec<&'static str> = rig.pods.iter().map(|p| p.id).collect();
        let mut now = 0.0_f64;
        let mut pointer: Option<(f64, f64)> = None;
        let mut button_down = false;
        let mut moving = false;
        let mut quiet = false;
        let mut opened = 0_u32;
        let mut held_ends = 0_u32;
        for step_no in 0..20_000 {
            now += rng.between(0.005, 0.2);
            pointer = match pointer {
                None if rng.chance(0.15) => Some(random_point(&mut rng, rig.room)),
                None => None,
                Some(_) if rng.chance(0.03) => None,
                Some(_) if rng.chance(0.1) => Some(random_point(&mut rng, rig.room)),
                Some((x, y)) => Some((
                    x + rng.between(-3.0, 3.0),
                    (y + rng.between(-3.0, 3.0)).clamp(40.0, 100.0),
                )),
            };
            if rng.chance(0.05) {
                button_down = !button_down;
            }
            if rng.chance(0.08) {
                moving = !moving;
            }
            if rng.chance(0.03) {
                quiet = !quiet;
            }
            if rng.chance(0.04) {
                rig.room = rng.between(300.0, 900.0);
            }
            if rng.chance(0.02) {
                // Equal fills (0 for two pods) and unequal ones alike.
                let i = rng.index(4);
                rig.pods[i].fill = rng.index(3) as u32;
            }
            if rng.chance(0.01) {
                // The Symbol pod (index 2) toggles between a whole pod and a shrinking one.
                rig.pods[2].whole = !rig.pods[2].whole;
            }
            if rng.chance(0.02) {
                let i = rng.index(rig.pods.len());
                let n = rig.pods[i].buttons.len();
                rig.pods[i].armed = if rng.chance(0.5) {
                    None
                } else {
                    Some(rng.index(n))
                };
            }
            if rng.chance(0.01) {
                let i = rng.index(rig.pods.len());
                rig.pods[i].id = IDS[rng.index(IDS.len())];
            }
            let ids_changed = rig.pods.iter().map(|p| p.id).collect::<Vec<_>>() != seen_ids;
            let was_held = rig.s.held;
            let prev_open = rig.open_pod();
            let mut input = Input {
                now,
                pointer,
                button_down,
                moving,
                quiet,
                clicked: rng.chance(0.03),
                ..Input::default()
            };
            if rng.chance(0.03) {
                input.open = Some(rng.index(rig.pods.len() + 1));
            }
            if rng.chance(0.03) {
                input.close = true;
            }
            let row = rig.step(&input).clone();
            seen_ids = rig.pods.iter().map(|p| p.id).collect();
            let open = rig.open_pod();
            if open.is_some() && open != prev_open {
                opened += 1;
            }
            if was_held && open != prev_open {
                let all_fit = rest(&rig.pods, &M, rig.room)
                    .pods
                    .iter()
                    .zip(&rig.pods)
                    .all(|(p, pod)| p.shown.len() == pod.buttons.len());
                let explained = input.close
                    || input.open.is_some_and(|p| p < rig.pods.len())
                    || ids_changed
                    || all_fit;
                assert!(
                    explained,
                    "step {step_no}: held pod {prev_open:?} ended with no cause"
                );
                held_ends += 1;
            }
            assert!(
                open.is_none_or(|p| p < rig.pods.len()),
                "step {step_no}: open pod {open:?}"
            );
            assert!(
                open.is_some() || !rig.s.held,
                "step {step_no}: held but closed"
            );
            let end = row_end(&row);
            assert!(
                end <= rig.room + 0.5,
                "step {step_no}: row ends at {end} in room {}",
                rig.room
            );
            for placed in &row.pods {
                assert!(
                    placed.x >= 0.0 && placed.x <= rig.room,
                    "step {step_no}: name strip at {} in room {}",
                    placed.x,
                    rig.room
                );
            }
            if open.is_none() {
                assert_eq!(
                    row,
                    rest(&rig.pods, &M, rig.room),
                    "step {step_no}: closed row is not the rest layout"
                );
            }
        }
        assert!(
            opened > 100,
            "the walk should open pods often, got {opened}"
        );
        assert!(
            held_ends > 20,
            "held pods should end often, got {held_ends}"
        );
    }

    /// The main ribbon's pods (model `2026-12-12_main-ribbon-sim.py`): widths, keep, fill, whole.
    fn m2_pod(name: &'static str) -> Pod {
        let (buttons, keep, fill, whole): (Vec<f64>, usize, u32, bool) = match name {
            "FILE" => (vec![29.8, 30.0, 30.0, 30.0, 30.0, 30.0, 29.8], 3, 7, false),
            "CREATE" => (
                vec![30.2, 30.0, 30.4, 30.8, 32.4, 34.0, 34.0, 32.0, 30.3],
                4,
                0,
                false,
            ),
            "MODIFY" => (
                vec![
                    29.7, 30.0, 34.2, 38.5, 34.2, 30.0, 30.0, 30.0, 30.0, 37.3, 44.6, 37.2, 30.0,
                    30.0, 30.0, 30.6, 32.0,
                ],
                4,
                2,
                false,
            ),
            "ANNOTATE" => (
                vec![29.8, 32.9, 40.3, 44.6, 42.1, 37.2, 38.6, 49.0],
                3,
                5,
                false,
            ),
            "TRANSFORM" => (
                vec![29.8, 30.0, 30.0, 30.0, 30.0, 30.0, 30.0, 30.6, 31.6],
                4,
                1,
                false,
            ),
            "CATEGORY" => (vec![90.0, 53.2], 2, 99, true),
            "MODIFY2" => (
                vec![34.4, 38.5, 34.2, 30.0, 30.8, 31.7, 34.9, 38.1, 33.8],
                4,
                3,
                false,
            ),
            "GROUPS" => (vec![31.3, 32.2, 35.7, 39.2, 34.4], 2, 8, false),
            "ARRAY" => (vec![30.2, 29.8], 2, 10, false),
            "D.ORDER" => (vec![31.8, 33.6, 34.9, 32.6], 2, 9, false),
            "EDIT" => (vec![30.1, 30.0, 30.0, 30.0, 29.9, 130.0], 2, 4, false),
            "VIEW" => (vec![30.8, 32.0, 32.5, 31.1, 31.0, 31.9, 30.8], 2, 6, false),
            other => panic!("no main-ribbon pod {other}"),
        };
        Pod {
            buttons,
            armed: None,
            keep,
            fill,
            whole,
            id: name,
        }
    }

    /// The main ribbon's measures: gaps 8, 8, 8 (it never tightens).
    const M2: Measures = Measures {
        lead: 24.0,
        tail: 8.0,
        cue: 10.0,
        bare: 28.0,
        gaps: [8.0, 8.0, 8.0],
        button_gap: None,
    };

    const IDLE: [&str; 6] = ["FILE", "CREATE", "MODIFY", "ANNOTATE", "EDIT", "VIEW"];
    const SEL: [&str; 8] = [
        "TRANSFORM",
        "CATEGORY",
        "MODIFY2",
        "GROUPS",
        "ARRAY",
        "D.ORDER",
        "EDIT",
        "VIEW",
    ];
    const LINE: [&str; 4] = ["CREATE", "CATEGORY", "EDIT", "VIEW"];

    /// Port of the model's `crossing()`: a pointer reaching a menu from the drawing,
    /// with the ribbon between y 40 and 100 and the idle pods in a 1400 window.
    /// Returns the number of reaches in which a pod opened.
    fn crossing_opens() -> (u32, u32) {
        let pods: Vec<Pod> = IDLE.iter().map(|n| m2_pod(*n)).collect();
        let room = 1400.0 - 15.0;
        let (top, bottom, dt) = (40.0, 100.0, 0.004);
        let (mut reaches, mut opened) = (0, 0);
        for slow in [1.0_f64, 1.5, 2.0, 3.0] {
            for dy in (120..700).step_by(40) {
                for dx in (-600..=600).step_by(100) {
                    reaches += 1;
                    let (dx, dy) = (dx as f64, dy as f64);
                    let d = dx.hypot(dy - 16.0);
                    let total = slow * (0.1 + 0.15 * (d / 20.0 + 1.0).log2());
                    let mut r = Rig::with(pods.clone(), room, M2);
                    let mut any = false;
                    let mut t = 0.0_f64;
                    while t <= total {
                        let u = t / total;
                        let s = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);
                        // Centred in the room: the path spans -600..600 around room / 2.
                        let x = dx * (1.0 - s) + room / 2.0;
                        let y = dy + (16.0 - dy) * s;
                        let pointer = (top <= y && y <= bottom).then_some((x, y));
                        // Far from the ribbon with nothing open, a step changes nothing: skip it.
                        if pointer.is_none() && r.open_pod().is_none() {
                            t += dt;
                            continue;
                        }
                        r.step(&Input {
                            now: t,
                            pointer,
                            ..Input::default()
                        });
                        any |= r.open_pod().is_some();
                        t += dt;
                    }
                    opened += u32::from(any);
                }
            }
        }
        (reaches, opened)
    }

    #[test]
    fn a_pointer_crossing_the_ribbon_opens_nothing() {
        let (reaches, opened) = crossing_opens();
        assert_eq!(reaches, 780);
        assert_eq!(opened, 0, "pods opened in {opened} of {reaches} crossings");
    }

    #[test]
    fn a_pointer_that_stops_on_the_ribbon_opens_a_pod() {
        // Straight up through the ribbon's middle, 0.1 s each way. With `stop`,
        // it holds still at y 70 for 0.2 s on the way.
        let room = 1400.0 - 15.0;
        let x = room / 2.0;
        let run = |stop: bool| -> bool {
            let mut r = Rig::with(IDLE.iter().map(|n| m2_pod(*n)).collect(), room, M2);
            let hold = if stop { 0.2 } else { 0.0 };
            let end = 0.1 + hold + 0.1;
            let mut any = false;
            let mut t = 0.0_f64;
            while t <= end {
                let y = if t < 0.1 {
                    130.0 + (70.0 - 130.0) * t / 0.1
                } else if t < 0.1 + hold {
                    70.0
                } else {
                    70.0 + (16.0 - 70.0) * (t - 0.1 - hold) / 0.1
                };
                let pointer = (40.0..=100.0).contains(&y).then_some((x, y));
                r.step(&Input {
                    now: t,
                    pointer,
                    ..Input::default()
                });
                any |= r.open_pod().is_some();
                t += 0.004;
            }
            any
        };
        assert!(!run(false), "moving without a stop must open nothing");
        assert!(run(true), "a 0.2 s stop on the ribbon must open a pod");
    }

    #[test]
    fn a_click_holds_when_a_different_pod_lands_under_the_pointer_after_the_ids_change() {
        let pods = model(false, false);
        // Over create's first command at rest, and still on create (index 1) once a spacer lands in front of it.
        let x0 = rest(&pods, &M, 494.0).pods[0].x + 45.0;
        let mut r = Rig::new(pods.clone(), 494.0);
        r.step(&Input {
            now: 0.0,
            pointer: Some((x0, RIBBON_Y)),
            clicked: true,
            ..Input::default()
        });
        let spacer = Pod {
            buttons: vec![],
            armed: None,
            keep: 2,
            fill: 0,
            whole: false,
            id: "spacer",
        };
        let mut renamed = vec![spacer];
        renamed.extend(pods);
        r.pods = renamed;
        let row = r.at(0.1, Some(x0)).clone();
        assert_eq!(
            row.under(&r.pods, &M, x0).map(|h| h.0),
            Some(1),
            "the pointer now lands on another index"
        );
        assert!(row.hides(&r.pods, 1), "create must hide a command");
        assert_eq!(r.open_pod(), None);
        r.at(0.5, Some(x0));
        assert_eq!(
            r.open_pod(),
            None,
            "the click still holds off the rest on the pod now under the pointer"
        );
        r.at(0.6, Some(x0 + 2.0));
        r.at(0.8, Some(x0 + 2.0));
        assert_eq!(r.open_pod(), None, "moved only 2 points");
        r.at(0.9, Some(x0 + 4.0));
        r.at(1.06, Some(x0 + 4.0));
        assert_eq!(
            r.open_pod(),
            Some(1),
            "moved 4 points: the rest counts again"
        );
    }

    #[test]
    fn narrowest_is_the_row_with_every_pod_at_none() {
        let pods = model(false, false);
        let row_end_at_none = row_end(&rest(&pods, &M, 0.0));
        assert!((narrowest(&pods, &M) - row_end_at_none).abs() < 1e-9);
    }

    #[test]
    fn narrowest_to_open_is_the_widest_single_open_row() {
        let pod = |id: &'static str, buttons: Vec<f64>, whole: bool| Pod {
            buttons,
            armed: None,
            keep: usize::MAX,
            fill: 1,
            whole,
            id,
        };
        let pods = [
            pod("a", vec![40.0, 40.0, 40.0], false),
            pod("b", vec![40.0, 40.0], false),
            pod("c", vec![100.0], true),
        ];
        // Gap 3. Open a: 24+8+120+6 = 158, b bare 28, c 132, two gaps of 3 = 324.
        // Open b: a bare 28, b 24+8+80+3 = 115, c 132, gaps 6 = 281.
        assert!((narrowest_to_open(&pods, &M) - 324.0).abs() < 1e-9);
        let whole_only = [pod("c", vec![100.0], true)];
        assert!((narrowest_to_open(&whole_only, &M) - narrowest(&whole_only, &M)).abs() < 1e-9);
    }

    #[derive(Debug, PartialEq)]
    struct M2Tally {
        shown: Vec<usize>,
        tries: u32,
        wrong_pod: u32,
        cut_off: u32,
        moved: u32,
    }

    /// Port of the model's `check` for the main ribbon: rest, then from rest and from
    /// each pod that hides something, the pointer at every sixth point from 2.
    fn m2_check(window: f64, names: &[&'static str]) -> M2Tally {
        let pods: Vec<Pod> = names.iter().map(|n| m2_pod(*n)).collect();
        let room = window - 15.0;
        let r = rest(&pods, &M2, room);
        let mut t = M2Tally {
            shown: counts(&r),
            tries: 0,
            wrong_pod: 0,
            cut_off: 0,
            moved: 0,
        };
        let mut states = vec![(r.clone(), None)];
        for p in 0..pods.len() {
            if r.hides(&pods, p) {
                let a = r.pods[p].x;
                states.push((open(&pods, &M2, room, p, a + 30.0, &r), Some(p)));
            }
        }
        for (state, was) in &states {
            for x in (2..(room as i64)).step_by(6) {
                let x = x as f64;
                let Some((p, cmd, _)) = state.under(&pods, &M2, x) else {
                    continue;
                };
                if Some(p) == *was || state.pods[p].shown.len() == pods[p].buttons.len() {
                    continue;
                }
                let n = open(&pods, &M2, room, p, x, state);
                t.tries += 1;
                let q = n.under(&pods, &M2, x);
                t.wrong_pod += u32::from(q.map(|h| h.0) != Some(p));
                t.cut_off += u32::from(row_end(&n) > room + 0.5);
                let cmd2 = q.and_then(|h| h.1);
                t.moved += u32::from(cmd.is_some() && cmd2 != cmd);
            }
        }
        t
    }

    #[test]
    fn main_ribbon_matches_the_model_check() {
        // (window, pods, per-pod shown, tries, wrong_pod, moved) from the model's run; cut_off is 0 throughout.
        let cases: Vec<(f64, &[&'static str], Vec<usize>, u32, u32, u32)> = vec![
            (2560.0, &IDLE, vec![7, 9, 17, 8, 6, 7], 0, 0, 0),
            (2560.0, &SEL, vec![9, 2, 9, 5, 2, 4, 6, 7], 0, 0, 0),
            (2560.0, &LINE, vec![9, 2, 6, 7], 0, 0, 0),
            (1900.0, &IDLE, vec![3, 9, 17, 4, 5, 3], 724, 0, 77),
            (1900.0, &SEL, vec![9, 2, 9, 2, 2, 2, 6, 4], 384, 0, 105),
            (1900.0, &LINE, vec![9, 2, 6, 7], 0, 0, 0),
            (1400.0, &IDLE, vec![3, 9, 9, 3, 3, 2], 916, 0, 255),
            (1400.0, &SEL, vec![9, 2, 4, 2, 2, 2, 2, 2], 596, 0, 94),
            (1400.0, &LINE, vec![9, 2, 6, 7], 0, 0, 0),
            (1024.0, &IDLE, vec![3, 5, 4, 3, 2, 2], 697, 8, 254),
            (1024.0, &SEL, vec![7, 2, 1, 1, 2, 1, 1, 1], 525, 30, 104),
            (1024.0, &LINE, vec![9, 2, 5, 4], 223, 0, 34),
        ];
        for (window, names, shown, tries, wrong_pod, moved) in cases {
            let got = m2_check(window, names);
            assert_eq!(
                got,
                M2Tally {
                    shown,
                    tries,
                    wrong_pod,
                    cut_off: 0,
                    moved,
                },
                "window {window} pods {names:?}"
            );
        }
    }

    /// Steps `motion` every 8 ms from `from` to `to` (inclusive) against `target`.
    fn steps(
        motion: &mut Motion,
        pods: &[Pod],
        target: &Row,
        from: f64,
        to: f64,
        reduce: bool,
    ) -> Vec<Frame> {
        let spring = Spring::PODS_REBALANCE;
        let mut out = Vec::new();
        let mut t = from;
        while t <= to + 1e-9 {
            out.push(motion.follow(t, pods, &M, target, spring, reduce));
            t += 0.008;
        }
        out
    }

    /// Holds the pointer at `x` on the Symbol Editor's Create pod until it opens. Returns the time.
    fn open_create_at(rig: &mut Rig, x: f64) -> f64 {
        let mut now = 0.0;
        rig.at(now, Some(x));
        while rig.open_pod() != Some(0) && now < 2.0 {
            now += 0.008;
            rig.at(now, Some(x));
        }
        assert_eq!(rig.open_pod(), Some(0), "Create should open");
        now
    }

    #[test]
    fn the_command_under_the_pointer_keeps_its_place_through_an_opening() {
        let pods = model(false, false);
        let x = rest(&pods, &M, 494.0).command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods, 494.0);
        let mut motion = Motion::default();
        let spring = Spring::PODS_REBALANCE;
        let first = rig.at(0.0, Some(x)).clone();
        let f0 = motion.follow(0.0, &rig.pods, &M, &first, spring, false);
        let place = |f: &Frame| {
            f.pods[0]
                .commands
                .iter()
                .find(|c| c.button == 1)
                .map(|c| f.pods[0].x + c.x)
        };
        let want = place(&f0).expect("command 1 shows at rest");
        let width_at_rest = f0.pods[0].width;
        let mut now = 0.0;
        let mut width_open = width_at_rest;
        while now < 0.8 {
            now += 0.008;
            let target = rig.at(now, Some(x)).clone();
            let f = motion.follow(now, &rig.pods, &M, &target, spring, false);
            if let Some(p) = place(&f) {
                assert!((p - want).abs() <= 0.6, "at {now}: {p} vs {want}");
            }
            width_open = width_open.max(f.pods[0].width);
        }
        assert!(
            width_open > width_at_rest + 10.0,
            "Create should have opened"
        );
    }

    #[test]
    fn a_slide_settles_within_half_a_second() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let open_row = rig.at(t_open, Some(x)).clone();
        let frames = steps(&mut motion, &pods, &open_row, t_open, t_open + 0.5, false);
        assert!(frames.iter().any(|f| f.moving), "the slide should move");
        let last = frames.last().unwrap();
        assert!(!last.moving, "still moving at 0.5 s");
        assert!((last.pods[0].x - open_row.pods[0].x).abs() < 0.5);
    }

    #[test]
    fn a_swinging_pod_stays_moving_until_it_settles() {
        // A spring overshoots: the pod crosses its target at speed, where its
        // distance is briefly under SETTLED. It must not count as still there.
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let open_row = rig.at(t_open, Some(x)).clone();
        let mut t = t_open;
        let mut seen_moving = false;
        let mut seen_still = false;
        while t <= t_open + 1.0 {
            let f = motion.follow(t, &pods, &M, &open_row, Spring::PODS_REBALANCE, false);
            if f.moving {
                assert!(
                    !seen_still,
                    "moving came back at {t:.3} s without a new target"
                );
                seen_moving = true;
            } else if seen_moving {
                seen_still = true;
            }
            t += 0.002;
        }
        assert!(
            seen_moving && seen_still,
            "the slide should move, then settle"
        );
    }

    #[test]
    fn interrupting_a_slide_halfway_does_not_jump() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let mut frames = Vec::new();
        for k in 0..80 {
            let now = t_open + k as f64 * 0.008;
            // Halfway into a 0.3 s slide, the ribbon closes under the pointer.
            let close = k == 12;
            let target = rig
                .step(&Input {
                    now,
                    pointer: Some((x, RIBBON_Y)),
                    close,
                    ..Input::default()
                })
                .clone();
            frames.push(motion.follow(now, &rig.pods, &M, &target, Spring::PODS_REBALANCE, false));
        }
        for pair in frames.windows(2) {
            for (a, b) in pair[0].pods.iter().zip(&pair[1].pods) {
                assert!(
                    (a.x - b.x).abs() <= 25.0,
                    "left edge jumped {} to {}",
                    a.x,
                    b.x
                );
                assert!(
                    ((a.x + a.width) - (b.x + b.width)).abs() <= 25.0,
                    "right edge jumped"
                );
            }
        }
        assert!(
            frames[11].pods[0].width != frames[0].pods[0].width,
            "the slide had started"
        );
    }

    #[test]
    fn reduce_motion_jumps_to_the_target() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let open_row = rig.at(t_open, Some(x)).clone();
        let f = motion.follow(t_open, &pods, &M, &open_row, Spring::PODS_REBALANCE, true);
        assert!(!f.moving);
        for (fp, placed) in f.pods.iter().zip(&open_row.pods) {
            assert!((fp.x - placed.x).abs() < 1e-3);
            assert!((fp.width - placed.width).abs() < 1e-3);
        }
    }

    #[test]
    fn a_command_that_appears_fades_in_over_0_12_seconds() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let open_row = rig.at(t_open, Some(x)).clone();
        let new_button = *open_row.pods[0]
            .shown
            .iter()
            .find(|b| !rest_row.pods[0].shown.contains(b))
            .expect("opening shows a new command");
        let frames = steps(&mut motion, &pods, &open_row, t_open, t_open + 0.2, false);
        let opacity = |f: &Frame| {
            f.pods[0]
                .commands
                .iter()
                .find(|c| c.button == new_button)
                .map(|c| c.opacity)
        };
        assert_eq!(opacity(&frames[0]), Some(0.0));
        let mid = opacity(&frames[7]).expect("still fading");
        assert!(mid > 0.0 && mid < 1.0, "mid fade {mid}");
        assert_eq!(opacity(&frames[16]), Some(1.0));
    }

    #[test]
    fn a_command_that_leaves_stays_put_fades_out_and_is_dropped() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let x = rest_row.command_x(&pods, &M, 0, 1) + 5.0;
        let mut rig = Rig::new(pods.clone(), 494.0);
        let mut motion = Motion::default();
        motion.follow(0.0, &pods, &M, &rest_row, Spring::PODS_REBALANCE, false);
        let t_open = open_create_at(&mut rig, x);
        let open_row = rig.at(t_open, Some(x)).clone();
        let leaving = *open_row.pods[0]
            .shown
            .iter()
            .find(|b| !rest_row.pods[0].shown.contains(b))
            .expect("opening shows a new command");
        steps(&mut motion, &pods, &open_row, t_open, t_open + 1.0, false);
        let t_close = t_open + 1.0;
        let closed = rig
            .step(&Input {
                now: t_close,
                pointer: Some((x, RIBBON_Y)),
                close: true,
                ..Input::default()
            })
            .clone();
        let frames = steps(&mut motion, &pods, &closed, t_close, t_close + 0.2, false);
        let find = |f: &Frame| {
            f.pods[0]
                .commands
                .iter()
                .find(|c| c.button == leaving)
                .map(|c| (c.x, c.opacity))
        };
        let (x0, o0) = find(&frames[0]).expect("leaving command is still drawn");
        assert_eq!(o0, 1.0);
        for f in &frames[1..10] {
            let (xi, oi) = find(f).expect("still fading");
            assert!((xi - x0).abs() < 0.01, "leaving command moved");
            assert!(oi < 1.0);
        }
        assert!(find(&frames[16]).is_none(), "dropped once faded");
    }

    #[test]
    fn a_settled_row_is_not_moving() {
        let pods = model(false, false);
        let rest_row = rest(&pods, &M, 494.0);
        let mut motion = Motion::default();
        let frames = steps(&mut motion, &pods, &rest_row, 0.0, 0.3, false);
        assert!(frames.iter().all(|f| !f.moving));
        assert!(!motion.fading(0.3));
    }

    fn no_swap() -> Swap<'static> {
        Swap {
            morphs: &[],
            exit: Spring::PODS_REBALANCE,
        }
    }

    fn swap_steps(
        motion: &mut Motion,
        pods: &[Pod],
        target: &Row,
        from: f64,
        to: f64,
        swap: &Swap<'_>,
    ) -> Vec<Frame> {
        let mut out = Vec::new();
        let mut t = from;
        while t <= to + 1e-9 {
            out.push(motion.follow_swapping(
                t,
                pods,
                &M,
                target,
                Spring::PODS_REBALANCE,
                false,
                swap,
            ));
            t += 0.008;
        }
        out
    }

    fn without_symbol(pods: &[Pod]) -> Vec<Pod> {
        [0, 1, 3].iter().map(|&i| pods[i].clone()).collect()
    }

    #[test]
    fn a_new_pod_grows_from_zero_at_its_target_x() {
        let all = model(false, false);
        let before = all[..3].to_vec();
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&all, &M, 494.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let f = motion.follow_swapping(
            0.0,
            &all,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let edit = &f.pods[3];
        assert!(
            (edit.x - rows_after.pods[3].x).abs() < 1e-3,
            "x starts at target"
        );
        assert!(edit.width.abs() < 1e-3, "width starts at 0");
        assert_eq!(edit.content, 0.0);
        assert!(motion.fading(0.1), "content fades in");
        let frames = swap_steps(&mut motion, &all, &rows_after, 0.008, 1.0, &swap);
        let last = frames.last().unwrap();
        assert!((last.pods[3].width - rows_after.pods[3].width).abs() < 0.5);
        assert_eq!(last.pods[3].content, 1.0);
        assert!(!last.moving);
    }

    #[test]
    fn a_leaving_pod_shrinks_then_is_dropped_and_its_neighbour_closes_the_gap_at_once() {
        let before = model(false, false);
        let after = without_symbol(&before);
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&after, &M, 494.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let f0 = motion.follow_swapping(
            0.0,
            &after,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        assert_eq!(f0.leaving.len(), 1);
        let gone = &f0.leaving[0];
        assert_eq!(gone.id, "symbol");
        assert!((gone.x - rows_before.pods[2].x).abs() < 1e-3, "holds its x");
        assert!((gone.width - rows_before.pods[2].width).abs() < 1e-3);
        assert!(f0.moving, "a leaving pod is moving");
        let frames = swap_steps(&mut motion, &after, &rows_after, 0.008, 0.2, &swap);
        let shrunk = &frames.last().unwrap().leaving;
        assert!(shrunk.len() == 1 && shrunk[0].width < gone.width, "shrinks");
        // The neighbour (edit) starts closing the gap in the same frame.
        let gap0 = (f0.pods[2].x - rows_after.pods[2].x).abs();
        let gap1 = (frames.last().unwrap().pods[2].x - rows_after.pods[2].x).abs();
        assert!(gap0 > 1.0, "the gap is there to close");
        assert!(gap1 < gap0, "the neighbour closes the gap");
        let done = swap_steps(&mut motion, &after, &rows_after, 0.208, 2.0, &swap);
        assert!(
            done.last().unwrap().leaving.is_empty(),
            "dropped once shrunk"
        );
    }

    #[test]
    fn a_morph_starts_at_the_old_pods_current_x_and_width_mid_slide() {
        let before = model(false, false);
        let rows_before = rest(&before, &M, 494.0);
        let rows_moved = rest(&before, &M, 300.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let pre = swap_steps(&mut motion, &before, &rows_moved, 0.008, 0.048, &swap)
            .pop()
            .unwrap();
        let old = pre.pods[2].clone();
        assert!(
            (old.width - rows_before.pods[2].width).abs() > 0.5
                || (old.x - rows_before.pods[2].x).abs() > 0.5,
            "the old pod should be mid-slide"
        );
        let mut after = before.clone();
        after[2].id = "symbol2";
        let rows_after = rest(&after, &M, 300.0);
        let morph = Swap {
            morphs: &[("symbol2", "symbol")],
            exit: Spring::PODS_REBALANCE,
        };
        let f = motion.follow_swapping(
            0.048,
            &after,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            false,
            &morph,
        );
        assert!((f.pods[2].x - old.x).abs() < 1e-3, "starts at the old x");
        assert!(
            (f.pods[2].width - old.width).abs() < 1e-3,
            "starts at the old width"
        );
        assert!(f.leaving.is_empty(), "the old pod is consumed");
        assert_eq!(f.pods[2].content, 0.0);
        // Hosts name a morph for one frame only: the new pod carries on by itself.
        let rest = swap_steps(&mut motion, &after, &rows_after, 0.056, 1.5, &swap);
        assert!(
            (rest[0].pods[2].width - old.width).abs() < 20.0,
            "no restart"
        );
        assert!(rest[0].leaving.is_empty());
        let last = rest.last().unwrap();
        assert_eq!(
            last.pods[2].content, 1.0,
            "its content fades all the way in"
        );
        assert!(!last.moving);
    }

    #[test]
    fn a_morph_whose_old_pod_is_still_present_steals_nothing() {
        let before = model(false, false);
        let rows_before = rest(&before, &M, 494.0);
        let morph = Swap {
            morphs: &[("extra", "symbol")],
            exit: Spring::PODS_REBALANCE,
        };
        let extra = Pod {
            id: "extra",
            ..before[2].clone()
        };
        for extra_first in [true, false] {
            let mut after = before.clone();
            if extra_first {
                after.insert(0, extra.clone());
            } else {
                after.push(extra.clone());
            }
            let rows_after = rest(&after, &M, 494.0);
            let mut motion = Motion::default();
            motion.follow_swapping(
                0.0,
                &before,
                &M,
                &rows_before,
                Spring::PODS_REBALANCE,
                false,
                &morph,
            );
            let f = motion.follow_swapping(
                0.0,
                &after,
                &M,
                &rows_after,
                Spring::PODS_REBALANCE,
                false,
                &morph,
            );
            let new_i = after.iter().position(|p| p.id == "extra").unwrap();
            let old_i = after.iter().position(|p| p.id == "symbol").unwrap();
            assert!(f.pods[new_i].width.abs() < 1e-3, "the new pod grows from 0");
            assert!(
                (f.pods[old_i].x - rows_before.pods[2].x).abs() < 1e-3,
                "symbol keeps its x"
            );
            assert!((f.pods[old_i].width - rows_before.pods[2].width).abs() < 1e-3);
            assert!(f.leaving.is_empty());
        }
    }

    #[test]
    fn an_id_that_returns_while_leaving_resumes_without_a_jump() {
        let before = model(false, false);
        let after = without_symbol(&before);
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&after, &M, 494.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let frames = swap_steps(&mut motion, &after, &rows_after, 0.0, 0.096, &swap);
        let l = frames.last().unwrap().leaving[0].clone();
        let back = motion.follow_swapping(
            0.096,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        assert!(back.leaving.is_empty());
        assert!((back.pods[2].x - l.x).abs() < 1e-3, "resumes at its x");
        assert!(
            (back.pods[2].width - l.width).abs() < 1e-3,
            "resumes at its width"
        );
    }

    #[test]
    fn no_pod_in_common_animates_instead_of_jumping() {
        let before = model(false, false);
        let mut after = before.clone();
        for (i, p) in after.iter_mut().enumerate() {
            p.id = ["n0", "n1", "n2", "n3"][i];
        }
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&after, &M, 494.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let f = motion.follow_swapping(
            0.0,
            &after,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        assert!(f.moving);
        assert_eq!(f.leaving.len(), 4, "the old pods shrink away");
        assert!(
            !f.pods
                .iter()
                .zip(&rows_after.pods)
                .all(|(a, b)| (a.width - b.width).abs() < 1e-3),
            "no jump to the target"
        );
        let frames = swap_steps(&mut motion, &after, &rows_after, 0.008, 1.5, &swap);
        let last = frames.last().unwrap();
        assert!(last.leaving.is_empty());
        assert!(!last.moving);
    }

    #[test]
    fn reduce_motion_jumps_and_clears_leaving() {
        let before = model(false, false);
        let after = without_symbol(&before);
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&after, &M, 494.0);
        let swap = no_swap();
        let mut motion = Motion::default();
        motion.follow_swapping(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        motion.follow_swapping(
            0.0,
            &after,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            false,
            &swap,
        );
        let f = motion.follow_swapping(
            0.05,
            &after,
            &M,
            &rows_after,
            Spring::PODS_REBALANCE,
            true,
            &swap,
        );
        assert!(f.leaving.is_empty());
        assert!(!f.moving);
        for (fp, placed) in f.pods.iter().zip(&rows_after.pods) {
            assert!((fp.x - placed.x).abs() < 1e-3);
            assert!((fp.width - placed.width).abs() < 1e-3);
        }
    }

    #[test]
    fn follow_reports_no_leaving_and_full_content() {
        let before = model(false, false);
        let after = without_symbol(&before);
        let rows_before = rest(&before, &M, 494.0);
        let rows_after = rest(&after, &M, 494.0);
        let mut motion = Motion::default();
        motion.follow(
            0.0,
            &before,
            &M,
            &rows_before,
            Spring::PODS_REBALANCE,
            false,
        );
        let f = motion.follow(0.0, &after, &M, &rows_after, Spring::PODS_REBALANCE, false);
        assert!(f.leaving.is_empty());
        assert!(f.pods.iter().all(|p| p.content == 1.0));
    }
}

#[cfg(test)]
mod button_gap_tests {
    use super::*;

    /// Three 40-point commands, one pod.
    fn pod(id: &'static str) -> Pod {
        Pod {
            buttons: vec![40.0, 40.0, 40.0],
            armed: None,
            keep: usize::MAX,
            fill: 1,
            whole: false,
            id,
        }
    }

    /// Button gap 2 inside a pod, pod gap stays at the row's gap.
    const BG: Measures = Measures {
        button_gap: Some(2.0),
        ..Measures::BASE
    };

    #[test]
    fn a_pod_is_as_wide_as_its_commands_at_the_button_gap() {
        // lead 24 + tail 8 + 120 + two gaps of 2.
        assert_eq!(width_of(&pod("a"), &BG, &[0, 1, 2], 8.0), 156.0);
        // With no button gap, the row's gap (8) is used inside the pod.
        assert_eq!(width_of(&pod("a"), &Measures::BASE, &[0, 1, 2], 8.0), 168.0);
    }

    #[test]
    fn commands_sit_at_the_button_gap_and_pods_at_the_row_gap() {
        let pods = vec![pod("a"), pod("b")];
        let shown = vec![vec![0, 1, 2], vec![0, 1, 2]];
        let row = plan_row(&pods, &BG, &shown, 8.0, None);
        assert_eq!(row.pods[0].width, 156.0);
        assert_eq!(row.pods[1].x, 156.0 + 8.0, "pod-to-pod gap is unchanged");
        assert_eq!(row.command_x(&pods, &BG, 0, 1), 24.0 + 40.0 + 2.0);
        assert_eq!(row.command_x(&pods, &BG, 0, 2), 24.0 + 2.0 * 42.0);
    }

    #[test]
    fn a_click_between_commands_uses_the_button_gap() {
        let pods = vec![pod("a")];
        let row = plan_row(&pods, &BG, &[vec![0, 1, 2]], 8.0, None);
        // Command 0 is hit from 23 to 65 (half the button gap either side).
        assert_eq!(row.under(&pods, &BG, 64.5), Some((0, Some(0), 40.5)));
        // Command 1 starts at 66.
        assert_eq!(row.under(&pods, &BG, 66.0), Some((0, Some(1), 0.0)));
    }

    #[test]
    fn scaling_scales_the_button_gap() {
        assert_eq!(BG.scaled(1.5).button_gap, Some(3.0));
        assert_eq!(Measures::BASE.scaled(1.5).button_gap, None);
    }

    #[test]
    fn no_button_gap_is_the_row_gap_as_before() {
        let pods = vec![pod("a")];
        let row = plan_row(&pods, &Measures::BASE, &[vec![0, 1, 2]], 8.0, None);
        assert_eq!(row.command_x(&pods, &Measures::BASE, 0, 1), 24.0 + 40.0 + 8.0);
    }
}
