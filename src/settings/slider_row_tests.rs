//! The settings slider row's typed value (SDB TASK-800): typing a number
//! into the box beside the track applies it once, on Enter, even when the app
//! re-applies the value as the window zoom every frame (Interface Scale).
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

struct Host;

impl SettingsHost for Host {
    fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
        None
    }
}

fn tree() -> Vec<SettingsNode<f32, f32>> {
    vec![SettingsNode::section(
        "interface",
        "Interface",
        vec![Field::slider(
            "settings.interface_scale",
            "Interface Scale",
            |scale: &f32| *scale,
            75.0..=200.0,
            5.0,
            "%",
            |v: f32| v,
        )],
    )]
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
    /// The app's Interface Scale, in percent.
    scale: f32,
    /// Every value the row asked the app to apply.
    applied: Vec<f32>,
}

impl Fx {
    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        // The app re-applies its scale as the zoom every frame.
        self.ctx.set_zoom_factor(self.scale / 100.0);
        let scale = self.scale;
        let mut actions = Vec::new();
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                ..Default::default()
            },
            |ui| render_content(ui, &scale, &Host, &tree(), None, &mut actions),
        );
        out.textures_delta.clear();
        for v in actions {
            self.applied.push(v);
            self.scale = v;
        }
    }

    fn value_box(&self) -> Rect {
        let id = egui::Id::unique(("settings_slider_value", "settings.interface_scale"));
        self.ctx.read_response(id).expect("the value box").rect
    }
}

#[test]
fn typing_120_into_the_interface_scale_box_applies_120_once_on_enter() {
    let mut fx = Fx {
        ctx: egui::Context::default(),
        frame: 0,
        scale: 100.0,
        applied: Vec::new(),
    };
    fx.ctx.set_pixels_per_point(1.0);
    for _ in 0..3 {
        fx.run(Vec::new());
    }
    let at = fx.value_box().center();
    fx.run(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        fx.run(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    fx.run(Vec::new());
    for ch in ["1", "2", "0"] {
        fx.run(vec![Event::Text(ch.into())]);
        fx.run(Vec::new());
    }
    assert!(
        fx.applied.is_empty(),
        "nothing applied while typing: {:?}",
        fx.applied
    );
    for pressed in [true, false] {
        fx.run(vec![Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    fx.run(Vec::new());
    assert_eq!(fx.applied, vec![120.0]);
    assert_eq!(fx.scale, 120.0);
}
