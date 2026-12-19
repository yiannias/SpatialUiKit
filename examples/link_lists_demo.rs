//! Demo of the link lists with generic data: 100 left rows and 100 right rows
//! joined by lines. The three key toggles above the lists show or hide one kind
//! of left row each. Run with `cargo run --example link_lists_demo`.

use egui::vec2;
use spatial_ui_kit::link_lists::key::{key_toggle, KeySample};
use spatial_ui_kit::link_lists::view::{LinkLists, LinkListsState, Picked};
use spatial_ui_kit::link_lists::{Link, LinkIndex, LinkLook, LinkRow, RowLook, Side};
use spatial_ui_kit::row_button::row_button;

/// How many rows each list holds.
const COUNT: usize = 100;

/// The kind of a left row's link, chosen by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Confirmed,
    Proposed,
    Unlinked,
}

/// Every 9th left row has no link. Every 5th linked row is only proposed.
fn kind(i: usize) -> Kind {
    if i % 9 == 0 {
        Kind::Unlinked
    } else if i % 5 == 0 {
        Kind::Proposed
    } else {
        Kind::Confirmed
    }
}

/// The right row that left row `i` links to.
fn target(i: usize) -> usize {
    (i * 7) % COUNT
}

/// How many left rows have this kind across the whole data set.
fn count(wanted: Kind) -> usize {
    (0..COUNT).filter(|&i| kind(i) == wanted).count()
}

/// The lists and links for one frame, after the key toggles hide some rows.
struct Scene {
    left: Vec<LinkRow>,
    right: Vec<LinkRow>,
    links: Vec<Link>,
}

/// Builds the visible rows and links. `shown` is in key order: Confirmed,
/// Proposed, Unlinked. Right rows take their look from the visible links only.
fn scene(shown: [bool; 3]) -> Scene {
    let is_shown = |k: Kind| match k {
        Kind::Confirmed => shown[0],
        Kind::Proposed => shown[1],
        Kind::Unlinked => shown[2],
    };
    let mut left = Vec::new();
    let mut links = Vec::new();
    let mut right_kind: Vec<Option<Kind>> = vec![None; COUNT];
    for i in 0..COUNT {
        let k = kind(i);
        if !is_shown(k) {
            continue;
        }
        let name = format!("Item {:03}", i + 1);
        let row = match k {
            Kind::Confirmed => LinkRow::new(name).look(RowLook::Confirmed),
            Kind::Proposed => LinkRow::new(name).look(RowLook::Proposed),
            Kind::Unlinked => LinkRow::new(name).look(RowLook::Unlinked).tag("As-is"),
        };
        if k != Kind::Unlinked {
            links.push(Link {
                left: left.len(),
                right: target(i),
                look: match k {
                    Kind::Proposed => LinkLook::Proposed,
                    _ => LinkLook::Confirmed,
                },
            });
            right_kind[target(i)] = Some(k);
        }
        left.push(row);
    }
    let right = (0..COUNT)
        .map(|r| {
            let name = format!("Group A / Part {:03}", r + 1);
            match right_kind[r] {
                Some(Kind::Proposed) => LinkRow::new(name).tag("87%").look(RowLook::Proposed),
                Some(_) => LinkRow::new(name).tag("Confirmed").look(RowLook::Confirmed),
                None => LinkRow::new(name).muted(true),
            }
        })
        .collect();
    Scene { left, right, links }
}

/// A short line naming the picked row or link, or that nothing is picked.
fn describe(s: &Scene, picked: Option<Picked>) -> String {
    match picked {
        Some(Picked::Row(Side::Left, i)) => s.left.get(i).map_or(String::new(), |row| {
            format!("Picked left row: {}", row.text)
        }),
        Some(Picked::Row(Side::Right, i)) => s.right.get(i).map_or(String::new(), |row| {
            format!("Picked right row: {}", row.text)
        }),
        Some(Picked::Link(k)) => match s.links.get(k) {
            Some(link) => format!(
                "Picked link: {} to {}",
                s.left[link.left].text, s.right[link.right].text
            ),
            None => String::new(),
        },
        None => "Nothing picked.".to_owned(),
    }
}

struct Demo {
    state: LinkListsState,
    shown: [bool; 3],
    note: String,
    scene: Scene,
    index: LinkIndex,
    /// The toggles the scene and index were built for.
    built_for: Option<[bool; 3]>,
}

impl Demo {
    fn new() -> Self {
        Self {
            state: LinkListsState::default(),
            shown: [true; 3],
            note: String::new(),
            scene: Scene {
                left: Vec::new(),
                right: Vec::new(),
                links: Vec::new(),
            },
            index: LinkIndex::default(),
            built_for: None,
        }
    }

    /// Rebuilds the rows, links, and their index when a key toggle changes.
    fn rebuild_if_needed(&mut self) {
        if self.built_for == Some(self.shown) {
            return;
        }
        self.scene = scene(self.shown);
        self.index = LinkIndex::new(
            &self.scene.links,
            self.scene.left.len(),
            self.scene.right.len(),
        );
        self.built_for = Some(self.shown);
    }
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let counts = [
            count(Kind::Confirmed),
            count(Kind::Proposed),
            count(Kind::Unlinked),
        ];
        let keys = [
            (KeySample::Line(LinkLook::Confirmed), "Confirmed"),
            (KeySample::Line(LinkLook::Proposed), "Proposed"),
            (KeySample::Frame(RowLook::Unlinked), "Unlinked"),
        ];
        ui.horizontal(|ui| {
            for (i, (sample, word)) in keys.into_iter().enumerate() {
                let label = format!("{} {word}", counts[i]);
                if key_toggle(ui, sample, &label, &mut self.shown[i]).changed() {
                    // Hiding rows changes the indices, so the old pick no longer applies.
                    self.state.picked = None;
                }
            }
        });
        ui.add_space(6.0);

        self.rebuild_if_needed();
        ui.allocate_ui(vec2(ui.available_width(), 420.0), |ui| {
            LinkLists::new(
                "demo",
                &self.scene.left,
                &self.scene.right,
                &self.scene.links,
            )
            .index(&self.index)
            .show(ui, &mut self.state);
        });
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if row_button(ui, "Show Match").clicked() {
                self.note = match self.state.show_match(&self.scene.links) {
                    Some((side, row)) => {
                        let (list, name) = match side {
                            Side::Left => ("left", &self.scene.left[row].text),
                            Side::Right => ("right", &self.scene.right[row].text),
                        };
                        format!("Centered {name} on the {list} list.")
                    }
                    None => "No partner to show.".to_owned(),
                };
                // The scroll applies on the next frame, so ask for one now.
                ui.ctx().request_repaint();
            }
            ui.label(describe(&self.scene, self.state.picked));
            ui.label(&self.note);
        });
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Link lists demo",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 620.0]),
            persist_window: false,
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(Demo::new()))
        }),
    )
}
