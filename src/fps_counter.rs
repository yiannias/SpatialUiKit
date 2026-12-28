//! The on-screen FPS + frame-time counter (moved from SDB).
//!
//! Deliberately **not** built on a session performance capture. That is inert
//! unless started, and its samples accumulate for the whole run rather than
//! sliding. An always-on
//! overlay wants a rolling window and must work whether or not anyone is capturing.
//! Coupling them would mean the counter only appeared during a capture.
//!
//! Cost is the design constraint, so this holds at most one second of samples in
//! a `VecDeque` and does four arithmetic ops per frame to read it.

use std::collections::VecDeque;

/// Window length. One second: long enough that a single slow frame does not swing
/// the average wildly, short enough to notice a regression while it happens.
pub const WINDOW_SECONDS: f32 = 1.0;

/// Hard cap on retained samples, so a frame taking longer than the window (a
/// breakpoint, a window drag) cannot grow the deque without bound. At 1 kHz one
/// second is 1000 samples; the cap is well above any realistic frame rate.
const MAX_SAMPLES: usize = 4096;

/// Rolling frame-time window.
#[derive(Default)]
pub struct FpsCounter {
    /// Oldest first: when (milliseconds on the host's clock) and how long.
    samples: VecDeque<(f64, f32)>,
    last_ms: f32,
    /// Timestamp of the previous `record`, or `None` before the first frame.
    ///
    /// Frame time is the **gap between frames**, measured from this clock -- not
    /// the time spent inside `fn ui`. Those differ whenever the app is idle: the
    /// UI pass is fast, then nothing happens until a repaint is requested, and the
    /// gap is what a person actually experiences. The earlier version took the
    /// frame duration as an argument, which is why it could report a healthy
    /// ~0.0 ms while presenting one frame every two seconds.
    prev_ms: Option<f64>,
    /// Time in the host's own frame code; distinct from the interval clock.
    ui_samples: VecDeque<(f64, f32)>,
    ui_label: Option<&'static str>,
}

impl FpsCounter {
    /// Records time spent in the UI function, excluding the primary window's
    /// later tessellation/submission/present and the idle gap between frames.
    pub fn record_ui(&mut self, now_ms: impl Into<f64>, duration_ms: f32) {
        let now_ms = now_ms.into();
        self.ui_samples.push_back((now_ms, duration_ms));
        while self
            .ui_samples
            .front()
            .is_some_and(|&(at, _)| now_ms - at > f64::from(WINDOW_SECONDS) * 1000.0)
            || self.ui_samples.len() > MAX_SAMPLES
        {
            self.ui_samples.pop_front();
        }
    }

    /// Records one presented frame.
    ///
    /// `now_ms` is a monotonic timestamp and the frame time is derived from the
    /// gap to the previous call, so a test can drive the counter with a fake clock
    /// and no GPU. The first call has no predecessor and contributes no sample --
    /// there is no interval to measure yet.
    pub fn record(&mut self, now_ms: impl Into<f64>) {
        let now_ms = now_ms.into();
        if let Some(prev) = self.prev_ms {
            let frame_ms = (now_ms - prev) as f32;
            // A non-positive gap means two timestamps in the same tick; recording
            // it would drag the average toward zero and report an absurd fps.
            if frame_ms > 0.0 {
                self.push(now_ms, frame_ms);
            }
        }
        self.prev_ms = Some(now_ms);
    }

    /// The words before the host's own frame-code time ("UI wall" unless set).
    pub fn set_ui_label(&mut self, label: &'static str) {
        self.ui_label = Some(label);
    }

    fn ui_label(&self) -> &'static str {
        self.ui_label.unwrap_or("UI wall")
    }

    fn push(&mut self, now_ms: f64, frame_ms: f32) {
        self.last_ms = frame_ms;
        self.samples.push_back((now_ms, frame_ms));
        while let Some(&(t, _)) = self.samples.front() {
            if now_ms - t > f64::from(WINDOW_SECONDS) * 1000.0 {
                self.samples.pop_front();
            } else {
                break;
            }
        }
        while self.samples.len() > MAX_SAMPLES {
            self.samples.pop_front();
        }
    }

    /// Frames per second over the window, or 0 before anything is recorded --
    /// rather than dividing by an empty sum and reporting `inf`.
    pub fn fps(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let total_ms: f32 = self.samples.iter().map(|&(_, ms)| ms).sum();
        if total_ms <= 0.0 {
            return 0.0;
        }
        (self.samples.len() as f32 * 1000.0) / total_ms
    }

    pub fn last_ms(&self) -> f32 {
        self.last_ms
    }

    pub fn avg_ms(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        self.samples.iter().map(|&(_, ms)| ms).sum::<f32>() / self.samples.len() as f32
    }

    /// Worst frame in the window. The counter's whole value for chasing a
    /// stutter, where the average is exactly the number that hides the problem.
    pub fn worst_ms(&self) -> f32 {
        self.samples
            .iter()
            .map(|&(_, ms)| ms)
            .fold(0.0f32, |a, b| a.max(b))
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_work_and_idle_interval_remain_independent() {
        let mut counter = FpsCounter::default();
        counter.record(0.0);
        counter.record(2000.0);
        counter.record_ui(2000.0, 1.0);
        assert_eq!(counter.last_ms(), 2000.0);
        assert_eq!(counter.ui_samples.back().unwrap().1, 1.0);
        counter.record_ui(3101.0, 2.0);
        assert_eq!(counter.ui_samples.len(), 1);
    }

    /// A steady 16.7 ms frame is ~60 fps, and the three frame-time figures must
    /// agree with each other rather than each telling a different story.
    #[test]
    fn a_steady_sixty_fps_reads_as_sixty() {
        let mut c = FpsCounter::default();
        for i in 0..=60 {
            c.record(i as f32 * 16.7);
        }
        assert!((c.fps() - 59.9).abs() < 0.5, "fps was {}", c.fps());
        assert!((c.avg_ms() - 16.7).abs() < 0.05);
        assert!((c.last_ms() - 16.7).abs() < 0.05);
        assert!((c.worst_ms() - 16.7).abs() < 0.05);
    }

    /// The window slides. This is the property that keeps "worst" meaningful: a
    /// single 500 ms hitch must age out rather than poison the number forever.
    #[test]
    fn a_hitch_ages_out_of_the_window() {
        let mut c = FpsCounter::default();
        for i in 0..=30 {
            c.record(i as f32 * 16.7);
        }
        c.record(30.0 * 16.7 + 500.0);
        assert!(
            (c.worst_ms() - 500.0).abs() < 0.05,
            "the hitch should be the worst frame while it is in the window"
        );

        // A gap is itself a frame time now, so the idle jump that follows the
        // hitch is a *longer* sample than the hitch was. That is the point of
        // gap-derived timing, not a bug: keep drawing normally and both age out.
        c.record(30.0 * 16.7 + 500.0 + 2000.0);
        let mut t = 30.0 * 16.7 + 500.0 + 2000.0;
        for _ in 0..120 {
            t += 16.7;
            c.record(t);
        }
        assert!(
            (c.worst_ms() - 16.7).abs() < 0.05,
            "both the hitch and the idle gap should have aged out; worst was {}",
            c.worst_ms()
        );
        assert!(
            c.sample_count() <= MAX_SAMPLES,
            "the deque must stay bounded"
        );
    }

    /// Before anything is recorded, every getter must return a finite 0 rather
    /// than dividing an empty sum. An overlay showing `inf` or `NaN` on the first
    /// frame would be the first thing anyone saw of it.
    #[test]
    fn nothing_recorded_reads_as_zero_rather_than_nan() {
        let c = FpsCounter::default();
        assert_eq!(c.fps(), 0.0);
        assert_eq!(c.avg_ms(), 0.0);
        assert_eq!(c.worst_ms(), 0.0);
        assert_eq!(c.last_ms(), 0.0);
        assert!(c.fps().is_finite());
    }

    /// A zero-length frame (which a paused or coalesced timer can produce) must
    /// not divide by zero.
    #[test]
    fn a_zero_length_frame_does_not_divide_by_zero() {
        let mut c = FpsCounter::default();
        c.record(0.0);
        c.record(0.0);
        assert!(c.fps().is_finite(), "fps was {}", c.fps());
        assert_eq!(
            c.fps(),
            0.0,
            "two timestamps in the same tick are not a frame"
        );
    }
}

/// Paints the counter as text in the open canvas just below the ribbon.
///
/// `window` is the whole window rect, and `ribbon_bottom` is the ribbon's lower
/// edge. The small physical-pixel inset scales consistently on HiDPI displays.
pub fn render_overlay(
    ui: &egui::Ui,
    window: egui::Rect,
    ribbon_bottom: f32,
    counter: &FpsCounter,
    repaint_reason: &str,
) {
    let scale = crate::theme::current_text_scale(ui);
    let font = egui::FontId::monospace(11.0 * scale);
    // Amber, not the UI text colour (2026-10-01). The monochrome-glyph rule
    // is about menu and ribbon icons; a diagnostics overlay is not chrome, and it
    // has to be findable at a glance without reading it.
    let colour = egui::Color32::from_rgb(255, 196, 64);

    let mut lines = vec![
        format!("{:.0} fps", counter.fps()),
        format!(
            "interval {:.1} ms  avg {:.1}  worst {:.1}",
            counter.last_ms(),
            counter.avg_ms(),
            counter.worst_ms()
        ),
    ];
    if !counter.ui_samples.is_empty() {
        let last = counter.ui_samples.back().map_or(0.0, |&(_, ms)| ms);
        let average = counter.ui_samples.iter().map(|&(_, ms)| ms).sum::<f32>()
            / counter.ui_samples.len() as f32;
        let worst = counter
            .ui_samples
            .iter()
            .map(|&(_, ms)| ms)
            .fold(0.0f32, f32::max);
        let label = counter.ui_label();
        lines.push(format!(
            "{label} {last:.1} ms  avg {average:.1}  worst {worst:.1}"
        ));
    }
    if !repaint_reason.is_empty() {
        lines.push(format!("repaint: {repaint_reason}"));
    }

    let galleys: Vec<_> = lines
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), colour))
        .collect();
    // Keep it clear of the ribbon, in the unobstructed canvas along the left,
    // the one surface gap from the window edge and from the pods' outer line
    // (it has no rim of its own).
    let mut origin = egui::pos2(
        window.left() + crate::surface_snap::SURFACE_GAP,
        ribbon_bottom + crate::surface_snap::SURFACE_RIM + crate::surface_snap::SURFACE_GAP,
    );
    for galley in &galleys {
        ui.painter().galley(origin, galley.clone(), colour);
        origin.y += galley.size().y;
    }
}

/// Renders the diagnostics as plain text inside the Command & Status Panel.
/// Keeping this in the panel's content makes it follow the panel when moved.
/// Returns the width it took, so the host can leave room beside it.
pub fn render_in_panel(ui: &mut egui::Ui, counter: &FpsCounter) -> f32 {
    let scale = crate::theme::current_text_scale(ui);
    // The panel's one text size: nothing in it is smaller than
    // the log.
    let font =
        egui::FontId::monospace(crate::theme::COMMAND_STATUS_PANEL_TEXT_SIZE * scale);
    let colour = egui::Color32::from_rgb(255, 196, 64);
    let frame = format!(
        "{:.0} fps  {:.1} ms  avg {:.1}  worst {:.1}",
        counter.fps(),
        counter.last_ms(),
        counter.avg_ms(),
        counter.worst_ms(),
    );

    // The diagnostics sit at the right edge of the text column, beside the
    // divider before the view controls. Set that alignment here so it does not
    // depend on the caller's surrounding layout.
    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
        let mut width = ui
            .label(egui::RichText::new(frame).font(font.clone()).color(colour))
            .rect
            .width();

        if !counter.ui_samples.is_empty() {
            let last = counter.ui_samples.back().map_or(0.0, |&(_, ms)| ms);
            let average = counter.ui_samples.iter().map(|&(_, ms)| ms).sum::<f32>()
                / counter.ui_samples.len() as f32;
            let worst = counter
                .ui_samples
                .iter()
                .map(|&(_, ms)| ms)
                .fold(0.0f32, f32::max);
            let line = ui.label(
                egui::RichText::new(format!(
                    "{} {last:.1} ms  avg {average:.1}  worst {worst:.1}",
                    counter.ui_label()
                ))
                .font(font)
                .color(colour),
            );
            width = width.max(line.rect.width());
        }
        width
    })
    .inner
}

/// The panel's two lines inside `rect`, right-aligned, for a host drawing the
/// readout while its panel is folded or hidden. Returns the width it took.
pub fn render_in_rect(ui: &mut egui::Ui, rect: egui::Rect, counter: &FpsCounter) -> f32 {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    render_in_panel(&mut child, counter)
}

/// The reported failure: N frames inside one second must read as
/// N fps, driven entirely by a fake clock.
#[test]
fn n_frames_in_one_second_reads_as_n_fps() {
    let mut c = FpsCounter::default();
    // 30 frames spread over exactly one second: 10 frames in the first 333 ms
    // and none after, which is what an idle app looks like.
    for i in 0..30 {
        c.record(i as f32 * (1000.0 / 30.0));
    }
    c.record(1000.0);
    assert!(
        (c.fps() - 30.0).abs() < 0.5,
        "30 frames in a second should read as 30 fps, got {}",
        c.fps()
    );
    assert!(
        (c.avg_ms() - (1000.0 / 30.0)).abs() < 0.5,
        "mean gap was {} ms",
        c.avg_ms()
    );
}

/// An idle app presents a frame, then nothing for seconds. The gap is what the
/// reader needs to see, so it must survive the window rather than being
/// smoothed away by the frames around it.
#[test]
fn a_long_idle_gap_shows_up_as_a_long_frame_time() {
    let mut c = FpsCounter::default();
    for i in 0..5 {
        c.record(i as f32 * 16.0);
    }
    // Two seconds of nothing, then one frame.
    c.record(2016.0);
    assert!(
        c.last_ms() > 1900.0,
        "the idle gap is the frame time; last_ms was {}",
        c.last_ms()
    );
}

#[test]
fn a_host_may_pass_a_long_running_f64_clock() {
    let mut c = FpsCounter::default();
    // A week in milliseconds: f32 could no longer tell two frames apart.
    let start: f64 = 604_800_000.0;
    c.record(start);
    c.record(start + 16.0);
    assert_eq!(c.last_ms(), 16.0);
}

/// The first frame has no predecessor, so it must not invent a frame time --
/// which is what produced a literal `0.0 ms` on screen.
#[test]
fn the_first_frame_is_not_a_sample() {
    let mut c = FpsCounter::default();
    c.record(500.0);
    assert_eq!(c.sample_count(), 0, "no interval exists yet");
    assert_eq!(c.fps(), 0.0);
    assert_eq!(c.avg_ms(), 0.0);
}
