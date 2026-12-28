//! Paper dimensions and picker labels in the order used by the print window.
use super::{bold_heading, PrintDialog, PrintHost};
use crate::manager_window as manager;

/// Physical sheet dimensions before the orientation choice is applied.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PaperSize {
    pub width_mm: f64,
    pub height_mm: f64,
    /// Display label for a named standard size (e.g. "ANSI D", "ISO A1"),
    /// `None` for a custom width/height with no standard name.
    pub name: Option<String>,
}

impl PaperSize {
    /// Common named sizes for the Layout paper-size picker and the Print
    /// dialog -- ANSI (inches, converted to mm here since `width_mm`/
    /// `height_mm` are always mm regardless of the document's own display
    /// units, matching how `LineWeight` stores a raw real-world mm value),
    /// ARCH, and ISO A/B-series. Landscape base dimensions, like the existing
    /// entries: the Orientation control flips them.
    pub fn standard_sizes() -> Vec<PaperSize> {
        const IN_TO_MM: f64 = 25.4;
        vec![
            PaperSize {
                width_mm: 11.0 * IN_TO_MM,
                height_mm: 8.5 * IN_TO_MM,
                name: Some("ANSI A (Letter)".to_string()),
            },
            PaperSize {
                width_mm: 17.0 * IN_TO_MM,
                height_mm: 11.0 * IN_TO_MM,
                name: Some("ANSI B".to_string()),
            },
            PaperSize {
                width_mm: 22.0 * IN_TO_MM,
                height_mm: 17.0 * IN_TO_MM,
                name: Some("ANSI C".to_string()),
            },
            PaperSize {
                width_mm: 34.0 * IN_TO_MM,
                height_mm: 22.0 * IN_TO_MM,
                name: Some("ANSI D".to_string()),
            },
            PaperSize {
                width_mm: 44.0 * IN_TO_MM,
                height_mm: 34.0 * IN_TO_MM,
                name: Some("ANSI E".to_string()),
            },
            PaperSize {
                width_mm: 12.0 * IN_TO_MM,
                height_mm: 9.0 * IN_TO_MM,
                name: Some("ARCH A".to_string()),
            },
            PaperSize {
                width_mm: 18.0 * IN_TO_MM,
                height_mm: 12.0 * IN_TO_MM,
                name: Some("ARCH B".to_string()),
            },
            PaperSize {
                width_mm: 24.0 * IN_TO_MM,
                height_mm: 18.0 * IN_TO_MM,
                name: Some("ARCH C".to_string()),
            },
            PaperSize {
                width_mm: 36.0 * IN_TO_MM,
                height_mm: 24.0 * IN_TO_MM,
                name: Some("ARCH D".to_string()),
            },
            PaperSize {
                width_mm: 48.0 * IN_TO_MM,
                height_mm: 36.0 * IN_TO_MM,
                name: Some("ARCH E".to_string()),
            },
            PaperSize {
                width_mm: 297.0,
                height_mm: 210.0,
                name: Some("ISO A4".to_string()),
            },
            // The ISO entries used to be one size out of step (A3 held A4's
            // dimensions, A0 held A1's and true A0 was missing). Corrected
            // while TASK-19.2 added A4, with a test pinning every size.
            PaperSize {
                width_mm: 420.0,
                height_mm: 297.0,
                name: Some("ISO A3".to_string()),
            },
            PaperSize {
                width_mm: 594.0,
                height_mm: 420.0,
                name: Some("ISO A2".to_string()),
            },
            PaperSize {
                width_mm: 841.0,
                height_mm: 594.0,
                name: Some("ISO A1".to_string()),
            },
            PaperSize {
                width_mm: 1189.0,
                height_mm: 841.0,
                name: Some("ISO A0".to_string()),
            },
            PaperSize {
                width_mm: 353.0,
                height_mm: 250.0,
                name: Some("ISO B4".to_string()),
            },
            PaperSize {
                width_mm: 500.0,
                height_mm: 353.0,
                name: Some("ISO B3".to_string()),
            },
            PaperSize {
                width_mm: 707.0,
                height_mm: 500.0,
                name: Some("ISO B2".to_string()),
            },
            PaperSize {
                width_mm: 1000.0,
                height_mm: 707.0,
                name: Some("ISO B1".to_string()),
            },
            PaperSize {
                width_mm: 1414.0,
                height_mm: 1000.0,
                name: Some("ISO B0".to_string()),
            },
        ]
    }
}

/// One selectable paper size: a standard entry from the document's list, or
/// a user-defined custom size loaded from settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSizeChoice {
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    /// True for the standard sizes the size editor lists with checkboxes;
    /// false for the user's own sizes.
    pub standard: bool,
}

impl PrintSizeChoice {
    /// Use the standard name when present and label unnamed sheets Custom.
    pub fn from_paper(paper: &PaperSize) -> Self {
        Self {
            name: paper.name.clone().unwrap_or_else(|| "Custom".to_string()),
            width_mm: paper.width_mm,
            height_mm: paper.height_mm,
            standard: paper.name.is_some(),
        }
    }

    pub(super) fn paper(&self) -> PaperSize {
        PaperSize {
            width_mm: self.width_mm,
            height_mm: self.height_mm,
            name: Some(self.name.clone()),
        }
    }
}

/// Standard sizes visible before the user configures the picker.
pub fn default_enabled_names() -> Vec<String> {
    [
        "ANSI A (Letter)",
        "ANSI B",
        "ARCH B",
        "ARCH C",
        "ARCH D",
        "ARCH E",
        "ISO A4",
        "ISO A3",
        "ISO A2",
        "ISO A1",
        "ISO A0",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect()
}

/// Show standard dimensions in the chosen orientation and leave custom names intact.
pub fn paper_size_label(size: &PrintSizeChoice, landscape: bool) -> String {
    if !size.standard {
        return size.name.clone();
    }
    let (width_mm, height_mm) = if landscape {
        (
            size.width_mm.max(size.height_mm),
            size.width_mm.min(size.height_mm),
        )
    } else {
        (
            size.width_mm.min(size.height_mm),
            size.width_mm.max(size.height_mm),
        )
    };
    let (width, height, unit) = if size.name.starts_with("ANSI") || size.name.starts_with("ARCH") {
        (width_mm / 25.4, height_mm / 25.4, "in")
    } else {
        (width_mm, height_mm, "mm")
    };
    format!(
        "{} \u{b7} {} × {} {}",
        size.name,
        format_paper_dimension(width),
        format_paper_dimension(height),
        unit
    )
}

/// Paper labels show whole numbers without a decimal but must keep a real
/// half-inch (ANSI A is 8.5 in) instead of rounding it away like `{:.0}` did.
fn format_paper_dimension(value: f64) -> String {
    if (value - value.round()).abs() < 1e-8 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// The family a standard size belongs to, for the Paper Sizes groups:
/// `ANSI`, `ARCH`, `ISO A`, `ISO B`, ...
pub fn size_group(name: &str) -> String {
    match name.strip_prefix("ISO ") {
        Some(rest) => format!("ISO {}", rest.chars().next().unwrap_or(' ')),
        None => name
            .split_whitespace()
            .next()
            .unwrap_or("Other")
            .to_string(),
    }
}

impl PrintDialog {
    /// Apply the custom size draft after the host parses both dimensions into millimeters.
    /// Keep the draft for correction if the dimensions or name are invalid.
    pub fn save_custom_size(&mut self, width: Option<f64>, height: Option<f64>) {
        let name = self.custom_name.trim().to_string();
        if name.is_empty() {
            self.notice = Some("A custom size needs a name.".into());
            return;
        }
        let Some((width_mm, height_mm)) = width
            .zip(height)
            .filter(|&(w, h)| w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0)
        else {
            self.notice = Some("A custom size needs a positive width and height.".into());
            return;
        };
        if self.sizes.iter().enumerate().any(|(i, size)| {
            Some(i) != self.editing_custom_index && size.name.eq_ignore_ascii_case(&name)
        }) {
            self.notice = Some(format!("'{name}' already exists."));
            return;
        }
        let size = PrintSizeChoice {
            name,
            width_mm,
            height_mm,
            standard: false,
        };
        if let Some(index) = self.editing_custom_index.take() {
            let Some(old) = self.sizes.get_mut(index).filter(|s| !s.standard) else {
                return;
            };
            if self.enabled_custom.contains(&old.name) {
                self.enabled_custom.retain(|n| n != &old.name);
                self.enabled_custom.push(size.name.clone());
            }
            *old = size;
        } else {
            self.enabled_custom.push(size.name.clone());
            self.sizes.push(size);
        }
        self.custom_name.clear();
        self.custom_width_mm.clear();
        self.custom_height_mm.clear();
        self.notice = None;
    }
}

/// Match the host footer's primary fill and its contrast against the panel.
fn done_colors(ui: &egui::Ui) -> (egui::Color32, egui::Color32) {
    let theme = crate::interface_tokens::theme_colors(ui);
    let fill = theme.map_or(ui.visuals().selection.bg_fill, |c| c.primary);
    let surface = ui.visuals().panel_fill.to_opaque();
    let opacity = if ui.is_enabled() {
        1.0
    } else {
        ui.visuals().disabled_alpha()
    };
    let seen =
        |c: egui::Color32| surface.lerp_to_gamma(c.to_opaque(), opacity * f32::from(c.a()) / 255.);
    let shown = seen(fill);
    let reads = |ink| crate::os_style::contrast_ratio(seen(ink), shown);
    let black = shown.gamma_multiply(0.).to_opaque();
    let white = crate::interface_tokens::InterfaceColors::DARK
        .text_strong
        .to_opaque();
    let preferred = theme.map_or(black, |c| c.text_strong.to_opaque());
    let floor = if ui.is_enabled() { 4.5 } else { 3.0 };
    let ink = if reads(preferred) >= floor {
        preferred
    } else {
        [preferred, black, white]
            .into_iter()
            .max_by(|a, b| reads(*a).total_cmp(&reads(*b)))
            .unwrap_or(white)
    };
    (fill, ink)
}

/// Stable settings key for the paper editor's independent zoom.
pub const PAPER_SIZES_ZOOM_KEY: &str = "paper_sizes";

/// Show a floating editor. The caller keeps the returned zoom when it changes.
pub fn render_paper_sizes_window(
    ctx: &egui::Context,
    dialog: &mut PrintDialog,
    persisted_scale: f32,
    host: &dyn PrintHost,
) -> Option<f32> {
    floating_editor(ctx, dialog, persisted_scale, host, false)
}

fn editor_bounds_id(ui: &egui::Ui, native: bool) -> egui::Id {
    egui::Id::unique(("paper_sizes_editor_bounds", ui.ctx().viewport_id(), native))
}

pub(super) fn pointer_over_editor(ui: &egui::Ui) -> bool {
    // Only an embedded editor in this viewport can cover Print.
    let id = editor_bounds_id(ui, false);
    let previous = ui.data(|d| d.get_temp::<egui::Rect>(id));
    ui.input(|i| {
        i.pointer
            .hover_pos()
            .zip(previous)
            .is_some_and(|(p, r)| r.contains(p))
    })
}

pub(super) fn floating_editor(
    ctx: &egui::Context,
    dialog: &mut PrintDialog,
    persisted_scale: f32,
    host: &dyn PrintHost,
    keyboard_taken: bool,
) -> Option<f32> {
    let mut changed = None;
    egui::Window::new("Paper Sizes")
        .order(crate::layers::Layer::Floating.order())
        .title_bar(false)
        .default_pos([20.0, 20.0])
        .fixed_size([720.0, 766.0])
        .show(ctx, |ui| {
            changed = editor_contents(ui, dialog, persisted_scale, host, false, keyboard_taken);
        });
    changed
}

/// Draw inside a host window. A native title bar replaces the 40 point heading.
/// Closing either way clears the dialog's editing flag.
pub fn paper_sizes_contents(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    persisted_scale: f32,
    host: &dyn PrintHost,
    native: bool,
) -> Option<f32> {
    editor_contents(ui, dialog, persisted_scale, host, native, false)
}

fn editor_contents(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    persisted_scale: f32,
    host: &dyn PrintHost,
    native: bool,
    keyboard_taken: bool,
) -> Option<f32> {
    let mut changed_scale = None;
    let mut close_requested = false;
    let height = if native { 726.0 } else { 766.0 };
    ui.set_min_height(height);
    let panel_fill = ui.visuals().window_fill();
    egui::Frame::new()
        .fill(panel_fill)
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 12,
            bottom: 4,
        })
        .show(ui, |ui| {
            if !native {
                ui.horizontal(|ui| {
                    ui.label(bold_heading(ui, "Paper Sizes", host.heading_font(ui, 20.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::icon_button::IconButton::letter(
                            egui::RichText::new("×").size(18.0),
                            egui::vec2(24.0, 28.0),
                            host.tool_accent(ui),
                        )
                        .show(ui)
                        .clicked()
                        {
                            close_requested = true;
                        }
                    });
                });
                ui.separator();
            }
            ui.add_space(12.0);
            let region = ui.available_rect_before_wrap();
            // Window bounds use viewport-local coordinates.
            let key = PAPER_SIZES_ZOOM_KEY;
            let bounds = editor_bounds_id(ui, native);
            let previous = ui
                .data(|d| d.get_temp::<egui::Rect>(bounds))
                .unwrap_or(egui::Rect::NOTHING);
            if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| previous.contains(p))) {
                let pass = ui.ctx().cumulative_pass_nr();
                ui.data_mut(|d| {
                    d.insert_temp(egui::Id::unique("sdb_region_zoom_claimed_pass"), pass)
                });
            }
            let saved = if persisted_scale > 0.0 {
                persisted_scale
            } else {
                1.0
            };
            let scale = crate::window_zoom::input_with_ids(
                ui,
                previous,
                saved.clamp(
                    *crate::window_zoom::RANGE.start(),
                    *crate::window_zoom::RANGE.end(),
                ),
                egui::Id::unique(("sdb_tab_zoom_latest", key)),
                egui::Id::unique(("sdb_tab_zoom_normal_hold", key)),
                keyboard_taken || host.paper_sizes_keyboard_taken(ui.ctx()),
            );
            changed_scale = (scale != saved).then_some(scale);
            ui.scope_builder(egui::UiBuilder::new().max_rect(region), |ui| {
                crate::window_zoom::apply(ui, scale);
                ui.spacing_mut().item_spacing.y = 8.0;
                // The shared search field (TASK-192), like every other search.
                ui.push_id("print_paper_search", |ui| {
                    crate::search::render_field(
                        ui,
                        &mut dialog.sizes_filter,
                        crate::search::SearchFieldOptions {
                            hint: "Search paper sizes",
                            height: ui.spacing().interact_size.y + 8.0,
                            count: crate::search::SearchCount::Hidden,
                        },
                    )
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Checked sizes appear in the Print window's Paper size list.",
                    )
                    .size(13.0),
                );
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.y = 10.0;
                super::solid_scroll_style(ui);
                egui::ScrollArea::vertical()
                    .max_height(450.0)
                    .show(ui, |ui| standard_size_groups(ui, dialog, host));
                ui.separator();
                custom_size_row(ui, dialog, host);
                ui.separator();
                ui.add_space((ui.available_height() - manager::FOOTER_HEIGHT).max(0.0));
                let footer = ui
                    .allocate_exact_size(
                        egui::vec2(ui.available_width(), manager::FOOTER_HEIGHT),
                        egui::Sense::hover(),
                    )
                    .0;
                let size = manager::FOOTER_BUTTON;
                let bottom_right = footer.right_bottom()
                    - egui::vec2(manager::MARGIN, manager::FOOTER_BUTTON_BOTTOM);
                let done = egui::Rect::from_min_max(bottom_right - size, bottom_right);
                let restore = done.translate(egui::vec2(-size.x - manager::FOOTER_BUTTON_GAP, 0.0));
                if manager::footer_button(ui, restore, 1., 1., "Restore Defaults", false, true)
                    .clicked()
                {
                    dialog.enabled_standard = default_enabled_names();
                }
                let colors = done_colors(ui);
                if manager::footer_button_with_colors(ui, done, 1., 1., "Done", Some(colors), true)
                    .clicked()
                {
                    dialog.editing_sizes = false;
                }
            });
            let rect = ui.max_rect();
            ui.data_mut(|d| d.insert_temp(bounds, rect));
            ui.painter().text(
                region.left_bottom() + egui::vec2(32., -4.),
                egui::Align2::LEFT_BOTTOM,
                manager::zoom_text(scale),
                egui::FontId::proportional(11. * crate::theme::current_text_scale(ui)),
                ui.visuals().weak_text_color(),
            );
        });
    if close_requested {
        dialog.editing_sizes = false;
    }
    changed_scale
}

/// The standard sizes grouped by family; each group is collapsible and its
/// header counts the checked sizes (`N of M shown`) against the search.
fn standard_size_groups(ui: &mut egui::Ui, dialog: &mut PrintDialog, host: &dyn PrintHost) {
    let needle = dialog.sizes_filter.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for size in dialog.sizes.iter().filter(|size| size.standard) {
        let group = size_group(&size.name);
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, names)) => names.push(size.name.clone()),
            None => groups.push((group, vec![size.name.clone()])),
        }
    }
    for (group, names) in groups {
        let matching: Vec<String> = names
            .iter()
            .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        if matching.is_empty() {
            continue;
        }
        let checked = names
            .iter()
            .filter(|name| dialog.enabled_standard.iter().any(|n| n == *name))
            .count();
        let expanded = !group.starts_with("ISO");
        let heading_size = ui.text_style_height(&egui::TextStyle::Body) * 1.02;
        let heading_font = host.heading_font(ui, heading_size);
        let id = format!("paper_size_group.{group}");
        let key = egui::Id::unique(("sdb_disclosure_section", id.as_str()));
        let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(expanded);
        let (toggle, _) = crate::folding_group::header_styled(
            ui,
            &group,
            Some(&format!("{checked} of {} shown", names.len())),
            false,
            open,
            crate::folding_group::TitleStyle::HeadingFont(heading_font),
        );
        if toggle {
            open = !open;
            ui.data_mut(|d| d.insert_temp(key, open));
            ui.ctx().request_repaint();
        }
        if open {
            ui.scope(|ui| {
                ui.visuals_mut().indent_has_left_vline = false;
                ui.push_id((id.as_str(), "body"), |ui| {
                    ui.indent(("paper_size_group_rows", &group), |ui| {
                        for name in matching {
                            let mut enabled = dialog.enabled_standard.iter().any(|n| *n == name);
                            let size = dialog.sizes.iter().find(|size| size.name == name);
                            let label = size.map_or_else(
                                || name.clone(),
                                |size| {
                                    let (name, suffix) = size
                                        .name
                                        .strip_suffix(" (Letter)")
                                        .map_or((size.name.as_str(), ""), |name| {
                                            (name, " (Letter)")
                                        });
                                    format!("{name}  ·  {}{suffix}", format_size_label(size, host))
                                },
                            );
                            if ui.checkbox(&mut enabled, label).changed() {
                                if enabled {
                                    dialog.enabled_standard.push(name);
                                } else {
                                    dialog.enabled_standard.retain(|n| *n != name);
                                }
                            }
                        }
                    });
                });
            });
        }
        if expanded {
            // The approved Paper Sizes mock has six extra pixels after each
            // expanded standards group; the compact default disclosure gap
            // alone makes the lower groups and Custom sizes drift upward.
            ui.add_space(6.0);
        }
    }
    // The reference leaves one final standard-group gap before Custom sizes.
    ui.add_space(10.0);
}

/// The add row for the user's own sizes (name, width, height, Add).
fn custom_size_row(ui: &mut egui::Ui, dialog: &mut PrintDialog, host: &dyn PrintHost) {
    let unit_label = host.unit_word();
    let heading_size = ui.text_style_height(&egui::TextStyle::Body);
    ui.label(bold_heading(
        ui,
        "Custom sizes",
        host.heading_font(ui, heading_size),
    ));
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.indent("paper_custom_size_rows", |ui| {
        let custom_indices: Vec<usize> = dialog
            .sizes
            .iter()
            .enumerate()
            .filter_map(|(i, size)| (!size.standard).then_some(i))
            .collect();
        for index in custom_indices {
            let size = dialog.sizes[index].clone();
            let mut remove = false;
            ui.horizontal(|ui| {
                let mut enabled = dialog.enabled_custom.iter().any(|name| name == &size.name);
                if ui.checkbox(&mut enabled, "").changed() {
                    if enabled {
                        dialog.enabled_custom.push(size.name.clone());
                    } else {
                        dialog.enabled_custom.retain(|name| name != &size.name);
                    }
                }
                ui.label(format!(
                    "{}  ·  {}",
                    size.name,
                    format_size_label(&size, host)
                ));
                ui.add_space(
                    (ui.available_width() - 48.0 - 64.0 - 2.0 * ui.spacing().item_spacing.x)
                        .max(0.0),
                );
                let edit = egui::Button::new(egui::RichText::new("Edit").color(host.accent(ui)))
                    .frame(false);
                if ui.add_sized([48.0, 28.0], edit).clicked() {
                    dialog.custom_name = size.name.clone();
                    dialog.custom_width_mm = host.length_text(size.width_mm, true);
                    dialog.custom_height_mm = host.length_text(size.height_mm, true);
                    dialog.editing_custom_index = Some(index);
                }
                let remove_button =
                    egui::Button::new(egui::RichText::new("Remove").color(host.accent(ui)))
                        .frame(false);
                if ui.add_sized([64.0, 28.0], remove_button).clicked() {
                    remove = true;
                }
            });
            if remove {
                dialog.sizes.remove(index);
                dialog.enabled_custom.retain(|name| name != &size.name);
                dialog.editing_custom_index = None;
                break;
            }
        }
        ui.horizontal(|ui| {
            ui.add(
                crate::value_field::ValueField::singleline(&mut dialog.custom_name).with(|edit| {
                    edit.id(egui::Id::unique("print_custom_name"))
                        .desired_width(230.0)
                        .hint_text("Name")
                }),
            );
            ui.add(
                crate::value_field::ValueField::singleline(&mut dialog.custom_width_mm).with(
                    |edit| {
                        edit.id(egui::Id::unique("print_custom_width"))
                            .desired_width(110.0)
                            .hint_text(if unit_label.is_empty() {
                                "Width".to_string()
                            } else {
                                format!("Width ({unit_label})")
                            })
                    },
                ),
            );
            ui.add(
                crate::value_field::ValueField::singleline(&mut dialog.custom_height_mm).with(
                    |edit| {
                        edit.id(egui::Id::unique("print_custom_height"))
                            .desired_width(110.0)
                            .hint_text(if unit_label.is_empty() {
                                "Height".to_string()
                            } else {
                                format!("Height ({unit_label})")
                            })
                    },
                ),
            );
            if !unit_label.is_empty() {
                ui.label(unit_label);
            }
            let editing = dialog.editing_custom_index.is_some();
            if ui
                .add_sized(
                    [90.0, 30.0],
                    egui::Button::new(if editing { "Save" } else { "Add" }),
                )
                .clicked()
            {
                let width = host.parse_length(dialog.custom_width_mm.trim());
                let height = host.parse_length(dialog.custom_height_mm.trim());
                dialog.save_custom_size(width, height);
            }
        });
    });
}

fn format_size_label(size: &PrintSizeChoice, host: &dyn PrintHost) -> String {
    let width = host.length_text(size.width_mm, false);
    let height = host.length_text(size.height_mm, true);
    format!("{width} × {height}")
}

#[cfg(test)]
mod tests;
