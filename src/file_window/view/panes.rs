use super::*;
use crate::file_window::{format_size, SortKey};
use crate::{menu_rows, tooltips::ResponseTooltipExt, tree_branches};

fn menu(
    response: &egui::Response,
    path: &Path,
    starred: bool,
    place: bool,
    out: &mut FileWindowOutput,
) {
    let popup = egui::Popup::context_menu(response)
        .frame(menu_rows::menu_frame(&response.ctx))
        .style(menu_rows::menu_card_style)
        .show(|ui| {
            use FileWindowEvent::*;
            let mut action = |label, event: fn(PathBuf) -> FileWindowEvent| {
                if menu_rows::menu_row(ui, None, label, "").clicked() {
                    out.events.push(event(path.to_owned()));
                    ui.close();
                }
            };
            action(if starred { "Unstar" } else { "Star" }, ToggleStar);
            if !place {
                action("Open containing folder", Reveal);
                action("Rename", Rename);
                action("Delete", Delete);
            }
        });
    if let Some(popup) = popup {
        crate::layers::keep_above(&response.ctx, response.layer_id, popup.response.layer_id);
    }
}

fn glyph(
    ui: &Ui,
    host: &impl FileWindowHost,
    center: egui::Pos2,
    side: f32,
    key: &str,
    color: Color32,
) {
    host.icon(
        ui,
        Rect::from_center_size(center, egui::Vec2::splat(side)),
        key,
        color,
    );
}

fn label(ui: &Ui, response: &egui::Response, name: &str, font: f32, room: f32) -> String {
    let shown = shorten(ui, name, font, room);
    if shown != name {
        response.clone().hover_hint(name.to_owned());
    }
    shown
}

pub(super) fn places<H: FileWindowHost>(
    ui: &mut Ui,
    p: &Panes,
    state: &mut Browser<H>,
    host: &H,
    out: &mut FileWindowOutput,
) {
    let z = p.z;
    let mut pane = child(ui, p.places, Layout::top_down(Align::Min));
    host.scroll_style(&mut pane, z);
    let mut target = None;
    egui::ScrollArea::vertical()
        .id_salt("file_window_places_scroll")
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            let width = p.places.width();
            ui.set_width(width);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(6.0 * z);
            let border = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
            let dim = ui.visuals().weak_text_color();
            for (index, group) in host.places().iter().enumerate() {
                let id = Id::unique(("file_window_places_group", index));
                let key = id.with("open");
                let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(true);
                let (band, _) = ui.allocate_exact_size(vec2(width, 27.0 * z), Sense::hover());
                let header = band.shrink2(vec2(10.0 * z, 0.0));
                let toggle = ui.interact(header, id, Sense::click());
                if toggle.clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(key, open));
                }
                ui.painter()
                    .rect_stroke(header, 6.0, border, egui::StrokeKind::Inside);
                if toggle.hovered() || toggle.has_focus() {
                    ui.painter().rect_filled(
                        header.shrink(1.0),
                        5.0,
                        ui.visuals().widgets.hovered.weak_bg_fill,
                    );
                }
                glyph(
                    ui,
                    host,
                    header.left_center() + vec2(10.0 * z, 0.0),
                    12.5 * z,
                    if open {
                        "chevron.down"
                    } else {
                        "chevron.right"
                    },
                    dim,
                );
                ui.painter().text(
                    header.left_center() + vec2(22.0 * z, 0.0),
                    Align2::LEFT_CENTER,
                    &group.title,
                    FontId::proportional(13.0 * z),
                    ui.visuals().text_color(),
                );
                if !open {
                    continue;
                }
                ui.add_space(4.0 * z);
                let trunk = header.left() + 9.0 * z;
                let x = header.left() + 55.0 * z;
                let radius = (11.2 * z).min(5.0);
                let mut last = None;
                for (n, item) in group.places.iter().enumerate() {
                    let (row, _) = ui.allocate_exact_size(vec2(width, 28.0 * z), Sense::hover());
                    let response = ui.interact(row, id.with(("place", n)), Sense::click());
                    menu(&response, &item.path, item.starred, true, out);
                    let current = item.is_folder && state.history().current() == item.path;
                    if response.clicked() {
                        target = Some(item);
                    }
                    if response.hovered() || response.has_focus() {
                        ui.painter().rect_filled(
                            row.shrink2(vec2(10.0, 2.0) * z),
                            4.0,
                            ui.visuals().widgets.hovered.weak_bg_fill,
                        );
                    }
                    let y = row.center().y;
                    let icon = if item.starred {
                        "star"
                    } else if group.drives {
                        "drive"
                    } else if item.is_folder {
                        "folder"
                    } else {
                        "file.doc"
                    };
                    glyph(
                        ui,
                        host,
                        pos2(x - 12.0 * z, y),
                        15.0 * z,
                        icon,
                        if item.starred {
                            host.sidebar_star_ink(ui)
                        } else {
                            dim
                        },
                    );
                    let text = label(ui, &response, &item.label, 13.0 * z, header.right() - x);
                    let color = if current {
                        host.accent(ui)
                    } else {
                        ui.visuals().text_color()
                    };
                    let painted = ui.painter().text(
                        pos2(x, y),
                        Align2::LEFT_CENTER,
                        text,
                        FontId::proportional(13.0 * z),
                        color,
                    );
                    if current {
                        ui.painter().hline(
                            painted.x_range(),
                            y + painted.height() * 0.48,
                            Stroke::new(1.0, color),
                        );
                    }
                    tree_branches::paint_elbow(
                        ui.painter(),
                        trunk,
                        y,
                        x - 24.0 * z,
                        radius,
                        border,
                    );
                    last = Some(y);
                }
                if let Some(y) = last {
                    ui.painter()
                        .vline(trunk, header.bottom()..=y - radius, border);
                }
            }
        });
    if let Some(item) = target {
        out.activate(state.activate_place(item.path.clone(), item.is_folder));
    }
}

struct Columns {
    name: f32,
    modified: f32,
    kind: f32,
    size: f32,
}
impl Columns {
    fn new(p: &Panes) -> Self {
        let x = p.list.left();
        let unit = (p.list.width() / 515.0).min(p.z);
        Self {
            name: x + 27.0 * p.z,
            modified: x + 219.0 * unit,
            kind: x + 373.0 * unit,
            size: p.list.right() - 8.0 * p.z,
        }
    }

    fn header<H: FileWindowHost>(
        &self,
        ui: &mut Ui,
        p: &Panes,
        state: &Browser<H>,
    ) -> Option<SortKey> {
        let z = p.z;
        let y = p.list.top() + 17.0 * z;
        let mut click = None;
        for (text, key, x) in [
            ("Name", SortKey::Name, self.name),
            ("Modified", SortKey::Modified, self.modified),
            ("Kind", SortKey::Kind, self.kind),
            ("Size", SortKey::Size, self.size),
        ] {
            let font = FontId::proportional(11.5 * z);
            let width = ui
                .painter()
                .layout_no_wrap(text.into(), font.clone(), ui.visuals().text_color())
                .size()
                .x;
            let left = if key == SortKey::Size { x - width } else { x };
            let hit = Rect::from_center_size(
                pos2(left + width * 0.5, y),
                vec2(width + 8.0 * z, 22.0 * z),
            );
            let r = ui.interact(hit, Id::unique(("file_window_sort", text)), Sense::click());
            if r.clicked() {
                click = Some(key);
            }
            let active = state.sort().key == key;
            let ink = if active || r.hovered() {
                ui.visuals().text_color()
            } else {
                ui.visuals().weak_text_color()
            };
            ui.painter()
                .text(pos2(left, y), Align2::LEFT_CENTER, text, font, ink);
            if active && state.sort() != Default::default() {
                let dir = if state.sort().descending {
                    crate::glyphs::Dir::Down
                } else {
                    crate::glyphs::Dir::Up
                };
                crate::glyphs::chevron(
                    ui.painter(),
                    Rect::from_center_size(
                        pos2(left + width + 6.0 * z, y),
                        egui::Vec2::splat(11.0 * z),
                    ),
                    dir,
                    ink,
                );
            }
        }
        click
    }
}

fn image(ui: &Ui, rect: Rect, texture: TextureId) {
    egui::Image::new((texture, rect.size())).paint_at(ui, rect);
}

fn tile<H: FileWindowHost>(
    ui: &Ui,
    host: &H,
    r: &egui::Response,
    row: &DirectoryEntry<H::Kind>,
    star: bool,
    z: f32,
) {
    let rect = r.rect;
    let pic = Rect::from_min_size(rect.min + vec2(8.0, 6.0) * z, vec2(104.0, 48.0) * z);
    let dim = ui.visuals().weak_text_color();
    if let Some(texture) = host.texture(&row.path) {
        image(ui, pic, texture);
    } else if row.is_dir {
        glyph(ui, host, pic.center(), 34.0 * z, "folder", dim);
    } else {
        ui.painter().text(
            pic.center(),
            Align2::CENTER_CENTER,
            host.tile_label(&row.kind),
            FontId::proportional(22.0 * z),
            dim,
        );
    }
    let caption = label(ui, r, &row.name, 12.0 * z, rect.width() - 12.0 * z);
    ui.painter().text(
        rect.center_bottom() - vec2(0.0, 16.0 * z),
        Align2::CENTER_CENTER,
        caption,
        FontId::proportional(12.0 * z),
        ui.visuals().text_color(),
    );
    if star {
        glyph(
            ui,
            host,
            rect.min + vec2(14.0, 14.0) * z,
            14.0 * z,
            "star",
            ui.visuals().strong_text_color(),
        );
    }
}

fn line<H: FileWindowHost>(
    ui: &Ui,
    host: &H,
    r: &egui::Response,
    row: &DirectoryEntry<H::Kind>,
    star: bool,
    c: &Columns,
    z: f32,
) {
    let y = r.rect.center().y;
    let dim = ui.visuals().weak_text_color();
    glyph(
        ui,
        host,
        pos2(c.name - 12.0 * z, y),
        15.0 * z,
        if row.is_dir { "folder" } else { "file.doc" },
        dim,
    );
    let text = label(ui, r, &row.name, 13.0 * z, c.modified - c.name - 10.0 * z);
    ui.painter().text(
        pos2(c.name, y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.0 * z),
        ui.visuals().text_color(),
    );
    if star {
        glyph(
            ui,
            host,
            pos2(c.modified - 26.0 * z, y),
            12.0 * z,
            "star",
            ui.visuals().strong_text_color(),
        );
    }
    let font = FontId::proportional(12.0 * z);
    if let Some(time) = row.modified {
        ui.painter().text(
            pos2(c.modified, y),
            Align2::LEFT_CENTER,
            host.modified(time),
            font.clone(),
            dim,
        );
    }
    let kind = if row.is_dir {
        "Folder"
    } else {
        host.kind_label(&row.kind)
    };
    ui.painter().text(
        pos2(c.kind, y),
        Align2::LEFT_CENTER,
        kind,
        font.clone(),
        dim,
    );
    if !row.is_dir {
        ui.painter().text(
            pos2(c.size, y),
            Align2::RIGHT_CENTER,
            format_size(row.size),
            font,
            dim,
        );
    }
}

pub(super) fn listing<H: FileWindowHost>(
    ui: &mut Ui,
    p: &Panes,
    state: &mut Browser<H>,
    host: &mut H,
    out: &mut FileWindowOutput,
) {
    let z = p.z;
    let tiles = host.allow_tiles() && state.thumbnails;
    let columns = Columns::new(p);
    let mut area = p.list.shrink(2.0 * z);
    let sort = if tiles {
        out.thumbnails = state.missing_thumbnails(|kind| host.reads_thumbnail(kind));
        area.min.y = p.list.top();
        None
    } else {
        area.min.y = p.list.top() + 31.0 * z;
        columns.header::<H>(ui, p, state)
    };
    let mut pane = child(ui, area, Layout::top_down(Align::Min));
    host.scroll_style(&mut pane, z);
    let mut pick = None;
    egui::ScrollArea::vertical()
        .id_salt("file_window_list_scroll")
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            host.leading_row(ui, state, z);
            let mut draw = |ui: &mut Ui| {
                let size = if tiles {
                    vec2(120.0, 86.0) * z
                } else {
                    vec2(area.width(), 30.0 * z)
                };
                for (index, row) in state.visible() {
                    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
                    let star = host
                        .places()
                        .iter()
                        .flat_map(|g| &g.places)
                        .any(|item| item.starred && item.path == row.path);
                    let fill = if state.selected() == Some(row.path.as_path()) {
                        Some(sketch::colors(ui).row_selected)
                    } else if r.hovered() {
                        Some(ui.visuals().widgets.hovered.weak_bg_fill)
                    } else {
                        None
                    };
                    if let Some(fill) = fill {
                        ui.painter()
                            .rect_filled(rect, if tiles { 4.0 } else { 3.0 }, fill);
                    }
                    if tiles {
                        tile(ui, host, &r, row, star, z);
                    } else {
                        line(ui, host, &r, row, star, &columns, z);
                    }
                    menu(&r, &row.path, star, false, out);
                    if r.clicked() {
                        pick = Some((
                            index,
                            r.double_clicked(),
                            host.reads_preview(&row.kind),
                            host.reads_thumbnail(&row.kind),
                        ));
                    }
                }
            };
            if tiles {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::splat(10.0 * z);
                    draw(ui);
                });
            } else {
                draw(ui);
            }
            ui.add_space(12.0 * z);
            let (hint, _) = ui.allocate_exact_size(vec2(area.width(), 16.0 * z), Sense::hover());
            ui.painter().text(
                hint.left_center() + vec2(10.0 * z, 0.0),
                Align2::LEFT_CENTER,
                "Times are local. Right-click a row for more actions.",
                FontId::proportional(11.0 * z),
                ui.visuals().weak_text_color(),
            );
        });
    if let Some((i, activate, metadata, thumbnail)) = pick {
        let requests = state.select(i, metadata, thumbnail);
        out.preview = requests.preview;
        out.thumbnails.extend(requests.thumbnail);
        if activate {
            out.activate(state.activate_row(i));
        }
    }
    if let Some(key) = sort {
        state.sort_by(key);
    }
}

pub(super) fn preview<H: FileWindowHost>(ui: &mut Ui, p: &Panes, state: &Browser<H>, host: &H) {
    let z = p.z;
    let area = p.preview;
    let dim = ui.visuals().weak_text_color();
    match host.preview(state) {
        Preview::Empty(hint) => {
            ui.painter().text(
                area.left_top() + vec2(0.0, 30.0 * z),
                Align2::LEFT_CENTER,
                hint,
                FontId::proportional(12.0 * z),
                dim,
            );
        }
        Preview::Custom(draw) => draw(ui, area, z),
        Preview::Document {
            title,
            details,
            image: picture,
        } => {
            let frame = Rect::from_min_size(
                area.min + vec2(0.0, 10.0 * z),
                vec2(area.width(), 174.0 * z),
            );
            outline(ui, frame, 4.0);
            if let Some(pic) = picture {
                let inner = frame.shrink(z);
                let dest = pic
                    .size
                    .filter(|s| s.x > 0.0 && s.y > 0.0 && s.is_finite())
                    .map_or(inner, |s| {
                        Rect::from_center_size(
                            inner.center(),
                            s * (inner.width() / s.x).min(inner.height() / s.y),
                        )
                    });
                image(ui, dest, pic.texture);
            } else {
                glyph(ui, host, frame.center(), 44.0 * z, "file.doc", dim);
            }
            let origin = frame.left_bottom() + vec2(30.0, 24.0) * z;
            let name = shorten(ui, title, 14.0 * z, area.width() - 46.0 * z);
            ui.painter().text(
                origin,
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(14.0 * z),
                ui.visuals().strong_text_color(),
            );
            for (i, line) in details.iter().enumerate() {
                ui.painter().text(
                    origin + vec2(0.0, (27.0 + i as f32 * 23.5) * z),
                    Align2::LEFT_CENTER,
                    *line,
                    FontId::proportional(12.0 * z),
                    if i == 0 {
                        ui.visuals().text_color()
                    } else {
                        dim
                    },
                );
            }
        }
    }
}
