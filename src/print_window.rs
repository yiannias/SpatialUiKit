//! Print setup shared by hosts that provide their own source selection and unit parsing.
//! Adapted from SpatialDrawingBoard's print_dialog.rs, page.rs, and ecs/resources.rs.

mod paper_sizes;
pub use paper_sizes::{
    default_enabled_names, paper_size_label, paper_sizes_contents, render_paper_sizes_window,
    size_group, PaperSize, PrintSizeChoice, PAPER_SIZES_ZOOM_KEY,
};

/// Minimum printable stroke width, also used when line weights are off.
pub const HAIRLINE_MM: f64 = 0.05;

/// Stored as Fit or the denominator N of a 1:N scale.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PrintScale {
    Fit,
    Ratio(f64),
}

/// Area draws the print area in the preview; Page shows the final page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintView {
    Area,
    Page,
}

/// Output destination. `Printer` is a phase-4 control and stays disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintOutput {
    Pdf,
    Printer,
}

/// Output-only color choice shown in the setup column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PrintColorMode {
    AsDrawn,
    #[default]
    Grayscale,
    Black,
}

/// How entity line weights are resolved on the printed page (TASK-595).
///
/// `Scaled` is the existing A8 behavior (shrink stored weights with the sheet
/// output scale). `AsDrawn` keeps the stored weight, `Override` prints every
/// stroke at one chosen width and `Hairline` prints every stroke at the
/// thinnest width the print path can emit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PrintLineweightMode {
    AsDrawn,
    #[default]
    Scaled,
    Override,
    Hairline,
}

impl PrintLineweightMode {
    /// Output choices in menu order.
    pub const LABELS: &'static [(Self, &'static str)] = &[
        (Self::AsDrawn, "As drawn"),
        (Self::Scaled, "Scaled"),
        (Self::Override, "Override"),
        (Self::Hairline, "Hairline"),
    ];

    /// Whether stored weights follow the sheet output scale (A8). Only
    /// `Scaled` does; the other choices either keep or replace the weight.
    pub fn scales(self) -> bool {
        self == Self::Scaled
    }

    /// The single width every stroke takes when this choice replaces stored
    /// weights, in paper millimeters. `None` means keep each entity's own
    /// weight. Hairline deliberately resolves through the print path's own
    /// floor rather than a new hard-coded number.
    pub fn fixed_weight_mm(self, override_mm: f64) -> Option<f64> {
        match self {
            Self::AsDrawn | Self::Scaled => None,
            Self::Override => Some(override_mm.max(HAIRLINE_MM)),
            Self::Hairline => Some(HAIRLINE_MM),
        }
    }
}

fn default_line_weights() -> bool {
    true
}

fn default_paper_color() -> bool {
    true
}

fn default_lineweight_override_mm() -> f64 {
    0.18
}

/// The Print dialog's choices. Seeded from `UserSettings` when the dialog
/// opens, so it remembers the last print; the app writes the sticky parts
/// back to settings after the window closes.
pub struct PrintDialog {
    pub view: PrintView,
    pub scale: PrintScale,
    /// The five most recently typed print scales (1:N denominators), newest
    /// first. Per-machine, not part of the drawing; seeded from `UserSettings`.
    pub recent_custom_scales: Vec<f64>,
    /// Open text entry for a custom scale picked from the Scale list.
    pub custom_scale_input: Option<String>,
    /// Output-only color choice shown in the setup column.
    pub color_mode: PrintColorMode,
    /// Print in the sheet's paper color. Off forces black output (TASK-595).
    pub paper_color: bool,
    /// Include entity line weights in the output. Off prints every line thin.
    pub line_weights: bool,
    /// How line weights are resolved when they are on (TASK-595).
    pub lineweight_mode: PrintLineweightMode,
    /// The editable width used by [`PrintLineweightMode::Override`], in paper
    /// millimeters. Defaults to 0.18 mm.
    pub lineweight_override_mm: f64,
    pub output: PrintOutput,
    /// Landscape orientation for the chosen paper. Saved by
    /// the host. Choosing Portrait clears it.
    pub landscape: bool,
    /// Every size the size editor lists, in display order: the standard
    /// sizes first, then the user's custom sizes.
    pub sizes: Vec<PrintSizeChoice>,
    /// The standard sizes the user has enabled (checkboxes in the editor).
    /// Kept as names so a renamed standard size cannot silently re-enable.
    pub enabled_standard: Vec<String>,
    /// Custom paper sizes shown in the Paper size list (app-wide setting).
    pub enabled_custom: Vec<String>,
    /// Index into `sizes` of the chosen paper.
    pub chosen: usize,
    pub centered: bool,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    /// The size editor is shown inline under the Paper size row.
    pub editing_sizes: bool,
    /// The Paper Sizes window's search text (TASK-186 slice 2).
    pub sizes_filter: String,
    /// The user asked the preview to fit the drawing (the app owns the
    /// preview camera; this is a one-shot request).
    pub zoom_extents_requested: bool,
    /// Set by the "From selection" pod button; the app fits the print area to
    /// the selected objects and clears it.
    pub from_selection_requested: bool,
    /// Area drawing mode: the next drag in the preview defines the print
    /// area rectangle (orthogonal by construction).
    pub drawing_area: bool,
    /// The in-progress or last drawn print area, in world coordinates:
    /// `((min_x, min_y), (max_x, max_y))`. `None` until the user draws one.
    pub area_rect: Option<((f64, f64), (f64, f64))>,
    /// Index of the print-area grip currently being dragged, if any.
    pub dragging_area_grip: Option<usize>,
    /// Original area bounds for the active grip drag, kept fixed so each
    /// pointer update is measured from the same opposite edges.
    pub dragging_area_grip_origin: Option<((f64, f64), (f64, f64))>,
    /// New custom size being typed in the editor.
    pub custom_name: String,
    pub custom_width_mm: String,
    pub custom_height_mm: String,
    /// Existing app-wide custom paper being edited in the size window.
    pub editing_custom_index: Option<usize>,
    /// One-line note from the last validation (e.g. the fallback message).
    pub notice: Option<String>,
    /// Whether `notice` reports a failure (shown as an error).
    pub notice_is_error: bool,
    /// A PDF job is running: the dialog shows it and Print is disabled
    /// (the spec's "while Page is rendering, show progress").
    pub busy: bool,
    /// The last print on this machine, for "Same as last print" (set by the app).
    pub last_print: Option<LastPrint>,
    /// The setup that Same as last print replaced, for Ctrl+Z in the window.
    pub before_last_print: Option<LastPrint>,
}

/// The setup of the last print, kept app-wide so "Same as last print" (key P)
/// can copy it onto another source. It never carries Source or area.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LastPrint {
    pub size_name: String,
    pub landscape: bool,
    pub scale: PrintScale,
    /// The last chosen output color mode.
    #[serde(default)]
    pub color_mode: PrintColorMode,
    /// Whether the last print kept paper color.
    #[serde(default = "default_paper_color")]
    pub paper_color: bool,
    /// Whether to retain entity line weights.
    #[serde(default = "default_line_weights")]
    pub line_weights: bool,
    /// How the last print resolved line weights.
    #[serde(default)]
    pub lineweight_mode: PrintLineweightMode,
    /// The last Override width, in paper millimeters.
    #[serde(default = "default_lineweight_override_mm")]
    pub lineweight_override_mm: f64,
    pub centered: bool,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
}

impl LastPrint {
    /// The hover line: `ARCH D · Landscape · 1:1`.
    pub fn summary(&self) -> String {
        let orientation = if self.landscape {
            "Landscape"
        } else {
            "Portrait"
        };
        format!(
            "{} · {} · {} · {}",
            self.size_name,
            orientation,
            scale_label(self.scale),
            if self.paper_color {
                match self.color_mode {
                    PrintColorMode::AsDrawn => "As drawn",
                    PrintColorMode::Grayscale => "Grayscale",
                    PrintColorMode::Black => "Black",
                }
            } else {
                "Black"
            }
        )
    }
}

impl PrintDialog {
    /// The output color mode after the paper-color switch is applied. Off
    /// means no color at all, whatever the As drawn / Grayscale / Black choice
    /// says; the choice is kept so turning color back on restores it.
    pub fn effective_color_mode(&self) -> PrintColorMode {
        if self.paper_color {
            self.color_mode
        } else {
            PrintColorMode::Black
        }
    }

    /// Whether stored weights shrink with the sheet output scale (A8). Off or
    /// any replacement choice makes this false.
    pub fn scales_lineweights(&self) -> bool {
        self.line_weights && self.lineweight_mode.scales()
    }

    /// If line weights are replaced rather than kept, the one width every
    /// stroke takes in paper millimeters. Off prints every line thin, using
    /// the same hairline floor as the Hairline choice.
    pub fn fixed_lineweight_mm(&self) -> Option<f64> {
        if !self.line_weights {
            Some(HAIRLINE_MM)
        } else {
            self.lineweight_mode
                .fixed_weight_mm(self.lineweight_override_mm)
        }
    }

    /// This dialog's current setup as a last-print record.
    pub fn last_print_record(&self) -> Option<LastPrint> {
        let size = self.sizes.get(self.chosen)?;
        Some(LastPrint {
            size_name: size.name.clone(),
            landscape: self.landscape,
            scale: self.scale,
            color_mode: self.color_mode,
            paper_color: self.paper_color,
            line_weights: self.line_weights,
            lineweight_mode: self.lineweight_mode,
            lineweight_override_mm: self.lineweight_override_mm,
            centered: self.centered,
            offset_x_mm: self.offset_x_mm,
            offset_y_mm: self.offset_y_mm,
        })
    }

    /// [`Self::apply_last_print`], remembering what it replaced so Ctrl+Z in
    /// the window can restore it.
    pub fn apply_last_print_undoably(&mut self, last: &LastPrint) -> bool {
        let before = self.last_print_record();
        let applied = self.apply_last_print(last);
        if applied {
            self.before_last_print = before;
        }
        applied
    }

    /// Restores the setup Same as last print replaced. False when there is
    /// nothing to restore.
    pub fn undo_last_print_apply(&mut self) -> bool {
        match self.before_last_print.take() {
            Some(before) => self.apply_last_print(&before),
            None => false,
        }
    }

    /// Copies `last` onto this dialog (not Source or area). False when its
    /// paper size no longer exists, in which case nothing changes.
    pub fn apply_last_print(&mut self, last: &LastPrint) -> bool {
        let Some(index) = self.sizes.iter().position(|s| s.name == last.size_name) else {
            return false;
        };
        self.chosen = index;
        self.landscape = last.landscape;
        self.scale = last.scale;
        self.color_mode = last.color_mode;
        self.paper_color = last.paper_color;
        self.line_weights = last.line_weights;
        self.lineweight_mode = last.lineweight_mode;
        self.lineweight_override_mm = last.lineweight_override_mm;
        self.centered = last.centered;
        self.offset_x_mm = last.offset_x_mm;
        self.offset_y_mm = last.offset_y_mm;
        true
    }
}

impl PrintDialog {
    /// Seeds the dialog from the current document and the per-machine
    /// settings. `standard` is `PaperSize::standard_sizes()`; `custom` is
    /// the user's own sizes (name, width, height); `enabled` is the stored
    /// enabled-standard names (empty falls back to the starting set).
    pub fn seed(
        standard: &[PaperSize],
        custom: &[(String, f64, f64)],
        enabled: &[String],
        sticky_landscape: bool,
        chosen: Option<&PaperSize>,
    ) -> Self {
        let enabled = if enabled.is_empty() {
            default_enabled_names()
        } else {
            enabled.to_vec()
        };
        let mut sizes: Vec<PrintSizeChoice> =
            standard.iter().map(PrintSizeChoice::from_paper).collect();
        sizes.extend(
            custom
                .iter()
                .map(|(name, width_mm, height_mm)| PrintSizeChoice {
                    name: name.clone(),
                    width_mm: *width_mm,
                    height_mm: *height_mm,
                    standard: false,
                }),
        );
        let chosen = chosen
            .and_then(|paper| {
                sizes.iter().position(|size| {
                    size.name == paper.name.clone().unwrap_or_default()
                        || ((size.width_mm - paper.width_mm).abs() < 1e-9
                            && (size.height_mm - paper.height_mm).abs() < 1e-9)
                })
            })
            .unwrap_or(0);
        Self {
            view: PrintView::Area,
            scale: PrintScale::Fit,
            recent_custom_scales: Vec::new(),
            custom_scale_input: None,
            color_mode: PrintColorMode::Grayscale,
            paper_color: true,
            line_weights: true,
            lineweight_mode: PrintLineweightMode::Scaled,
            lineweight_override_mm: 0.18,
            output: PrintOutput::Pdf,
            landscape: sticky_landscape,
            sizes,
            enabled_standard: enabled,
            enabled_custom: custom.iter().map(|(name, _, _)| name.clone()).collect(),
            chosen,
            centered: true,
            offset_x_mm: 0.0,
            offset_y_mm: 0.0,
            editing_sizes: false,
            sizes_filter: String::new(),
            zoom_extents_requested: false,
            from_selection_requested: false,
            drawing_area: false,
            area_rect: None,
            dragging_area_grip: None,
            dragging_area_grip_origin: None,
            custom_name: String::new(),
            custom_width_mm: String::new(),
            custom_height_mm: String::new(),
            editing_custom_index: None,
            notice: None,
            notice_is_error: false,
            busy: false,
            last_print: None,
            before_last_print: None,
        }
    }

    /// Seeds explicit custom-size visibility when the saved setting exists;
    /// `None` keeps every existing custom size enabled for older settings.
    #[allow(clippy::too_many_arguments)]
    pub fn seed_with_custom_visibility(
        standard: &[PaperSize],
        custom: &[(String, f64, f64)],
        enabled_standard: &[String],
        enabled_custom: Option<&[String]>,
        sticky_landscape: bool,
        chosen: Option<&PaperSize>,
    ) -> Self {
        let mut dialog = Self::seed(standard, custom, enabled_standard, sticky_landscape, chosen);
        if let Some(enabled_custom) = enabled_custom {
            dialog.enabled_custom = enabled_custom.to_vec();
        }
        dialog
    }

    /// Enabled sizes in display order. If none match, offer every available size.
    pub fn enabled_indices(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .sizes
            .iter()
            .enumerate()
            .filter(|(_, size)| {
                if size.standard {
                    self.enabled_standard.iter().any(|n| n == &size.name)
                } else {
                    self.enabled_custom.iter().any(|n| n == &size.name)
                }
            })
            .map(|(index, _)| index)
            .collect();
        if out.is_empty() {
            out = (0..self.sizes.len()).collect();
        }
        out
    }

    /// The chosen size, if it is still enabled; otherwise the first enabled
    /// size, and `notice` explains the fallback.
    pub fn resolved(&mut self) -> Option<usize> {
        let enabled = self.enabled_indices();
        let fallback = *enabled.first()?;
        if enabled.contains(&self.chosen) {
            return Some(self.chosen);
        }
        self.notice = Some(format!(
            "The size in use is no longer enabled; switched to {}.",
            self.sizes[fallback].name
        ));
        self.chosen = fallback;
        Some(fallback)
    }

    /// Resolve a disabled choice before orienting the sheet for output.
    pub fn paper(&mut self) -> Option<PaperSize> {
        let index = self.resolved()?;
        let size = &self.sizes[index];
        let mut paper = size.paper();
        // The stored standard sizes are landscape base dimensions, and a
        // custom size may be entered either way round, so orientation is
        // enforced by dimension rather than assumed from the entry.
        let is_landscape = paper.width_mm >= paper.height_mm;
        if self.landscape != is_landscape {
            std::mem::swap(&mut paper.width_mm, &mut paper.height_mm);
        }
        Some(paper)
    }
}

/// Named scales in the Scale list, as (label, 1:N denominator).
const METRIC_SCALES: [(&str, f64); 9] = [
    ("1:1", 1.0),
    ("1:2", 2.0),
    ("1:5", 5.0),
    ("1:10", 10.0),
    ("1:20", 20.0),
    ("1:50", 50.0),
    ("1:100", 100.0),
    ("1:200", 200.0),
    ("1:500", 500.0),
];

const IMPERIAL_SCALES: [(&str, f64); 7] = [
    ("1/4\" = 1'-0\"", 48.0),
    ("1:1", 1.0),
    ("1/8\" = 1'-0\"", 96.0),
    ("1/2\" = 1'-0\"", 24.0),
    ("1\" = 1'-0\"", 12.0),
    ("1:50", 50.0),
    ("1:100", 100.0),
];

/// Presets in menu order for the active unit system.
pub fn named_scales(imperial: bool) -> &'static [(&'static str, f64)] {
    if imperial {
        &IMPERIAL_SCALES
    } else {
        &METRIC_SCALES
    }
}

/// Resolve a saved denominator to its named or custom display text.
pub fn scale_label(scale: PrintScale) -> String {
    match scale {
        PrintScale::Fit => "Fit".into(),
        PrintScale::Ratio(denominator) => IMPERIAL_SCALES
            .iter()
            .chain(METRIC_SCALES.iter())
            .find(|(_, named_denominator)| (*named_denominator - denominator).abs() < 1e-9)
            .map(|(label, _)| (*label).to_string())
            .unwrap_or_else(|| custom_scale_label(denominator)),
    }
}

/// The five typed scales kept in the pull-down, newest first. A per-machine
/// printing convenience like custom paper sizes, never document data.
pub const MAX_RECENT_CUSTOM_SCALES: usize = 5;

/// Sanitize a persisted recent-custom-scale list with the same tolerance-aware
/// front-first rule used while typing. A hand-edited settings file can contain
/// near-duplicates or values larger than any drafting scale; neither should
/// produce two rows that look identical or a misleading denominator label.
pub fn normalize_recent_custom_scales(saved: Vec<f64>) -> Vec<f64> {
    let mut list: Vec<f64> = Vec::with_capacity(saved.len().min(MAX_RECENT_CUSTOM_SCALES));
    for denominator in saved {
        if !denominator.is_finite() || denominator <= 0.0 {
            continue;
        }
        if list.iter().any(|kept| (*kept - denominator).abs() <= 1e-9) {
            continue;
        }
        list.push(denominator);
        if list.len() == MAX_RECENT_CUSTOM_SCALES {
            break;
        }
    }
    list
}

/// Dedup and cap a recent-custom-scale list through the one most-recent-first
/// rule shared with settings load (`normalize_recent_custom_scales`).
fn remember_custom_scale(list: &mut Vec<f64>, denominator: f64) {
    let mut saved = std::mem::take(list);
    saved.insert(0, denominator);
    *list = normalize_recent_custom_scales(saved);
}

/// A recent scale is always labeled as a custom one, even when its number
/// also happens to match a named scale in the list.
fn custom_scale_label(denominator: f64) -> String {
    if denominator.fract() == 0.0 && denominator <= u64::MAX as f64 {
        format!("Custom: 1:{}", denominator as u64)
    } else {
        format!("Custom: 1:{denominator}")
    }
}

/// Takes what a drafter typed (`1:40`, `40`, `1/4" = 1'-0"`), already read by
/// the host into the 1:N denominator `PrintScale::Ratio`
/// stores, and remembers it for the pull-down.
pub fn commit_custom_scale(dialog: &mut PrintDialog, parsed: Option<f64>) -> bool {
    let Some(denominator) = parsed else {
        return false;
    };
    if !denominator.is_finite() || denominator <= 0.0 {
        return false;
    }
    dialog.scale = PrintScale::Ratio(denominator);
    remember_custom_scale(&mut dialog.recent_custom_scales, denominator);
    true
}

/// One scale menu row, including group headings and the custom prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleChoice {
    /// Display text, including the drawing scale hint when applicable.
    pub label: String,
    /// Absent for headings and the custom entry prompt.
    pub value: Option<PrintScale>,
    /// Headings cannot be selected.
    pub heading: bool,
}

/// Fit, the named scales with the unit format's drafting equations, then the
/// typed recents and the selectable Custom row. Headings (including the
/// "Custom: Recent" group) are never selectable.
pub fn scale_choices(dialog: &PrintDialog, imperial: bool) -> Vec<ScaleChoice> {
    let mut choices = vec![ScaleChoice {
        label: "Fit".into(),
        value: Some(PrintScale::Fit),
        heading: false,
    }];
    for (label, denominator) in named_scales(imperial) {
        let label = if (denominator - 48.0).abs() < 1e-9 {
            format!("{label}    drawing scale")
        } else {
            (*label).to_owned()
        };
        choices.push(ScaleChoice {
            label,
            value: Some(PrintScale::Ratio(*denominator)),
            heading: false,
        });
    }
    if !dialog.recent_custom_scales.is_empty() {
        choices.push(ScaleChoice {
            label: "Custom: Recent".into(),
            value: None,
            heading: true,
        });
        for denominator in &dialog.recent_custom_scales {
            choices.push(ScaleChoice {
                label: custom_scale_label(*denominator),
                value: Some(PrintScale::Ratio(*denominator)),
                heading: false,
            });
        }
    }
    choices.push(ScaleChoice {
        label: "Custom…".into(),
        value: None,
        heading: false,
    });
    choices
}

#[cfg(test)]
mod tests;

/// Host services used by print controls. All lengths cross this boundary in millimeters.
pub trait PrintHost {
    /// Include any field claim that survives focus loss in the editor viewport.
    fn paper_sizes_keyboard_taken(&self, ctx: &egui::Context) -> bool {
        ctx.egui_wants_keyboard_input()
    }
    /// Use the document's precision and optional unit suffix for paper dimensions.
    fn length_text(&self, mm: f64, suffix: bool) -> String;
    /// Accept the same unit expressions as the host's length fields.
    fn parse_length(&self, text: &str) -> Option<f64>;
    /// Unit shown beside custom size fields.
    fn unit_word(&self) -> &'static str;
    /// Resolve the host's heading face at the requested size.
    fn heading_font(&self, ui: &egui::Ui, size: f32) -> egui::FontId;
    /// Color for text actions in the paper list.
    fn accent(&self, ui: &egui::Ui) -> egui::Color32 {
        crate::interface_tokens::interface_colors(ui.ctx()).highlight
    }
    /// Hosts can distinguish the close control from text actions.
    fn tool_accent(&self, ui: &egui::Ui) -> egui::Color32 {
        self.accent(ui)
    }
}

mod window;
pub use window::{
    render_window, render_window_header, AreaOptions, MainPrintHost, PaperSizesWindow,
    PrintOutcome, PRINT_TAB_ZOOM_KEY,
};

fn bold_heading(ui: &egui::Ui, text: &str, font: egui::FontId) -> egui::RichText {
    egui::RichText::new(text)
        .font(font)
        .color(ui.visuals().strong_text_color())
}

fn solid_scroll_style(ui: &mut egui::Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    *scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = crate::manager_window::SCROLL_BAR;
    scroll.dormant_background_opacity = 1.0;
    scroll.dormant_handle_opacity = 1.0;
    scroll.active_background_opacity = 1.0;
    scroll.active_handle_opacity = 1.0;
}
