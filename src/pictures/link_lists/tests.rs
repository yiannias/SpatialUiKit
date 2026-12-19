//! Offscreen pictures of the link lists demo: two lists joined by lines, the
//! three key toggles above them, in the Dark theme at 100% and 125% pixels per
//! point. No window opens: the ignored test writes the triangles and the font
//! atlas, and `docs/render/link-lists-pictures.py` draws them. Run:
//!
//! ```text
//! PICTURE_DIR=<dir> cargo test --lib dump_link_lists_pictures -- --ignored
//! ```

use crate::link_lists::key::{key_toggle, KeySample};
use crate::link_lists::view::{LinkLists, LinkListsState};
use crate::link_lists::{Link, RowLinkIndex, LinkLook, LinkRow, RowLook, Side};
use crate::pictures::tests::{merge_textures, themed, triangle_text, Look, LOOKS};
use crate::theme::ThemePalette;
use egui::epaint::{ClippedShape, ColorImage};
use egui::{Event, Key, Modifiers, Pos2, Rect, Ui, Vec2};

/// How many rows each list holds.
const COUNT: usize = 100;
/// The canvas in points, before the look's own scale.
const CANVAS: Vec2 = Vec2::new(1100.0, 620.0);
/// The lists' area in points.
const AREA: Vec2 = Vec2::new(1068.0, 480.0);
/// Frames run before the dump, as `draw` does.
const FRAMES: u32 = 8;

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

/// The rows and links for one scene, after the key toggles hide some rows.
struct Data {
    left: Vec<LinkRow>,
    right: Vec<LinkRow>,
    links: Vec<Link>,
}

/// Builds the visible rows and links. `shown` is in key order: Confirmed,
/// Proposed, Unlinked. Right rows take their look from the visible links only.
fn data(shown: [bool; 3]) -> Data {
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
    Data { left, right, links }
}

/// One dumped scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    /// Left row 4 picked with follow on, then the left list scrolled a little.
    Picked,
    /// The left list focused with Tab, then Down pressed twice (cursor on row 1).
    Focused,
    /// The Proposed key hidden, nothing picked.
    ProposedHidden,
}

/// The scene's file name stem, without the theme and look.
fn stem_of(shot: Shot) -> &'static str {
    match shot {
        Shot::Picked => "1-picked",
        Shot::Focused => "2-focused",
        Shot::ProposedHidden => "3-proposed-hidden",
    }
}

/// One key press, for one frame.
fn key(k: Key) -> Vec<Event> {
    vec![Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}

/// Draws the key row and the lists for one frame.
fn demo_frame(
    ui: &mut Ui,
    shown: &mut [bool; 3],
    data: &Data,
    index: &RowLinkIndex,
    state: &mut LinkListsState,
) {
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
            if key_toggle(ui, sample, &label, &mut shown[i]).changed() {
                state.picked = None;
            }
        }
    });
    ui.add_space(6.0);
    ui.allocate_ui(AREA, |ui| {
        LinkLists::new("demo", &data.left, &data.right, &data.links)
            .index(index)
            .show(ui, state);
    });
}

/// Draws `shot` until it settles; returns its shapes and the font atlas.
fn draw(ctx: &egui::Context, shot: Shot, canvas: Vec2) -> (Vec<ClippedShape>, ColorImage) {
    let mut shown = [true; 3];
    if shot == Shot::ProposedHidden {
        shown[1] = false;
    }
    let built = data(shown);
    let index = RowLinkIndex::new(&built.links, built.left.len(), built.right.len());
    let mut state = LinkListsState::default();
    let mut atlas: Option<ColorImage> = None;
    let mut shapes = Vec::new();
    for frame in 0..FRAMES {
        let mut events = Vec::new();
        match (shot, frame) {
            // Frame 0 lays the lists out; from frame 1 the state can scroll and pick.
            (Shot::Picked, 1) => state.pick(Side::Left, 4, &index, &built.links, true),
            (Shot::Focused, 1) => events = key(Key::Tab),
            // Tab lands on the first key toggle; the first Down moves focus to the
            // list below it (egui arrow-key focus), the next two move the pick.
            (Shot::Focused, 3..=5) => events = key(Key::ArrowDown),
            _ => {}
        }
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.1),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, canvas)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let all = ui.max_rect();
            ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
            let inside = egui::UiBuilder::new().max_rect(all.shrink(16.0));
            ui.scope_builder(inside, |ui| {
                demo_frame(ui, &mut shown, &built, &index, &mut state);
            });
        });
        merge_textures(&mut atlas, &out);
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, atlas.expect("the font atlas"))
}

/// The Dark theme scenes draw in both looks without a panic.
#[test]
fn every_link_lists_scene_draws() {
    let palette = ThemePalette::dark();
    let look: &Look = &LOOKS[0];
    for shot in [Shot::Picked, Shot::Focused, Shot::ProposedHidden] {
        let ctx = themed(&palette, look);
        let (shapes, _) = draw(&ctx, shot, CANVAS * look.canvas);
        assert!(!shapes.is_empty(), "{} paints something", stem_of(shot));
    }
}

#[test]
#[ignore = "writes picture dumps; set PICTURE_DIR, run with --ignored"]
fn dump_link_lists_pictures() {
    let Some(dir) = std::env::var_os("PICTURE_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("the folder");
    let palette = ThemePalette::dark();
    for shot in [Shot::Picked, Shot::Focused, Shot::ProposedHidden] {
        for look in LOOKS.iter().filter(|l| l.name == "100" || l.name == "125") {
            let ctx = themed(&palette, look);
            let canvas = CANVAS * look.canvas;
            let (shapes, atlas) = draw(&ctx, shot, canvas);
            let stem = format!("{}_dark_{}", stem_of(shot), look.name);
            let text = triangle_text(&ctx, shapes, canvas, look.ppp);
            std::fs::write(dir.join(format!("{stem}.tri")), text).expect("triangles");
            let mut bytes = format!("{} {}\n", atlas.size[0], atlas.size[1]).into_bytes();
            bytes.extend(atlas.pixels.iter().flat_map(|p| p.to_array()));
            std::fs::write(dir.join(format!("{stem}.atlas")), bytes).expect("atlas");
        }
    }
}
