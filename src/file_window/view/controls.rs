use super::*;
use crate::file_window::{collapse_segments_by_width, pathbar_segments, Direction};
use crate::{
    dropdown::Dropdown,
    search,
    sketch::{ButtonKind, SketchFrame, StyleListMode},
    tooltips::ResponseTooltipExt,
    value_field::ValueField,
};

struct Toolbar {
    path: Rect,
    star: Rect,
    new_folder: Option<Rect>,
    search: Rect,
    switch: Option<Rect>,
}

impl Toolbar {
    fn new(p: &Panes, save: bool, tiles: bool) -> Self {
        let z = p.z;
        let y = p.bounds.top() + 29.0 * z;
        let right = p.bounds.right() - 24.0 * z;
        let size = crate::choice_toggle::icon_choice_toggle_size(2, z);
        let switch = tiles.then(|| Rect::from_center_size(pos2(right - size.x * 0.5, y), size));
        let field = |edge: f32, width: f32| {
            Rect::from_center_size(pos2(edge - width * z * 0.5, y), vec2(width, 34.0) * z)
        };
        let search = field(
            switch.map_or(right, |r| r.left() - 11.0 * z),
            if save { 253.0 } else { 293.0 },
        );
        let new_folder = save.then(|| field(search.left() - 8.0 * z, 36.0));
        let end = new_folder.map_or(search.left() - 13.0 * z, |r| r.left() - 14.0 * z);
        let start = p.bounds.left() + 150.0 * z;
        let path = Rect::from_min_max(
            pos2(start, search.top()),
            pos2(end.max(start), search.bottom()),
        );
        let star = Rect::from_center_size(pos2(end - 15.0 * z, y), vec2(22.0, 34.0) * z);
        Self {
            path,
            star,
            new_folder,
            search,
            switch,
        }
    }
}

fn tool(
    ui: &mut Ui,
    host: &impl FileWindowHost,
    rect: Rect,
    id: Id,
    key: &str,
    enabled: bool,
    side: f32,
) -> egui::Response {
    let mut slot = ui.new_child(
        UiBuilder::new()
            .scope_id(id)
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    let response = slot.add_enabled(enabled, egui::Button::new("").min_size(rect.size()));
    let ink = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.6)
    };
    host.icon(
        ui,
        Rect::from_center_size(response.rect.center(), egui::Vec2::splat(side)),
        key,
        ink,
    );
    response
}

pub(super) fn toolbar<H: FileWindowHost>(
    ui: &mut Ui,
    p: &Panes,
    state: &mut Browser<H>,
    host: &H,
    out: &mut FileWindowOutput,
) {
    let z = p.z;
    let bar = Toolbar::new(p, state.is_save(), host.allow_tiles());
    let id = Id::unique("file_window_toolbar");
    let mut arrow = None;
    for (i, (key, dir)) in [
        ("nav.back", Direction::Back),
        ("nav.forward", Direction::Forward),
        ("nav.up", Direction::Up),
    ]
    .into_iter()
    .enumerate()
    {
        let bounds = Rect::from_min_size(
            p.bounds.min + vec2(24.0 + i as f32 * 40.0, 12.0) * z,
            egui::Vec2::splat(34.0 * z),
        );
        if tool(
            ui,
            host,
            bounds,
            id.with(key),
            key,
            state.history().destination(dir).is_some(),
            14.0 * z,
        )
        .clicked()
        {
            arrow = Some(dir);
        }
    }
    if let Some(rect) = bar.switch {
        let mut view = if state.thumbnails {
            StyleListMode::Thumbnails
        } else {
            StyleListMode::List
        };
        if crate::style_list::view_mode_switch_at(ui, rect, id.with("view_toggle"), &mut view) {
            state.thumbnails = view == StyleListMode::Thumbnails;
        }
    }
    let path = state.history().current();
    let folder = path
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("folder");
    let hint = format!("Search {folder}");
    let mut search_ui = child(ui, bar.search, Layout::left_to_right(Align::Center));
    search_ui.push_id("file_window_search", |ui| {
        search::render_field(
            ui,
            &mut state.search,
            search::SearchFieldOptions {
                hint: &hint,
                height: bar.search.height(),
                count: search::SearchCount::Hidden,
            },
        )
    });
    if let Some(rect) = bar.new_folder {
        if tool(
            ui,
            host,
            rect,
            id.with("new_folder"),
            "folder.new",
            true,
            18.0 * z,
        )
        .hover_hint("New folder")
        .clicked()
        {
            out.events.push(FileWindowEvent::NewFolder);
        }
    }
    let path = state.history().current();
    outline(ui, bar.path, bar.path.height() / 2.0);
    let starred = host
        .places()
        .iter()
        .flat_map(|g| &g.places)
        .any(|item| item.is_folder && item.starred && item.path == path);
    let star = ui
        .interact(bar.star, id.with("star"), Sense::click())
        .hover_hint(if starred {
            "Unstar this folder"
        } else {
            "Star this folder"
        });
    host.icon(
        ui,
        Rect::from_center_size(bar.star.center(), egui::Vec2::splat(13.0 * z)),
        if starred { "star" } else { "star.outline" },
        if starred {
            host.accent(ui)
        } else {
            ui.visuals().weak_text_color()
        },
    );
    if star.clicked() {
        out.events.push(FileWindowEvent::ToggleStar(path.into()));
    }
    if let Some(target) = breadcrumbs(ui, host, &bar, id, z, path) {
        out.listing = Some(state.visit(target));
    } else if let Some(dir) = arrow {
        out.listing = state.navigate(dir);
    }
}

fn breadcrumbs(
    ui: &mut Ui,
    host: &impl FileWindowHost,
    bar: &Toolbar,
    id: Id,
    z: f32,
    path: &Path,
) -> Option<PathBuf> {
    let mut trail = pathbar_segments(path);
    if let Some(root) = trail.first_mut() {
        if let Some(volume) = host
            .places()
            .iter()
            .filter(|g| g.drives)
            .flat_map(|g| &g.places)
            .find(|v| root.target.as_ref() == Some(&v.path))
        {
            root.label.clone_from(&volume.label);
        }
    }
    let font = FontId::proportional(13.0 * z);
    let mut x = bar.path.left() + 12.0 * z;
    let end = bar.star.left() - 8.0 * z;
    if end <= x {
        return None;
    }
    let mut clip = bar.path;
    clip.min.x += 8.0 * z;
    clip.max.x = end;
    let paint = ui.painter().with_clip_rect(clip);
    let text = ui.visuals().text_color();
    let crumbs = collapse_segments_by_width(
        &trail,
        end - x,
        |label| {
            paint
                .layout_no_wrap(label.into(), font.clone(), text)
                .size()
                .x
        },
        22.0 * z,
    );
    let mut visit = None;
    let count = crumbs.len();
    for (i, crumb) in crumbs.into_iter().enumerate() {
        let last = i + 1 == count;
        let ink = if last {
            ui.visuals().strong_text_color()
        } else {
            text
        };
        let mut job = egui::text::LayoutJob::simple_singleline(crumb.label, font.clone(), ink);
        job.wrap.max_rows = 1;
        job.wrap.max_width = (end - x).max(0.0);
        job.wrap.overflow_character = Some('…');
        let galley = paint.layout_job(job);
        let width = galley.size().x;
        let hit = Rect::from_min_max(
            pos2(x - 4.0 * z, clip.top()),
            pos2(x + width + 4.0 * z, clip.bottom()),
        );
        let response = ui.interact(hit, id.with(("segment", i)), Sense::click());
        if crumb.target.is_some() && response.hovered() {
            paint.rect_filled(
                hit.shrink2(vec2(0.0, 4.0 * z)),
                3.0,
                ui.visuals().widgets.hovered.weak_bg_fill,
            );
        }
        if response.clicked() {
            visit = crumb.target;
        }
        paint.galley(
            pos2(x, clip.center().y - galley.size().y * 0.5),
            galley,
            text,
        );
        x += width;
        if !last {
            paint.text(
                pos2(x + 11.0 * z, clip.center().y),
                Align2::CENTER_CENTER,
                "›",
                FontId::proportional(14.0 * z),
                ui.visuals().weak_text_color(),
            );
            x += 22.0 * z;
        }
    }
    visit
}

fn field(ui: &mut Ui, rect: Rect) -> Ui {
    let mut field = child(ui, rect, Layout::left_to_right(Align::Center));
    field.spacing_mut().interact_size.y = rect.height();
    field
}

pub(super) fn footer<H: FileWindowHost>(
    ui: &mut Ui,
    p: &Panes,
    state: &mut Browser<H>,
    host: &mut H,
    out: &mut FileWindowOutput,
) {
    let z = p.z;
    let bottom = p.list.bottom();
    let mid = bottom + 68.0 * z;
    let weak = ui.visuals().weak_text_color();
    let label_x = p.list.left() + 27.0 * z;
    let start = label_x + 64.0 * z;
    let end = p.list.right() - 28.0 * z;
    let width = (p.list.width() * 0.39).clamp(150.0 * z, 202.0 * z);
    let picker = Rect::from_center_size(pos2(end - width / 2.0, mid), vec2(width, 34.0 * z));
    let name = Rect::from_min_max(
        pos2(start, picker.top()),
        pos2((picker.left() - 10.0 * z).max(start), picker.bottom()),
    );
    ui.painter().text(
        pos2(p.bounds.left() + 32.0 * z, mid + 6.0 * z),
        Align2::LEFT_BOTTOM,
        crate::manager_window::zoom_text(z),
        FontId::proportional(11.0 * z),
        weak,
    );
    ui.painter().text(
        pos2(label_x, mid),
        Align2::LEFT_CENTER,
        "File name",
        FontId::proportional(12.0 * z),
        weak,
    );

    let mut edit = field(ui, name);
    let id = Id::unique("file_window_file_name");
    if state.focus_file_name {
        edit.memory_mut(|m| m.request_focus(id));
    }
    let response = edit.add(
        ValueField::singleline(&mut state.file_name).with(|e| e.id(id).desired_width(name.width())),
    );
    if response.has_focus() {
        state.focus_file_name = false;
    }
    let types = state.file_types();
    let selected = state.type_index();
    let choice = Dropdown::new("file_window_type")
        .width(width)
        .selected_text(types.get(selected).map_or("", |t| t.label.as_str()))
        .show_items(
            &mut field(ui, picker),
            0..types.len(),
            |i| types[*i].label.clone(),
            |i| *i == selected,
        );
    if let Some(request) = choice.and_then(|i| state.choose_type(i)) {
        out.activate(Some(Activation::Navigate(request)));
    }

    let options = Rect::from_min_size(p.preview.left_bottom(), vec2(p.preview.width(), 48.0 * z));
    host.options(ui, options, z);
    let strip = Rect::from_min_max(
        pos2(p.preview.left(), mid - 26.0 * z),
        pos2(p.preview.right(), mid + 26.0 * z),
    );
    match host.footer_actions(ui, strip, z) {
        Some(FooterAction::Cancel) => out.events.push(FileWindowEvent::Cancel),
        Some(FooterAction::Primary) => match state.target_with(host.save_extension()) {
            Err(error) => state.error = Some(error.to_string()),
            Ok(path) if state.is_save() => out.events.push(FileWindowEvent::Save(path)),
            Ok(path) => out.events.push(FileWindowEvent::Open(path)),
        },
        None => {}
    }
    let hint = if state.is_save() {
        Some("A name that is already in this folder asks before replacing it.")
    } else {
        host.footer_hint()
    };
    if let Some(message) = hint {
        ui.painter().text(
            pos2(
                if state.is_save() { start } else { label_x },
                mid + 27.0 * z,
            ),
            Align2::LEFT_CENTER,
            message,
            FontId::proportional(11.0 * z),
            weak,
        );
    }
}

pub(super) fn default_actions(
    ui: &mut Ui,
    strip: Rect,
    zoom: f32,
    primary: &str,
) -> Option<FooterAction> {
    let group = Rect::from_min_size(
        strip.right_bottom() - vec2(272.0, 46.0) * zoom,
        vec2(248.0, 34.0) * zoom,
    );
    let sk = SketchFrame {
        origin: strip.min,
        scale: zoom,
    };
    match sketch::footer_row(
        ui,
        &sk,
        group,
        8.0,
        &["Cancel", primary],
        &[ButtonKind::Normal, ButtonKind::Primary],
        &[true, true],
    ) {
        Some(0) => Some(FooterAction::Cancel),
        Some(1) => Some(FooterAction::Primary),
        _ => None,
    }
}
