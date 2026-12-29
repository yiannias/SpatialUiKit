use super::*;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense};

const TEXT: f32 = 11.0;
const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1200.0, 700.0));
/// The clear drawing area: left of the cards on the right.
const AREA: Rect = Rect::from_min_max(pos2(0.0, 80.0), pos2(940.0, 700.0));

fn steps(done: &str, share: Option<f32>) -> [LoadingStep<'_>; 3] {
    [
        LoadingStep {
            name: "First",
            state: StepState::Done,
            count: "100,000",
            share: None,
        },
        LoadingStep {
            name: "Second",
            state: StepState::Now,
            count: done,
            share,
        },
        LoadingStep {
            name: "Third",
            state: StepState::ToCome,
            count: "",
            share: None,
        },
    ]
}

struct Frame {
    out: egui::FullOutput,
    notice: LoadingResponse,
    under_clicked: bool,
    wants_pointer: bool,
}

/// One frame over a drawing that senses clicks.
fn frame(
    ctx: &egui::Context,
    time: f64,
    events: Vec<Event>,
    steps: &[LoadingStep<'_>],
    elapsed: f32,
    panel: Option<Rect>,
) -> Frame {
    let mut notice = None;
    let mut under_clicked = false;
    let input = RawInput {
        time: Some(time),
        screen_rect: Some(SCREEN),
        events,
        ..Default::default()
    };
    let out = crate::layout_output(ctx.run_ui(input, |ui| {
        under_clicked = ui
            .interact(
                SCREEN,
                egui::Id::unique("drawing"),
                Sense::CLICK | Sense::DRAG,
            )
            .clicked();
        notice = Some(loading_notice(
            ui,
            &LoadingNotice {
                name: "A name",
                steps,
                elapsed: std::time::Duration::from_secs_f32(elapsed),
                cancel: "Stop",
            },
            AREA,
            panel,
            TEXT,
            Layer::Floating,
        ));
    }));
    Frame {
        out,
        notice: notice.expect("shown"),
        under_clicked,
        wants_pointer: ctx.egui_wants_pointer_input(),
    }
}

fn click(ctx: &egui::Context, at: Pos2, steps: &[LoadingStep<'_>]) -> Frame {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let now = ctx.input(|i| i.time);
    let at_frame = |i: u8, events| frame(ctx, now + 0.05 * f64::from(i), events, steps, 1.0, None);
    at_frame(1, vec![Event::PointerMoved(at)]);
    at_frame(2, vec![button(true)]);
    at_frame(3, vec![button(false)])
}

fn settled(steps: &[LoadingStep<'_>], panel: Option<Rect>) -> (egui::Context, Frame) {
    let ctx = egui::Context::default();
    for i in 0..3 {
        frame(&ctx, 0.1 * f64::from(i), vec![], steps, 1.0, panel);
    }
    let last = frame(&ctx, 0.4, vec![], steps, 1.0, panel);
    (ctx, last)
}

fn texts(out: &egui::FullOutput) -> Vec<(String, Rect)> {
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((
                t.galley.rows.iter().map(|r| r.text()).collect(),
                t.visual_bounding_rect(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn it_stands_where_the_message_box_stands_with_the_panel_folded() {
    let size = vec2(330.0, 90.0);
    let rect = loading_notice_rect(AREA, None, size);
    let folded = Rect::from_min_size(pos2(10.0, 660.0), vec2(200.0, 30.0));
    let message = super::super::folded_hint_rect(folded, AREA, size, &[]);
    assert_eq!(rect, message);
    assert_eq!(rect.center().x, AREA.center().x);
}

#[test]
fn an_open_panel_apart_leaves_it_and_a_touching_one_moves_it_straight_up() {
    let size = vec2(330.0, 90.0);
    let low = loading_notice_rect(AREA, None, size);
    let panel = |right: f32| Rect::from_min_max(pos2(0.0, 500.0), pos2(right, 700.0));
    // More than the gap to the left of it.
    assert_eq!(
        loading_notice_rect(AREA, Some(panel(low.left() - 9.0)), size),
        low
    );
    // Within the gap, though not over it, and well over it.
    for right in [low.left() - 5.0, low.center().x] {
        let up = loading_notice_rect(AREA, Some(panel(right)), size);
        assert_eq!(up.left(), low.left(), "never sideways");
        assert_eq!(up.bottom(), 500.0 - 8.0);
        assert_eq!(up.size(), size);
    }
}

#[test]
fn with_no_room_above_the_panel_it_stays_in_the_area() {
    let size = vec2(330.0, 90.0);
    let panel = Rect::from_min_max(pos2(0.0, 100.0), pos2(700.0, 700.0));
    let rect = loading_notice_rect(AREA, Some(panel), size);
    assert_eq!(rect.top(), AREA.top());
    assert_eq!(rect.center().x, AREA.center().x);
    assert!(SCREEN.contains_rect(rect));
}

#[test]
fn a_click_beside_cancel_reaches_the_drawing_and_one_on_it_cancels() {
    let steps = steps("26,500 of 100,000", Some(0.265));
    let (ctx, shown) = settled(&steps, None);
    let cancel = shown.notice.cancel_rect;
    assert!(shown.notice.rect.contains_rect(cancel));
    // Inside the box, beside Cancel.
    for at in [
        shown.notice.rect.left_top() + vec2(12.0, 12.0),
        cancel.left_center() - vec2(20.0, 0.0),
    ] {
        let after = click(&ctx, at, &steps);
        assert!(after.under_clicked, "{at:?} did not reach the drawing");
        assert!(!after.notice.cancelled);
        assert!(!after.wants_pointer);
    }
    let after = click(&ctx, cancel.center(), &steps);
    assert!(after.notice.cancelled);
    assert!(!after.under_clicked);
}

#[test]
fn cancel_never_takes_the_keyboard() {
    let steps = steps("", None);
    let (ctx, shown) = settled(&steps, None);
    click(&ctx, shown.notice.cancel_rect.center(), &steps);
    assert_eq!(ctx.memory(|m| m.focused()), None);
    let tab = Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, 2.0, vec![tab], &steps, 1.0, None);
    frame(&ctx, 2.1, vec![], &steps, 1.0, None);
    assert_eq!(ctx.memory(|m| m.focused()), None);
}

#[test]
fn it_shows_every_word_from_the_app_and_seconds_only_without_a_count() {
    let counted = steps("26,500 of 100,000", Some(0.265));
    let words: Vec<String> = texts(&settled(&counted, None).1.out)
        .into_iter()
        .map(|t| t.0)
        .collect();
    for word in [
        "A name",
        "First",
        "100,000",
        "2",
        "Second",
        "26,500 of 100,000",
        "3",
        "Third",
        "Stop",
    ] {
        assert!(words.iter().any(|w| w == word), "{word} in {words:?}");
    }
    assert!(!words.iter().any(|w| w == "1 s"), "{words:?}");
    let uncounted = steps("", None);
    let words = texts(&settled(&uncounted, None).1.out);
    assert!(words.iter().any(|t| t.0 == "1 s"), "{words:?}");
}

#[test]
fn cancel_stands_on_the_last_steps_line_whether_or_not_it_runs() {
    let mut steps = steps("", None);
    for state in [StepState::ToCome, StepState::Now] {
        steps[2].state = state;
        let shown = settled(&steps, None).1;
        let at = texts(&shown.out)
            .into_iter()
            .find(|t| t.0 == "Third")
            .expect("the step")
            .1;
        let off = at.center().y - shown.notice.cancel_rect.center().y;
        assert!(off.abs() < 2.5, "{state:?}: {off}");
    }
}

#[test]
fn the_box_keeps_its_height_with_or_without_a_total() {
    for now in 0..3 {
        let rects = |share: Option<f32>| {
            let mut steps = steps("5 of 10", None);
            for (i, step) in steps.iter_mut().enumerate() {
                step.state = match i.cmp(&now) {
                    std::cmp::Ordering::Less => StepState::Done,
                    std::cmp::Ordering::Equal => StepState::Now,
                    std::cmp::Ordering::Greater => StepState::ToCome,
                };
                step.share = share.filter(|_| i == now);
            }
            let shown = settled(&steps, None).1.notice;
            (shown.rect, shown.cancel_rect)
        };
        assert_eq!(rects(Some(0.5)), rects(None), "step {now}");
    }
}

#[test]
fn counting_moves_neither_the_box_nor_the_right_edge_of_the_count() {
    let right = |count: &str, share: f32| {
        let steps = steps(count, Some(share));
        let shown = settled(&steps, None).1;
        let at = texts(&shown.out)
            .into_iter()
            .find(|t| t.0 == count)
            .expect("the count")
            .1;
        (shown.notice.rect, at.right())
    };
    let (a, a_right) = right("1 of 100,000", 0.0);
    let (b, b_right) = right("99,999 of 100,000", 0.99);
    assert_eq!(a, b);
    assert!((a_right - b_right).abs() < 1.5, "{a_right} {b_right}");
}

#[test]
fn a_narrow_area_cuts_names_and_never_the_count_or_cancel() {
    let long = "A very long step name that cannot fit in a narrow drawing area at all";
    let mut steps = steps("26,500 of 100,000", Some(0.265));
    steps[1].name = long;
    let narrow = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 500.0));
    let ctx = egui::Context::default();
    let mut shown = None;
    let out = crate::layout_output(ctx.run_ui(
        RawInput {
            screen_rect: Some(SCREEN),
            ..Default::default()
        },
        |ui| {
            shown = Some(loading_notice(
                ui,
                &LoadingNotice {
                    name: long,
                    steps: &steps,
                    elapsed: Default::default(),
                    cancel: "Stop",
                },
                narrow,
                None,
                TEXT,
                Layer::Floating,
            ));
        },
    ));
    let shown = shown.expect("shown");
    let texts = texts(&out);
    assert!(texts.iter().any(|t| t.0.ends_with('…')), "{texts:?}");
    for word in ["26,500 of 100,000", "Stop"] {
        let at = texts.iter().find(|t| t.0 == word).expect("whole").1;
        assert!(shown.rect.expand(0.5).contains_rect(at), "{word}");
    }
    assert!(SCREEN.contains_rect(shown.rect));
    for (word, at) in &texts {
        assert!(
            at.right() <= shown.rect.right() + 0.5,
            "{word} leaves the box"
        );
    }
}

#[test]
fn seconds_ask_for_one_frame_at_the_next_second_and_a_count_asks_for_none() {
    let delay = |count: &str, share: Option<f32>| {
        let steps = steps(count, share);
        let ctx = egui::Context::default();
        for i in 0..5 {
            frame(&ctx, 0.1 * f64::from(i), vec![], &steps, 3.25, None);
        }
        let last = frame(&ctx, 0.5, vec![], &steps, 3.25, None);
        last.out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
    };
    assert_eq!(delay("5 of 10", Some(0.5)), std::time::Duration::MAX);
    let seconds = delay("", None);
    assert!((0.6..=0.76).contains(&seconds.as_secs_f32()), "{seconds:?}");
}
