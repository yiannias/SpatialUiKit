//! Print controls adapted from SpatialDrawingBoard's print_dialog.rs.
//! The host owns the source, drawing coordinates, preview renderer, and output.
use super::*;
use crate::tooltips::ResponseTooltipExt;

/// Source-specific entries for the Print area menu, in display order.
pub struct AreaOptions {
    /// Include disabled headings when an area only applies to another source.
    pub options: Vec<crate::dropdown::DropdownOption<'static>>,
    /// Index of the current choice in the full list.
    pub current: usize,
    /// Whether the preview supports drawing an area or fitting a selection.
    pub editable: bool,
}

/// Result of asking the host to present the modeless paper editor.
pub enum PaperSizesWindow {
    /// Let the kit show the floating editor inside Print.
    Embedded,
    /// The host owns a separate window and draws [`paper_sizes_contents`] there.
    Native {
        /// The native title bar requested closure of the editor alone.
        closed: bool,
        /// A new editor zoom for the host to persist.
        zoom: Option<f32>,
    },
}

/// Additional services needed by the main print window, beyond paper editing.
pub trait MainPrintHost: PrintHost {
    /// Called each frame while editing. Native hosts open or update their own
    /// window and report its close request here. Done clears editing_sizes.
    fn paper_sizes_window(
        &mut self,
        _ctx: &egui::Context,
        _dialog: &mut PrintDialog,
        _saved: f32,
    ) -> PaperSizesWindow {
        PaperSizesWindow::Embedded
    }
    /// Supply the source's area choices without exposing drawing types.
    fn print_area(&self) -> AreaOptions;
    /// Apply a menu choice to the host's drawing state.
    fn choose_area(&mut self, index: usize, dialog: &mut PrintDialog);
    /// Reuse the host's ribbon palette and symbol library in the preview.
    fn preview_theme(&self, ui: &egui::Ui) -> crate::mini_ribbon::MiniRibbonTheme;
    /// Paint host glyphs for the preview actions.
    fn preview_glyphs(&self) -> crate::mini_ribbon::GlyphPainter<'_>;
    /// Paints the live preview into `rect`.
    fn draw_preview(
        &mut self,
        ui: &mut egui::Ui,
        dialog: &mut PrintDialog,
        rect: egui::Rect,
        response: &egui::Response,
    );
    /// The "1 Source" column above the preview.
    fn source_column(&mut self, ui: &mut egui::Ui, dialog: &mut PrintDialog);
    /// The host's own rows at the end of "2 Setup". None by default.
    fn extra_rows(
        &mut self,
        _rows: &mut crate::folding_group::GroupRows,
        _ui: &mut egui::Ui,
        _dialog: &mut PrintDialog,
    ) {
    }
    /// A typed length field; `Some` when a new value was committed. `None`
    /// for `width` keeps the field's own width.
    fn length_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        value_mm: f64,
        width: Option<f32>,
    ) -> Option<f64>;
    /// Whether the Scale list offers the imperial scales.
    fn imperial(&self) -> bool;
    /// A typed scale as its 1:N denominator.
    fn parse_scale(&self, text: &str) -> Option<f64>;
    /// The help tip on the Print area pull-down.
    fn print_area_help(&self, _ui: &mut egui::Ui, _response: &egui::Response) {}
    /// Whether a field has the keyboard, so window shortcuts stay quiet.
    fn keyboard_taken(&self, ctx: &egui::Context) -> bool;
}
/// What the Print window asks to happen, for the host to act on.
#[derive(Default)]
pub struct PrintOutcome {
    /// The window's new zoom, to be saved.
    pub zoom: Option<f32>,
    /// The Paper Sizes window's new zoom, to be saved.
    pub paper_sizes_zoom: Option<f32>,
    /// The user requested output.
    pub print: bool,
    /// The host should dismiss the window.
    pub close: bool,
}

/// Saved zoom key for the main print window.
pub const PRINT_TAB_ZOOM_KEY: &str = "print_dialog";

/// Draw the main window and return actions for the host to handle.
pub fn render_window(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    persisted_scale: f32,
    paper_sizes_scale: f32,
    host: &mut dyn MainPrintHost,
) -> PrintOutcome {
    use crate::manager_window::{BodyState, Footer, ManagerWindow};

    let mut outcome = PrintOutcome::default();
    let window_id = ui.make_persistent_id("print_manager_window");
    // A floating editor owns zoom gestures over its region before the
    // underlying manager gets a chance to consume the same shortcuts.
    let zoom_region = if dialog.editing_sizes && paper_sizes::pointer_over_editor(ui) {
        egui::Rect::NOTHING
    } else {
        ui.available_rect_before_wrap()
    };
    let output = ManagerWindow::new(window_id, persisted_scale)
        .footer(Footer {
            close: "Close",
            primary: Some("Print"),
            ask_on_close: false,
            message: "",
            ..Default::default()
        })
        .show_with_zoom_region(ui, zoom_region, |ui, body| {
            // One height for every field, dropdown, number field and button in
            // the form: the shared row-control height (22 at 100%, taller when
            // the text is), never a private 34.
            let row_height =
                crate::spacing::row_control_height(ui, &crate::spacing::row_text_font(ui));
            ui.spacing_mut().interact_size.y = row_height;
            render_body(
                ui,
                dialog,
                paper_sizes_scale,
                host,
                &mut outcome,
                body.parts(),
            );
            BodyState {
                ready: !dialog.busy,
                not_ready_hint: if dialog.busy {
                    "The PDF is being written…".to_owned()
                } else {
                    String::new()
                },
                ..Default::default()
            }
        });
    outcome.zoom = output.zoom;
    outcome.print = output.primary;
    outcome.close = output.close;
    outcome
}

/// Draws the Print header shown in the approved window mock-up.
pub fn render_window_header(ui: &mut egui::Ui, open: &mut bool, host: &dyn PrintHost) {
    let (header, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.0), egui::Sense::hover());
    ui.painter().rect_filled(
        header,
        egui::CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        },
        ui.visuals().window_fill(),
    );
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    let title_rect = egui::Rect::from_min_max(
        egui::pos2(header.left() + 24.0, header.top()),
        egui::pos2(header.right() - 52.0, header.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.label(bold_heading(ui, "Print", host.heading_font(ui, 19.0)));
        });
    });
    let close_rect = egui::Rect::from_min_size(
        egui::pos2(header.right() - 44.0, header.top()),
        egui::vec2(44.0, header.height()),
    );
    let close = ui.interact(
        close_rect,
        ui.scope_id().with("print_header_close"),
        egui::Sense::click(),
    );
    if close.hovered() {
        ui.painter()
            .rect_filled(close_rect, 0.0, ui.visuals().widgets.hovered.bg_fill);
    }
    ui.painter().text(
        close_rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::proportional(20.0),
        ui.visuals().strong_text_color(),
    );
    if close.clicked() {
        *open = false;
    }
}

/// Width of the Print window's right (setup) column, matching the approved
/// 496-point design while leaving the preview to take the remaining width.
const SETUP_COLUMN_W: f32 = 496.0;
/// Smallest the preview is drawn, however small the window.
const PREVIEW_MIN: egui::Vec2 = egui::vec2(320.0, 260.0);
/// The least height the body and the preview are ever given, so a very small
/// window still draws a preview instead of a zero-height one.
const PREVIEW_FLOOR_H: f32 = 48.0;
const SOURCE_PREVIEW_GAP: f32 = 8.0;

fn render_body(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    paper_sizes_scale: f32,
    host: &mut dyn MainPrintHost,
    outcome: &mut PrintOutcome,
    parts: crate::manager_window::ManagerLayout,
) {
    // The preview fills the whole left side and grows with the window (the
    // setup column keeps its width), TASK-186 item 3. The manager window owns
    // the footer: the body is the whole area above it, between its margins.
    let available = egui::Rect::from_min_max(
        parts.list.min,
        egui::pos2(parts.side.right(), parts.list.bottom()),
    );
    // Draw in a child of the manager's body area: `ui` itself still starts at
    // the window's top edge, above the frame-top margin the manager keeps for
    // its headings.
    let mut content = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(available)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut content;
    let total = available.size();
    let body_h = total.y;
    // The setup column's width follows the text scale, the same scale the
    // window's own size uses (frame.rs, TASK-891): at 125% the form's label
    // column and controls need more than the 496-point design width. The
    // scrollbar rides outside the content width. This is computed, not the
    // previous frame's measured width, so the first frame lays out exactly
    // like the rest and the footer never moves under the pointer (TASK-899:
    // the second-frame jump swallowed the first Print click).
    let scale = crate::theme::current_text_scale(ui);
    let scrollbar =
        (ui.spacing().scroll.bar_width + 2.0 * ui.spacing().scroll.bar_outer_margin).round();
    // Whole points: a fractional column edge makes every widget on it land
    // between pixels, which egui's debug marks flag as unaligned.
    let setup_w = (SETUP_COLUMN_W * scale + scrollbar).round();
    // The horizontal row adds its standard item gap around the explicit 28 px spacer:
    // together they match the mock's 36 px column gap.
    let gap = ui.spacing().item_spacing.x;
    let preview_w = (total.x - setup_w - 28.0 - 2.0 * gap).max(PREVIEW_MIN.x);
    let body_clip = egui::Rect::from_min_size(available.min, egui::vec2(total.x, body_h));
    ui.scope(|ui| {
        ui.shrink_clip_rect(body_clip);
        ui.horizontal_top(|ui| {
            let area = ui
                .vertical(|ui| {
                    ui.set_width(preview_w);
                    host.source_column(ui, dialog);
                    ui.add_space(SOURCE_PREVIEW_GAP);
                    let source_h = ui.min_rect().height();
                    // The Area note sits under the preview it describes, so it is
                    // part of this column and its room is taken first.
                    let note =
                    "Pan, zoom and snaps work as in the drawing. Drag a grip to adjust the area.";
                    let note_h = if dialog.view == PrintView::Area {
                        let font =
                            egui::FontId::proportional(11.0 * crate::theme::current_text_scale(ui));
                        ui.painter()
                            .layout(
                                note.to_owned(),
                                font,
                                ui.visuals().weak_text_color(),
                                preview_w,
                            )
                            .size()
                            .y
                            + 4.0
                    } else {
                        0.0
                    };
                    // Tall as the body allows; PREVIEW_MIN.y is only what a window of
                    // a normal size gives it, never forced past the room there is.
                    let preview_h = (body_h - source_h - note_h).max(PREVIEW_FLOOR_H);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(preview_w, preview_h),
                        egui::Sense::click_and_drag(),
                    );
                    ui.painter()
                        .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                    host.draw_preview(ui, dialog, rect, &response);
                    ui.painter().rect_stroke(
                        rect,
                        4.0,
                        egui::Stroke::new(1.0, ui.visuals().weak_text_color()),
                        egui::StrokeKind::Inside,
                    );
                    let area = host.print_area();
                    render_preview_pods(ui, dialog, rect, host, area.editable);
                    if dialog.view == PrintView::Area {
                        ui.label(
                            egui::RichText::new(note)
                                .size(11.0 * crate::theme::current_text_scale(ui))
                                .weak(),
                        );
                    }
                    area
                })
                .inner;
            ui.add_space(28.0);

            ui.vertical(|ui| {
                // The column keeps its width; the preview takes what is left.
                ui.set_width(setup_w);
                render_setup_column(
                    ui,
                    dialog,
                    paper_sizes_scale,
                    host,
                    outcome,
                    body_h,
                    setup_w,
                    area,
                );
            });
        });
    });
}

#[derive(Clone, Copy)]
enum PreviewAction {
    Area,
    Page,
    DrawArea,
    Extents,
    FromSelection,
}

/// Where the preview pods' covered rect is remembered for the layout test.
fn preview_pods_rect_id() -> egui::Id {
    egui::Id::unique("print_preview_pods_rect")
}

/// The preview pods' look: the icon and the caption both grow with Text Size,
/// and the button keeps room for the icon, the gap and the caption's whole
/// line, so the caption never sits on the icon or runs out of the button.
fn preview_pod_style(ui: &egui::Ui) -> crate::mini_ribbon::MiniRibbonStyle {
    let scale = crate::theme::current_text_scale(ui);
    let caption_pt = 9.0;
    let caption_font = egui::FontId::proportional(caption_pt * scale);
    // A galley's height, not the font table's row height: the shared-control
    // guard reads a direct font-metric call as a private control override.
    let caption_height = ui
        .painter()
        .layout_no_wrap("Ag".to_owned(), caption_font, ui.visuals().text_color())
        .size()
        .y;
    let icon_top = 4.0 * scale;
    let icon_size = 20.0 * scale;
    let caption_gap = 4.0 * scale;
    crate::mini_ribbon::MiniRibbonStyle {
        button_height: icon_top + icon_size + caption_gap + caption_height + 2.0 * scale,
        icon_size,
        icon_top,
        caption_pt,
        caption_gap,
        side_pad: 2.0 * scale,
    }
}

fn render_preview_pods(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    rect: egui::Rect,
    host: &dyn MainPrintHost,
    editable: bool,
) {
    let workspace_area = editable && dialog.view == PrintView::Area;
    let theme = host.preview_theme(ui);
    let glyphs = host.preview_glyphs();
    use crate::mini_ribbon::{MiniRibbonGroup as Group, MiniRibbonItem as Item};
    let item = |id, glyph, label, tooltip, action, selected, enabled| Item {
        id,
        glyph,
        label,
        tooltip,
        action,
        selected,
        enabled,
        flyout: Vec::new(),
    };
    let mut groups = vec![
        Group {
            label: "View",
            items: vec![
                item(
                    "print.area_view",
                    "viewport",
                    "area",
                    "Show the Workspace and its print area",
                    PreviewAction::Area,
                    dialog.view == PrintView::Area,
                    true,
                ),
                item(
                    "print.page_view",
                    "print",
                    "page",
                    "Preview the chosen paper",
                    PreviewAction::Page,
                    dialog.view == PrintView::Page,
                    true,
                ),
            ],
        },
        Group {
            label: "Area",
            items: vec![
                item(
                    "print.draw_area",
                    "rectangle",
                    "draw area",
                    "Draw an orthogonal print-area rectangle",
                    PreviewAction::DrawArea,
                    dialog.drawing_area,
                    workspace_area,
                ),
                item(
                    "print.extents",
                    "zoom_in",
                    "extents",
                    "Fit the drawing extents in the preview",
                    PreviewAction::Extents,
                    false,
                    true,
                ),
            ],
        },
    ];
    if editable {
        groups[1].items.push(item(
            "print.selection_area",
            "select",
            "from selection",
            "Fit the print area to the selected objects",
            PreviewAction::FromSelection,
            false,
            workspace_area,
        ));
    }
    // Both pod rows carry their name in the strip, the same form, with the
    // ribbon's own strip colour and ink.
    let pod_style = preview_pod_style(ui);
    let output = crate::mini_ribbon::show_floating(
        ui,
        "print_preview_pods_view",
        rect.min + egui::vec2(15.0, 8.0),
        rect.width() - 24.0,
        &groups[..1],
        &pod_style,
        &theme,
        glyphs,
    );
    // The Area group gets its own row: one row of all the pods ran past the
    // preview and over the Setup column's "Print area" label at 125%
    // (screen audit item 8). Each row stays inside the preview.
    let area = crate::mini_ribbon::show_floating(
        ui,
        ("print_preview_pods_area",),
        egui::pos2(rect.min.x + 15.0, output.rect.bottom() + 4.0),
        rect.width() - 24.0,
        &groups[1..],
        &pod_style,
        &theme,
        glyphs,
    );
    ui.ctx().data_mut(|data| {
        data.insert_temp(preview_pods_rect_id(), output.rect.union(area.rect));
    });
    for action in output.actions.into_iter().chain(area.actions) {
        match action {
            PreviewAction::Area => dialog.view = PrintView::Area,
            PreviewAction::Page => dialog.view = PrintView::Page,
            PreviewAction::DrawArea => dialog.drawing_area = !dialog.drawing_area,
            PreviewAction::Extents => dialog.zoom_extents_requested = true,
            PreviewAction::FromSelection => dialog.from_selection_requested = true,
        }
    }
}

/// One setting as a shared form row (TASK-878): its label in the form's label
/// column and a full-width kit pull-down as the value. `options` are built by
/// the caller because several rows add a trailing "Edit…" or a disabled,
/// explained choice. Returns the chosen option index; the caller maps it back
/// to the value it owns.
fn pulldown_row(
    ui: &mut egui::Ui,
    host: &dyn MainPrintHost,
    metrics: &crate::form::FormMetrics,
    label: &str,
    id: &'static str,
    selected: &str,
    options: Vec<crate::dropdown::DropdownOption<'static>>,
    current: Option<usize>,
) -> Option<usize> {
    crate::form::row_with(ui, metrics, label, |ui| {
        dropdown_value(ui, id, selected, options, current, None, |ui, response| {
            if label == "Print area" {
                host.print_area_help(ui, response);
            }
        })
    })
}

/// The kit pull-down filling the value side of a form row. `shown` gets the
/// drawn pull-down (for a help tip); `width` defaults to the available width.
#[allow(clippy::too_many_arguments)]
fn dropdown_value(
    ui: &mut egui::Ui,
    id: &'static str,
    selected: &str,
    options: Vec<crate::dropdown::DropdownOption<'static>>,
    current: Option<usize>,
    width: Option<f32>,
    shown: impl FnOnce(&mut egui::Ui, &egui::Response),
) -> Option<usize> {
    let response = crate::dropdown::Dropdown::new(id)
        .width(width.unwrap_or_else(|| ui.available_width()))
        // The form owns the column width: a long selected text is shortened
        // inside it instead of widening the row (TASK-899: the Paper size text
        // pushed the Print window 158 pt wider on its second frame, which moved
        // the Print button out from under the first click).
        .truncate()
        .selected_text(selected)
        .options(options)
        .selected(current)
        .show(ui);
    shown(ui, &response.response);
    response.chosen
}

/// One section of the Print window: the shared folding-group heading with its
/// tree lines, the rows indented under it, and a small gap after.
fn print_group(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    add_rows: impl FnOnce(&mut crate::folding_group::GroupRows, &mut egui::Ui),
) {
    crate::folding_group::FoldingGroup::new(ui.make_persistent_id(id), title)
        .default_open(true)
        .show(ui, add_rows);
    ui.add_space(6.0 * crate::theme::current_text_scale(ui));
}

#[allow(clippy::too_many_arguments)]
fn render_setup_column(
    ui: &mut egui::Ui,
    dialog: &mut PrintDialog,
    paper_sizes_scale: f32,
    host: &mut dyn MainPrintHost,
    outcome: &mut PrintOutcome,
    body_h: f32,
    setup_w: f32,
    area: AreaOptions,
) {
    // Whole points: a fractional column edge makes every widget on it land
    // between pixels, which egui's debug marks flag as unaligned.
    let setup_w = setup_w.round();
    ui.set_width(setup_w);
    let metrics = crate::form::FormMetrics::for_ui(ui);
    solid_scroll_style(ui);
    egui::ScrollArea::vertical()
        .id_salt("print_setup_scroll")
        .auto_shrink([false, false])
        // The bar shows only when the rows need it; its room is reserved
        // either way, so the rows do not move when it appears.
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .max_height(body_h)
        .show(ui, |ui| {
            crate::form::apply_row_gap(ui, &metrics);

            print_group(ui, "print_setup_group", "2 Setup", |rows, ui| {
                let last = dialog.last_print.clone();
                // A row with no label of its own belongs to the row above: it
                // gets no branch, and the trunk ends at the last labeled row.
                rows.row_without_branch(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "", |ui| {
                        let response = ui.add_enabled_ui(last.is_some(), |ui| {
                            crate::row_button::row_button(ui, "Same as last print")
                        });
                        let hint = match &last {
                            Some(last) => format!("Shortcut: P\n{}", last.summary()),
                            None => "Shortcut: P".to_owned(),
                        };
                        let response = response.inner.hover_hint(hint);
                        // Ctrl+Z inside the window restores what Same as last
                        // print replaced.
                        if !host.keyboard_taken(ui.ctx())
                            && ui.input(|i| {
                                i.modifiers.command
                                    && !i.modifiers.shift
                                    && i.key_pressed(egui::Key::Z)
                            })
                        {
                            dialog.undo_last_print_apply();
                        }
                        // Key P while no field is being typed in.
                        let pressed = !host.keyboard_taken(ui.ctx())
                            && ui.input(|i| i.key_pressed(egui::Key::P) && !i.modifiers.any());
                        if response.clicked() || pressed {
                            if let Some(last) = last {
                                dialog.apply_last_print_undoably(&last);
                            }
                        }
                    });
                });

                let selected = area.options.get(area.current)
                    .map(|o| o.text.clone()).unwrap_or_default();
                let current = Some(area.current);
                let options = area.options;
                let picked = rows.row(ui, |ui| {
                    pulldown_row(
                        ui,
                        host,
                        &metrics,
                        "Print area",
                        "print_area",
                        &selected,
                        options,
                        current,
                    )
                });
                if let Some(index) = picked {
                    host.choose_area(index, dialog);
                }

                let enabled = dialog.enabled_indices();
                let current = enabled
                    .iter()
                    .position(|&index| index == dialog.chosen)
                    .unwrap_or(0);
                let paper = enabled
                    .get(current)
                    .map(|&index| paper_size_label(&dialog.sizes[index], dialog.landscape))
                    .unwrap_or_else(|| "None".to_string());
                let mut paper_options: Vec<_> = enabled
                    .iter()
                    .map(|&index| {
                        crate::dropdown::DropdownOption::new(paper_size_label(
                            &dialog.sizes[index],
                            dialog.landscape,
                        ))
                    })
                    .collect();
                paper_options.push(crate::dropdown::DropdownOption::new(
                    "Edit paper sizes…",
                ));
                // Paper size and Orientation share one form row; Orientation
                // keeps its own label and sits at the row's top edge
                // (TASK-878). Its label over its toggle is taller than one
                // control, so the row is as tall as the pair.
                let orientation_height =
                    ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().interact_size.y;
                let paper_metrics = crate::form::FormMetrics {
                    row_height: metrics.row_height.max(orientation_height),
                    ..metrics
                };
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &paper_metrics, "Paper size", |ui| {
                        let text_scale = crate::theme::current_text_scale(ui);
                        // The orientation toggle draws its own natural width:
                        // reserve exactly that, or the row's rightmost control
                        // stops short of the column edge.
                        let orientation_w = {
                            let mut landscape = dialog.landscape;
                            crate::choice_toggle::ChoiceToggle::new(
                                &mut landscape,
                                &[(false, "Portrait"), (true, "Landscape")],
                            )
                            .one_row_width(ui)
                        };
                        let gap = 12.0 * text_scale;
                        let paper_w = (ui.available_width() - orientation_w - gap).max(120.0);
                        ui.horizontal_top(|ui| {
                            // The explicit gap is the whole gap: egui's item
                            // spacing would add two more and push the
                            // orientation choice past the column's edge.
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.vertical(|ui| {
                                ui.set_width(paper_w);
                                let picked = dropdown_value(
                                    ui,
                                    "print_paper_size",
                                    &paper,
                                    paper_options,
                                    Some(current),
                                    None,
                                    |_, _| {},
                                );
                                if let Some(index) = picked {
                                    if index < enabled.len() {
                                        dialog.chosen = enabled[index];
                                    } else {
                                        dialog.editing_sizes = !dialog.editing_sizes;
                                    }
                                }
                            });
                            ui.add_space(gap);
                            ui.vertical(|ui| {
                                ui.set_width(orientation_w);
                                ui.label("Orientation");
                                // TASK-488.6: a two-way choice is one
                                // segmented control, not a pull-down that
                                // hides the other option until it is opened.
                                let _ = crate::choice_toggle::choice_toggle(
                                    ui,
                                    &mut dialog.landscape,
                                    &[(false, "Portrait"), (true, "Landscape")],
                                );
                            });
                        });
                    });
                });

                // Fit, the named drawing scales, the five typed recents, then
                // the selectable Custom row that opens the text entry. With no
                // recents the approved mock's row count is unchanged.
                let choices = scale_choices(dialog, host.imperial());
                let scale_options: Vec<_> = choices
                    .iter()
                    .map(|choice| {
                        let option = if choice.heading {
                            crate::dropdown::DropdownOption::heading(choice.label.clone())
                        } else {
                            crate::dropdown::DropdownOption::new(choice.label.clone())
                        };
                        if choice.label == "Custom…" {
                            option.tooltip("Type a scale such as 1:40")
                        } else {
                            option
                        }
                    })
                    .collect();
                let current_scale = choices
                    .iter()
                    .position(|choice| choice.value == Some(dialog.scale));
                let picked = rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Scale", |ui| {
                        crate::dropdown::Dropdown::new("print_scale")
                            .width(ui.available_width())
                            .selected_text(scale_label(dialog.scale))
                            .options(scale_options)
                            .selected(current_scale)
                            .show(ui)
                            .chosen
                    })
                });
                if let Some(index) = picked {
                    // Any Scale-list choice supersedes a previous "Not a
                    // scale" message, including opening the entry again with
                    // a clean slate.
                    dialog.notice = None;
                    dialog.notice_is_error = false;
                    match choices[index].value {
                        Some(scale) => {
                            dialog.scale = scale;
                            dialog.custom_scale_input = None;
                        }
                        None => dialog.custom_scale_input = Some(String::new()),
                    }
                }
                if dialog.custom_scale_input.is_some() {
                    rows.row_without_branch(ui, |ui| {
                        crate::form::row_with(ui, &metrics, "", |ui| {
                            ui.horizontal(|ui| {
                                let entry = {
                                    let text =
                                        dialog.custom_scale_input.get_or_insert_with(String::new);
                                    ui.add(
                                        crate::value_field::ValueField::singleline(text)
                                            .with(|edit| {
                                                edit.id(egui::Id::unique("print_custom_scale"))
                                                    .hint_text("1:40 or 1/4\"=1'-0\"")
                                                    .desired_width(240.0)
                                            }),
                                    )
                                };
                                let commit = ui.button("Use").clicked()
                                    || (entry.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                if commit {
                                    let text =
                                        dialog.custom_scale_input.take().unwrap_or_default();
                                    if commit_custom_scale(dialog, host.parse_scale(&text)) {
                                        dialog.custom_scale_input = None;
                                        dialog.notice = None;
                                        dialog.notice_is_error = false;
                                    } else {
                                        dialog.notice = Some("Not a scale".into());
                                        dialog.notice_is_error = true;
                                        dialog.custom_scale_input = Some(text);
                                    }
                                }
                            });
                        });
                    });
                }
                let explicit_scale = explicit_scale_for(dialog);
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Center", |ui| {
                        ui.add_enabled_ui(explicit_scale, |ui| {
                            crate::off_on_switch::switch(
                                ui,
                                &mut dialog.centered,
                                "Center",
                            )
                        })
                        .inner
                        .disabled_hover_hint(
                            "Content is already centered on the page while Scale is Fit.",
                        );
                    });
                });
                let offsets_on = explicit_scale && !dialog.centered;
                // TASK-163: these are lengths too -- a typed `.5 in` must land
                // as 12.7 mm and the field must repaint in the project's
                // display format. The offsets are stored in millimeters
                // independently of the drawing's internal units.
                rows.row_without_branch(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "", |ui| {
                        ui.horizontal(|ui| {
                            let gap = ui.spacing().item_spacing.x;
                            let half = ((ui.available_width() - gap) / 2.0).max(80.0);
                            for (label, id, value) in [
                                (
                                    "Horizontal offset",
                                    egui::Id::unique("print_offset_x"),
                                    &mut dialog.offset_x_mm,
                                ),
                                (
                                    "Vertical offset",
                                    egui::Id::unique("print_offset_y"),
                                    &mut dialog.offset_y_mm,
                                ),
                            ] {
                                ui.vertical(|ui| {
                                    ui.set_width(half);
                                    ui.label(label);
                                    let edited = ui.add_enabled_ui(offsets_on, |ui| {
                                        host.length_field(ui, id, *value, Some(half))
                                    });
                                    if let Some(next) = edited.inner {
                                        *value = next;
                                    }
                                    edited.response.disabled_hover_hint(
                                        "Offsets place the page's lower-left corner; turn Center off and choose a drawn scale.",
                                    );
                                });
                            }
                        });
                    });
                });
                if !offsets_on {
                    rows.row_without_branch(ui, |ui| {
                        ui.label(egui::RichText::new("Offsets apply only when Center is off.")
                            .small().weak());
                    });
                }
                host.extra_rows(rows, ui, dialog);
            });
            if dialog.editing_sizes {
                outcome.paper_sizes_zoom = match host.paper_sizes_window(ui.ctx(), dialog, paper_sizes_scale) {
                    PaperSizesWindow::Embedded => paper_sizes::floating_editor(
                        ui.ctx(), dialog, paper_sizes_scale, host, host.keyboard_taken(ui.ctx()),
                    ),
                    PaperSizesWindow::Native { closed, zoom } => {
                        if closed {
                            dialog.editing_sizes = false;
                        }
                        zoom
                    }
                };
            }

            print_group(ui, "print_colors_group", "Colors", |rows, ui| {
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Paper color", |ui| {
                        crate::off_on_switch::switch(
                            ui,
                            &mut dialog.paper_color,
                            "Paper color",
                        )
                    });
                });
                // TASK-488.6: all three modes stay visible as one choice set.
                rows.row_without_branch(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "", |ui| {
                        let _ = crate::choice_toggle::choice_toggle(
                            ui,
                            &mut dialog.color_mode,
                            &[
                                (PrintColorMode::AsDrawn, "As drawn"),
                                (PrintColorMode::Grayscale, "Grayscale"),
                                (PrintColorMode::Black, "Black"),
                            ],
                        );
                    });
                });
            });

            print_group(ui, "print_lineweights_group", "Line Weights", |rows, ui| {
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Line weights", |ui| {
                        crate::off_on_switch::switch(
                            ui,
                            &mut dialog.line_weights,
                            "Line weights",
                        )
                    });
                });
                // One row of four choices at the column's full width.
                rows.row_without_branch(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "", |ui| {
                        let _ = crate::choice_toggle::choice_toggle(
                            ui,
                            &mut dialog.lineweight_mode,
                            PrintLineweightMode::LABELS,
                        );
                    });
                });
                if dialog.lineweight_mode == PrintLineweightMode::Override {
                    rows.row(ui, |ui| {
                        crate::form::row_with(ui, &metrics, "Override weight", |ui| {
                            let edited = host.length_field(
                                ui,
                                egui::Id::unique("print_lineweight_override"),
                                dialog.lineweight_override_mm,
                                None,
                            );
                            if let Some(next) = edited {
                                dialog.lineweight_override_mm =
                                    next.max(HAIRLINE_MM);
                            }
                        });
                    });
                }
            });

            print_group(ui, "print_output_group", "3 Output", |rows, ui| {
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Destination", |ui| {
                        let text_scale = crate::theme::current_text_scale(ui);
                        let button_w = 104.0 * text_scale;
                        let gap = 8.0 * text_scale;
                        let field_w = (ui.available_width() - button_w - gap).max(120.0);
                        ui.horizontal(|ui| {
                            let picked = dropdown_value(
                                ui,
                                "print_destination",
                                "PDF (vector)",
                                vec![
                                    crate::dropdown::DropdownOption::new("PDF (vector)"),
                                    crate::dropdown::DropdownOption::heading("Printer").tooltip(
                                        "Printing to a printer, with the driver's own options, is planned for a later phase.",
                                    ),
                                ],
                                Some(0),
                                Some(field_w),
                                |_, _| {},
                            );
                            if picked == Some(0) {
                                dialog.output = PrintOutput::Pdf;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(false, |ui| {
                                        ui.add_sized(
                                            [button_w, ui.spacing().interact_size.y],
                                            egui::Button::new("Properties…"),
                                        )
                                    })
                                    .inner
                                    .disabled_hover_hint(
                                        "Available once printing to a printer exists.",
                                    );
                                },
                            );
                        });
                    });
                });
                rows.row(ui, |ui| {
                    crate::form::row_with(ui, &metrics, "Copies", |ui| {
                        let text_scale = crate::theme::current_text_scale(ui);
                        let button_w = 172.0 * text_scale;
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(false, |ui| {
                                let mut copies = 1.0;
                                crate::value_field::NumberField::new(
                                    &mut copies,
                                    1.0..=99.0,
                                )
                                .decimals(0)
                                .width(100.0 * text_scale)
                                .id(egui::Id::unique("print_copies"))
                                .show(ui);
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(false, |ui| {
                                        ui.add_sized(
                                            [button_w, ui.spacing().interact_size.y],
                                            egui::Button::new("Batch Output…"),
                                        )
                                    })
                                    .inner
                                    .disabled_hover_hint(
                                        "Batch output is future functionality.",
                                    );
                                },
                            );
                        });
                    });
                });
            });

            if dialog.busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Writing the PDF…");
                });
            }
            if let Some(notice) = &dialog.notice {
                let color = if dialog.notice_is_error {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.label(egui::RichText::new(notice).small().color(color));
            }
            // Put the column's bottom edge on the pixel grid: the kit's rows
            // carry fractional text heights, and a fractional bottom edge makes
            // egui's debug build mark the column as unaligned.
            ui.expand_to_include_y(ui.min_rect().bottom().ceil());
        });
}
/// Whether the scale is a drawn one (not Fit), the only case where the page
/// is positioned explicitly.
fn explicit_scale_for(dialog: &PrintDialog) -> bool {
    !matches!(dialog.scale, PrintScale::Fit)
}

#[cfg(test)]
mod tests;
