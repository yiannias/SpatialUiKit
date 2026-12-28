//! Topic capsules adapted from SpatialDrawingBoard's settings_topics.rs.
//! The host supplies group names, colors, and icon artwork.
use super::SettingsWindowHost;
use crate::nav_tree::{
    draw_children, note_label_shortfall, tree_expanded, Metrics, NavNode, TreeCtx,
};

/// Sizes at 100%, from the signed-off picture.
const ROW_HEIGHT: f32 = 30.0;
const ROW_GAP: f32 = 6.0;
const ICON: f32 = 18.0;
const CHEVRON_X: f32 = 12.0;
const ICON_X: f32 = 32.0;
const LABEL_X: f32 = 48.0;
const LABEL_SIZE: f32 = 14.0;
const HEADING_SIZE: f32 = 12.0;

pub(super) fn draw_topics<A: Clone, C>(
    host: &impl SettingsWindowHost<A, C>,
    ui: &mut egui::Ui,
    topics: &[NavNode],
    m: &Metrics,
    cx: &mut TreeCtx<'_, &'static str>,
) {
    let f = m.scale * crate::theme::current_text_scale(ui);
    ui.spacing_mut().item_spacing.y = ROW_GAP * f;
    let mut previous = None;
    for topic in topics {
        let group = host.topic_group(topic.id);
        if group != previous {
            let muted = host.muted_color(ui);
            if let Some(name) = group {
                group_heading(ui, f, name, muted);
            } else {
                divider(ui, f, muted);
            }
            previous = group;
        }
        draw_topic(ui, topic, host, f, m, cx);
    }
}

/// The span the topic capsules take: the shared root capsule's own.
fn capsule_span(ui: &egui::Ui, row: egui::Rect, f: f32) -> egui::Rangef {
    crate::tree_branches::root_row_capsule(ui.max_rect(), row, f).x_range()
}

fn line_stroke(ui: &egui::Ui, width: f32, lift: f32) -> egui::Stroke {
    let color = ui.visuals().widgets.noninteractive.bg_stroke.color;
    egui::Stroke::new(width, color.gamma_multiply(lift))
}

/// A group label with a line to the list's edge.
fn group_heading(ui: &mut egui::Ui, f: f32, name: &str, muted: egui::Color32) {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 16.0 * f),
        egui::Sense::hover(),
    );
    let span = capsule_span(ui, row, f);
    let word = ui.painter().text(
        egui::pos2(span.min + 2.0 * f, row.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(HEADING_SIZE * f),
        muted,
    );
    ui.painter().hline(
        word.right() + 8.0 * f..=span.max,
        row.center().y.round() + 0.5,
        line_stroke(ui, 1.0, 1.5),
    );
}

/// The stronger line over the two settings topics.
fn divider(ui: &mut egui::Ui, f: f32, color: egui::Color32) {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 4.0 * f),
        egui::Sense::hover(),
    );

    ui.painter().hline(
        capsule_span(ui, row, f),
        row.center().y.round(),
        egui::Stroke::new(1.5, color),
    );
}

fn draw_topic<A: Clone, C>(
    ui: &mut egui::Ui,
    topic: &NavNode,
    host: &impl SettingsWindowHost<A, C>,
    f: f32,
    m: &Metrics,
    cx: &mut TreeCtx<'_, &'static str>,
) {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT * f),
        egui::Sense::hover(),
    );
    let span = capsule_span(ui, row, f);
    let cap = egui::Rect::from_x_y_ranges(span, row.y_range());
    crate::tooltips::mark_anchor(ui.ctx(), &format!("nav.{}", topic.id), row);

    let id = ui.scope_id().with(("settings_topic", topic.id));
    let split = cap.left() + (CHEVRON_X + 9.0) * f;
    let label_resp = ui.interact(cap.with_min_x(split), id, egui::Sense::click());
    let chevron_resp = ui.interact(
        cap.with_max_x(split),
        id.with("chevron"),
        egui::Sense::click(),
    );
    label_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, topic.label.to_owned())
    });
    if cx.focus_row == Some(topic.id) {
        label_resp.request_focus();
        cx.focus_row = None;
    }

    fn holds(node: &NavNode, selected: Option<&'static str>) -> bool {
        let Some(selected) = selected else {
            return false;
        };
        node.id == selected
            || node
                .children
                .iter()
                .any(|child| holds(child, Some(selected)))
    }
    let shown = holds(topic, *cx.selected);
    let open = tree_expanded(topic, cx);
    // A search holds a topic with hits open; its fold comes back afterward.
    let held = cx.searching && topic.count > 0;
    let mut toggle = chevron_resp.clicked();
    if label_resp.has_focus() || chevron_resp.has_focus() {
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        toggle |= (left && open) || (right && !open);
    }
    if label_resp.clicked() {
        if shown && open {
            toggle = true;
        } else {
            // A topic is not a page: picking it opens it on its first page,
            // or on its first page with a hit.
            let first = topic
                .children
                .iter()
                .find(|page| !held || page.count > 0)
                .or(topic.children.first());
            if let Some(page) = first {
                *cx.chosen = Some(page.id);
                *cx.selected = Some(page.id);
            }
            cx.collapsed.remove(topic.id);
        }
    }
    if toggle && !held {
        if open {
            cx.collapsed.insert(topic.id);
        } else {
            cx.collapsed.remove(topic.id);
        }
    }

    if ui.is_rect_visible(row) {
        paint_topic(
            ui,
            topic,
            cap,
            host,
            f,
            m,
            cx,
            TopicState {
                open,
                shown,
                hot: label_resp.hovered()
                    || label_resp.has_focus()
                    || chevron_resp.hovered()
                    || chevron_resp.has_focus(),
            },
        );
    }
    if open {
        let trunk = egui::pos2(cap.left() + CHEVRON_X * f, row.bottom());
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = crate::spacing::SPACE_1;
            // A picked page's gray ends where the topic's capsule does.
            ui.set_max_width(cap.right() - ui.max_rect().left());
            draw_children(ui, topic, 0, trunk, m, cx);
        });
    }
}

struct TopicState {
    open: bool,
    /// The window is on one of this topic's pages.
    shown: bool,
    hot: bool,
}

#[allow(clippy::too_many_arguments)]
fn paint_topic<A: Clone, C>(
    ui: &egui::Ui,
    topic: &NavNode,
    cap: egui::Rect,
    host: &impl SettingsWindowHost<A, C>,
    f: f32,
    m: &Metrics,
    cx: &TreeCtx<'_, &'static str>,
    state: TopicState,
) {
    let visuals = ui.visuals();
    let painter = ui.painter();
    let corner = (6.0 * f).round();
    if state.shown {
        // The same gray as a picked page's row.
        let gray = match crate::interface_tokens::theme_colors(ui) {
            Some(colors) => colors.chip_hover,
            None => visuals.widgets.hovered.weak_bg_fill,
        };
        painter.rect_filled(cap, corner, gray);
    } else if state.hot {
        painter.rect_filled(cap, corner, visuals.widgets.hovered.weak_bg_fill);
    }
    // The shared capsule line; its corner is 4 at a scale of 1.
    crate::tree_branches::paint_root_row_capsule(ui, cap, f * 1.5);

    let mid = cap.center().y;
    crate::nav_tree::fold_arrow(
        ui,
        egui::pos2(cap.left() + CHEVRON_X * f, mid),
        f,
        state.open,
    );
    let dimmed = cx.searching && topic.count == 0;
    let ink = if dimmed {
        visuals.weak_text_color()
    } else {
        visuals.strong_text_color()
    };
    let icon_center = egui::pos2(cap.left() + ICON_X * f, mid);
    let icon = egui::Rect::from_center_size(icon_center, egui::Vec2::splat(ICON * f));
    host.topic_icon(ui, topic.id, icon, ink, dimmed);

    let mut right = cap.right() - 6.0 * f;
    if topic.has_changes {
        crate::settings::paint_changed_dot(ui, egui::pos2(right - 2.0 * f, mid));
        right -= 10.0 * f;
    }
    if cx.searching && topic.count > 0 {
        let count = painter.layout_no_wrap(
            topic.count.to_string(),
            m.font.clone(),
            visuals.strong_text_color(),
        );
        let badge = egui::Rect::from_center_size(
            egui::pos2(right - count.size().x / 2.0 - 4.0, mid),
            count.size() + egui::vec2(8.0, 3.0),
        );
        painter.rect_filled(badge, 4.0, visuals.selection.bg_fill.gamma_multiply(0.18));
        painter.rect_stroke(
            badge,
            4.0,
            egui::Stroke::new(1.0, visuals.selection.bg_fill),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            badge.center() - count.size() / 2.0,
            count,
            visuals.strong_text_color(),
        );
        right = badge.left() - 4.0 * f;
    }

    let left = cap.left() + LABEL_X * f;
    let font = egui::FontId::proportional(LABEL_SIZE * f);
    let mut job = if cx.searching && topic.title_match.is_some() {
        crate::search::marked_job(
            topic.label,
            cx.search_query.unwrap_or_default(),
            None,
            font.clone(),
            ink,
            visuals.selection.bg_fill,
        )
    } else {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            topic.label,
            0.0,
            egui::TextFormat::simple(font.clone(), ink),
        );
        job
    };
    let room = (right - left).max(20.0);
    job.wrap = egui::text::TextWrapping {
        max_width: room,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = painter.layout_job(job);
    if galley.elided && cx.report_shortfall {
        let natural = painter
            .layout_no_wrap(topic.label.to_owned(), font, ink)
            .size()
            .x;
        note_label_shortfall(ui.ctx(), natural - room + 1.0);
    }
    painter.galley(egui::pos2(left, mid - galley.size().y / 2.0), galley, ink);
}
