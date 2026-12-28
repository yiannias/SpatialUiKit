use super::*;
use crate::file_window::{EntryFilter, FileType, Mode};
use egui::{Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Shape};

struct Fake {
    save: bool,
    places: Vec<PlaceGroup>,
    options: Rect,
    tiles: bool,
    show_texture: bool,
}

impl FileWindowHost for Fake {
    type Kind = u8;
    type Metadata = String;
    type Thumbnail = ();
    fn places(&self) -> &[PlaceGroup] {
        &self.places
    }
    fn icon(&self, ui: &Ui, b: Rect, key: &str, ink: Color32) {
        let t = match key {
            "star.outline" => "S",
            "nav.up" => "U",
            "folder.new" => "+",
            _ => ".",
        };
        ui.painter().text(
            b.center(),
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(10.0),
            ink,
        );
    }
    fn primary_label(&self) -> &str {
        if self.save {
            "Save"
        } else {
            "Open"
        }
    }
    fn kind_label(&self, _: &u8) -> &str {
        "Document"
    }
    fn tile_label(&self, _: &u8) -> &str {
        "DOC"
    }
    fn known_extensions(&self) -> &[&str] {
        &["one", "two"]
    }
    fn modified(&self, _: SystemTime) -> String {
        "Today".into()
    }
    fn reads_thumbnail(&self, _: &u8) -> bool {
        true
    }
    fn texture(&self, path: &Path) -> Option<TextureId> {
        (self.show_texture && path.ends_with("Page.one")).then_some(TextureId::User(8))
    }
    fn preview<'a>(&'a self, state: &'a Browser<Self>) -> Preview<'a> {
        match state.preview() {
            None => Preview::Empty("Choose a file"),
            Some(title) => Preview::Document {
                title,
                details: &["Two sheets", "1:50"],
                image: Some(PreviewImage {
                    texture: TextureId::User(7),
                    size: Some(vec2(100.0, 200.0)),
                }),
            },
        }
    }
    fn allow_tiles(&self) -> bool {
        self.tiles
    }
    fn options(&mut self, _: &mut Ui, area: Rect, _: f32) {
        self.options = area;
    }
}

struct Rig {
    ctx: egui::Context,
    state: Browser<Fake>,
    host: Fake,
    size: egui::Vec2,
    zoom: f32,
    time: f64,
}

impl Rig {
    fn new(save: bool) -> Self {
        let path = std::env::current_dir().unwrap().join("Drawings/Sheets");
        let mode = if save {
            Mode::Save(EntryFilter::new(["one", "two"]))
        } else {
            Mode::Open
        };
        let (mut state, read) = FileWindowState::new(
            path.clone(),
            mode,
            vec![
                FileType {
                    label: "First format".into(),
                    extensions: ".one".into(),
                },
                FileType {
                    label: "Second format".into(),
                    extensions: ".two".into(),
                },
            ],
        );
        let item = |name: &str, is_dir| DirectoryEntry {
            name: name.into(),
            path: path.join(name),
            kind: 1u8,
            is_dir,
            modified: Some(SystemTime::UNIX_EPOCH),
            size: 2048,
        };
        state.finish_listing(
            &read,
            Ok(vec![item("Page.one", false), item("Nested", true)]),
        );
        let host = Fake {
            save,
            tiles: true,
            show_texture: false,
            options: Rect::NOTHING,
            places: vec![PlaceGroup {
                title: "Starred".into(),
                drives: false,
                places: vec![Place {
                    label: "Favorite".into(),
                    path: path.join("Favorite.one"),
                    is_folder: false,
                    starred: true,
                }],
            }],
        };
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut rig = Self {
            ctx,
            host,
            state,
            size: vec2(1200.0, 760.0),
            zoom: 1.0,
            time: 0.0,
        };
        let _ = rig.frame(vec![]);
        rig
    }
    fn frame(&mut self, events: Vec<Event>) -> (FileWindowOutput, FullOutput) {
        self.time += 0.016;
        let raw = RawInput {
            events,
            time: Some(self.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            ..Default::default()
        };
        let mut out = FileWindowOutput::default();
        let full = self.ctx.run_ui(raw, |ui| {
            out = render_contents(ui, &mut self.state, &mut self.host, self.zoom)
        });
        (out, crate::layout_output(full))
    }
    fn click(&mut self, pos: Pos2) -> FileWindowOutput {
        self.pointer(pos, PointerButton::Primary)
    }
    fn pointer(&mut self, pos: Pos2, button: PointerButton) -> FileWindowOutput {
        let button = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let _ = self.frame(vec![Event::PointerMoved(pos)]);
        let _ = self.frame(vec![button(true)]);
        self.frame(vec![button(false)]).0
    }
    fn at(&mut self, label: &str) -> Pos2 {
        let out = self.frame(vec![]).1;
        text(&out, label).unwrap_or_else(|| panic!("missing {label}"))
    }
    fn press(&mut self, label: &str) -> FileWindowOutput {
        let pos = self.at(label);
        self.click(pos)
    }
}

fn text(out: &FullOutput, label: &str) -> Option<Pos2> {
    fn find(shape: &Shape, label: &str) -> Option<Pos2> {
        match shape {
            Shape::Vec(v) => v.iter().find_map(|s| find(s, label)),
            Shape::Text(t) if t.galley.text() == label => {
                Some(t.pos + t.galley.rect.center().to_vec2())
            }
            _ => None,
        }
    }
    out.shapes.iter().find_map(|s| find(&s.shape, label))
}

fn picture(ctx: &egui::Context, out: &FullOutput, id: u64) -> Rect {
    ctx.tessellate(out.shapes.clone(), out.pixels_per_point)
        .into_iter()
        .find_map(|s| match s.primitive {
            egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == TextureId::User(id) => {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
        .expect("texture painted")
        // At one pixel per point the antialias fringe extends half a point per edge.
        .shrink(0.5)
}

#[test]
fn list_selection_requests_metadata_and_paints_a_fitted_preview() {
    let mut rig = Rig::new(false);
    let out = rig.frame(vec![]).1;
    for label in [
        "Name",
        "Modified",
        "Kind",
        "Size",
        "2 KB",
        "Choose a file",
        "Document",
    ] {
        assert!(text(&out, label).is_some(), "{label}");
    }
    let file = rig.state.history().current().join("Page.one");
    let picked = rig.press("Page.one");
    let preview = picked.preview.unwrap();
    assert_eq!(preview.path(), file);
    assert_eq!(picked.thumbnails[0].path(), file);
    assert!(rig
        .state
        .finish_preview(&preview, Ok("Preview title".into())));
    let frame = rig.frame(vec![]).1;
    for label in ["Preview title", "Two sheets", "1:50"] {
        assert!(text(&frame, label).is_some());
    }
    let bounds = picture(&rig.ctx, &frame, 7);
    assert!(
        (bounds.height() - 172.0).abs() < 0.1 && (bounds.width() - 86.0).abs() < 0.1,
        "{bounds:?}"
    );
    assert_eq!(rig.press("Open").events, [FileWindowEvent::Open(file)]);
}

#[test]
fn view_switch_changes_to_tiles_and_reuses_pending_reads() {
    let mut rig = Rig::new(false);
    let click = rig.click(pos2(1161.0, 29.0));
    assert!(rig.state.thumbnails);
    assert_eq!(click.thumbnails.len(), 1);
    let (next, out) = rig.frame(vec![]);
    assert!(next.thumbnails.is_empty());
    assert!(text(&out, "Name").is_none());
    assert!(text(&out, "DOC").is_some());
    assert!(rig.state.thumbnails_pending());
    assert!(rig.state.finish_thumbnail(&click.thumbnails[0], Some(())));
    assert!(!rig.state.thumbnails_pending());
    rig.host.show_texture = true;
    let frame = rig.frame(vec![]).1;
    let bounds = picture(&rig.ctx, &frame, 8);
    assert_eq!(bounds.size(), vec2(104.0, 48.0));
    let clicked = rig.click(bounds.center());
    assert!(clicked.preview.unwrap().path().ends_with("Page.one"));
    assert!(clicked.thumbnails.is_empty());
    let _ = rig.click(pos2(1134.0, 29.0));
    assert!(!rig.state.thumbnails);
    rig.at("Modified");
}

#[test]
fn zoom_updates_caption_and_geometry_in_the_input_frame() {
    let mut rig = Rig::new(false);
    let original = rig.host.options;
    let (out, full) = rig.frame(vec![
        Event::PointerMoved(pos2(430.0, 340.0)),
        Event::Zoom(1.1),
    ]);
    assert_eq!(out.scale, Some(1.1));
    assert!(text(&full, &crate::manager_window::zoom_text(1.1)).is_some());
    assert!((rig.host.options.height() - original.height() * 1.1).abs() < 0.01);
    assert!(crate::window_zoom::claimed(&rig.ctx));
    rig.zoom = 1.1;
    assert!(rig.frame(vec![]).0.scale.is_none());
}

#[test]
fn save_uses_output_format_without_hiding_files_and_cancel_is_independent() {
    let mut rig = Rig::new(true);
    assert_eq!(
        rig.ctx.memory(|m| m.focused()),
        Some(Id::unique("file_window_file_name"))
    );
    rig.state.file_name = "Sheet.one".into();
    let _ = rig.press("First format");
    let change = rig.press("Second format");
    assert_eq!(rig.state.type_index(), 1);
    assert!(change.listing.is_none());
    rig.at("Page.one");
    let path = rig.state.history().current().join("Sheet.two");
    assert_eq!(rig.press("Save").events, [FileWindowEvent::Save(path)]);
    rig.state.file_name = "bad?".into();
    assert!(rig.press("Save").events.is_empty());
    assert!(rig.state.error.as_ref().unwrap().contains('?'));
    assert_eq!(rig.press("Cancel").events, [FileWindowEvent::Cancel]);
    assert_eq!(rig.press("+").events, [FileWindowEvent::NewFolder]);
}

#[test]
fn places_breadcrumbs_and_star_return_full_paths() {
    let mut rig = Rig::new(false);
    let folder = rig.state.history().current().to_owned();
    assert_eq!(
        rig.press("S").events,
        [FileWindowEvent::ToggleStar(folder.clone())]
    );
    assert_eq!(
        rig.press("Favorite").events,
        [FileWindowEvent::Open(folder.join("Favorite.one"))]
    );
    let parent = rig.press("Drawings").listing.unwrap();
    assert_eq!(parent.folder(), folder.parent().unwrap());
    let back = rig.click(pos2(41.0, 29.0)).listing.unwrap();
    assert_eq!(back.folder(), folder);
}

#[test]
fn double_clicking_a_folder_navigates_and_a_file_opens_only_in_open_mode() {
    for save in [false, true] {
        let mut rig = Rig::new(save);
        let file = rig.at("Page.one");
        let _ = rig.click(file);
        let result = rig.click(file);
        if save {
            assert!(result.events.is_empty());
        } else {
            assert_eq!(
                result.events,
                [FileWindowEvent::Open(
                    rig.state.history().current().join("Page.one")
                )]
            );
        }
        rig.time += 1.0;
        let dir = rig.at("Nested");
        let _ = rig.click(dir);
        let result = rig.click(dir);
        assert!(result.listing.unwrap().folder().ends_with("Nested"));
        assert!(result.events.is_empty());
    }
}

#[test]
fn row_menu_dispatches_the_target_path() {
    use FileWindowEvent::*;
    for (label, event) in [
        ("Star", ToggleStar as fn(PathBuf) -> FileWindowEvent),
        ("Open containing folder", Reveal),
        ("Rename", Rename),
        ("Delete", Delete),
    ] {
        let mut rig = Rig::new(false);
        let file = rig.at("Page.one");
        let path = rig.state.history().current().join("Page.one");
        assert!(rig
            .pointer(file, PointerButton::Secondary)
            .events
            .is_empty());
        let _ = rig.frame(vec![]);
        assert_eq!(rig.press(label).events, [event(path)]);
    }
}

#[test]
fn host_footer_supplies_intent_and_browser_validates_the_path() {
    struct CustomFooter(FooterAction);
    impl FileWindowHost for CustomFooter {
        type Kind = u8;
        type Metadata = String;
        type Thumbnail = ();
        fn icon(&self, _: &Ui, _: Rect, _: &str, _: Color32) {}
        fn primary_label(&self) -> &str {
            "Export"
        }
        fn kind_label(&self, _: &u8) -> &str {
            "Document"
        }
        fn modified(&self, _: SystemTime) -> String {
            String::new()
        }
        fn preview<'a>(&'a self, _: &'a Browser<Self>) -> Preview<'a> {
            Preview::Empty("No preview")
        }
        fn footer_actions(&self, _: &mut Ui, strip: Rect, zoom: f32) -> Option<FooterAction> {
            assert_eq!(zoom, 1.0);
            assert_eq!(strip.height(), 52.0);
            assert_eq!(strip.right(), 1176.0);
            assert_eq!(strip.center().y, 696.0);
            Some(self.0)
        }
    }
    let mut rig = Rig::new(true);
    let mut submit = |action, name: &str| {
        rig.state.file_name = name.into();
        rig.state.error = None;
        let mut output = FileWindowOutput::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, rig.size)),
            ..Default::default()
        };
        let frame = crate::layout_output(rig.ctx.run_ui(input, |ui| {
            output = render_contents(ui, &mut rig.state, &mut CustomFooter(action), 1.0);
        }));
        assert!(text(&frame, "Cancel").is_none() && text(&frame, "Export").is_none());
        (output.events, rig.state.error.clone())
    };
    let (events, error) = submit(FooterAction::Primary, "bad?");
    assert!(events.is_empty() && error.is_some());
    assert_eq!(
        submit(FooterAction::Cancel, "bad?"),
        (vec![FileWindowEvent::Cancel], None)
    );
    let (events, error) = submit(FooterAction::Primary, "Sheet");
    assert_eq!(error, None);
    assert_eq!(
        events,
        [FileWindowEvent::Save(
            rig.state.history().current().join("Sheet.one")
        )]
    );
}
