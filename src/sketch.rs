//! Sketch-style widgets: a selectable list with thumbnails, framed regions,
//! pill buttons and the hover actions on a preview tile.
//!
//! Generic over the host: nothing here names a document, a style or an ECS
//! type, so any app can draw the same list, tile and button chrome. Callers
//! that need a renderer-specific preview keep that half in their own module
//! and pass in a paint closure.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// The theme's interface colours, which the sketch-space widgets paint with
/// (SDB TASK-384): the published theme's, or the built-in Dark ones.
pub fn colors(ui: &egui::Ui) -> crate::interface_tokens::InterfaceColors {
    crate::interface_tokens::interface_colors(ui.ctx())
}

/// The one outline every row control wears (One Look, Chris 2026-12-12): the
/// theme's `field_border`. The built-in Light theme has no interface colours,
/// and [`colors`] answers Dark's for it, so it takes the platform's line.
pub fn control_line(ui: &egui::Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui).map_or_else(
        || ui.visuals().widgets.noninteractive.bg_stroke.color,
        |c| c.field_border,
    )
}

/// The fill of a box the user types in; see [`control_line`] for Light.
pub fn field_fill(ui: &egui::Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().extreme_bg_color, |c| c.field)
}

/// Colors taken from the sketch's fills and borders. Color stays out of the
/// chrome: only previews, color chips and the selection use it.
///
/// Since SDB TASK-384 these are the built-in Dark values of the theme's
/// interface tokens, kept for source compatibility; the widgets here paint
/// with [`colors`] (the theme in force) instead.
pub mod palette {
    use crate::interface_tokens::InterfaceColors;
    use egui::Color32;
    /// Window background (sketch `1E1E23`).
    pub const WINDOW_BG: Color32 = crate::theme::DARK_SURFACE_BACKGROUND;
    /// Frame outlines (sketch `3C3C3D`).
    pub const FRAME: Color32 = InterfaceColors::DARK.frame;
    /// Headings and muted labels (`#8A8B93`, 2026-11-09 theming pass).
    pub const MUTED: Color32 = InterfaceColors::DARK.text_muted;
    /// Values, style names and field text.
    pub const BRIGHT: Color32 = InterfaceColors::DARK.text_strong;
    /// Field outlines, the hairline grey `#4A4B52`.
    pub const FIELD_BORDER: Color32 = InterfaceColors::DARK.field_border;
    /// Secondary button chip fill (`#2E2F35`).
    pub const BUTTON: Color32 = InterfaceColors::DARK.chip;
    /// Hovered button chip.
    pub const BUTTON_HOVER: Color32 = InterfaceColors::DARK.chip_hover;
    /// Pressed button chip.
    pub const BUTTON_PRESSED: Color32 = InterfaceColors::DARK.chip_pressed;
    /// Text-entry field fill: lighter than the card.
    pub const FIELD: Color32 = InterfaceColors::DARK.field;
    /// List selection bar: brightness, not the accent.
    pub const SELECTED: Color32 = InterfaceColors::DARK.chip_hover;
    /// Text of a destructive button (Delete).
    pub const DANGER_TEXT: Color32 = InterfaceColors::DARK.error;
    /// Corner radius, in screen points, of chips, fields and the selection bar.
    pub const CHIP_RADIUS: u8 = 5;
    /// Primary button fill and the list selection bar (sketch `557EAF`).
    pub const PRIMARY: Color32 = InterfaceColors::DARK.primary;
    /// The hover pill on a preview tile (sketch `6B6B6B`, near-black edge).
    pub const PILL: Color32 = InterfaceColors::DARK.pill;
    /// Outline of the hover pill, near-black so it reads on the tile.
    pub const PILL_EDGE: Color32 = InterfaceColors::DARK.pill_edge;
    /// Tile and field backgrounds.
    pub const TILE_BG: Color32 = InterfaceColors::DARK.well;
}

/// The sketch's text sizes are 20 pt on a 1618-pt-wide window; drawn at full
/// size they crowd the 24 pt row pitch the sketch also uses, so text is set
/// a little smaller than drawn. Geometry is not scaled by this.
///
/// Do not use this to make manager text smaller: the host fits its sketch
/// frame so manager body text equals `TextStyle::Body` at this ratio (SDB's
/// `scaling_calibration` test), so the managers follow the app-wide baseline
/// in [`crate::theme::apply_text_scale`]. A 2026-11-09 attempt at 0.86 made
/// the managers smaller than the Properties panel and was reverted.
const FONT_RATIO: f32 = 0.95;

/// Maps the sketch's coordinate grid onto the window.
///
/// Built once per frame from the window's content rect by [`Self::fit`]. The
/// scale is uniform, so everything (fonts included) keeps the sketch's
/// proportions at any window size.
#[derive(Clone, Copy, Debug)]
pub struct SketchFrame {
    /// Top-left corner of the sketch, in screen points.
    pub origin: Pos2,
    /// Uniform factor from sketch units to screen points.
    pub scale: f32,
}

impl SketchFrame {
    /// Fits a `design`-sized sketch into `available`, anchored top-left.
    pub fn fit(available: Rect, design: Vec2) -> Self {
        let scale = (available.width() / design.x)
            .min(available.height() / design.y)
            .max(0.25);
        Self {
            origin: available.min,
            scale,
        }
    }
    /// Maps a sketch-space point to screen space.
    pub fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, y) * self.scale
    }
    /// Maps a sketch-space rectangle (x, y, width, height) to screen space.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.pos(x, y), Vec2::new(w, h) * self.scale)
    }
    /// Scales a sketch-space length to screen points.
    pub fn len(&self, v: f32) -> f32 {
        v * self.scale
    }
    /// A proportional font for a sketch text size (20 for body, 14 for small).
    pub fn font(&self, sketch_size: f32) -> FontId {
        FontId::proportional(sketch_size * FONT_RATIO * self.scale)
    }
    /// Scales a sketch-space corner radius to a whole-pixel `CornerRadius`.
    pub fn radius(&self, r: f32) -> CornerRadius {
        CornerRadius::same(self.len(r).round().clamp(0.0, 255.0) as u8)
    }
}

/// A rounded frame with an optional heading sitting just above its top edge,
/// as the sketch draws its titled panels.
pub fn framed_region(ui: &egui::Ui, sk: &SketchFrame, frame: Rect, heading: Option<&str>) {
    let painter = ui.painter();
    painter.rect_stroke(
        frame,
        sk.radius(12.0),
        Stroke::new(1.0, colors(ui).frame),
        StrokeKind::Inside,
    );
    if let Some(heading) = heading {
        painter.text(
            frame.left_top() + Vec2::new(sk.len(8.0), -sk.len(4.0)),
            Align2::LEFT_BOTTOM,
            heading,
            sk.font(20.0),
            colors(ui).text_muted,
        );
    }
}

/// Shortens `text` to fit `max_width` by cutting out its middle
/// ("Very long hat….ttern name"), so both a style's family prefix and its
/// distinguishing suffix stay readable.
/// Middle-ellipsis truncation, as a pure function of a width measurer.
///
/// The head and the tail of the string stay visible and a single `…` stands in
/// for the middle, which is what Chris asked for (2026-09-30) and why this is
/// shared: a truncated tail hides *which* item it is, and in the Help command
/// reference and the Library Manager conflict view the ends are the identifying
/// parts. "Mac-style" and "Always 12345" survive; "SomeVeryLongCategoryName…"
/// would not.
///
/// **Separated from [`truncate_middle`] so the algorithm is testable.** The
/// painter-based version needs a live `egui::Ui` -- a `Context`, a pass, and in
/// practice a GPU -- so its behaviour could not be checked by a normal
/// `cargo test`. Passing the measurer in means the whole algorithm, including
/// the awkward cases, is covered by ordinary unit tests: see
/// `truncate_middle_with_keeps_both_ends` and friends.
///
/// There is exactly one implementation of this. Do not add a second truncator
/// for a new panel; pass a measurer here.
pub fn truncate_middle_with(text: &str, max_width: f32, width: impl Fn(&str) -> f32) -> String {
    if width(text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let head = keep.div_ceil(2);
        let tail = keep / 2;
        let candidate: String = chars[..head]
            .iter()
            .chain(std::iter::once(&'…'))
            .chain(chars[chars.len() - tail..].iter())
            .collect();
        if width(&candidate) <= max_width {
            return candidate;
        }
    }
    "…".to_owned()
}

/// Truncate at the **end**, keeping a prefix: `"XREFRESHALL…"`, not `"XRE…XD"`.
///
/// The counterpart to [`truncate_middle_with`], for the columns where a middle
/// ellipsis is wrong. A hotkey or a command alias is a literal thing the reader
/// types or presses, so the *end* is the identifying part and must survive — but
/// unlike a filename it must also never be split through the middle, which is
/// what makes the middle form unusable here.
///
/// Exists because the Command Reference panel's first draft "clipped" overflowing cells by
/// painting the full string with a trailing `…` appended, which is not clipping
/// at all: the neighbour column's text was overpainted and the row read
/// `XREFRESHALLXDload`. Anything that has to fit in a cell needs a real
/// measurement here, not a shorter string.
pub fn truncate_end_with(text: &str, max_width: f32, width: impl Fn(&str) -> f32) -> String {
    if width(text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let candidate: String = chars[..keep].iter().chain(std::iter::once(&'…')).collect();
        if width(&candidate) <= max_width {
            return candidate;
        }
    }
    "…".to_owned()
}

/// `truncate_middle_with`, measured with the real font through the painter.
pub fn truncate_middle(ui: &egui::Ui, text: &str, font: &FontId, max_width: f32) -> String {
    truncate_middle_with(text, max_width, |s| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

/// Paint `text` left-aligned in `rect`, middle-truncated to fit, with the **full**
/// text on hover. Returns what was painted, so a caller can assert on it.
///
/// The tooltip is not optional decoration: a truncated string is unreadable by
/// construction, so a panel that truncates without it has hidden information with
/// no way back to it. Doing both in one function is what stops the second half
/// being forgotten at a call site.
pub fn paint_truncated_middle(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    font: &FontId,
    color: Color32,
) -> String {
    let shown = truncate_middle(ui, text, font, rect.width());
    let galley = ui
        .painter()
        .layout_no_wrap(shown.clone(), font.clone(), color);
    ui.painter().galley(
        egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    if shown != text {
        ui.interact(
            rect,
            ui.scope_id().with(("truncated_middle", text)),
            Sense::hover(),
        )
        .on_hover_text(text.to_owned());
    }
    shown
}

/// How the style list shows its entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StyleListMode {
    #[default]
    /// Plain text rows, one name per line.
    List,
    /// Thumbnail previews instead of text rows.
    Thumbnails,
}

/// The closure that paints a [`StyleListRow`]'s thumbnail into the given rect.
/// Named so the row's field type stays readable; the lifetime ties the closure
/// to whatever the host borrows while painting.
pub type ThumbnailPaint<'a> = Box<dyn Fn(&egui::Ui, Rect) + 'a>;

/// One entry in a [`style_list`].
pub struct StyleListRow<'a> {
    /// The name shown on the row.
    pub name: &'a str,
    /// Paints this row's thumbnail cell in [`StyleListMode::Thumbnails`], and is
    /// ignored in [`StyleListMode::List`].
    ///
    /// A closure rather than a swatch colour or a fixed preview type: a thumbnail
    /// is whatever makes a row recognisable at 80 pt, and only the panel that
    /// owns the row knows what that is. A hatch row paints its own line geometry;
    /// a text row paints a glyph run in its own typeface.
    ///
    /// `None` leaves the empty outlined square, which is what the sketch uses for
    /// the `none` and `...new` rows -- they name an absence, so there is nothing
    /// to draw.
    pub thumbnail: Option<ThumbnailPaint<'a>>,
    /// Draw the name in italics -- for an entry the user cannot change (a
    /// built-in).
    pub italic: bool,
    /// The entry has unapplied changes: the shared changed dot after its name
    /// (see [`crate::style_list::UNSAVED_HINT`]). Off by default, so a row
    /// that does not ask looks exactly as it did before.
    pub unsaved: bool,
}

impl<'a> StyleListRow<'a> {
    /// A row with no thumbnail of its own: `none`, `...new`, and any style whose
    /// preview cannot be built. Renders as the sketch's empty outlined square.
    pub fn plain(name: &'a str) -> Self {
        Self {
            name,
            thumbnail: None,
            italic: false,
            unsaved: false,
        }
    }

    /// A row whose thumbnail the caller paints.
    pub fn with_thumbnail(name: &'a str, paint: impl Fn(&egui::Ui, Rect) + 'a) -> Self {
        Self {
            name,
            thumbnail: Some(Box::new(paint)),
            italic: false,
            unsaved: false,
        }
    }

    /// This row's name in italics.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// The entry has unapplied changes: a dot after its name, with the
    /// [`crate::style_list::UNSAVED_HINT`] hint on the dot.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }
}

/// What happened in a [`style_list`] this frame.
#[derive(Default)]
pub struct StyleListResponse {
    /// Index of the row clicked this frame.
    pub clicked: Option<usize>,
    /// Index of the row double-clicked this frame.
    pub double_clicked: Option<usize>,
    /// Index of the row right-clicked this frame.
    pub secondary_clicked: Option<usize>,
    /// First and last row the viewport showed, as indices into the `rows` slice
    /// [`style_list`] was given -- `None` for an empty list.
    ///
    /// Reported because a caller whose rows cost something to *prepare* needs to
    /// know what was on screen: painting alone tells it nothing, and every flick
    /// of the scrollbar lands on cells that were culled and so never prepared.
    pub shown: Option<(usize, usize)>,
}

/// The style list inside `frame`: one row per entry, the selected row on a
/// full-width blue bar, or a grid of swatches in thumbnail mode. Rows scroll
/// when they overflow the frame.
pub fn style_list(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    frame: Rect,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    mode: StyleListMode,
) -> StyleListResponse {
    let mut out = StyleListResponse::default();
    let font = sk.font(20.0);
    let inner = Rect::from_min_max(
        frame.min + Vec2::new(sk.len(8.0), sk.len(30.0)),
        frame.max - Vec2::new(sk.len(4.0), sk.len(8.0)),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("style_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut visible: Option<(usize, usize)> = None;
                let mut note_visible = |index: usize| {
                    visible = Some(match visible {
                        Some((first, _)) => (first.min(index), index),
                        None => (index, index),
                    });
                };
                match mode {
                    StyleListMode::List => {
                        let row_h = sk.len(24.2);
                        let width = ui.available_width();
                        for (index, row) in rows.iter().enumerate() {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                            crate::style_list::reveal(ui, index, rect);
                            if ui.is_rect_visible(rect) {
                                note_visible(index);
                            }
                            let is_selected = selected == Some(index);
                            if is_selected {
                                ui.painter().rect_filled(
                                    rect.shrink2(Vec2::new(sk.len(2.0), 0.0)),
                                    CornerRadius::same(palette::CHIP_RADIUS),
                                    colors(ui).chip_hover,
                                );
                            } else if response.hovered() {
                                ui.painter().rect_filled(
                                    rect.shrink2(Vec2::new(sk.len(2.0), 0.0)),
                                    sk.radius(12.0),
                                    colors(ui).row_hover,
                                );
                            }
                            let text_x = rect.left() + sk.len(10.0);
                            let dot_room = if row.unsaved {
                                sk.len(crate::style_list::DOT_ROOM)
                            } else {
                                0.0
                            };
                            let shown = truncate_middle(
                                ui,
                                row.name,
                                &font,
                                rect.right() - text_x - sk.len(8.0) - dot_room,
                            );
                            let name_w = row.unsaved.then(|| {
                                ui.painter()
                                    .layout_no_wrap(
                                        shown.clone(),
                                        font.clone(),
                                        colors(ui).text_strong,
                                    )
                                    .size()
                                    .x
                            });
                            if row.italic {
                                let galley =
                                    ui.painter()
                                        .layout_job(egui::text::LayoutJob::single_section(
                                            shown,
                                            egui::TextFormat {
                                                font_id: font.clone(),
                                                color: colors(ui).text_strong,
                                                italics: true,
                                                ..Default::default()
                                            },
                                        ));
                                ui.painter().galley(
                                    Pos2::new(text_x, rect.center().y - galley.size().y / 2.0),
                                    galley,
                                    colors(ui).text_strong,
                                );
                            } else {
                                ui.painter().text(
                                    Pos2::new(text_x, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    shown.clone(),
                                    font.clone(),
                                    colors(ui).text_strong,
                                );
                            }
                            let mut over_dot = false;
                            if row.unsaved {
                                let center = Pos2::new(
                                    text_x
                                        + name_w.expect("measured for an unsaved row")
                                        + sk.len(crate::style_list::DOT_GAP),
                                    rect.center().y,
                                );
                                over_dot = crate::style_list::paint_unsaved_dot(
                                    ui,
                                    index,
                                    center,
                                    sk.len(crate::style_list::DOT_SLOT),
                                )
                                .hovered();
                            }
                            if response.clicked() {
                                out.clicked = Some(index);
                            }
                            if response.double_clicked() {
                                out.double_clicked = Some(index);
                            }
                            if response.secondary_clicked() {
                                out.secondary_clicked = Some(index);
                            }
                            if row.name.chars().count() > 24 && !over_dot {
                                response.on_hover_text(row.name);
                            }
                        }
                    }
                    StyleListMode::Thumbnails => {
                        let layout = style_list_thumbnail_layout(sk, ui.available_width());
                        let small = sk.font(14.0);
                        for chunk_start in (0..rows.len()).step_by(layout.per_row) {
                            let count = (rows.len() - chunk_start).min(layout.per_row);
                            let (band, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), layout.cell.y),
                                Sense::hover(),
                            );
                            for (offset, row) in rows[chunk_start..].iter().take(count).enumerate()
                            {
                                let index = chunk_start + offset;
                                let cell_rect =
                                    style_list_thumbnail_cell(band, layout.cell, offset, count);
                                crate::style_list::reveal(ui, index, cell_rect);
                                // Rows the scroll viewport does not show are skipped
                                // whole -- no cell, no interact, no thumbnail
                                // closure. The ScrollArea would clip the output
                                // anyway, so this costs nothing visually; what it
                                // saves is the per-cell work, which for a caller
                                // whose closure resolves a preview means the
                                // difference between a dozen previews a frame and
                                // one per style in the document. A click cannot land
                                // on a cell that is off screen either, so the
                                // response is not being given up here.
                                if !ui.is_rect_visible(cell_rect) {
                                    continue;
                                }
                                note_visible(index);
                                let square = Rect::from_center_size(
                                    Pos2::new(
                                        cell_rect.center().x,
                                        cell_rect.top() + sk.len(8.0) + layout.swatch / 2.0,
                                    ),
                                    Vec2::splat(layout.swatch),
                                );
                                let response = ui.interact(
                                    cell_rect,
                                    ui.scope_id().with(("style_thumb", index)),
                                    Sense::click(),
                                );
                                if let Some(paint) = &row.thumbnail {
                                    // Filled for the caller, as the fill path used to
                                    // do for itself: a consumer that only draws
                                    // glyphs still gets a legible cell behind them.
                                    // Clipping is left to the caller, which already
                                    // has the rect and the `Ui` it needs to set one.
                                    ui.painter().rect_filled(
                                        square,
                                        sk.radius(6.0),
                                        colors(ui).well,
                                    );
                                    paint(ui, square);
                                }
                                let is_selected = selected == Some(index);
                                ui.painter().rect_stroke(
                                    square,
                                    sk.radius(6.0),
                                    if is_selected {
                                        Stroke::new(sk.len(3.0), colors(ui).primary)
                                    } else if response.hovered() {
                                        Stroke::new(1.0, colors(ui).text_strong)
                                    } else {
                                        Stroke::new(1.0, colors(ui).field_border)
                                    },
                                    StrokeKind::Inside,
                                );
                                let dot_room = if row.unsaved {
                                    sk.len(crate::style_list::DOT_ROOM)
                                } else {
                                    0.0
                                };
                                let shown = truncate_middle(
                                    ui,
                                    row.name,
                                    &small,
                                    layout.cell.x - sk.len(4.0) - dot_room,
                                );
                                let name_w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        shown.clone(),
                                        small.clone(),
                                        colors(ui).text_muted,
                                    )
                                    .size()
                                    .x;
                                let name_at =
                                    Pos2::new(cell_rect.center().x, square.bottom() + sk.len(8.0));
                                let painted = ui.painter().text(
                                    name_at,
                                    Align2::CENTER_TOP,
                                    shown,
                                    small.clone(),
                                    colors(ui).text_muted,
                                );
                                let mut over_dot = false;
                                if row.unsaved {
                                    let center = Pos2::new(
                                        name_at.x
                                            + name_w / 2.0
                                            + sk.len(crate::style_list::DOT_GAP),
                                        painted.center().y,
                                    );
                                    over_dot = crate::style_list::paint_unsaved_dot(
                                        ui,
                                        index,
                                        center,
                                        sk.len(crate::style_list::DOT_SLOT),
                                    )
                                    .hovered();
                                }
                                if response.clicked() {
                                    out.clicked = Some(index);
                                }
                                if response.double_clicked() {
                                    out.double_clicked = Some(index);
                                }
                                if response.secondary_clicked() {
                                    out.secondary_clicked = Some(index);
                                }
                                if !over_dot {
                                    response.on_hover_text(row.name);
                                }
                            }
                        }
                    }
                }
                out.shown = visible;
            });
    });
    out
}

/// Shared geometry for the thumbnail grid and its in-place rename editor.
pub(crate) struct StyleListThumbnailLayout {
    pub cell: Vec2,
    pub swatch: f32,
    pub per_row: usize,
}

pub(crate) fn style_list_thumbnail_layout(
    sk: &SketchFrame,
    available_width: f32,
) -> StyleListThumbnailLayout {
    // The enlarged squares use the list panel more deliberately; a 104 pt
    // pitch still keeps three columns in the Filled Region manager's frame.
    let cell = Vec2::new(sk.len(104.0), sk.len(132.0));
    StyleListThumbnailLayout {
        cell,
        swatch: sk.len(80.0),
        per_row: ((available_width / cell.x).floor() as usize).max(1),
    }
}

pub(crate) fn style_list_thumbnail_cell(
    band: Rect,
    cell: Vec2,
    index_in_row: usize,
    cells_in_row: usize,
) -> Rect {
    let row_width = cell.x * cells_in_row as f32;
    let left = band.left() + (band.width() - row_width).max(0.0) / 2.0;
    Rect::from_min_size(
        Pos2::new(left + cell.x * index_in_row as f32, band.top()),
        cell,
    )
}

/// A check box that always draws its box: a rounded outline on the field
/// background, with a tick when checked. `ui.checkbox` takes its box colours
/// from the theme's inactive widget fill and stroke, which a dark theme can set
/// to nothing -- an unchecked box then vanishes and the row looks empty. Returns
/// the response; `changed()` is true on the frame the value flipped. See
/// [`sketch_checkbox_labeled`] for the accessible name.
pub fn sketch_checkbox(ui: &mut egui::Ui, checked: &mut bool) -> egui::Response {
    sketch_checkbox_labeled(ui, checked, "")
}

/// [`sketch_checkbox`] with the text a screen reader announces (the row's
/// label, since the box is drawn with no text of its own).
///
/// It honours `ui.is_enabled()` (greyed, ignores clicks), draws a focus ring
/// when the keyboard has it (Space or Enter toggles), lightens its fill on
/// hover, and picks dark or light colours from the active theme.
pub fn sketch_checkbox_labeled(
    ui: &mut egui::Ui,
    checked: &mut bool,
    label: &str,
) -> egui::Response {
    let side = ui.spacing().icon_width.max(16.0);
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(Vec2::splat(side), sense);
    if enabled && response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    let value = *checked;
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, value, label));
    let (fill, border, hover_fill, ink) = if let Some(c) = crate::interface_tokens::theme_colors(ui)
    {
        (c.well, c.field_border, c.chip_pressed, c.text_strong)
    } else {
        (
            Color32::from_rgb(0xFA, 0xFA, 0xFC),
            Color32::from_rgb(0x70, 0x70, 0x78),
            Color32::from_rgb(0xEA, 0xEA, 0xF0),
            Color32::from_rgb(0x20, 0x20, 0x24),
        )
    };
    let hovered = enabled && response.hovered();
    let fade = |c: Color32| {
        if enabled {
            c
        } else {
            c.gamma_multiply(0.45)
        }
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, fade(if hovered { hover_fill } else { fill }));
    let border = if hovered { ink } else { border };
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, fade(border)),
        StrokeKind::Inside,
    );
    if *checked {
        let tick = Stroke::new((side * 0.11).max(1.5), fade(ink));
        let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * side;
        painter.line_segment([at(0.24, 0.52), at(0.43, 0.72)], tick);
        painter.line_segment([at(0.43, 0.72), at(0.78, 0.30)], tick);
    }
    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            5.0,
            Stroke::new(2.0, colors(ui).primary),
            StrokeKind::Outside,
        );
    }
    response
}

/// Visual weight of a [`button_row`] button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// The ordinary grey button.
    Normal,
    /// The blue default action (Apply).
    Primary,
    /// Like [`Self::Normal`] but with red-tinted text (Delete).
    Destructive,
}

/// One rounded button in the sketch's style.
pub fn sketch_button(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    rect: Rect,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with(("sketch_button", label)), sense);
    let base = match kind {
        ButtonKind::Normal | ButtonKind::Destructive => colors(ui).chip,
        ButtonKind::Primary => colors(ui).primary,
    };
    let chip = kind != ButtonKind::Primary;
    let fill = if !enabled {
        base.gamma_multiply(0.45)
    } else if response.is_pointer_button_down_on() {
        if chip {
            colors(ui).chip_pressed
        } else {
            base.gamma_multiply(0.8)
        }
    } else if response.hovered() {
        if chip {
            colors(ui).chip_hover
        } else {
            base.lerp_to_gamma(Color32::WHITE, 0.12)
        }
    } else {
        base
    };
    // A chip, not a pill: a fixed 5-point corner, capped at half the height so
    // a short button never turns into a capsule.
    let radius = CornerRadius::same(
        (palette::CHIP_RADIUS as f32)
            .min(rect.height() / 2.0)
            .round() as u8,
    );
    ui.painter().rect_filled(rect, radius, fill);
    if chip {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, colors(ui).outline),
            StrokeKind::Inside,
        );
    }
    let ink = if kind == ButtonKind::Destructive {
        colors(ui).error
    } else {
        colors(ui).text_strong
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        sk.font(20.0),
        if enabled {
            ink
        } else {
            ink.gamma_multiply(0.45)
        },
    );
    response
}

/// Equal buttons laid across `rect` with `gap` sketch points between them.
/// Returns the index of the button clicked this frame. `enabled[i]` and
/// `kinds[i]` default to enabled / [`ButtonKind::Normal`] when short.
pub fn button_row(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    rect: Rect,
    gap: f32,
    labels: &[&str],
    kinds: &[ButtonKind],
    enabled: &[bool],
) -> Option<usize> {
    let n = labels.len() as f32;
    let gap = sk.len(gap);
    let w = (rect.width() - gap * (n - 1.0)) / n;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + (w + gap) * i as f32, rect.top()),
            Vec2::new(w, rect.height()),
        );
        let kind = kinds.get(i).copied().unwrap_or(ButtonKind::Normal);
        let on = enabled.get(i).copied().unwrap_or(true);
        if sketch_button(ui, sk, r, label, kind, on).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A footer row (`button_row`) whose buttons each take the thicker 2 point
/// frame (Chris, 2026-12-12), drawn last inside each button's rectangle.
pub fn footer_row(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    rect: Rect,
    gap: f32,
    labels: &[&str],
    kinds: &[ButtonKind],
    enabled: &[bool],
) -> Option<usize> {
    let n = labels.len() as f32;
    let gap = sk.len(gap);
    let w = (rect.width() - gap * (n - 1.0)) / n;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + (w + gap) * i as f32, rect.top()),
            Vec2::new(w, rect.height()),
        );
        let kind = kinds.get(i).copied().unwrap_or(ButtonKind::Normal);
        let on = enabled.get(i).copied().unwrap_or(true);
        if sketch_button(ui, sk, r, label, kind, on).clicked() {
            clicked = Some(i);
        }
        footer_frame(ui, r);
    }
    clicked
}

/// The thicker frame a footer button wears: 2 points, radius 6 at 100% text
/// (scaled with the text), inside `rect`.
pub fn footer_frame(ui: &egui::Ui, rect: Rect) {
    let radius = (6.0 * crate::theme::current_text_scale(ui)).round() as u8;
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(2.0, control_line(ui)),
        StrokeKind::Inside,
    );
}

/// The literal `=` or `+` between composition tiles, centered in `rect`.
pub fn composition_operator(ui: &egui::Ui, sk: &SketchFrame, rect: Rect, op: &str) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        op,
        sk.font(48.0 / FONT_RATIO),
        colors(ui).text_strong,
    );
}

/// The hover button a tile offers ("Edit Color", "Edit Hatch", ...).
pub struct TileAction<'a> {
    /// The button's text, e.g. "Edit Hatch".
    pub label: &'a str,
    /// Whether the action can be taken right now.
    pub enabled: bool,
    /// Shown on hover when the action is disabled (e.g. "coming soon").
    pub disabled_hint: Option<&'a str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unchecked box is drawn: an outline and a fill, so a row with the
    /// box off does not look empty (Dimension Style Manager, 2026-10-19).
    #[test]
    fn an_unchecked_sketch_checkbox_still_draws_its_box() {
        let ctx = egui::Context::default();
        let mut checked = false;
        let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            sketch_checkbox(ui, &mut checked);
        }));
        let mut boxes = 0;
        fn walk(shape: &egui::Shape, boxes: &mut u32) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, boxes)),
                egui::Shape::Rect(r) if r.stroke.width > 0.0 => *boxes += 1,
                _ => {}
            }
        }
        for clipped in &out.shapes {
            walk(&clipped.shape, &mut boxes);
        }
        assert_eq!(boxes, 1);
        assert!(!checked);
    }

    /// One frame of a check box at the top-left with `events`.
    fn checkbox_frame(
        ctx: &egui::Context,
        checked: &mut bool,
        enabled: bool,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        crate::layout_output(ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    sketch_checkbox_labeled(ui, checked, "Hide the thing");
                });
            },
        ))
    }

    fn click_checkbox(ctx: &egui::Context, checked: &mut bool, enabled: bool) -> Vec<egui::Event> {
        let at = Pos2::new(12.0, 12.0);
        let mut seen = Vec::new();
        checkbox_frame(ctx, checked, enabled, vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            let out = checkbox_frame(
                ctx,
                checked,
                enabled,
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            for e in out.platform_output.events {
                seen.push(e);
            }
        }
        // `OutputEvent` is not an input event; report them as a debug string list.
        let _ = &seen;
        Vec::new()
    }

    #[test]
    fn a_disabled_sketch_checkbox_ignores_clicks() {
        let ctx = egui::Context::default();
        let mut checked = false;
        checkbox_frame(&ctx, &mut checked, false, Vec::new());
        click_checkbox(&ctx, &mut checked, false);
        assert!(!checked, "a disabled box must not toggle");
        let mut on = false;
        checkbox_frame(&ctx, &mut on, true, Vec::new());
        click_checkbox(&ctx, &mut on, true);
        assert!(on, "an enabled box toggles");
    }

    #[test]
    fn a_sketch_checkbox_announces_its_label_and_state() {
        let ctx = egui::Context::default();
        let mut checked = false;
        checkbox_frame(&ctx, &mut checked, true, Vec::new());
        let at = Pos2::new(12.0, 12.0);
        checkbox_frame(
            &ctx,
            &mut checked,
            true,
            vec![egui::Event::PointerMoved(at)],
        );
        let mut said = String::new();
        for pressed in [true, false] {
            let out = checkbox_frame(
                &ctx,
                &mut checked,
                true,
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            for e in &out.platform_output.events {
                said.push_str(&format!("{e:?}"));
            }
        }
        assert!(said.contains("Hide the thing"), "{said}");
    }

    #[test]
    fn a_focused_sketch_checkbox_draws_a_focus_ring_and_space_toggles() {
        let ctx = egui::Context::default();
        let mut checked = false;
        checkbox_frame(&ctx, &mut checked, true, Vec::new());
        // Tab moves the keyboard focus onto it.
        let tab = |pressed| egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: Some(egui::Key::Tab),
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        checkbox_frame(&ctx, &mut checked, true, vec![tab(true)]);
        checkbox_frame(&ctx, &mut checked, true, vec![tab(false)]);
        assert!(!checked);
        let out = checkbox_frame(&ctx, &mut checked, true, Vec::new());
        let ring = |out: &egui::FullOutput| {
            fn walk(shape: &egui::Shape, n: &mut u32) {
                match shape {
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, n)),
                    egui::Shape::Rect(r) if r.stroke.width >= 2.0 => *n += 1,
                    _ => {}
                }
            }
            let mut n = 0;
            for c in &out.shapes {
                walk(&c.shape, &mut n);
            }
            n
        };
        assert_eq!(ring(&out), 1, "a keyboard-focused box shows the ring");
        // Space toggles it back.
        let space = |pressed| egui::Event::Key {
            key: egui::Key::Space,
            physical_key: Some(egui::Key::Space),
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        checkbox_frame(&ctx, &mut checked, true, vec![space(true)]);
        checkbox_frame(&ctx, &mut checked, true, vec![space(false)]);
        assert!(checked, "Space toggles the focused box");
    }

    #[test]
    fn the_sketch_checkbox_follows_the_theme() {
        let fills = |visuals: egui::Visuals| {
            let ctx = egui::Context::default();
            ctx.set_visuals(visuals);
            let mut checked = false;
            let out = checkbox_frame(&ctx, &mut checked, true, Vec::new());
            fn walk(shape: &egui::Shape, out: &mut Vec<Color32>) {
                match shape {
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    egui::Shape::Rect(r) if r.fill != Color32::TRANSPARENT => out.push(r.fill),
                    _ => {}
                }
            }
            let mut v = Vec::new();
            for c in &out.shapes {
                walk(&c.shape, &mut v);
            }
            v
        };
        let dark = fills(egui::Visuals::dark());
        let light = fills(egui::Visuals::light());
        assert!(dark.contains(&palette::TILE_BG));
        assert!(
            !light.contains(&palette::TILE_BG),
            "light theme has its own fill"
        );
    }

    #[test]
    fn sketch_frame_fits_uniformly_and_anchors_top_left() {
        let avail = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(809.0, 1000.0));
        let sk = SketchFrame::fit(avail, Vec2::new(1618.0, 873.0));
        assert!((sk.scale - 0.5).abs() < 1e-6);
        assert_eq!(sk.pos(0.0, 0.0), Pos2::new(10.0, 20.0));
        assert_eq!(
            sk.rect(100.0, 100.0, 20.0, 10.0).size(),
            Vec2::new(10.0, 5.0)
        );
    }

    #[test]
    fn truncate_middle_keeps_both_ends() {
        let ctx = egui::Context::default();
        let mut result = String::new();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(14.0);
            let full = "Very long hatch pattern name";
            let width = ui
                .painter()
                .layout_no_wrap(full.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x;
            result = truncate_middle(ui, full, &font, width * 0.6);
            assert_eq!(truncate_middle(ui, full, &font, width + 1.0), full);
        })
        .drop_without_applying_deltas();
        assert!(result.starts_with("Very"), "{result}");
        assert!(result.ends_with("name"), "{result}");
        assert!(result.contains('…'));
    }

    // --- truncate_middle_with: the same algorithm, testable without a GPU ----
    //
    // A measurer that gives every character a fixed width, so the arithmetic in
    // the truncation can be checked exactly. `egui`'s real metrics are not needed
    // to know that a 10-unit budget keeps 3 characters and an ellipsis.
    fn fixed() -> impl Fn(&str) -> f32 {
        |s: &str| s.chars().count() as f32
    }

    #[test]
    fn end_truncation_keeps_the_start_and_never_the_end() {
        // The point of this variant: the identifying part of a chord or alias is
        // its tail, but the part that must not be *split* is also the tail, so we
        // keep a prefix and mark the loss rather than inventing a middle form.
        // The mark costs a character, as it does in the middle form: 6 wide
        // keeps 5 letters, 11 wide keeps 10.
        assert_eq!(truncate_end_with("XREFRESHALLXD", 6.0, fixed()), "XREFR…");
        assert_eq!(
            truncate_end_with("XREFRESHALLXD", 11.0, fixed()),
            "XREFRESHAL…"
        );
    }

    #[test]
    fn end_truncation_leaves_short_text_alone_and_fits_every_budget() {
        assert_eq!(truncate_end_with("REC", 3.0, fixed()), "REC");
        // The property a cell actually depends on: whatever the budget, the
        // result fits. A caller that ignores the return value and paints the
        // original string is what produced the `XREFRESHALLXDload` overlap.
        for budget in 1..="XREFRESHALLXD".chars().count() {
            let budget = budget as f32;
            let out = truncate_end_with("XREFRESHALLXD", budget, fixed());
            assert!(
                out.chars().count() as f32 <= budget,
                "{out:?} is wider than a budget of {budget}"
            );
        }
    }

    #[test]
    fn end_truncation_degrades_to_a_bare_ellipsis() {
        // A budget too small for even one character plus the mark.
        assert_eq!(truncate_end_with("ABC", 0.5, fixed()), "…");
    }

    #[test]
    fn truncation_leaves_short_text_alone() {
        // At or under the budget, untouched.
        assert_eq!(truncate_middle_with("Note", 4.0, fixed()), "Note");
        assert_eq!(truncate_middle_with("Note", 10.0, fixed()), "Note");
        // One character over, it truncates -- and the ellipsis *costs* a
        // character, so a 3-wide budget keeps 2 letters, not 3.
        assert_eq!(truncate_middle_with("Note", 3.0, fixed()), "N…e");
    }

    #[test]
    fn truncation_keeps_the_head_and_the_tail_with_one_ellipsis_between() {
        // 4 units is 3 characters plus the ellipsis. The head is the larger
        // half, so the end that identifies the item survives.
        let out = truncate_middle_with("CategoryName", 4.0, fixed());
        assert_eq!(out, "Ca…e");
        assert_eq!(out.chars().filter(|c| *c == '…').count(), 1);
        assert!(out.starts_with('C'), "{out}");
        assert!(out.ends_with('e'), "{out}");
    }

    #[test]
    fn truncation_never_returns_something_wider_than_the_budget() {
        // Sweep every budget: the result must fit, or the panel clips it and the
        // "fits" claim is a lie. This is the property that actually matters --
        // the exact split is an implementation detail.
        let text = "AVeryLongCategoryNameIndeed";
        for budget in 1..=text.chars().count() {
            let budget = budget as f32;
            let out = truncate_middle_with(text, budget, fixed());
            assert!(
                out.chars().count() as f32 <= budget,
                "budget {budget} produced {out:?} ({} chars)",
                out.chars().count()
            );
        }
    }

    #[test]
    fn an_impossible_budget_degrades_to_a_bare_ellipsis_rather_than_looping() {
        // One unit: only the ellipsis fits, and the loop must terminate rather
        // than walk off the start of the string.
        assert_eq!(truncate_middle_with("CategoryName", 1.0, fixed()), "…");
    }

    #[test]
    fn truncation_preserves_every_character_of_the_original() {
        // The head and tail are taken from the real string, so no character can
        // be mangled or duplicated at the seam.
        // 6 units is 5 characters plus the ellipsis, split 3 head / 2 tail --
        // the head is favoured, so the identifying start of the name survives.
        let out = truncate_middle_with("SomeCategoryName", 6.0, fixed());
        assert_eq!(out, "Som…me");
        let head_tail: String = out.chars().filter(|c| *c != '…').collect();
        assert!(
            "SomeCategoryName".starts_with(&head_tail[..3]),
            "{out:?} head is not a prefix of the original"
        );
        assert!(
            "SomeCategoryName".ends_with(&head_tail[head_tail.len() - 2..]),
            "{out:?} tail is not a suffix of the original"
        );
    }

    #[test]
    fn multibyte_text_is_truncated_by_character_not_by_byte() {
        // Counting bytes here would split a code point and panic on slicing.
        let out = truncate_middle_with("Ω≈ç√∫˜µ", 4.0, fixed());
        assert!(out.starts_with('Ω'), "{out}");
        assert!(out.ends_with('µ'), "{out}");
        assert!(out.contains('…'));
    }

    /// A list row's thumbnail is whatever the owning panel says it is, and this
    /// stops compiling the moment that stops being true.
    ///
    /// The row used to carry a swatch colour and a fill-only preview type, so a
    /// text row passed neither and rendered as an empty square -- a grid of holes
    /// that looked like a finished feature. A test that only ever paints a fill
    /// could not tell that seam from a coincidence.
    #[test]
    fn style_list_row_accepts_a_non_fill_thumbnail_paint() {
        // `Fn`, not `FnMut`: the row's paint is stored and may be called any
        // number of times, so it cannot mutate captured state directly.
        let painted = std::cell::Cell::new(0usize);
        let rows = [StyleListRow::with_thumbnail("Serif Note", |ui, rect| {
            painted.set(painted.get() + 1);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Aa",
                egui::FontId::proportional(20.0),
                palette::BRIGHT,
            );
        })];
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let sk = SketchFrame::fit(ui.available_rect_before_wrap(), Vec2::new(300.0, 300.0));
            let frame = Rect::from_min_size(Pos2::ZERO, Vec2::new(280.0, 260.0));
            let _ = style_list(ui, &sk, frame, &rows, None, StyleListMode::Thumbnails);
        })
        .drop_without_applying_deltas();
        assert_eq!(
            painted.get(),
            1,
            "the caller's thumbnail paint must run in thumbnail mode"
        );
    }

    /// The row's paint runs in **thumbnail mode only**. In list mode a row is a
    /// name and a selection bar, so painting a glyph into it would draw over the
    /// text -- the seam has to be inert in the mode that does not use it.
    #[test]
    fn style_list_row_thumbnail_does_not_paint_in_list_mode() {
        let painted = std::cell::Cell::new(0usize);
        let row = StyleListRow::with_thumbnail("Serif Note", |_ui, _rect| {
            painted.set(painted.get() + 1);
        });
        let rows = [row];
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let sk = SketchFrame::fit(ui.available_rect_before_wrap(), Vec2::new(300.0, 300.0));
            let frame = Rect::from_min_size(Pos2::ZERO, Vec2::new(280.0, 260.0));
            let _ = style_list(ui, &sk, frame, &rows, Some(0), StyleListMode::List);
        })
        .drop_without_applying_deltas();
        assert_eq!(
            painted.get(),
            0,
            "list mode must not run the thumbnail paint"
        );
    }

    /// `plain` is how `none` and `...new` are built, and it must leave the
    /// sketch's empty outlined square rather than nothing at all -- an unpainted
    /// cell with no stroke reads as a gap in the grid.
    #[test]
    fn a_plain_row_has_no_thumbnail_paint() {
        assert!(StyleListRow::plain("...new").thumbnail.is_none());
        assert!(StyleListRow::plain("none").name == "none");
    }

    /// The thumbnail grid is the one list where every row's cell is a real paint
    /// job, so a Maple-sized document pays it for hundreds of rows per frame --
    /// nearly all of them scrolled out of sight inside the ScrollArea. Only the
    /// cells the viewport actually shows may paint.
    ///
    /// The ScrollArea's clip rect already discards the off-screen output, so this
    /// drops work rather than pixels, and the visible set is not something to
    /// re-derive: `Ui::is_rect_visible` asks egui the same question the painter
    /// would.
    #[test]
    fn scrolled_out_thumbnail_cells_are_never_painted() {
        let names: Vec<String> = (0..200).map(|i| format!("Style {i:03}")).collect();
        let painted = std::cell::RefCell::new(Vec::new());
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0));
        let ctx = egui::Context::default();
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                let sk = SketchFrame::fit(screen, screen.size());
                // 400x200 inside a 600x300 screen: 4 columns of 97 pt and bands
                // 122 pt tall, so two bands fit and 48 more are off-screen.
                let frame = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(400.0, 200.0));
                let rows: Vec<StyleListRow<'_>> = names
                    .iter()
                    .map(|name| {
                        let painted = &painted;
                        StyleListRow::with_thumbnail(name, move |_ui, _rect| {
                            painted.borrow_mut().push((*name).to_owned());
                        })
                    })
                    .collect();
                let _ = style_list(ui, &sk, frame, &rows, None, StyleListMode::Thumbnails);
            },
        )
        .drop_without_applying_deltas();
        let painted = painted.into_inner();
        assert!(
            !painted.is_empty(),
            "the rows in view must still paint -- a grid that culls everything is not culling"
        );
        assert_eq!(
            painted.first().map(String::as_str),
            Some("Style 000"),
            "the top-left visible cell must paint; a visibility test that was inverted, \
             or applied to the wrong rect, would skip it and paint somewhere else"
        );
        assert!(
            painted.len() <= 12,
            "only cells inside the scroll viewport may paint, but {} of 200 did -- 4 columns \
             and at most 3 bands of 122 pt fit the 152-pt-tall viewport",
            painted.len()
        );
    }

    /// The list knows which rows the viewport showed, and a caller whose rows
    /// cost something to *prepare* needs to be told which those were. Without it
    /// the caller can only prepare what is painted, and every flick of the
    /// scrollbar lands on cells that were culled and so never prepared.
    #[test]
    fn the_list_reports_the_rows_the_viewport_showed() {
        let names: Vec<String> = (0..200).map(|i| format!("Style {i:03}")).collect();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0));
        let ctx = egui::Context::default();
        let reported = std::cell::Cell::new(None);
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                let sk = SketchFrame::fit(screen, screen.size());
                let frame = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(400.0, 200.0));
                let rows: Vec<StyleListRow<'_>> =
                    names.iter().map(|name| StyleListRow::plain(name)).collect();
                reported
                    .set(style_list(ui, &sk, frame, &rows, None, StyleListMode::Thumbnails).shown);
            },
        )
        .drop_without_applying_deltas();
        let (first, last) = reported
            .get()
            .expect("200 rows in a 152-pt viewport show some of them");
        assert_eq!(first, 0, "an unscrolled list starts at the first row");
        assert!(last > first, "a screenful is more than one row");
        assert!(
            last < names.len() - 1,
            "the reported range must stop where the viewport does -- reported {last} of {}",
            names.len() - 1
        );
    }
}
