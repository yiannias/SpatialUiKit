//! Settings topic rows with caller supplied icons and topic grouping.
use crate::settings_nav::{draw_node, Metrics, NavNode, TreeCtx};

/// App-owned details that shape a Settings topic list.
pub struct TopicOptions {
    /// Heading above the user topics, or none when the list has no heading.
    pub heading: Option<&'static str>,
    /// Topic ids omitted from the heading group.
    pub no_heading_ids: &'static [&'static str],
    /// Topic ids that begin the group below the divider.
    pub divider_before_ids: &'static [&'static str],
    /// Paints the app-owned icon for a topic id in its supplied square.
    pub paint_icon: fn(&egui::Painter, egui::Rect, &str, egui::Color32),
    /// Supplies the special theme color for an app-owned topic id.
    pub special_color: fn(&egui::Ui, &str) -> Option<egui::Color32>,
}

/// Draws topic rows and their visible pages using the shared Settings tree.
pub fn draw_topics(
    ui: &mut egui::Ui,
    topics: &[NavNode],
    metrics: &Metrics,
    cx: &mut TreeCtx<'_, &'static str>,
    options: &TopicOptions,
) {
    let f = metrics.scale * crate::theme::current_text_scale(ui);
    let grouped = |id: &str| !options.no_heading_ids.contains(&id);
    ui.spacing_mut().item_spacing.y = 6.0 * f;
    if topics.first().is_some_and(|n| grouped(n.id)) {
        if let Some(heading) = options.heading {
            crate::theme::section_label(ui, heading);
        }
    }
    for (i, topic) in topics.iter().enumerate() {
        if i > 0 && options.divider_before_ids.contains(&topic.id) {
            ui.add_space(4.0 * f);
            let y = ui.cursor().min.y;
            ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(1.5, ui.visuals().weak_text_color()));
            ui.add_space(4.0 * f);
        }
        let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0 * f), egui::Sense::hover());
        let rect = crate::tree_branches::root_row_capsule(ui.max_rect(), row, f);
        let id = ui.scope_id().with(("settings_topic", topic.id));
        let response = ui.interact(rect, id, egui::Sense::click());
        if response.clicked() {
            if let Some(first) = topic.children.first() {
                *cx.chosen = Some(first.id);
                *cx.selected = Some(first.id);
            }
            cx.collapsed.remove(&topic.id);
        }
        let open = crate::settings_nav::tree_expanded(topic, cx);
        if response.has_focus() {
            let toggle = ui.input(|i| i.key_pressed(egui::Key::ArrowLeft) && open || i.key_pressed(egui::Key::ArrowRight) && !open);
            if toggle { if open { cx.collapsed.insert(topic.id); } else { cx.collapsed.remove(&topic.id); } }
        }
        let selected = topic.children.iter().any(|n| Some(n.id) == *cx.selected);
        if selected { ui.painter().rect_filled(rect, 6.0 * f, ui.visuals().widgets.hovered.weak_bg_fill); }
        else if response.hovered() || response.has_focus() { ui.painter().rect_filled(rect, 6.0 * f, ui.visuals().widgets.hovered.weak_bg_fill); }
        let ink = options.special_color(ui, topic.id).unwrap_or_else(|| ui.visuals().strong_text_color());
        let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 32.0 * f, rect.center().y), egui::Vec2::splat(18.0 * f));
        (options.paint_icon)(ui.painter(), icon_rect, topic.id, ink);
        ui.painter().text(egui::pos2(rect.left() + 48.0 * f, rect.center().y), egui::Align2::LEFT_CENTER, topic.label, egui::FontId::proportional(14.0 * f), ui.visuals().strong_text_color());
        if topic.has_changes { crate::settings::paint_changed_dot(ui, egui::pos2(rect.right() - 8.0 * f, rect.center().y)); }
        if open { for child in &topic.children { draw_node(ui, child, 1, Some(topic.id), metrics, cx); } }
    }
}

