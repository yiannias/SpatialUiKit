use super::{DialogHost, BUTTON, INSET};
use egui::{pos2, vec2, Align, Align2, Button, FontId, Layout, Rect, Sense, Ui};

/// Display text for one affected item, independent of the host's file model.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptRow {
    /// Primary item label.
    pub name: String,
    /// Optional second line, typically a path or status.
    pub detail: String,
    /// Optional time label aligned at the right.
    pub when: String,
}

/// Wording and affected items for a save, discard, or cancel decision.
#[derive(Clone, Debug)]
pub struct Prompt<'a> {
    /// Question shown above the affected items.
    pub lead: String,
    /// Explanation of consequences. Empty text takes no space.
    pub note: &'a str,
    /// Omit the list by passing an empty slice.
    pub rows: &'a [PromptRow],
    /// Optional irreversible action, separated from the other buttons.
    pub destructive: Option<&'a str>,
    /// Safe exit via Escape.
    pub cancel: &'a str,
    /// Suggested action via Enter.
    pub primary: &'a str,
}

/// A host translates these outcomes into its own actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptChoice {
    /// The separate action on the left was explicitly chosen.
    Destructive,
    /// Abandon the request.
    Cancel,
    /// Proceed with the emphasized action.
    Primary,
}

/// Draw a prompt and resolve its shortcuts only if no button answered.
pub fn prompt_on(host: &impl DialogHost, ui: &mut Ui, prompt: &Prompt<'_>) -> Option<PromptChoice> {
    prompt_body(host, ui, prompt).or_else(|| host.prompt_key(ui.ctx()))
}

/// Button answers only, for a native window that routes its own shortcuts.
pub fn prompt_body(
    host: &impl DialogHost,
    ui: &mut Ui,
    prompt: &Prompt<'_>,
) -> Option<PromptChoice> {
    ui.label(host.title(&prompt.lead));
    if !prompt.note.is_empty() {
        ui.label(host.note(prompt.note).color(ui.visuals().weak_text_color()));
    }
    if !prompt.rows.is_empty() {
        ui.add_space(12.0);
        items(host, ui, prompt.rows);
    }
    ui.add_space(INSET);
    ui.horizontal(|ui| {
        let discard = prompt
            .destructive
            .is_some_and(|label| ui.add(Button::new(label).min_size(BUTTON)).clicked());
        let action = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                let primary = ui.add(host.accent(ui, prompt.primary).min_size(BUTTON));
                primary.request_focus();
                let cancel = ui.add(Button::new(prompt.cancel).min_size(BUTTON));
                if cancel.clicked() {
                    Some(PromptChoice::Cancel)
                } else {
                    primary.clicked().then_some(PromptChoice::Primary)
                }
            })
            .inner;
        action.or_else(|| discard.then_some(PromptChoice::Destructive))
    })
    .inner
}

fn items(host: &impl DialogHost, ui: &mut Ui, rows: &[PromptRow]) {
    let scale = crate::theme::current_text_scale(ui);
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    let frame = egui::Frame::new()
        .corner_radius(12.0)
        .stroke(border)
        .fill(ui.visuals().extreme_bg_color);
    frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        host.scroll_style(ui);
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .max_height(220.0)
            .show(ui, |ui| {
                for (index, row) in rows.iter().enumerate() {
                    if index != 0 {
                        ui.painter()
                            .hline(ui.max_rect().x_range(), ui.cursor().top(), border);
                    }
                    let single = row.detail.is_empty();
                    let size = vec2(ui.available_width(), if single { 36.0 } else { 48.0 });
                    let (bounds, _) = ui.allocate_exact_size(size, Sense::hover());
                    let mid = bounds.center().y;
                    let icon =
                        Rect::from_center_size(pos2(bounds.left() + 24.0, mid), vec2(22.0, 22.0));
                    host.row_icon(ui, icon);
                    let x = bounds.left() + 46.0;
                    let secondary = |point, align, text: &str| {
                        ui.painter().text(
                            point,
                            align,
                            text,
                            FontId::proportional(scale * 12.0),
                            ui.visuals().weak_text_color(),
                        );
                    };
                    if !row.when.is_empty() {
                        secondary(
                            pos2(bounds.right() - 12.0, mid),
                            Align2::RIGHT_CENTER,
                            &row.when,
                        );
                    }
                    let (y, align) = if single {
                        (mid, Align2::LEFT_CENTER)
                    } else {
                        (bounds.top() + 7.0, Align2::LEFT_TOP)
                    };
                    ui.painter().text(
                        pos2(x, y),
                        align,
                        &row.name,
                        FontId::proportional(scale * 15.0),
                        ui.visuals().strong_text_color(),
                    );
                    if !single {
                        secondary(
                            pos2(x, bounds.bottom() - 7.0),
                            Align2::LEFT_BOTTOM,
                            &row.detail,
                        );
                    }
                }
            });
    });
}
