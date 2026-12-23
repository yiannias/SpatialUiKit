use super::*;
use crate::command_status_panel::{FeedEntry, FeedKind};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The hint is centered along the bottom edge of the work area, at both
/// text scales and wherever the folded panel sits, and never covers it
/// or a card in the way (TASK-974).
#[test]
fn the_folded_hint_is_centered_on_the_work_area_and_clear_of_the_panel() {
    let work = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1500.0, 900.0));
    let panel = |left: f32, top: f32| {
        egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(300.0, 90.0))
    };
    for scale in [1.0_f32, 1.25] {
        let size = egui::vec2(420.0, 40.0) * scale;
        for folded in [
            panel(10.0, 800.0),
            panel(1190.0, 800.0),
            panel(600.0, 800.0),
            panel(10.0, 10.0),
        ] {
            let rect = folded_hint_rect(folded, work, size, &[]);
            assert!(
                (rect.center().x - work.center().x).abs() < 0.5,
                "{rect:?} not centered at {scale}"
            );
            assert!(!rect.intersects(folded), "{rect:?} over {folded:?}");
            assert!(rect.bottom() <= work.bottom());
        }
        let rect = folded_hint_rect(panel(10.0, 800.0), work, size, &[]);
        assert!(
            rect.bottom() > work.bottom() - 16.0,
            "sits on the bottom edge"
        );
        // A card stacked above the panel lifts the box again.
        let card = egui::Rect::from_min_size(egui::pos2(600.0, 700.0), egui::vec2(260.0, 90.0));
        let rect = folded_hint_rect(panel(600.0, 800.0), work, size, &[card]);
        assert!(!rect.intersects(panel(600.0, 800.0)), "{rect:?}");
        assert!(!rect.intersects(card), "{rect:?} over the card {card:?}");
    }
}

/// The minimized panel's hint: an option prompt stays however old it is,
/// and a plain message fades away.
#[test]
fn an_option_prompt_stays_in_the_folded_hint_and_a_message_fades() {
    let old = Instant::now() - Duration::from_secs(60);
    let row = |text: &str| FeedEntry {
        kind: FeedKind::Info,
        text: text.into(),
        at: old,
    };
    let mut feed = VecDeque::new();
    feed.push_back(row("Fillet: Click the first object  [Radius 5]"));
    feed.push_back(row("Multiple: on"));
    assert_eq!(
        folded_hint(&feed, &["Radius"]),
        Some(("Fillet: Click the first object  [Radius 5]".into(), 1.0))
    );
    assert_eq!(folded_hint(&feed, &[]), None);
}

#[test]
fn a_feed_line_is_solid_for_the_hold_then_fades_to_nothing() {
    assert_eq!(feed_line_alpha(Instant::now()), 1.0);
    let old = Instant::now() - Duration::from_secs(60);
    assert_eq!(feed_line_alpha(old), 0.0);
}

#[test]
fn a_running_step_shows_its_prompt_and_the_newest_line_from_this_command() {
    let old = Instant::now() - Duration::from_secs(60);
    let now = Instant::now();
    let mut feed = VecDeque::new();
    feed.push_back(FeedEntry {
        kind: FeedKind::Info,
        text: "Fillet: Click the first object  [Radius 5]".into(),
        at: old,
    });
    feed.push_back(FeedEntry {
        kind: FeedKind::Success,
        text: "Multiple: on".into(),
        at: now,
    });
    let (prompt, newest) = active_collapsed_command_lines(&feed, &["Radius"], None)
        .expect("the prompt row marks a running command");
    assert_eq!(prompt, "Fillet: Click the first object  [Radius 5]");
    assert_eq!(newest.map(|(text, _)| text), Some("Multiple: on".into()));
}

#[test]
fn no_command_and_no_options_means_no_command_lines() {
    let feed = VecDeque::new();
    assert!(active_collapsed_command_lines(&feed, &[], None).is_none());
    assert!(active_collapsed_command_lines(&feed, &[], Some("   ")).is_none());
}

#[test]
fn a_dismissed_message_box_keeps_the_running_prompt_only() {
    let now = Instant::now();
    let mut feed = VecDeque::new();
    feed.push_back(FeedEntry {
        kind: FeedKind::Info,
        text: "Move: Pick a base point  [Copy]".into(),
        at: now,
    });
    let mut state = MessageBoxState::default();
    let lines = state.lines(&feed, &["Copy"], None, None);
    assert_eq!(lines.len(), 1);
    state.dismiss();
    assert!(state.is_dismissed());
    let lines = state.lines(&feed, &["Copy"], None, None);
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, vec!["Move: Pick a base point  [Copy]"]);
}

#[test]
fn changed_notice_words_are_a_new_showing_and_undo_a_dismissal() {
    let feed = VecDeque::new();
    let mut state = MessageBoxState::default();
    assert_eq!(state.lines(&feed, &[], None, Some("Loading")).len(), 1);
    state.dismiss();
    assert!(state.lines(&feed, &[], None, Some("Loading")).is_empty());
    assert_eq!(state.lines(&feed, &[], None, Some("Rendering")).len(), 1);
    assert!(!state.is_dismissed());
}

#[test]
fn a_painted_box_is_centered_and_absent_without_lines() {
    let ctx = egui::Context::default();
    let work = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
    let folded = egui::Rect::from_min_size(egui::pos2(10.0, 560.0), egui::vec2(300.0, 30.0));
    let mut painted = Vec::new();
    let _ = crate::layout_output(ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(work),
            ..Default::default()
        },
        |ui| {
            let line = BoxLine {
                text: "Done".into(),
                alpha: 1.0,
                repaint: None,
            };
            painted.push(paint(
                ui,
                &[],
                folded,
                work,
                &[],
                10.0,
                crate::layers::Layer::Backdrop,
            ));
            painted.push(paint(
                ui,
                std::slice::from_ref(&line),
                folded,
                work,
                &[],
                10.0,
                crate::layers::Layer::Backdrop,
            ));
        },
    ));
    assert_eq!(painted[0], None);
    let rect = painted[1].expect("one line paints a box");
    assert!((rect.center().x - work.center().x).abs() < 0.5);
    assert!(!rect.intersects(folded));
}
