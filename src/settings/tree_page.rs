//! The settings page drawn as a tree ([`SettingsHost::page_as_tree`]): each
//! section and group is a heading with a trunk down to its children, every
//! setting's control sits in one column for the whole page, and nothing is
//! ruled. Geometry is stated at 100% text and scaled by `s`, the text scale.

use super::*;
use crate::folding_group::{
    header_styled, paint_branch, paint_trunk, TitleStyle, BRANCH_GAP, INDENT, ROW_INDENT,
};
use crate::search::{apply_row_dim, marked_job, paint_row_band, reserve_row_band};
use crate::setting_rows::{
    ARROW_CLEAR, MARK_CENTRE, MARK_ROOM, NOTE_HEIGHT, NOTE_SIZE, ROW_HEIGHT,
};
use crate::spacing::{row_control_height, row_text_font, ROW_CONTROL_HEIGHT};
use crate::text_centre::{line_top_for_lowercase_middle, lowercase_middle};
use crate::theme::current_text_scale;
use egui::{Align, Layout, Pos2, Rect, Sense, UiBuilder};
use std::collections::HashSet;

/// Heading row height (points at 100%).
const HEADING_ROW: f32 = ROW_HEIGHT;
/// Space above a heading that is not the first child: root, then nested.
const HEADING_GAP_ROOT: f32 = 8.0;
const HEADING_GAP_NESTED: f32 = 4.0;
/// From a control's bottom edge to a help line's lowercase middle: the default
/// that [`super::set_help_settle`] overrides for `help_top`. `help_gap` always
/// uses this constant, so a raised settle only moves the help and grows the row.
pub(super) const HELP_SETTLE: f32 = 7.2;
/// Clear space under a wrapped label, or a taller control, or a custom row.
const CLEAR_BELOW: f32 = 4.0;
/// The control column: ideally this far from the left, never closer than the
/// deepest label plus `LABEL_FLOOR_EXTRA`, and never wider than `CONTROL_WIDTH`.
const CONTROL_IDEAL: f32 = 260.0;
const CONTROL_RESERVE: f32 = 280.0;
const CONTROL_MARGIN: f32 = 100.0;
const LABEL_FLOOR_EXTRA: f32 = 80.0;
const CONTROL_WIDTH: f32 = 280.0;
/// The browse button's width; its gap to the path field is 6.
const BROWSE_WIDTH: f32 = 24.0;
const BROWSE_GAP: f32 = 6.0;

/// Where a page's rows sit: every x is absolute, every size is at 100% text.
#[derive(Clone, Copy)]
struct Geo {
    left: f32,
    right: f32,
    /// The text scale.
    s: f32,
    density: f32,
    /// The vertical gap a row packs to (the parent ui's item spacing, restored
    /// inside each control and custom row).
    item_y: f32,
    control_h: f32,
    /// The one control column, for the whole page.
    control: f32,
    /// The control column's width (`R - control`, at most 280 at 100%).
    width: f32,
}

impl Geo {
    fn new<A, Ctx>(ui: &egui::Ui, tree: &[SettingsNode<A, Ctx>], left: f32, right: f32) -> Self {
        let s = current_text_scale(ui);
        let mut geo = Self {
            left,
            right,
            s,
            density: density(ui),
            item_y: ui.spacing().item_spacing.y,
            control_h: row_control_height(ui, &row_text_font(ui)),
            control: left,
            width: 0.0,
        };
        let floor = deepest_label_x(&geo, tree, None) + LABEL_FLOOR_EXTRA * s;
        let ideal = left + CONTROL_IDEAL * s;
        let control = ideal
            .max(floor)
            .min(right - CONTROL_RESERVE * s)
            .max(floor)
            .min(right - CONTROL_MARGIN * s)
            .max(left);
        geo.control = control;
        geo.width = (CONTROL_WIDTH * s).min(right - control).max(0.0);
        geo
    }

    /// Left edge of a heading's arrow box at `depth`.
    fn arrow_left(&self, depth: usize) -> f32 {
        self.left + INDENT * self.s * depth as f32
    }

    /// Where a setting's label starts, under a heading at `parent` (`None` at
    /// the root), indented 16 more when `nested`.
    fn label_x(&self, parent: Option<usize>, nested: bool) -> f32 {
        let base = match parent {
            Some(d) => self.arrow_left(d) + ROW_INDENT * self.s,
            None => self.left,
        };
        base + if nested { INDENT * self.s } else { 0.0 }
    }

    /// The trunk x for the children of a heading at `depth`.
    fn trunk_x(&self, depth: usize) -> f32 {
        self.arrow_left(depth) + INDENT * self.s / 2.0
    }

    fn sizes(&self) -> ControlSizes {
        let w = self.width;
        let s = self.s;
        ControlSizes {
            width: w,
            slider_track: (w - 70.0 * s).max(40.0 * s),
            slider_box: 56.0 * s,
            path_field: (w - (BROWSE_WIDTH + BROWSE_GAP) * s).max(0.0),
            browse: Some(egui::vec2(BROWSE_WIDTH * s, self.control_h)),
        }
    }
}

/// A heading's depth: a root heading is 0, each level down adds one.
fn heading_depth(parent: Option<usize>) -> usize {
    parent.map_or(0, |p| p + 1)
}

/// The deepest label x of any field or custom row in `nodes`.
fn deepest_label_x<A, Ctx>(
    geo: &Geo,
    nodes: &[SettingsNode<A, Ctx>],
    parent: Option<usize>,
) -> f32 {
    let mut worst = geo.left;
    for node in nodes {
        let x = match node {
            SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
                deepest_label_x(geo, children, Some(heading_depth(parent)))
            }
            SettingsNode::Field(f) => geo.label_x(parent, f.nested),
            SettingsNode::Custom { .. } => geo.label_x(parent, false),
        };
        worst = worst.max(x);
    }
    worst
}

/// The key a group is folded under: its path, its label, its sibling index.
fn group_key(path: &str, label: &str, index: usize) -> String {
    format!("{path}{label}#{index}")
}

fn group_id(key: &str) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit_settings_tree_group", key))
}

fn folded_key() -> egui::Id {
    egui::Id::unique("spatial_ui_kit_settings_tree_folded_groups")
}

fn control_height_key(field_id: &'static str, ui: &egui::Ui) -> egui::Id {
    ui.scope_id()
        .with(("spatial_ui_kit_settings_tree_control_h", field_id))
}

/// Unfolds every group on the path to `target`, and every group inside it.
fn unfold_for_target<A, Ctx>(
    nodes: &[SettingsNode<A, Ctx>],
    target: &str,
    path: &str,
    inside: bool,
    folded: &mut HashSet<egui::Id>,
) -> bool {
    let mut found = false;
    for (i, node) in nodes.iter().enumerate() {
        match node {
            SettingsNode::Section { id, children, .. } => {
                let is_target = *id == target;
                let below = unfold_for_target(
                    children,
                    target,
                    &format!("{path}{id}/"),
                    inside || is_target,
                    folded,
                );
                found |= below || is_target;
            }
            SettingsNode::Group { label, children } => {
                let key = group_key(path, label, i);
                let below = unfold_for_target(children, target, &format!("{key}/"), inside, folded);
                if below || inside {
                    folded.remove(&group_id(&key));
                }
                found |= below;
            }
            _ => {}
        }
    }
    found
}

/// The spacing before a heading that is not the first child.
fn heading_gap(geo: &Geo, depth: usize) -> f32 {
    let base = if depth == 0 {
        HEADING_GAP_ROOT
    } else {
        HEADING_GAP_NESTED
    };
    base * geo.s * geo.density
}

/// A heading row at `top`, drawn with its arrow at `depth`. Returns whether the
/// user toggled it, and its rectangle.
fn heading(
    ui: &mut egui::Ui,
    geo: &Geo,
    top: f32,
    depth: usize,
    label: &str,
    open: bool,
) -> (bool, Rect) {
    let row = Rect::from_min_max(
        Pos2::new(geo.arrow_left(depth), top),
        Pos2::new(geo.right, top + HEADING_ROW * geo.s),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().interact_size.y = HEADING_ROW * geo.s;
            header_styled(ui, label, None, depth > 0, open, TitleStyle::Heading)
        },
    )
    .inner
}

/// Walks the page top to bottom, keeping the cursor `y`.
struct Page {
    geo: Geo,
    scroll_to: Option<&'static str>,
    collapsed: Collapsed,
    folded: HashSet<egui::Id>,
    y: f32,
}

impl Page {
    /// Draws one list of sibling nodes. `parent` is the heading they hang from
    /// (its depth, and its first-line middle), `path` names them for folding.
    #[allow(clippy::too_many_arguments)]
    fn nodes<A: Clone, Ctx>(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Ctx,
        host: &impl SettingsHost,
        nodes: &[SettingsNode<A, Ctx>],
        parent: Option<(usize, f32)>,
        path: &str,
        actions: &mut Vec<A>,
    ) {
        let g = self.geo;
        let pd = parent.map(|p| p.0);
        // Custom rows take no branch, so only the other nodes count.
        let branched = nodes
            .iter()
            .filter(|n| !matches!(n, SettingsNode::Custom { .. }))
            .count()
            >= 2;
        let radius = BRANCH_ROUND * g.s;
        let mut trunk_bottom: Option<f32> = None;
        for (i, node) in nodes.iter().enumerate() {
            // (first-line middle, where its branch ends) for a row with a branch.
            let branch: Option<(f32, f32)> = match node {
                SettingsNode::Section {
                    id,
                    label,
                    children,
                } => {
                    let d = heading_depth(pd);
                    if i > 0 {
                        self.y += heading_gap(&g, d);
                    }
                    let top = self.y;
                    let open = !self.collapsed.contains(id);
                    let (toggled, rect) = heading(ui, &g, top, d, label, open);
                    if toggled {
                        if open {
                            self.collapsed.insert(id);
                        } else {
                            self.collapsed.remove(id);
                        }
                    }
                    if self.scroll_to == Some(*id) {
                        ui.scroll_to_rect(rect, Some(Align::TOP));
                    }
                    let mid = top + HEADING_ROW * g.s / 2.0;
                    self.y = top + HEADING_ROW * g.s;
                    if open {
                        let child_path = format!("{path}{id}/");
                        self.nodes(
                            ui,
                            ctx,
                            host,
                            children,
                            Some((d, mid)),
                            &child_path,
                            actions,
                        );
                    }
                    Some((mid, g.arrow_left(d) + 4.0 * g.s))
                }
                SettingsNode::Group { label, children } => {
                    let d = heading_depth(pd);
                    if i > 0 {
                        self.y += heading_gap(&g, d);
                    }
                    let top = self.y;
                    let key = group_key(path, label, i);
                    let gid = group_id(&key);
                    let open = !self.folded.contains(&gid);
                    let (toggled, _) = heading(ui, &g, top, d, label, open);
                    if toggled {
                        if open {
                            self.folded.insert(gid);
                        } else {
                            self.folded.remove(&gid);
                        }
                    }
                    let mid = top + HEADING_ROW * g.s / 2.0;
                    self.y = top + HEADING_ROW * g.s;
                    if open {
                        self.nodes(
                            ui,
                            ctx,
                            host,
                            children,
                            Some((d, mid)),
                            &format!("{key}/"),
                            actions,
                        );
                    }
                    Some((mid, g.arrow_left(d) + 4.0 * g.s))
                }
                SettingsNode::Field(field) => {
                    let mid = self.field_row(ui, ctx, host, field, pd, actions);
                    Some((mid, g.label_x(pd, field.nested) - BRANCH_GAP * g.s))
                }
                SettingsNode::Custom { label, render, .. } => {
                    self.custom_row(ui, ctx, host, label, render, pd, actions);
                    None
                }
            };
            if let (true, Some((d, _)), Some((mid, end_x))) = (branched, parent, branch) {
                paint_branch(ui, g.trunk_x(d), mid, end_x);
                trunk_bottom = Some(mid - radius);
            }
        }
        if let (true, Some((d, pmid)), Some(bottom)) = (branched, parent, trunk_bottom) {
            let top = pmid + INDENT * g.s / 2.0;
            if bottom > top {
                paint_trunk(ui, g.trunk_x(d), top, bottom);
            }
        }
    }

    /// One setting: label at its depth, control in the shared column, help
    /// under the control. Returns the first line's middle.
    fn field_row<A: Clone, Ctx>(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Ctx,
        host: &impl SettingsHost,
        field: &Field<A, Ctx>,
        parent: Option<usize>,
        actions: &mut Vec<A>,
    ) -> f32 {
        let g = self.geo;
        let s = g.s;
        let top = self.y;
        let font = row_text_font(ui);
        let line_h = (ROW_CONTROL_HEIGHT * s).max(g.control_h) + 8.0 * s * g.density;
        let middle = top + line_h / 2.0;
        let mark = host.row_mark(ui.ctx(), field.id);
        let changed_row = field
            .changed_row
            .as_ref()
            .filter(|row| (row.is_changed)(ctx));
        let label_x = g.label_x(parent, field.nested);
        let muted = crate::manager_window::muted_ink(ui);
        let mut name_col = field.label_color.unwrap_or(muted);
        if mark.as_ref().is_some_and(|m| m.dim) {
            name_col = ui.visuals().weak_text_color();
        }
        if !field.enabled {
            name_col = crate::os_style::faded_ink(name_col, ui.visuals().panel_fill, 3.0);
        }
        let slot = mark.as_ref().map(|_| reserve_row_band(ui));

        // The label: its first line's lowercase middle on the row's middle.
        let label_w = (g.control - label_x - MARK_ROOM * s).max(0.0);
        let label_top = line_top_for_lowercase_middle(ui, &font, middle);
        let label_box = Rect::from_min_max(
            Pos2::new(label_x, label_top),
            Pos2::new(
                label_x + label_w,
                ui.available_rect_before_wrap()
                    .bottom()
                    .max(label_top + line_h),
            ),
        );
        let label_rect = ui
            .scope_builder(UiBuilder::new().max_rect(label_box), |ui| {
                let text: egui::WidgetText = match &mark {
                    Some(m) => marked_job(
                        field.label,
                        &m.query,
                        m.current.then_some(0),
                        font.clone(),
                        name_col,
                        ui.visuals().selection.bg_fill,
                    )
                    .into(),
                    None => egui::RichText::new(field.label)
                        .font(font.clone())
                        .color(name_col)
                        .into(),
                };
                let label = egui::Label::new(text).wrap();
                if host.label_menu_enabled(ui.ctx()) {
                    let r = ui.add(label.sense(Sense::click()));
                    r.context_menu(|ui| host.label_context_menu(ui, field.id));
                    r.rect
                } else {
                    ui.add(label).rect
                }
            })
            .inner;
        let label_wrapped = label_rect.height() > ui.ctx().fonts_mut(|f| f.row_height(&font)) * 1.5;

        // The control: at the shared column, centred on the middle when shorter.
        let ctrl_top = middle - g.control_h / 2.0;
        let key = control_height_key(field.id, ui);
        let remembered: Option<f32> = ui.ctx().data(|d| d.get_temp(key));
        let shift = match remembered {
            Some(h) if h < g.control_h => (g.control_h - h) / 2.0,
            _ => 0.0,
        };
        let box_h = (ui.available_rect_before_wrap().bottom() - ctrl_top).max(g.control_h);
        let ctrl_box = Rect::from_min_size(
            Pos2::new(g.control, ctrl_top + shift),
            egui::vec2((g.right - g.control).max(0.0), box_h),
        );
        let sizes = g.sizes();
        let label_col = label_color(ui);
        let drawn = ui
            .scope_builder(UiBuilder::new().max_rect(ctrl_box), |ui| {
                ui.spacing_mut().item_spacing.y = g.item_y;
                if !field.enabled {
                    ui.disable();
                }
                apply_row_dim(ui, mark.as_ref());
                draw_control(ui, ctx, host, field, &sizes, label_col, actions);
            })
            .response
            .rect;
        let drawn_h = drawn.height();
        if remembered != Some(drawn_h) {
            ui.ctx().data_mut(|d| d.insert_temp(key, drawn_h));
            ui.ctx().request_repaint();
        }
        let control_bottom = (middle + g.control_h / 2.0).max(drawn.bottom());

        let mut bottom = top + line_h;
        if drawn_h > g.control_h {
            bottom = bottom.max(drawn.bottom() + CLEAR_BELOW * s);
        }
        if label_wrapped {
            bottom = bottom.max(label_rect.bottom() + CLEAR_BELOW * s);
        }

        // Help: the hover text, or the disabled hint while the row is off.
        let help: Option<&'static str> = match field.disabled_hint {
            Some(hint) => (!field.enabled).then_some(hint),
            None => field.hover,
        };
        if let Some(text) = help {
            let help_font = egui::FontId::proportional(NOTE_SIZE * s);
            let help_color = if mark.as_ref().is_some_and(|m| m.dim) {
                ui.visuals().weak_text_color()
            } else {
                muted
            };
            let help_w = (g.right - g.control)
                .min(comfortable_reading_width(ui))
                .max(0.0);
            let help_top =
                control_bottom + help_settle(ui) * s - lowercase_middle(ui, &help_font);
            let job: egui::WidgetText = match &mark {
                Some(m) => marked_job(
                    text,
                    &m.query,
                    (m.current && match_range(field.label, &m.query).is_none()).then_some(0),
                    help_font.clone(),
                    help_color,
                    ui.visuals().selection.bg_fill,
                )
                .into(),
                None => egui::RichText::new(text)
                    .font(help_font.clone())
                    .color(help_color)
                    .into(),
            };
            let help_rect = ui
                .scope_builder(
                    UiBuilder::new().max_rect(Rect::from_min_size(
                        Pos2::new(g.control, help_top),
                        egui::vec2(help_w, (NOTE_HEIGHT * s).max(1.0)),
                    )),
                    |ui| ui.add(egui::Label::new(job).wrap()).rect,
                )
                .inner;
            // The gap a one-line help leaves in a normal 45 point row. Each
            // wrapped line then adds its own height below the help.
            let one_line = ui.ctx().fonts_mut(|f| f.row_height(&help_font));
            let nominal_help_bottom = middle + g.control_h / 2.0 + HELP_SETTLE * s
                - lowercase_middle(ui, &help_font)
                + one_line;
            let help_gap = top + line_h + NOTE_HEIGHT * s - nominal_help_bottom;
            bottom = bottom.max(help_rect.bottom() + help_gap);
        }

        let row = Rect::from_min_max(Pos2::new(label_x, top), Pos2::new(g.right, bottom));
        if let Some(changed_row) = changed_row {
            let center = Pos2::new(g.control - MARK_CENTRE * s, middle);
            let default_text = changed_row.default_text.as_ref().map(|text| text(ctx));
            if field.enabled {
                let arrow = Pos2::new(g.control - ARROW_CLEAR * s - reset_arrow_reach(ui), middle);
                let resp = changed_mark_with_arrow_at(
                    ui,
                    changed_mark_id(field.id),
                    center,
                    arrow,
                    row,
                    default_text.as_deref(),
                );
                if resp.clicked() {
                    actions.push((changed_row.reset)(ctx));
                }
            } else {
                paint_changed_dot(ui, center);
            }
        }
        if let (Some(m), Some(slot)) = (&mark, slot) {
            paint_row_band(
                ui,
                slot,
                Rect::from_min_max(Pos2::new(label_x, top), Pos2::new(g.right - 6.0, bottom)),
                m,
            );
        }
        self.y = bottom;
        middle
    }

    /// A custom row: at the label x of its depth, to the right edge, 4 clear
    /// above and below, and no branch.
    #[allow(clippy::too_many_arguments)]
    fn custom_row<A: Clone, Ctx>(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Ctx,
        host: &impl SettingsHost,
        label: &'static str,
        render: &(dyn Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync),
        parent: Option<usize>,
        actions: &mut Vec<A>,
    ) {
        let g = self.geo;
        let label_x = g.label_x(parent, false);
        let top = self.y + CLEAR_BELOW * g.s;
        let mark = host.row_mark(ui.ctx(), label);
        let slot = mark.as_ref().map(|_| reserve_row_band(ui));
        let area = Rect::from_min_max(
            Pos2::new(label_x, top),
            Pos2::new(g.right, ui.available_rect_before_wrap().bottom().max(top)),
        );
        let used = ui
            .scope_builder(UiBuilder::new().max_rect(area), |ui| {
                ui.spacing_mut().item_spacing.y = g.item_y;
                apply_row_dim(ui, mark.as_ref());
                render(ui, ctx, actions);
            })
            .response
            .rect;
        if let (Some(m), Some(slot)) = (&mark, slot) {
            paint_row_band(
                ui,
                slot,
                Rect::from_min_max(
                    Pos2::new(label_x, top),
                    Pos2::new(g.right - 6.0, used.bottom()),
                ),
                m,
            );
        }
        self.y = used.bottom() + CLEAR_BELOW * g.s;
    }
}

/// How far a branch's rounded corner reaches, at 100% text.
const BRANCH_ROUND: f32 = crate::folding_group::BRANCH_RADIUS;

/// Draws the page as a tree; see the module docs. Called by `render_content`
/// when [`SettingsHost::page_as_tree`] is true.
pub(super) fn render<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl SettingsHost,
    tree: &[SettingsNode<A, Ctx>],
    scroll_to: Option<&'static str>,
    actions: &mut Vec<A>,
) {
    let avail = ui.available_rect_before_wrap();
    let geo = Geo::new(ui, tree, avail.left(), avail.right());
    let saved_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;

    let mut collapsed: Collapsed = ui
        .ctx()
        .memory(|m| m.data.get_temp(collapsed_key()))
        .unwrap_or_default();
    let mut folded: HashSet<egui::Id> = ui
        .ctx()
        .memory(|m| m.data.get_temp(folded_key()))
        .unwrap_or_default();
    if let Some(target) = scroll_to {
        expand_path(tree, target, &mut collapsed);
        unfold_for_target(tree, target, "", false, &mut folded);
    }

    let mut page = Page {
        geo,
        scroll_to,
        collapsed,
        folded,
        y: avail.top(),
    };
    page.nodes(ui, ctx, host, tree, None, "", actions);

    ui.spacing_mut().item_spacing.y = saved_y;
    let end = page.y.max(avail.top());
    ui.allocate_rect(
        Rect::from_min_max(
            Pos2::new(avail.left(), avail.top()),
            Pos2::new(avail.right(), end),
        ),
        Sense::hover(),
    );
    ui.ctx().memory_mut(|m| {
        m.data.insert_temp(collapsed_key(), page.collapsed);
        m.data.insert_temp(folded_key(), page.folded);
    });
}
