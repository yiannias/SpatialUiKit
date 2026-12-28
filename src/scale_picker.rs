//! Shared UI control for choosing a drafting scale.
//!
//! Apps supply their own preset tables, scale parser, typography, and icons
//! through [`ScalePickerHost`] so the trigger, three scale tabs, grouped chip
//! rows, footer, and Custom entry stay identical across applications without
//! depending on any app's domain crates.

/// How far the joined tab's foot reaches past the trigger button on each side
/// (8 points across, 6 down/up). The pop-up anchors to this foot and its
/// outline wraps it, so the button and the pop-up read as one shape.
const FOOT_EXPAND: egui::Vec2 = egui::vec2(8.0, 6.0);

/// The far corners' radius of the joined tab, matching [`crate::menu::tab_outline`].
const FOOT_RADIUS: f32 = 6.0;

/// Width of the typed custom scale box, shared by the real row and its
/// measuring placeholder.
const CUSTOM_INPUT_WIDTH: f32 = 140.0;

/// One named scale entry offered by the picker.
#[derive(Clone, Copy, Debug)]
pub struct ScalePreset {
    /// Metric captions are displayed as supplied. Imperial labels are equations:
    /// use `= 1'-0"` for Architectural or `1" =` for Engineering. Straight
    /// marks, typographic primes, and curly quote marks are accepted. The
    /// shared part of each imperial equation is drawn once per row.
    pub label: &'static str,
    /// Model units per paper unit (the `N` in `1:N`).
    pub ratio: f64,
}

/// Custom and hidden scales for one display system.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScaleList {
    /// User-added scale ratios shown under "Your scales".
    pub custom_ratios: Vec<f64>,
    /// Built-in preset ratios hidden by the user or project.
    pub hidden_builtin_ratios: Vec<f64>,
    /// Custom ratios hidden by the user or project.
    pub hidden_custom_ratios: Vec<f64>,
}

impl ScaleList {
    /// Returns whether `ratios` contains a finite entry matching `ratio`
    /// within the picker's floating-point tolerance.
    pub fn contains_ratio(ratios: &[f64], ratio: f64) -> bool {
        ratios
            .iter()
            .any(|known| known.is_finite() && (*known - ratio).abs() <= ratio.abs().max(1.0) * 1e-8)
    }
}

/// Project-owned custom and hidden scales for both display systems.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScaleCatalog {
    /// Metric custom and hidden ratios.
    pub metric: ScaleList,
    /// Imperial (architectural and engineering) custom and hidden ratios.
    pub imperial: ScaleList,
}

/// Data shown by the shared drafting-scale picker.
#[derive(Clone, Copy)]
pub struct ScalePicker<'a> {
    /// Header used as the pop-up's accessible name.
    pub heading: &'a str,
    /// Stored drafting-scale ratio that the picker displays and changes.
    pub ratio: f64,
    /// Whether the project displays in imperial units.
    pub imperial: bool,
    /// False for fixed paper scale, which hides scale rows and the footer.
    pub editable: bool,
    /// True when the pop-up opens above its button, false when below.
    pub opens_upward: bool,
    /// Custom and hidden ratios for both display systems.
    pub catalog: &'a ScaleCatalog,
    /// Caption for the button that opens the free-text custom scale box.
    pub custom_label: &'a str,
    /// Architectural and engineering presets supplied by the host app.
    pub imperial_presets: &'a [ScalePreset],
    /// Metric presets supplied by the host app.
    pub metric_presets: &'a [ScalePreset],
}

/// The trigger response and any choice made during the current frame.
pub struct ScalePickerResponse {
    /// Response for anchoring tooltips and caller-owned behavior.
    pub response: egui::Response,
    /// New drafting-scale ratio chosen from a preset or accepted from Custom.
    pub selected_ratio: Option<f64>,
    /// True when the user clicked "Edit scales…".
    pub edit_scales: bool,
}

/// App-specific hooks required by [`show`] and [`show_in`].
///
/// Keeping parsing, ratio formatting, text roles, and icon painting behind
/// this trait lets the picker stay generic over every host application.
pub trait ScalePickerHost {
    /// Parse a free-text custom scale into its `1:N` ratio.
    fn parse_scale(&self, text: &str) -> Option<f64>;
    /// Format a `1:N` ratio for display (matching the host's preset fallback).
    fn format_ratio(&self, ratio: f64, imperial: bool) -> String;
    /// Font used on the trigger face and for measuring trigger width.
    fn value_font(&self, ui: &egui::Ui) -> egui::FontId;
    /// Styled heading text for each scale group inside the pop-up.
    fn heading_text(&self, text: &str) -> egui::RichText;
    /// Styled hint text for validation messages inside the pop-up.
    fn hint_text(&self, text: &str) -> egui::RichText;
    /// Paint the trigger's chevron glyph pointing up when `open` is true.
    fn paint_chevron(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        open: bool,
        color: egui::Color32,
    );
    /// Paint the joined-tab trim seam between the pop-up card and its foot.
    /// Defaults to [`crate::menu::tab_trim_above_with`] and [`crate::menu::tab_trim_with`].
    #[allow(clippy::too_many_arguments)]
    fn draw_tab_trim(
        &self,
        ui: &mut egui::Ui,
        foot: egui::Rect,
        card_edge: f32,
        bar_fill: egui::Color32,
        card_fill: egui::Color32,
        stroke: egui::Stroke,
        card_right: Option<f32>,
        opens_upward: bool,
    ) {
        if opens_upward {
            crate::menu::tab_trim_above_with(
                ui, foot, card_edge, bar_fill, card_fill, stroke, card_right,
            );
        } else {
            crate::menu::tab_trim_with(
                ui, foot, card_edge, bar_fill, card_fill, stroke, card_right,
            );
        }
    }
}

/// The three ways the picker writes a scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ScaleTab {
    Architectural,
    Engineering,
    Metric,
}

impl ScaleTab {
    const ALL: [Self; 3] = [Self::Architectural, Self::Engineering, Self::Metric];

    fn label(self) -> &'static str {
        match self {
            Self::Architectural => "Architectural",
            Self::Engineering => "Engineering",
            Self::Metric => "Metric",
        }
    }
}

/// The fixed part a tab writes once on every visual row.
#[derive(Clone, Copy)]
enum FixedPart {
    None,
    /// Architectural: `= 1'-0"` at the row's right end.
    Suffix(&'static str),
    /// Engineering: `1" =` at the row's left end.
    Prefix(&'static str),
}

/// One heading and its scale rows.
struct ScaleGroup {
    heading: &'static str,
    entries: Vec<(f64, String)>,
}

/// Draw the shared drafting-scale trigger and its pop-up menu.
///
/// `custom_input` and `focus_pending` are owned by the caller's persistent
/// panel state so the widget remains stateless across immediate-mode frames.
pub fn show(
    ui: &mut egui::Ui,
    picker: ScalePicker<'_>,
    host: &dyn ScalePickerHost,
    custom_input: &mut Option<String>,
    focus_pending: &mut bool,
) -> ScalePickerResponse {
    show_in(ui, picker, host, custom_input, focus_pending, None)
}

/// [`show`] with the closed trigger held to `face_width` points when given.
/// Labels wider than the available room beside the chevron are shortened
/// (`1/4" = 1'-0"` becomes `1/4"=1'-0"`, then `1/4"`, then truncated).
pub fn show_in(
    ui: &mut egui::Ui,
    picker: ScalePicker<'_>,
    host: &dyn ScalePickerHost,
    custom_input: &mut Option<String>,
    focus_pending: &mut bool,
    face_width: Option<f32>,
) -> ScalePickerResponse {
    let full_label = closed_label(picker, host);
    let full_label = match face_width {
        Some(width) => fit_label(ui, host, &full_label, width),
        None => full_label,
    };
    let response = scale_expander(ui, host, &full_label, face_width);
    let popup_id = egui::Popup::default_response_id(&response);

    // A programmatically seeded or just-entered Custom field must reopen the
    // same menu, including on the host's first edit frame.
    if *focus_pending {
        egui::Popup::open_id(ui.ctx(), popup_id);
    }

    let open = egui::Popup::is_id_open(ui.ctx(), popup_id) || response.clicked();
    if open {
        seed_tab_state(ui.ctx(), popup_id, picker);
    }
    if !open {
        // The closed face has its own normal outline; the open one is joined
        // to the pop-up's foot instead, and has no outline of its own.
        ui.painter().rect_stroke(
            response.rect,
            4.0,
            egui::Stroke::new(
                1.0,
                crate::interface_tokens::interface_colors(ui.ctx()).field_border,
            ),
            egui::StrokeKind::Inside,
        );
    }

    // The foot that joins the pop-up to its button; kept inside the panel so
    // the outline can never be pushed off its anchor.
    let foot = response.rect.expand2(FOOT_EXPAND).intersect(ui.clip_rect());
    let mut selected_ratio: Option<f64> = None;
    let mut edit_scales = false;
    egui::Popup::menu(&response)
        .anchor(foot)
        .align(if picker.opens_upward {
            egui::RectAlign::TOP_END
        } else {
            egui::RectAlign::BOTTOM_END
        })
        .align_alternatives(&[])
        .gap(0.0)
        .frame(egui::Frame::NONE)
        .layout(egui::Layout::top_down(egui::Align::Min))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .accessible_name(picker.heading)
        .show(|ui| {
            // Measure only while the pop-up is open, and in this real context
            // so the app's own fonts and zoom apply. The result is cached
            // until one of its inputs changes.
            let size = measured_popup_size(ui, host, picker, popup_id, custom_input.is_some());
            let frame = crate::menu::menu_frame(ui.ctx());
            let card_fill = frame.fill;
            let card_stroke = frame.stroke;
            let max_height =
                (ui.ctx().content_rect().height() - frame.total_margin().sum().y - 1.0).max(1.0);
            let mut draw_body = |ui: &mut egui::Ui| {
                ui.set_min_width(size.x);
                ui.set_max_width(size.x);
                ui.set_min_height(size.y);
                let tab_key = popup_id.with("scale_tab");
                let picked_key = popup_id.with("scale_picked");
                let mut tab = ui
                    .ctx()
                    .data(|data| data.get_temp::<ScaleTab>(tab_key))
                    .unwrap_or_else(|| opening_tab(picker));
                let mut picked = ui
                    .ctx()
                    .data(|data| data.get_temp::<ScaleTab>(picked_key))
                    .unwrap_or(tab);
                popup_body(
                    ui,
                    host,
                    picker,
                    popup_id,
                    false,
                    &mut tab,
                    &mut picked,
                    custom_input,
                    focus_pending,
                    &mut selected_ratio,
                    &mut edit_scales,
                    Some(size.x),
                );
            };
            let body = frame
                .show(ui, |ui| {
                    if size.y > max_height {
                        // Keep the card on-screen and give all rows and the footer
                        // a scrollable viewport when the content cannot fit.
                        crate::manager_window::scroll_style(ui, 1.0);
                        let scroll = &ui.spacing().scroll;
                        ui.set_width(size.x + scroll.bar_width + scroll.bar_inner_margin);
                        egui::ScrollArea::vertical()
                            .id_salt("scale_picker_scroll")
                            .max_height(max_height)
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .show(ui, draw_body);
                    } else {
                        draw_body(ui);
                    }
                })
                .response
                .rect;
            let bar_fill = ui.visuals().panel_fill;
            if open {
                // The joined tab is one shade, the pop-up's, painted here so
                // the card's shadow cannot darken it and it covers whatever
                // button sits behind the join. The face text goes back on top.
                paint_foot(ui, response.rect, picker.opens_upward, card_fill);
                paint_scale_face(ui, host, response.rect, &full_label, true);
            }
            let card_edge = if picker.opens_upward {
                body.bottom()
            } else {
                body.top()
            };
            host.draw_tab_trim(
                ui,
                foot,
                card_edge,
                bar_fill,
                card_fill,
                card_stroke,
                Some(body.right()),
                picker.opens_upward,
            );
        });

    if !response.clicked() && !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        *custom_input = None;
        ui.ctx().data_mut(|data| {
            data.remove::<ScaleTab>(popup_id.with("scale_tab"));
            data.remove::<ScaleTab>(popup_id.with("scale_picked"));
        });
    }

    ScalePickerResponse {
        response,
        selected_ratio,
        edit_scales,
    }
}

/// Seed the tab shown by an opening pop-up: the tab holding the current
/// scale, or the project's units for a scale in none of them. A scale picked
/// earlier from a tab that also holds it comes back to that tab.
fn seed_tab_state(ctx: &egui::Context, popup_id: egui::Id, picker: ScalePicker<'_>) {
    if ctx
        .data(|data| data.get_temp::<ScaleTab>(popup_id.with("scale_tab")))
        .is_some()
    {
        return;
    }
    let bits = picker.ratio.to_bits();
    let last = ctx.data(|data| data.get_temp::<(ScaleTab, u64)>(popup_id.with("last_scale_pick")));
    let tab = match last {
        Some((tab, picked_bits)) if picked_bits == bits => tab,
        _ => opening_tab(picker),
    };
    ctx.data_mut(|data| {
        data.insert_temp(popup_id.with("scale_tab"), tab);
        data.insert_temp(popup_id.with("scale_picked"), tab);
    });
}

fn opening_tab(picker: ScalePicker<'_>) -> ScaleTab {
    tab_of_ratio(
        picker,
        picker.ratio,
        !picker.imperial,
        project_tab(picker.imperial),
    )
}

fn project_tab(imperial: bool) -> ScaleTab {
    if imperial {
        ScaleTab::Architectural
    } else {
        ScaleTab::Metric
    }
}

/// The typed box's id: scoped to one picker's pop-up so it is stable across
/// frames and tab switches and never shared between two pickers or windows.
fn custom_input_id(popup_id: egui::Id) -> egui::Id {
    popup_id.with("custom_input")
}

/// One frame of the picker's menu body.
///
/// In a measuring pass `measure` is true: `tab` and `picked` are throwaway
/// copies, `popup_id` is salted away from the real pop-up, and nothing here
/// writes context state.
#[allow(clippy::too_many_arguments)]
fn popup_body(
    ui: &mut egui::Ui,
    host: &dyn ScalePickerHost,
    picker: ScalePicker<'_>,
    popup_id: egui::Id,
    measure: bool,
    tab: &mut ScaleTab,
    picked: &mut ScaleTab,
    custom_input: &mut Option<String>,
    focus_pending: &mut bool,
    selected_ratio: &mut Option<f64>,
    edit_scales: &mut bool,
    width: Option<f32>,
) {
    let colors = crate::interface_tokens::interface_colors(ui.ctx());
    ui.set_min_width(150.0);

    let modes: Vec<(ScaleTab, &str)> = ScaleTab::ALL
        .into_iter()
        .map(|tab| (tab, tab.label()))
        .collect();
    if crate::choice_toggle::ChoiceToggle::new(tab, &modes)
        .fit_labels()
        .show(ui)
        .changed()
        && !measure
    {
        ui.ctx()
            .data_mut(|data| data.insert_temp(popup_id.with("scale_tab"), *tab));
        egui::Popup::open_id(ui.ctx(), popup_id);
    }

    // Every tab keeps the caption band, so the rows below start at one place.
    let caption_top = ui.cursor().top();
    let caption_h = ui.spacing().interact_size.y;
    ui.add_space(caption_h);
    if *tab == ScaleTab::Metric {
        ui.painter().text(
            egui::pos2(ui.min_rect().left(), caption_top + caption_h * 0.5),
            egui::Align2::LEFT_CENTER,
            "Drawing to building",
            egui::TextStyle::Small.resolve(ui.style()),
            colors.text_muted,
        );
    }

    if !picker.editable {
        return;
    }

    let fixed = match *tab {
        ScaleTab::Architectural => FixedPart::Suffix("= 1'-0\""),
        ScaleTab::Engineering => FixedPart::Prefix("1\" ="),
        ScaleTab::Metric => FixedPart::None,
    };
    for group in groups_for(*tab, picker, host) {
        if group.entries.is_empty() {
            continue;
        }
        if let Some(ratio) = scale_group(
            ui,
            host,
            group.heading,
            &group.entries,
            fixed,
            picker.ratio,
            *picked == *tab,
            width,
        ) {
            *selected_ratio = Some(ratio);
            *picked = *tab;
            if !measure {
                ui.ctx().data_mut(|data| {
                    data.insert_temp(popup_id.with("last_scale_pick"), (*tab, ratio.to_bits()));
                });
            }
            ui.close();
        }
    }

    // Pin the footer to the bottom of the measured box: the tab with the most
    // rows sets the height, and a shorter tab must not float its footer up.
    if width.is_some() {
        let footer_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y + 1.0;
        let remaining = (ui.min_rect().bottom() - footer_h - ui.cursor().top()).max(0.0);
        ui.add_space(remaining);
    }
    ui.separator();
    let custom_seed = if opening_tab(picker) == ScaleTab::Metric {
        host.format_ratio(picker.ratio, false)
    } else {
        closed_label(picker, host)
    };
    match custom_input {
        None => {
            ui.horizontal(|ui| {
                if ui.button("Edit scales…").clicked() {
                    *edit_scales = true;
                    ui.close();
                }
                if width.is_some() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        custom_button(
                            ui,
                            picker.custom_label,
                            custom_input,
                            focus_pending,
                            &custom_seed,
                        );
                    });
                } else {
                    custom_button(
                        ui,
                        picker.custom_label,
                        custom_input,
                        focus_pending,
                        &custom_seed,
                    );
                }
            });
        }
        Some(buf) => {
            let mut accepted = None;
            let mut not_a_scale = false;
            ui.horizontal(|ui| {
                if ui.button("Edit scales…").clicked() {
                    *edit_scales = true;
                    ui.close();
                }
                if width.is_some() {
                    let remaining = ui.available_width() - CUSTOM_INPUT_WIDTH;
                    if remaining > 0.0 {
                        ui.add_space(remaining);
                    }
                }
                if measure {
                    // A sizing pass must register no focusable box: the same
                    // fixed id would land in every tab's measuring layer in
                    // one frame, which egui rejects. Reserve the box's space.
                    ui.allocate_space(egui::vec2(
                        CUSTOM_INPUT_WIDTH.min(ui.available_width()),
                        ui.spacing().interact_size.y,
                    ));
                } else {
                    let entry = ui.add(crate::value_field::ValueField::singleline(buf).with(
                        |edit| {
                            edit.id(custom_input_id(popup_id))
                                .desired_width(CUSTOM_INPUT_WIDTH)
                        },
                    ));
                    if *focus_pending {
                        entry.request_focus();
                        *focus_pending = false;
                    }
                    if entry.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        if let Some(ratio) = host.parse_scale(buf) {
                            accepted = Some(ratio);
                            ui.close();
                        } else {
                            not_a_scale = true;
                        }
                    }
                }
            });
            if not_a_scale {
                ui.label(host.hint_text("Not a scale"));
            }
            if let Some(ratio) = accepted {
                *selected_ratio = Some(ratio);
                *picked = *tab;
                *custom_input = None;
                if !measure {
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(popup_id.with("last_scale_pick"), (*tab, ratio.to_bits()));
                    });
                }
            }
        }
    }
}

fn custom_button(
    ui: &mut egui::Ui,
    custom_label: &str,
    custom_input: &mut Option<String>,
    focus_pending: &mut bool,
    label: &str,
) {
    if ui.button(custom_label).clicked() {
        *custom_input = Some(label.to_owned());
        *focus_pending = true;
    }
}

/// One group of scale chips. The fixed part is written once per visual row,
/// in one column, and wrapped rows carry it too.
#[allow(clippy::too_many_arguments)]
fn scale_group(
    ui: &mut egui::Ui,
    host: &dyn ScalePickerHost,
    heading: &str,
    entries: &[(f64, String)],
    fixed: FixedPart,
    selected: f64,
    highlight: bool,
    width: Option<f32>,
) -> Option<f64> {
    let colors = crate::interface_tokens::interface_colors(ui.ctx());
    let font = egui::TextStyle::Button.resolve(ui.style());
    let muted_font = egui::FontId::new((font.size - 1.0).max(1.0), font.family.clone());

    ui.label(host.heading_text(heading));

    let fixed_galley = match fixed {
        FixedPart::None => None,
        FixedPart::Suffix(text) | FixedPart::Prefix(text) => Some(ui.painter().layout_no_wrap(
            text.to_owned(),
            muted_font,
            colors.text_muted,
        )),
    };
    let fixed_w = fixed_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().x + 10.0);

    let chips: Vec<(f64, std::sync::Arc<egui::Galley>, f32)> = entries
        .iter()
        .map(|(ratio, label)| {
            let galley = ui
                .painter()
                .layout_no_wrap(label.clone(), font.clone(), colors.text);
            let w = galley.size().x + 12.0;
            (*ratio, galley, w)
        })
        .collect();

    let gap = 6.0;
    let pack_w = match width {
        Some(width) => (width - fixed_w).max(1.0),
        None => f32::INFINITY,
    };
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut x = 0.0;
    for (index, (_, _, w)) in chips.iter().enumerate() {
        if !rows.last().expect("one row").is_empty() && x + w > pack_w + 0.01 {
            rows.push(Vec::new());
            x = 0.0;
        }
        rows.last_mut().expect("one row").push(index);
        x += w + gap;
    }
    let row_extent = |row: &[usize]| {
        row.iter().map(|index| chips[*index].2).sum::<f32>()
            + gap * row.len().saturating_sub(1) as f32
    };
    let widest = rows
        .iter()
        .map(|row| row_extent(row) + fixed_w)
        .fold(150.0_f32, f32::max);
    let block_w = width.unwrap_or(widest);
    let row_h = ui.spacing().interact_size.y.max(font.size + 8.0);
    let pitch = row_h + 4.0;
    let (block_id, block) = ui.allocate_space(egui::vec2(block_w, rows.len() as f32 * pitch));

    let mut clicked = None;
    for (row_index, row) in rows.iter().enumerate() {
        let y = block.top() + row_index as f32 * pitch;
        let center_y = y + row_h * 0.5;
        if let Some(galley) = &fixed_galley {
            let pos = match fixed {
                FixedPart::Suffix(_) => egui::pos2(
                    block.right() - galley.size().x,
                    center_y - galley.size().y * 0.5,
                ),
                FixedPart::Prefix(_) => egui::pos2(block.left(), center_y - galley.size().y * 0.5),
                FixedPart::None => egui::Pos2::ZERO,
            };
            ui.painter().galley(pos, galley.clone(), colors.text_muted);
        }
        let mut x = block.left()
            + if matches!(fixed, FixedPart::Prefix(_)) {
                fixed_w
            } else {
                0.0
            };
        for index in row {
            let (ratio, galley, w) = &chips[*index];
            let chip = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(*w, row_h));
            let response = ui.interact(
                chip,
                block_id.with(("scale", heading, ratio.to_bits())),
                egui::Sense::click(),
            );
            let is_selected = same_ratio(*ratio, selected);
            let fill = if is_selected && highlight {
                Some(colors.pill_active)
            } else if response.hovered() {
                Some(colors.chip_hover)
            } else {
                None
            };
            if let Some(fill) = fill {
                ui.painter().rect_filled(chip, 4.0, fill);
            }
            let ink = if is_selected && highlight {
                colors.text_strong
            } else {
                colors.text
            };
            ui.painter()
                .galley(chip.center() - galley.size() * 0.5, galley.clone(), ink);
            if response.clicked() {
                clicked = Some(*ratio);
            }
            x += *w + gap;
        }
    }
    ui.add_space(8.0);
    clicked
}

fn groups_for(
    tab: ScaleTab,
    picker: ScalePicker<'_>,
    host: &dyn ScalePickerHost,
) -> Vec<ScaleGroup> {
    let imperial_list = &picker.catalog.imperial;
    let metric_list = &picker.catalog.metric;
    let mut groups = Vec::new();
    match tab {
        ScaleTab::Architectural => {
            groups.push(preset_group(
                "Details",
                arch_presets(picker).filter(|preset| preset.ratio <= 16.0),
                &imperial_list.hidden_builtin_ratios,
                |preset| imperial_parts(preset.label).unwrap().0.to_owned(),
            ));
            groups.push(preset_group(
                "Plans and sections",
                arch_presets(picker).filter(|preset| preset.ratio > 16.0 && preset.ratio < 384.0),
                &imperial_list.hidden_builtin_ratios,
                |preset| imperial_parts(preset.label).unwrap().0.to_owned(),
            ));
            groups.push(preset_group(
                "Site and context",
                arch_presets(picker).filter(|preset| preset.ratio >= 384.0),
                &imperial_list.hidden_builtin_ratios,
                |preset| imperial_parts(preset.label).unwrap().0.to_owned(),
            ));
            groups.push(your_scales(
                picker,
                host,
                imperial_list,
                ScaleTab::Architectural,
            ));
        }
        ScaleTab::Engineering => {
            groups.push(preset_group(
                "Site and context",
                eng_presets(picker),
                &imperial_list.hidden_builtin_ratios,
                |preset| imperial_parts(preset.label).unwrap().1.to_owned(),
            ));
            groups.push(your_scales(
                picker,
                host,
                imperial_list,
                ScaleTab::Engineering,
            ));
        }
        ScaleTab::Metric => {
            groups.push(preset_group(
                "Details",
                picker
                    .metric_presets
                    .iter()
                    .filter(|preset| preset.ratio <= 10.0),
                &metric_list.hidden_builtin_ratios,
                |preset| preset.label.to_owned(),
            ));
            groups.push(preset_group(
                "Plans and sections",
                picker
                    .metric_presets
                    .iter()
                    .filter(|preset| preset.ratio > 10.0 && preset.ratio < 200.0),
                &metric_list.hidden_builtin_ratios,
                |preset| preset.label.to_owned(),
            ));
            groups.push(preset_group(
                "Site and context",
                picker
                    .metric_presets
                    .iter()
                    .filter(|preset| preset.ratio >= 200.0),
                &metric_list.hidden_builtin_ratios,
                |preset| preset.label.to_owned(),
            ));
            groups.push(your_scales(picker, host, metric_list, ScaleTab::Metric));
        }
    }
    groups
}

fn preset_group<'a>(
    heading: &'static str,
    presets: impl Iterator<Item = &'a ScalePreset>,
    hidden: &[f64],
    short: impl Fn(&ScalePreset) -> String,
) -> ScaleGroup {
    let entries = presets
        .filter(|preset| !ScaleList::contains_ratio(hidden, preset.ratio))
        .map(|preset| (preset.ratio, short(preset)))
        .collect();
    ScaleGroup { heading, entries }
}

fn your_scales(
    picker: ScalePicker<'_>,
    host: &dyn ScalePickerHost,
    list: &ScaleList,
    tab: ScaleTab,
) -> ScaleGroup {
    let entries = list
        .custom_ratios
        .iter()
        .copied()
        .filter(|ratio| !ScaleList::contains_ratio(&list.hidden_custom_ratios, *ratio))
        .filter(|ratio| custom_tab(picker, *ratio, tab == ScaleTab::Metric) == tab)
        .map(|ratio| {
            let short = match tab {
                ScaleTab::Architectural => arch_short(picker, ratio),
                ScaleTab::Engineering => eng_short(picker, ratio),
                ScaleTab::Metric => metric_short(host, ratio),
            };
            (ratio, short)
        })
        .collect();
    ScaleGroup {
        heading: "Your scales",
        entries,
    }
}

fn custom_tab(picker: ScalePicker<'_>, ratio: f64, from_metric_list: bool) -> ScaleTab {
    if from_metric_list {
        ScaleTab::Metric
    } else if arch_presets(picker).any(|preset| same_ratio(preset.ratio, ratio)) {
        ScaleTab::Architectural
    } else if eng_presets(picker).any(|preset| same_ratio(preset.ratio, ratio))
        || (ratio >= 120.0 && (ratio / 12.0).fract().abs() < 1e-6)
    {
        ScaleTab::Engineering
    } else {
        ScaleTab::Architectural
    }
}

fn tab_of_ratio(
    picker: ScalePicker<'_>,
    ratio: f64,
    prefer_metric: bool,
    fallback: ScaleTab,
) -> ScaleTab {
    let arch = arch_presets(picker).any(|preset| same_ratio(preset.ratio, ratio));
    let eng = eng_presets(picker).any(|preset| same_ratio(preset.ratio, ratio));
    let metric = picker
        .metric_presets
        .iter()
        .any(|preset| same_ratio(preset.ratio, ratio));
    if prefer_metric {
        if metric {
            ScaleTab::Metric
        } else if arch {
            ScaleTab::Architectural
        } else if eng {
            ScaleTab::Engineering
        } else {
            fallback
        }
    } else if arch {
        ScaleTab::Architectural
    } else if eng {
        ScaleTab::Engineering
    } else if metric {
        ScaleTab::Metric
    } else {
        fallback
    }
}

fn imperial_parts(label: &str) -> Option<(&str, &str)> {
    let (left, right) = label.split_once('=')?;
    Some((left.trim(), right.trim()))
}

// Compare only the shared part of an equation. Keep the host's original
// punctuation and spacing in the part that becomes a chip.
fn matches_fixed_part(text: &str, fixed: &str) -> bool {
    text.chars()
        .filter(|ch| !ch.is_whitespace())
        .map(|ch| match ch {
            '′' | '’' | '‘' => '\'',
            '″' | '”' | '“' => '"',
            '–' | '−' => '-',
            ch => ch,
        })
        .eq(fixed.chars())
}

fn arch_presets<'a>(picker: ScalePicker<'a>) -> impl Iterator<Item = &'a ScalePreset> {
    picker.imperial_presets.iter().filter(|preset| {
        imperial_parts(preset.label).is_some_and(|(_, right)| matches_fixed_part(right, "1'-0\""))
    })
}

fn eng_presets<'a>(picker: ScalePicker<'a>) -> impl Iterator<Item = &'a ScalePreset> {
    picker.imperial_presets.iter().filter(|preset| {
        imperial_parts(preset.label).is_some_and(|(left, right)| {
            matches_fixed_part(left, "1\"") && !matches_fixed_part(right, "1'-0\"")
        })
    })
}

fn same_ratio(a: f64, b: f64) -> bool {
    (a - b).abs() <= a.abs().max(1.0) * 1e-8
}

fn arch_short(picker: ScalePicker<'_>, ratio: f64) -> String {
    arch_presets(picker)
        .find(|preset| same_ratio(preset.ratio, ratio))
        .and_then(|preset| imperial_parts(preset.label))
        .map_or_else(
            || format!("{}\"", format_fraction(12.0 / ratio)),
            |(left, _)| left.to_owned(),
        )
}

fn eng_short(picker: ScalePicker<'_>, ratio: f64) -> String {
    eng_presets(picker)
        .find(|preset| same_ratio(preset.ratio, ratio))
        .and_then(|preset| imperial_parts(preset.label))
        .map_or_else(
            || format!("{}'", format_fraction(ratio / 12.0)),
            |(_, right)| right.to_owned(),
        )
}

fn metric_short(host: &dyn ScalePickerHost, ratio: f64) -> String {
    host.format_ratio(ratio, false)
}

/// The full form on the closed button: `1/4" = 1'-0"`, `1" = 20'`, `1:50`.
fn closed_label(picker: ScalePicker<'_>, host: &dyn ScalePickerHost) -> String {
    scale_full_label(picker, host, picker.ratio, opening_tab(picker))
}

fn scale_full_label(
    picker: ScalePicker<'_>,
    host: &dyn ScalePickerHost,
    ratio: f64,
    tab: ScaleTab,
) -> String {
    match tab {
        ScaleTab::Architectural => {
            if let Some(preset) =
                arch_presets(picker).find(|preset| same_ratio(preset.ratio, ratio))
            {
                preset.label.to_owned()
            } else {
                format!("{}\" = 1'-0\"", format_fraction(12.0 / ratio))
            }
        }
        ScaleTab::Engineering => {
            if let Some(preset) = eng_presets(picker).find(|preset| same_ratio(preset.ratio, ratio))
            {
                preset.label.to_owned()
            } else {
                format!("1\" = {}'", format_fraction(ratio / 12.0))
            }
        }
        ScaleTab::Metric => picker
            .metric_presets
            .iter()
            .find(|preset| same_ratio(preset.ratio, ratio))
            .map_or_else(
                || host.format_ratio(ratio, false),
                |preset| preset.label.to_owned(),
            ),
    }
}

/// A value in inches as a mixed fraction to the nearest 1/64, without a unit.
fn format_fraction(value: f64) -> String {
    const DENOMINATOR: i64 = 64;
    let total = (value * DENOMINATOR as f64).round() as i64;
    let whole = total / DENOMINATOR;
    let mut numerator = total % DENOMINATOR;
    let mut denominator = DENOMINATOR;
    if numerator == 0 {
        return whole.to_string();
    }
    while numerator % 2 == 0 {
        numerator /= 2;
        denominator /= 2;
    }
    if whole == 0 {
        format!("{numerator}/{denominator}")
    } else {
        format!("{whole} {numerator}/{denominator}")
    }
}

/// One cached pop-up measurement and every input it was made from.
#[derive(Clone)]
struct MeasuredPopupSize {
    content: u64,
    custom_open: bool,
    zoom_bits: u32,
    pixels_per_point_bits: u32,
    style: egui::Style,
    fonts: u64,
    size: egui::Vec2,
}

impl MeasuredPopupSize {
    fn still_matches(
        &self,
        content: u64,
        custom_open: bool,
        style: &egui::Style,
        fonts: u64,
        zoom_bits: u32,
        pixels_per_point_bits: u32,
    ) -> bool {
        self.content == content
            && self.custom_open == custom_open
            && self.zoom_bits == zoom_bits
            && self.pixels_per_point_bits == pixels_per_point_bits
            && self.fonts == fonts
            && self.style == *style
    }
}

/// A cheap identity for the fonts currently loaded in `ctx`: the families and
/// the font data each family names. Font data is compared by `Arc` identity,
/// so this never walks the bytes of a font.
fn font_fingerprint(ctx: &egui::Context) -> u64 {
    use std::hash::{Hash, Hasher};
    ctx.fonts(|fonts| {
        let definitions = fonts.definitions();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for (name, data) in &definitions.font_data {
            name.hash(&mut hasher);
            (std::sync::Arc::as_ptr(data) as usize).hash(&mut hasher);
        }
        for (family, names) in &definitions.families {
            family.hash(&mut hasher);
            names.hash(&mut hasher);
        }
        hasher.finish()
    })
}

/// Fingerprint what the host actually gives the layout, including formatted
/// custom ratios and heading typography that can change outside egui's style.
fn popup_content_fingerprint(
    ui: &egui::Ui,
    host: &dyn ScalePickerHost,
    picker: ScalePicker<'_>,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    picker.editable.hash(&mut hasher);
    if picker.editable {
        picker.custom_label.hash(&mut hasher);
        for tab in ScaleTab::ALL {
            tab.hash(&mut hasher);
            for group in groups_for(tab, picker, host) {
                if group.entries.is_empty() {
                    continue;
                }
                let heading = egui::WidgetText::from(host.heading_text(group.heading)).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Body,
                );
                heading.job.hash(&mut hasher);
                group.entries.len().hash(&mut hasher);
                for (_, label) in group.entries {
                    label.hash(&mut hasher);
                }
            }
        }
    }
    hasher.finish()
}

/// The largest size any tab needs, measured in the real context with its
/// fonts, zoom, and style. Cached until an input changes.
fn measured_popup_size(
    ui: &egui::Ui,
    host: &dyn ScalePickerHost,
    picker: ScalePicker<'_>,
    popup_id: egui::Id,
    custom_open: bool,
) -> egui::Vec2 {
    let ctx = ui.ctx().clone();
    let fonts = font_fingerprint(&ctx);
    let content = popup_content_fingerprint(ui, host, picker);
    // Read these before entering `data`/`data_mut`: those hold the context lock.
    let zoom_bits = ctx.zoom_factor().to_bits();
    let pixels_per_point_bits = ctx.pixels_per_point().to_bits();
    let style = ui.style().as_ref().clone();
    let key = popup_id.with("measured_size");
    if let Some(cached) = ctx.data(|data| data.get_temp::<MeasuredPopupSize>(key)) {
        if cached.still_matches(
            content,
            custom_open,
            &style,
            fonts,
            zoom_bits,
            pixels_per_point_bits,
        ) {
            return cached.size;
        }
    }

    // The largest natural row, capped to a menu's width so long rows wrap.
    let mut natural_w = 0.0_f32;
    for tab in ScaleTab::ALL {
        let size = measure_mode(&ctx, &style, host, picker, tab, custom_open, popup_id, None);
        natural_w = natural_w.max(size.x);
    }
    let width = natural_w.clamp(150.0, style.spacing.menu_width.max(150.0));
    let mut height = 0.0_f32;
    for tab in ScaleTab::ALL {
        let size = measure_mode(
            &ctx,
            &style,
            host,
            picker,
            tab,
            custom_open,
            popup_id,
            Some(width),
        );
        height = height.max(size.y);
    }
    let size = egui::vec2(width, height);

    ctx.data_mut(|data| {
        data.insert_temp(
            key,
            MeasuredPopupSize {
                content,
                custom_open,
                zoom_bits,
                pixels_per_point_bits,
                style,
                fonts,
                size,
            },
        );
    });
    size
}

/// Lay out one tab in an invisible sizing area. Nothing is painted, nothing
/// takes input, and every widget id is salted away from the real pop-up.
#[allow(clippy::too_many_arguments)]
fn measure_mode(
    ctx: &egui::Context,
    style: &egui::Style,
    host: &dyn ScalePickerHost,
    picker: ScalePicker<'_>,
    tab: ScaleTab,
    custom_open: bool,
    popup_id: egui::Id,
    width: Option<f32>,
) -> egui::Vec2 {
    let measure_id = popup_id.with(("measure", tab, width.map(f32::to_bits)));
    let mut tab = tab;
    let mut picked = tab;
    let mut custom_input = custom_open.then(|| host.format_ratio(picker.ratio, false));
    let mut focus_pending = false;
    let mut selected_ratio = None;
    let mut edit_scales = false;
    let mut size = egui::Vec2::ZERO;
    egui::Area::new(measure_id)
        .order(crate::layers::Layer::Floating.order())
        .fixed_pos(egui::Pos2::ZERO)
        .movable(false)
        .interactable(false)
        .constrain(false)
        .sizing_pass(true)
        .show(ctx, |ui| {
            *ui.style_mut() = style.clone();
            // Plenty of room so nothing wraps unless a width says so; a sizing
            // pass keeps separators and justified rows from claiming all of it.
            ui.set_max_size(egui::vec2(10_000.0, 10_000.0));
            if let Some(width) = width {
                ui.set_max_width(width);
                ui.set_min_width(width);
            }
            popup_body(
                ui,
                host,
                picker,
                measure_id,
                true,
                &mut tab,
                &mut picked,
                &mut custom_input,
                &mut focus_pending,
                &mut selected_ratio,
                &mut edit_scales,
                width,
            );
            size = ui.min_size();
        });
    size
}

/// The trigger's rectangle and response. The face itself is painted by
/// [`paint_scale_face`]: here when closed, and over the joined tab when open
/// (the tab is painted after the pop-up, so its shadow cannot darken it).
fn scale_expander(
    ui: &mut egui::Ui,
    host: &dyn ScalePickerHost,
    text: &str,
    face_width: Option<f32>,
) -> egui::Response {
    const HEIGHT: f32 = 22.0;
    const CHEVRON_W: f32 = 16.0;

    let style = crate::dropdown::DropdownStyle::for_ui(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), host.value_font(ui), style.text);
    let size = egui::vec2(
        face_width.unwrap_or(8.0 + galley.size().x + 4.0 + CHEVRON_W),
        face_width.map_or(HEIGHT.max(galley.size().y + 4.0), |_| {
            ui.max_rect().height().max(HEIGHT)
        }),
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) && !open {
        // Closed, the trigger is its own rounded face; open, the joined tab
        // is (see `show`), and this would only be a second shade under it.
        let fill = if response.hovered() {
            style.control_fill_hovered
        } else {
            style.control_fill
        };
        ui.painter()
            .rect_filled(rect, f32::from(style.corner_radius), fill);
        paint_scale_face(ui, host, rect, text, false);
    }
    response
}

/// `text`, shortened until it fits a face `width` wide (the room beside the
/// chevron): spaces around the `=` go first, then everything after it.
fn fit_label(ui: &egui::Ui, host: &dyn ScalePickerHost, text: &str, width: f32) -> String {
    let room = (width - 8.0 - 4.0 - 16.0).max(1.0);
    let wide = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), host.value_font(ui), ui.visuals().text_color())
            .size()
            .x
    };
    if wide(text) <= room {
        return text.to_owned();
    }
    let tight = text.replace(" = ", "=");
    if wide(&tight) <= room {
        return tight;
    }
    let mut candidate = match text.split_once(" = ") {
        Some((head, _)) => head.to_owned(),
        None => text.to_owned(),
    };
    // Last step truncates by measured width so a wide head never overlaps the chevron.
    while wide(&candidate) > room && !candidate.is_empty() {
        candidate.pop();
    }
    candidate
}

/// The trigger's text and chevron, drawn on whatever face is under them.
fn paint_scale_face(
    ui: &mut egui::Ui,
    host: &dyn ScalePickerHost,
    rect: egui::Rect,
    text: &str,
    open: bool,
) {
    const CHEVRON_W: f32 = 16.0;
    let style = crate::dropdown::DropdownStyle::for_ui(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), host.value_font(ui), style.text);
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y * 0.5),
        galley,
        style.text,
    );
    host.paint_chevron(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - CHEVRON_W * 0.5 - 2.0, rect.center().y),
            egui::Vec2::splat(12.0),
        ),
        open,
        style.text,
    );
}

/// The joined tab's foot: the area its outline wraps around the trigger,
/// square on the side that meets the pop-up and rounded on the far side.
fn paint_foot(ui: &mut egui::Ui, button: egui::Rect, opens_upward: bool, fill: egui::Color32) {
    let far = egui::CornerRadius::same(FOOT_RADIUS as u8);
    let near = egui::CornerRadius::ZERO;
    let corners = if opens_upward {
        egui::CornerRadius {
            nw: near.nw,
            ne: near.ne,
            sw: far.sw,
            se: far.se,
        }
    } else {
        egui::CornerRadius {
            nw: far.nw,
            ne: far.ne,
            sw: near.sw,
            se: near.se,
        }
    };
    ui.painter()
        .rect_filled(button.expand2(FOOT_EXPAND), corners, fill);
}

#[cfg(test)]
mod tests;
