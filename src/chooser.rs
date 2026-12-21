//! Type-ahead chooser: a [`Dropdown`] whose open list has a search field, a
//! virtualized list of items and an optional "New Category..." row.

use std::fmt::Debug;
use std::hash::{Hash, Hasher};

use egui::{Align2, CornerRadius, Key, Modifiers, Response, Stroke, StrokeKind, Ui, Vec2};

use crate::dropdown::{Dropdown, DropdownBody, DropdownStyle};
use crate::virtual_list;

/// One row of a [`Chooser`]. Headings are not selectable.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChooserItem {
    pub text: String,
    pub detail: Option<String>,
    pub indent: f32,
    pub heading: bool,
}

impl ChooserItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: None,
            indent: 0.0,
            heading: false,
        }
    }
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn indent(mut self, points: f32) -> Self {
        self.indent = points;
        self
    }
    pub fn heading(mut self, heading: bool) -> Self {
        self.heading = heading;
        self
    }
}

/// Rows the open list shows before it scrolls.
const MAX_VISIBLE_ROWS: usize = 10;

/// Indices (into the original slice) of the items that match `query`, in
/// order. An empty query keeps everything. Matching is case-insensitive
/// substring on `text`. A heading is kept only when an item under it (up to
/// the next heading) matches; its own text does not count.
pub fn filter_items(items: &[ChooserItem], query: &str) -> Vec<usize> {
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    let needle = query.to_lowercase();
    let matches = |item: &ChooserItem| {
        !item.heading && item.text.to_lowercase().contains(&needle)
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < items.len() {
        if items[i].heading {
            let mut end = i + 1;
            while end < items.len() && !items[end].heading {
                end += 1;
            }
            let children: Vec<usize> = (i + 1..end).filter(|&k| matches(&items[k])).collect();
            if !children.is_empty() {
                out.push(i);
                out.extend(children);
            }
            i = end;
        } else {
            if matches(&items[i]) {
                out.push(i);
            }
            i += 1;
        }
    }
    out
}

/// The next highlighted row after `current`, moving `step` places through
/// `selectable` (wrapping at both ends). With no current row, `step` > 0
/// gives the first and `step` < 0 the last.
pub fn step_highlight(selectable: &[usize], current: Option<usize>, step: isize) -> Option<usize> {
    if selectable.is_empty() {
        return None;
    }
    let n = selectable.len() as isize;
    let pos = current.and_then(|c| selectable.iter().position(|&s| s == c));
    let next = match pos {
        None if step < 0 => n - 1,
        None => 0,
        Some(p) => (p as isize + step).rem_euclid(n),
    };
    Some(selectable[next as usize])
}

/// Remembered while the list is open: the search text, the highlighted item
/// (an index into the original slice) and whether the body has drawn yet.
#[derive(Clone, Default)]
struct ChooserState {
    query: String,
    highlight: Option<usize>,
    started: bool,
}

pub struct Chooser<'a> {
    id_salt: u64,
    selected_text: String,
    items: &'a [ChooserItem],
    selected: Option<usize>,
    search_hint: String,
    new_item_label: Option<String>,
    width: Option<f32>,
    changed_frame: bool,
}

pub struct ChooserResponse {
    pub response: Response,
    pub chosen: Option<usize>,
    pub new_requested: Option<String>,
    pub open: bool,
}

impl<'a> Chooser<'a> {
    pub fn new(id_salt: impl Hash + Debug) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id_salt.hash(&mut h);
        Self {
            id_salt: h.finish(),
            selected_text: String::new(),
            items: &[],
            selected: None,
            search_hint: "Search".to_owned(),
            new_item_label: None,
            width: None,
            changed_frame: false,
        }
    }
    pub fn selected_text(mut self, s: impl Into<String>) -> Self {
        self.selected_text = s.into();
        self
    }
    pub fn items(mut self, items: &'a [ChooserItem]) -> Self {
        self.items = items;
        self
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    pub fn search_hint(mut self, hint: impl Into<String>) -> Self {
        self.search_hint = hint.into();
        self
    }
    pub fn new_item_label(mut self, label: Option<impl Into<String>>) -> Self {
        self.new_item_label = label.map(Into::into);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn changed_frame(mut self, on: bool) -> Self {
        self.changed_frame = on;
        self
    }

    pub fn show(self, ui: &mut Ui) -> ChooserResponse {
        let key = ui.make_persistent_id(("sdb_chooser", self.id_salt));
        let open_before = ui.data(|d| d.get_temp::<ChooserState>(key)).is_some();

        // Box height, from the row count only (no filtering while closed).
        let font = crate::spacing::row_text_font(ui);
        let row_h = ui.spacing().interact_size.y.max(font.size + 8.0);
        let search_h = row_h + 6.0;
        let rows = if open_before {
            let q = ui
                .data(|d| d.get_temp::<ChooserState>(key))
                .map(|s| s.query)
                .unwrap_or_default();
            filter_items(self.items, &q).len()
        } else {
            self.items.len()
        };
        let new_h = if self.new_item_label.is_some() { row_h + 1.0 } else { 0.0 };
        let body_h = search_h + 4.0 + rows.min(MAX_VISIBLE_ROWS) as f32 * row_h + new_h;

        let mut chosen: Option<usize> = None;
        let mut new_requested: Option<String> = None;

        let items = self.items;
        let hint = self.search_hint;
        let new_label = self.new_item_label;
        let selected = self.selected;
        let salt = self.id_salt;

        let mut dd = Dropdown::new(("sdb_chooser_box", salt))
            .selected_text(self.selected_text)
            .custom_body(body_h, |ui: &mut Ui, body: &mut DropdownBody| {
                let style = DropdownStyle::for_ui(ui);
                let text_scale = crate::theme::current_text_scale(ui);
                let pad = 8.0 * text_scale;
                let weak = ui.visuals().weak_text_color();

                let mut st: ChooserState = ui.data(|d| d.get_temp(key)).unwrap_or_default();
                let fresh = !st.started;
                st.started = true;
                // The box is sized from the row heights alone, so no gaps
                // may be added between them.
                ui.spacing_mut().item_spacing.y = 0.0;

                // Search field.
                let mut q = st.query.clone();
                let sr = crate::search::render_field(
                    ui,
                    &mut q,
                    crate::search::SearchFieldOptions {
                        hint: &hint,
                        height: search_h,
                        count: crate::search::SearchCount::Hidden,
                    },
                );
                if fresh {
                    sr.text.request_focus();
                }
                let query_changed = q != st.query;
                st.query = q;

                let filtered = filter_items(items, &st.query);
                let selectable: Vec<usize> =
                    filtered.iter().copied().filter(|&i| !items[i].heading).collect();
                let highlight_ok = st.highlight.is_some_and(|h| selectable.contains(&h));
                if fresh || query_changed || !highlight_ok {
                    st.highlight = selectable.first().copied();
                }

                ui.add_space(4.0);

                // Keys: Up/Down move, Enter picks (or makes a new one when nothing matches).
                let down = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
                let up = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
                let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                if down || up {
                    st.highlight =
                        step_highlight(&selectable, st.highlight, if down { 1 } else { -1 });
                }
                if enter {
                    match st.highlight {
                        Some(i) => {
                            chosen = Some(i);
                            body.close();
                        }
                        None if new_label.is_some() => {
                            new_requested = Some(st.query.clone());
                            body.close();
                        }
                        None => {}
                    }
                }

                // The list, virtualized.
                let scroll_to = st
                    .highlight
                    .and_then(|h| filtered.iter().position(|&f| f == h));
                let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                let mut hover_pick: Option<usize> = None;
                let mut clicked: Option<usize> = None;
                let highlight = st.highlight;
                virtual_list::show(
                    ui,
                    ("sdb_chooser_list", salt),
                    filtered.len(),
                    // Only as tall as its rows: the scroll area otherwise
                    // takes all the room left and pushes the New row out.
                    Some(filtered.len().min(MAX_VISIBLE_ROWS) as f32 * row_h),
                    scroll_to,
                    |ui: &mut Ui, r: usize| {
                        let i = filtered[r];
                        let item = &items[i];
                        let sense = if item.heading {
                            egui::Sense::hover()
                        } else {
                            egui::Sense::click()
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), sense);
                        let painter = ui.painter();
                        if item.heading {
                            painter.text(
                                egui::pos2(rect.left() + pad, rect.center().y),
                                Align2::LEFT_CENTER,
                                &item.text,
                                font.clone(),
                                weak,
                            );
                            return;
                        }
                        if highlight == Some(i) {
                            painter.rect_filled(rect, 0.0, style.selected_fill);
                        } else if resp.hovered() {
                            painter.rect_filled(rect, 0.0, style.hover_fill);
                        }
                        if resp.hovered() && moved {
                            hover_pick = Some(i);
                        }
                        if resp.clicked() {
                            clicked = Some(i);
                        }
                        // The current value is drawn in the strong text colour.
                        let ink = if selected == Some(i) {
                            ui.visuals().strong_text_color()
                        } else {
                            style.text
                        };
                        painter.text(
                            egui::pos2(rect.left() + pad + item.indent, rect.center().y),
                            Align2::LEFT_CENTER,
                            &item.text,
                            font.clone(),
                            ink,
                        );
                        if let Some(detail) = &item.detail {
                            painter.text(
                                egui::pos2(rect.right() - pad, rect.center().y),
                                Align2::RIGHT_CENTER,
                                detail,
                                font.clone(),
                                weak,
                            );
                        }
                    },
                );
                if let Some(i) = hover_pick {
                    st.highlight = Some(i);
                }
                if let Some(i) = clicked {
                    chosen = Some(i);
                    body.close();
                }

                // "New Category..." row, after a thin line.
                if let Some(label) = &new_label {
                    let (line, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().hline(
                        line.x_range(),
                        line.center().y,
                        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    );
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), row_h),
                        egui::Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, style.hover_fill);
                    }
                    let mut job = egui::text::LayoutJob::default();
                    let main = egui::text::TextFormat::simple(font.clone(), style.text);
                    let faint = egui::text::TextFormat::simple(font.clone(), weak);
                    if st.query.is_empty() {
                        job.append(label, 0.0, main);
                        job.append("  (type a path to make one)", 0.0, faint);
                    } else {
                        let stem = label.trim_end_matches("...").trim_end_matches('\u{2026}');
                        job.append(&format!("{stem}: "), 0.0, main);
                        job.append(&st.query, 0.0, faint);
                    }
                    let galley = ui.painter().layout_job(job);
                    let pos = egui::pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0);
                    ui.painter().galley(pos, galley, style.text);
                    if resp.clicked() {
                        new_requested = Some(st.query.clone());
                        body.close();
                    }
                }

                ui.data_mut(|d| d.insert_temp(key, st));
            });
        if let Some(w) = self.width {
            dd = dd.width(w);
        }
        let out = dd.show(ui);
        let open = out.popup_rect.is_some() && chosen.is_none() && new_requested.is_none();
        if !open {
            // Closed: forget the search text and highlight, so the next open starts fresh.
            ui.data_mut(|d| d.remove::<ChooserState>(key));
        }
        if self.changed_frame {
            let scale = crate::theme::current_text_scale(ui);
            let radius = (f32::from(DropdownStyle::for_ui(ui).corner_radius) * scale).round() as u8;
            ui.painter().rect_stroke(
                out.response.rect,
                CornerRadius::same(radius),
                Stroke::new(1.0, ui.visuals().selection.stroke.color),
                StrokeKind::Inside,
            );
        }
        ChooserResponse {
            response: out.response,
            chosen,
            new_requested,
            open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, Pos2, PointerButton, RawInput, Rect, Vec2};
    use std::cell::Cell;

    fn item(t: &str) -> ChooserItem {
        ChooserItem::new(t)
    }

    fn sample_items(n: usize) -> Vec<ChooserItem> {
        (0..n)
            .map(|i| ChooserItem::new(format!("item {i}")).detail("path"))
            .collect()
    }

    #[test]
    fn filter_empty_query_returns_everything() {
        let items = vec![
            item("Work").heading(true),
            item("a/one"),
            item("Home").heading(true),
        ];
        assert_eq!(filter_items(&items, ""), vec![0, 1, 2]);
    }

    #[test]
    fn filter_is_case_insensitive_substring() {
        let items = vec![item("Alpha"), item("beta"), item("GAMMA")];
        assert_eq!(filter_items(&items, "ALP"), vec![0]);
        assert_eq!(filter_items(&items, "mm"), vec![2]);
        assert_eq!(filter_items(&items, "zzz"), Vec::<usize>::new());
    }

    #[test]
    fn filter_keeps_a_heading_only_with_a_matching_child() {
        let items = vec![
            item("Work").heading(true),
            item("a/one"),
            item("Home").heading(true),
            item("b/two"),
        ];
        assert_eq!(filter_items(&items, "one"), vec![0, 1]);
        assert_eq!(filter_items(&items, "two"), vec![2, 3]);
        // The heading's own text does not count as a match for its children.
        assert_eq!(filter_items(&items, "work"), Vec::<usize>::new());
    }

    #[test]
    fn highlight_steps_over_selectable_rows_and_wraps() {
        let sel = [1, 3, 5];
        assert_eq!(step_highlight(&sel, Some(5), 1), Some(1));
        assert_eq!(step_highlight(&sel, Some(1), -1), Some(5));
        assert_eq!(step_highlight(&sel, Some(1), 1), Some(3));
        assert_eq!(step_highlight(&sel, None, 1), Some(1));
        assert_eq!(step_highlight(&sel, None, -1), Some(5));
        assert_eq!(step_highlight(&[], None, 1), None);
    }

    struct Harness {
        ctx: egui::Context,
        frame: u32,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(1.0);
            Self { ctx, frame: 0 }
        }
        fn frame(&mut self, events: Vec<egui::Event>, ui_fn: &mut dyn FnMut(&mut Ui)) -> egui::FullOutput {
            self.frame += 1;
            crate::layout_output(self.ctx.run_ui(
                RawInput {
                    time: Some(self.frame as f64 / 60.0),
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    ..Default::default()
                },
                ui_fn,
            ))
        }
        fn settle(&mut self, n: u32, ui_fn: &mut dyn FnMut(&mut Ui)) {
            for _ in 0..n {
                self.frame(Vec::new(), ui_fn);
            }
        }
        fn click(&mut self, pos: Pos2, ui_fn: &mut dyn FnMut(&mut Ui)) {
            self.frame(vec![egui::Event::PointerMoved(pos)], ui_fn);
            for pressed in [true, false] {
                self.frame(
                    vec![egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                    ui_fn,
                );
            }
            self.settle(2, ui_fn);
        }
    }

    #[test]
    fn the_new_row_of_a_short_list_is_inside_the_box_and_clickable() {
        let items = sample_items(1);
        let mut h = Harness::new();
        let asked = std::cell::RefCell::new(None);
        let open_at = Cell::new(Pos2::ZERO);
        let mut ui_fn = |ui: &mut Ui| {
            let r = Chooser::new("short")
                .items(&items).width(300.0)
                .selected_text("item 0")
                .new_item_label(Some("New Category..."))
                .show(ui);
            open_at.set(r.response.rect.center());
            if r.new_requested.is_some() {
                *asked.borrow_mut() = r.new_requested;
            }
        };
        h.settle(1, &mut ui_fn);
        let at = open_at.get();
        h.click(at, &mut ui_fn);
        h.frame(vec![egui::Event::Text("zzz".into())], &mut ui_fn);
        h.settle(3, &mut ui_fn);
        let out = h.frame(Vec::new(), &mut ui_fn);
        let row = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("New Category") => {
                    Some((t.visual_bounding_rect(), c.clip_rect))
                }
                _ => None,
            })
            .expect("the New row is painted");
        assert!(row.1.y_range().contains(row.0.center().y), "clipped away: {row:?}");
        h.click(row.0.center(), &mut ui_fn);
        assert_eq!(asked.borrow().as_deref(), Some("zzz"));
    }

    #[test]
    fn closed_chooser_with_500_items_paints_little_and_reports_nothing() {
        let items = sample_items(500);
        let mut h = Harness::new();
        let seen = Cell::new(None);
        let out = h.frame(Vec::new(), &mut |ui: &mut Ui| {
            let r = Chooser::new("big")
                .items(&items)
                .selected_text("item 0")
                .new_item_label(Some("New Category..."))
                .show(ui);
            seen.set(Some((r.chosen, r.new_requested.clone(), r.open)));
        });
        assert!(out.shapes.len() < 40, "closed chooser painted {} shapes", out.shapes.len());
        assert_eq!(seen.take(), Some((None, None, false)));
    }

    #[test]
    fn five_hundred_closed_choosers_in_one_ui_do_not_panic() {
        let items = sample_items(3);
        let mut h = Harness::new();
        h.frame(Vec::new(), &mut |ui: &mut Ui| {
            for i in 0..500 {
                Chooser::new(("row", i))
                    .items(&items)
                    .selected_text("x")
                    .show(ui);
            }
        });
    }

    #[test]
    fn clicking_the_closed_control_opens_the_chooser() {
        let items = sample_items(4);
        let mut h = Harness::new();
        let rect = Cell::new(None);
        let open = Cell::new(false);
        let mut frame = |ui: &mut Ui| {
            let r = Chooser::new("clicky")
                .items(&items)
                .selected_text("item 0")
                .show(ui);
            rect.set(Some(r.response.rect));
            open.set(r.open);
        };
        h.settle(1, &mut frame);
        assert!(!open.get());
        let center = rect.get().expect("control drawn").center();
        h.click(center, &mut frame);
        assert!(open.get());
    }
}
