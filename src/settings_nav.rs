//! Shared Settings navigation list.
//! Settings navigation: the collapsible hierarchy beside the content page.
//!
//! Replaces the shared kit's flat `render_nav` for SDB (UI brief 2026-10-25,
//! section 3). Only the root headings are capsules (the Settings window's eight
//! topics have their own row, `settings_topics`); subordinate sections are plain text joined to their
//! parent by rounded elbow branches, and any section that has sub-sections
//! collapses, recursively. Selection is quiet text emphasis, not a pill. This
//! is a Settings-specific refinement; the Document Navigator keeps its own
//! capsule rows.
//!
//! The rows are sections only, as in the kit's nav: nothing is invented
//! below a section. The tree comes from the same `SettingsNode` tree that
//! drives the content page, so ids stay the kit's stable section ids.
//!
//! Collapse state is egui memory keyed by section id, so it survives level
//! changes and searching. While searching, branches holding a hit are shown
//! expanded *without* touching the stored state, so clearing the search puts
//! back exactly what was open. A search never removes a row: sections without
//! a hit are dimmed and the rest carry a hit count.

use crate::settings::{SettingsNode, match_range};
use crate::tooltips::ResponseTooltipExt;
use std::collections::HashSet;

/// The list's preferred appearance (UI brief: "preferred 80%").
pub const DEFAULT_SCALE: f32 = 0.8;
/// Provisional bounds; the brief leaves them open.
pub const MIN_SCALE: f32 = 0.5;
pub const MAX_SCALE: f32 = 1.5;
/// One Ctrl +/- press.
const SCALE_STEP: f32 = 0.1;

const SCALE_ID: &str = "sdb_settings_nav_scale";
// Keep the hierarchy and page body on one fold state. This is the key used
// by spatial-ui-kit's settings::render_content (pinned kit revision).
const COLLAPSED_ID: &str = "spatial_ui_kit_settings_collapsed";
const SELECTED_ID: &str = "sdb_settings_nav_selected";
const GOTO_ID: &str = "sdb_settings_nav_goto";
/// The Settings topic page that holds one page per command (Command Options).
/// It is a branch in the list, not a page of its own.
pub const DEFAULT_COMMAND_OPTIONS_FOLDER_ID: &str = "user.tool_options";

/// One navigable section, with only its sub-sections as children.
#[derive(Debug, PartialEq, Eq)]
pub struct NavNode {
    pub id: &'static str,
    pub label: &'static str,
    pub children: Vec<NavNode>,
    /// Search hits at or under this section (0 without a query).
    pub count: usize,
    /// Where the query sits in this section's own title, if it does.
    pub title_match: Option<std::ops::Range<usize>>,
    /// Whether this page or a descendant has a setting changed from default.
    pub has_changes: bool,
}

/// One flat choice shown in a compact Settings-style navigator.
pub struct ChoiceRow<'a> {
    /// Stable key used for selection and egui memory.
    pub key: &'a str,
    /// Label shown at the left of the row.
    pub label: &'a str,
    /// Count shown at the right of the row.
    pub count: usize,
    /// Explanation shown on hover when the choice needs one.
    pub hint: Option<&'a str>,
}

/// What a search hit is: a settings row, or a section/group title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    Row,
    Header,
}

/// One search hit, in page order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchEntry {
    /// Field id, custom row label, section id, or group title.
    pub key: &'static str,
    pub kind: MatchKind,
    /// Section ids from the top down to the nearest enclosing section
    /// (including the section itself for a section-title hit). A section's
    /// count is the hits whose chain contains it.
    pub chain: Vec<&'static str>,
}

impl MatchEntry {
    /// The nearest enclosing section, to scroll to.
    pub fn section(&self) -> &'static str {
        self.chain.last().copied().unwrap_or("")
    }
}

/// The query as matched: trimmed and ASCII-lowercased (empty = no search).
pub fn normalize_query(query: &str) -> String {
    query.trim().to_ascii_lowercase()
}

/// Every hit for `query`, in page order: row labels and descriptions, custom
/// row labels, and section and group titles. Case-insensitive substring.
pub fn find_matches<A, Ctx>(tree: &[SettingsNode<A, Ctx>], query: &str) -> Vec<MatchEntry> {
    find_matches_with(tree, query, |_| &[])
}

pub fn find_matches_with<A, Ctx>(tree: &[SettingsNode<A, Ctx>], query: &str, aliases: fn(&str) -> &'static [&'static str]) -> Vec<MatchEntry> {
    fn walk<A, Ctx>(
        nodes: &[SettingsNode<A, Ctx>],
        q: &str,
        chain: &mut Vec<&'static str>,
        out: &mut Vec<MatchEntry>,
        aliases: fn(&str) -> &'static [&'static str],
    ) {        let hit = |text: &str| match_range(text, q).is_some();
        let alias_hit = |key: &str| aliases(key).iter().any(|alias| alias.contains(q));
        for node in nodes {
            match node {
                SettingsNode::Section {
                    id,
                    label,
                    children,
                } => {
                    chain.push(id);
                    if hit(label) || alias_hit(id) {
                        out.push(MatchEntry {
                            key: id,
                            kind: MatchKind::Header,
                            chain: chain.clone(),
                        });
                    }
                    walk(children, q, chain, out, aliases);
                    chain.pop();
                }
                SettingsNode::Group { label, children } => {
                    if hit(label) || alias_hit(label) {
                        out.push(MatchEntry {
                            key: label,
                            kind: MatchKind::Header,
                            chain: chain.clone(),
                        });
                    }
                    walk(children, q, chain, out, aliases);
                }
                SettingsNode::Field(f) => {
                    if hit(f.label) || f.hover.is_some_and(hit) || alias_hit(f.id) {
                        out.push(MatchEntry {
                            key: f.id,
                            kind: MatchKind::Row,
                            chain: chain.clone(),
                        });
                    }
                }
                SettingsNode::Custom { label, .. } => {
                    if hit(label) || alias_hit(label) {
                        out.push(MatchEntry {
                            key: label,
                            kind: MatchKind::Row,
                            chain: chain.clone(),
                        });
                    }
                }
            }
        }
    }
    let q = normalize_query(query);
    let mut out = Vec::new();
    if !q.is_empty() {
        walk(tree, &q, &mut Vec::new(), &mut out, aliases);
    }
    out
}

/// The hit after (or before) `current`, wrapping at both ends; the first hit
/// forward and the last backward when nothing is current. `None` when there
/// are no hits.
pub fn step_match(current: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (current, forward) {
        (None, true) => 0,
        (None, false) => len - 1,
        (Some(i), true) => (i + 1) % len,
        (Some(i), false) => (i.min(len - 1) + len - 1) % len,
    })
}

/// The count shown beside the search box.
pub fn match_count_text(n: usize) -> String {
    match n {
        0 => "No matches".to_owned(),
        1 => "1 match".to_owned(),
        n => format!("{n} matches"),
    }
}

/// The section hierarchy for `tree`. A query never removes a row: it only
/// sets each section's hit count and title match.
pub fn build_nav<A, Ctx>(tree: &[SettingsNode<A, Ctx>], query: &str) -> Vec<NavNode> {
    build_nav_inner(tree, query, None)
}

fn build_nav_inner<A, Ctx>(
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    changes: Option<&Ctx>,
) -> Vec<NavNode> {
    let q = normalize_query(query);
    let entries = find_matches(tree, query);
    build_nav_nodes(tree, &q, &entries, changes)
}

fn build_nav_nodes<A, Ctx>(
    tree: &[SettingsNode<A, Ctx>],
    q: &str,
    entries: &[MatchEntry],
    changes: Option<&Ctx>,
) -> Vec<NavNode> {
    let mut out = Vec::new();
    for node in tree {
        match node {
            SettingsNode::Section {
                id,
                label,
                children,
            } => out.push(NavNode {
                id,
                label,
                children: build_nav_nodes(children, q, entries, changes),
                count: entries.iter().filter(|e| e.chain.contains(id)).count(),
                title_match: match_range(label, q),
                has_changes: changes
                    .is_some_and(|ctx| crate::settings::section_has_changes(node, ctx)),
            }),
            // Groups have no row of their own; sections inside one still do.
            SettingsNode::Group { children, .. } => {
                out.extend(build_nav_nodes(children, q, entries, changes))
            }
            SettingsNode::Field(_) | SettingsNode::Custom { .. } => {}
        }
    }
    out
}

/// Whether `node`'s children are drawn: opened while searching if the branch
/// holds a hit (so it is visible), otherwise unless the user collapsed it.
pub fn is_expanded(node: &NavNode, collapsed: &HashSet<&'static str>, searching: bool) -> bool {
    !node.children.is_empty() && ((searching && node.count > 0) || !collapsed.contains(node.id))
}

/// The list scale after `key_steps` Ctrl +/- presses (each one step) and a
/// wheel/pinch `zoom_delta` (a factor, 1.0 = none), kept within bounds.
pub fn next_scale(scale: f32, key_steps: i32, zoom_delta: f32) -> f32 {
    // A snapshot built without a saved value carries 0.0: use the default.
    let scale = if scale > 0.0 { scale } else { DEFAULT_SCALE };
    let stepped = scale + SCALE_STEP * key_steps as f32;
    // Three decimals: a single wheel notch is a small factor, and rounding to
    // whole percents swallowed it so the wheel felt sticky. The shared window
    // clamp (TASK-1017) keeps a garbage wheel factor from leaving NaN or an
    // unreachable scale behind.
    ((stepped * zoom_delta).clamp(MIN_SCALE, MAX_SCALE) * 1000.0).round() / 1000.0
}

/// Snap a scale to the nearest 5% step, so a continuous Ctrl+wheel gesture
/// lands on whole percentages (and exactly 100%) instead of accumulating
/// arbitrary values such as 101%. Stepped-zoom surfaces — the Command
/// Reference — quantise their scale through this rather than per-panel code.
pub fn snap_scale_to_steps(scale: f32) -> f32 {
    const STEP: f32 = 0.05;
    let snapped = (scale / STEP).round() * STEP;
    // Three decimals: `17 * 0.05` is `0.85000001` in f32, so round the noise
    // away or `assert_eq!(snap_scale_to_steps(0.83), 0.85)` would fail.
    ((snapped.clamp(MIN_SCALE, MAX_SCALE)) * 1000.0).round() / 1000.0
}

/// The scale to build this frame's zoom input on (TASK-148, the one shared
/// rule for every zoomable region). A window's saved scale reaches it a few
/// frames after a change (action -> settings -> snapshot); rebuilding from that
/// stale saved value made the region snap back between a wheel notch and the
/// saved value arriving -- the jitter. So the region remembers its own latest
/// result under `id` and builds on it until the saved value changes (which
/// means someone else, such as a reset, changed it, and that wins).
pub fn zoom_base(ui: &egui::Ui, id: egui::Id, persisted: f32) -> f32 {
    let (seen, latest) = ui
        .memory(|m| m.data.get_temp::<(f32, f32)>(id))
        .unwrap_or((persisted, persisted));
    if seen == persisted { latest } else { persisted }
}

/// Records this frame's result for [`zoom_base`].
pub fn remember_zoom(ui: &egui::Ui, id: egui::Id, persisted: f32, scale: f32) {
    ui.memory_mut(|m| m.data.insert_temp(id, (persisted, scale)));
}

const ZOOM_CLAIM_ID: &str = "sdb_region_zoom_claimed_pass";

/// Marks this pass as one where a region that scales on its own is under the
/// pointer, so the whole-interface scale hotkeys must stand down: a key the
/// region did not get to consume (first frame, focus churn) must never also
/// change the whole interface.
pub fn claim_zoom_input(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ZOOM_CLAIM_ID), pass));
}

/// Whether a self-scaling region claimed zoom input this pass or the last
/// (the hotkey check runs after the panels, but panels draw earlier in the
/// pass, so the previous pass also counts for a region not yet drawn).
pub fn zoom_input_claimed(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(egui::Id::unique(ZOOM_CLAIM_ID)))
        .is_some_and(|p| p + 1 >= pass)
}

/// The one store for a navigation list's latest scale: the key the shared
/// region handler writes under, made from the list's scope (`None` for the
/// unscoped Settings list). [`scale`] and [`scoped_scale`] read it, so the
/// list keeps no second copy of its own.
fn nav_scale_id(scope: Option<egui::Id>) -> egui::Id {
    scope.map_or_else(|| egui::Id::unique(SCALE_ID), |scope| scope.with(SCALE_ID))
}

/// The Settings list's current scale (shown in the pinned caption).
pub fn scale(ctx: &egui::Context) -> f32 {
    ctx.memory(|m| m.data.get_temp::<(f32, f32)>(nav_scale_id(None)))
        .map_or(DEFAULT_SCALE, |(_, latest)| latest)
}

/// A scoped list's current scale (shown in its pinned caption), isolated under
/// `scope` so one window's zoom never shares another's. [`render_nav_scoped`]
/// writes this same key each frame through [`region_scale_input_scoped`]; a
/// caption reads it from here rather than from a frame-local return value, so
/// its wording does not depend on which nested panel's closure happens to run
/// first (Help Center, TASK-193).
pub fn scoped_scale(ctx: &egui::Context, scope: egui::Id) -> f32 {
    ctx.memory(|m| m.data.get_temp::<(f32, f32)>(nav_scale_id(Some(scope))))
        .map_or(DEFAULT_SCALE, |(_, latest)| latest)
}

/// Scale input for any independently scaled region (UI brief 2026-10-25):
/// Ctrl +/- when a widget inside `region` has keyboard focus (and no text
/// editor wants the keyboard), Ctrl+wheel with the pointer over it, Ctrl+0 to
/// reset to `reset_to`. Handled keys are consumed so they never reach the
/// drawing zoom or the whole-interface scale shortcuts. `region` is last
/// frame's rect of the region (`None` before it has been drawn).
pub fn region_scale_input(
    ui: &mut egui::Ui,
    scale: f32,
    region: Option<egui::Rect>,
    reset_to: f32,
) -> f32 {
    let id = egui::Id::unique(("sdb_region_zoom_latest", ui.scope_id()));
    region_scale_input_with_key(ui, scale, region, reset_to, id)
}

/// [`region_scale_input`] for a navigation list: the result is stored under
/// the key made from the list's `scope`, the same key [`scale`] and
/// [`scoped_scale`] read for the pinned captions. One store, no mirror.
pub fn region_scale_input_scoped(
    ui: &mut egui::Ui,
    scale: f32,
    region: Option<egui::Rect>,
    reset_to: f32,
    scope: Option<egui::Id>,
) -> f32 {
    region_scale_input_with_key(ui, scale, region, reset_to, nav_scale_id(scope))
}

fn region_scale_input_with_key(
    ui: &mut egui::Ui,
    scale: f32,
    region: Option<egui::Rect>,
    reset_to: f32,
    id: egui::Id,
) -> f32 {
    let ctx = ui.ctx().clone();
    let over = region.is_some_and(|rect| {
        ui.input(|i| i.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p))
    });
    // The pointer picks the region; focus only decides when there is no pointer.
    let no_pointer = ui.input(|i| i.pointer.hover_pos().is_none());
    // A text editor owning the keyboard blocks the keys; a focused
    // non-text widget inside the region (a nav row) is exactly the
    // no-pointer focus this branch exists for, so the gate is the text
    // edit (plus a field that just finished with a key arriving), not
    // `keyboard_taken`'s any-focused-widget answer.
    let text_wants_keyboard = ctx.text_edit_focused() || ctx.egui_wants_keyboard_input();
    let focus_in = !text_wants_keyboard
        && (over
            || (no_pointer
                && region.is_some_and(|rect| {
                    ctx.memory(|m| m.focused())
                        .and_then(|id| ctx.read_response(id))
                        .is_some_and(|r| rect.contains(r.rect.center()))
                })));
    if over {
        claim_zoom_input(&ctx);
    }
    let (steps, reset) = if focus_in {
        ui.input_mut(|i| {
            let mut steps = 0;
            for (key, step) in [
                (egui::Key::Minus, -1),
                (egui::Key::Equals, 1),
                (egui::Key::Plus, 1),
            ] {
                while i.consume_key(egui::Modifiers::COMMAND, key) {
                    steps += step;
                }
            }
            (
                steps,
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num0),
            )
        })
    } else {
        (0, false)
    };
    let zoom = if over {
        ui.input(|i| i.zoom_delta())
    } else {
        1.0
    };
    // The caller's `scale` is its saved value, which can lag behind; `id` is
    // this region's one latest-scale store (see `zoom_base`).
    let result = if reset {
        reset_to
    } else {
        next_scale(zoom_base(ui, id, scale), steps, zoom)
    };
    remember_zoom(ui, id, scale, result);
    result
}

fn shortfall_id() -> egui::Id {
    egui::Id::unique("sdb_settings_nav_label_shortfall")
}

/// Records that a navigation label needed `points` more room this frame.
pub fn note_label_shortfall(ctx: &egui::Context, points: f32) {
    ctx.data_mut(|d| {
        let worst = d.get_temp::<f32>(shortfall_id()).unwrap_or(0.0);
        d.insert_temp(shortfall_id(), worst.max(points));
    });
}

/// The widest label shortfall recorded since the last call, cleared for the
/// next frame: how much wider the navigation list must be so no label is cut.
pub fn take_label_shortfall(ctx: &egui::Context) -> f32 {
    ctx.data_mut(|d| d.remove_temp::<f32>(shortfall_id()).unwrap_or(0.0))
}

pub struct Metrics {
    row_h: f32,
    pub font: egui::FontId,
    chevron: f32,
    /// The list's own zoom (Settings' preferred 80% or the caller's), before
    /// the live text size.
    pub scale: f32,
}

impl Metrics {
    pub fn new(ui: &egui::Ui, scale: f32) -> Self {
        let body = egui::TextStyle::Body.resolve(ui.style());
        let font = egui::FontId::proportional(body.size * scale);
        let row_h = crate::spacing::row_control_height(ui, &font);
        Self {
            row_h,
            font,
            chevron: 12.0 * scale,
            scale,
        }
    }
}

/// Draws the hierarchy and returns the section id the user chose this frame.
///
/// The list scales on its own (Ctrl +/- while it has focus, Ctrl+wheel over
/// it); the switch, search and file actions around it never do. The scaling
/// input is consumed here so a focused list's Ctrl +/- does not also step the
/// whole interface's scale, and egui's own end-of-frame zoom shortcut finds
/// nothing left to act on.
pub fn render_nav<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
) -> NavOutput {
    render_nav_inner(ui, tree, query, persisted_scale, None, None)
}

/// Draws the Settings window's list: the eight topics, each with its icon and
/// its pages, marked where a setting is changed. `current` is the page the
/// window shows. A page's own headings stay on the page, not in the list.
pub fn render_topics<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
    changes: &Ctx,
    current: Option<&'static str>,
    topic_options: &crate::settings_topics::TopicOptions,
) -> NavOutput {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(SELECTED_ID), current));
    render_nav_styled(ui, tree, query, persisted_scale, None, Some(changes), true, Some(topic_options))
}
/// Folds every topic in `topics` but `open`: how the Settings list starts.
pub fn fold_topics_except(
    ctx: &egui::Context,
    topics: impl IntoIterator<Item = &'static str>,
    open: &'static str,
) {
    ctx.data_mut(|d| {
        let folded: &mut HashSet<&'static str> =
            d.get_temp_mut_or_default(egui::Id::unique(COLLAPSED_ID));
        folded.extend(topics.into_iter().filter(|id| *id != open));
        folded.remove(open);
    });
}

/// Opens `topic` in the Settings list and leaves the others as they are.
pub fn open_topic(ctx: &egui::Context, topic: &'static str) {
    fold_topics_except(ctx, [], topic);
}

/// Draw the Settings hierarchy with state isolated under `scope`. Settings
/// uses [`render_nav`] and Help uses this form so the two windows can share
/// the same navigation behavior without sharing their fold, selection, or
/// zoom state.
pub fn render_nav_scoped<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
    scope: egui::Id,
) -> NavOutput {
    render_nav_inner(ui, tree, query, persisted_scale, Some(scope), None)
}

/// Scoped form of [`render_nav`] that marks each page with changed descendants.
pub fn render_nav_scoped_with_changes<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
    scope: egui::Id,
    changes: &Ctx,
) -> NavOutput {
    render_nav_inner(ui, tree, query, persisted_scale, Some(scope), Some(changes))
}

/// Draws a flat set of counted choices with the Settings navigator's row
/// density, selection outline, hover fill and keyboard-accessible buttons.
/// Command menus need counts beside every category, while the full settings
/// tree intentionally computes counts only for active searches.
pub fn render_choice_rows<'a>(
    ui: &mut egui::Ui,
    scope: egui::Id,
    choices: &[ChoiceRow<'a>],
    selected: &str,
) -> Option<&'a str> {
    let metrics = Metrics::new(ui, 1.0);
    let mut chosen = None;
    for choice in choices {
        let row_height = metrics.row_h.max(ui.spacing().interact_size.y);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), row_height),
            egui::Sense::hover(),
        );
        let response = ui.interact(
            rect,
            scope.with(("settings_nav_choice", choice.key)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, choice.label.to_owned())
        });
        if response.clicked() {
            chosen = Some(choice.key);
        }
        let hovered = response.hovered();
        let focused = response.has_focus();
        if let Some(hint) = choice.hint {
            response.hover_hint(hint);
        }

        let visuals = ui.visuals();
        if choice.key == selected {
            ui.painter().rect_stroke(
                rect.shrink2(egui::vec2(0.0, 1.0)),
                7.0,
                egui::Stroke::new(1.0, visuals.selection.bg_fill),
                egui::StrokeKind::Inside,
            );
        } else if hovered || focused {
            ui.painter().rect_filled(
                rect.shrink2(egui::vec2(0.0, 2.0)),
                4.0,
                visuals.widgets.hovered.weak_bg_fill,
            );
        }
        let color = if choice.key == selected {
            visuals.strong_text_color()
        } else {
            visuals.text_color()
        };
        ui.painter().text(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            choice.label,
            metrics.font.clone(),
            color,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            choice.count.to_string(),
            egui::TextStyle::Small.resolve(ui.style()),
            visuals.weak_text_color(),
        );
    }
    chosen
}

/// Puts `id` in a scoped navigator's selected slot regardless of what was
/// there, so the list shows the page its window is really on: a row picked by
/// a click is remembered by the window itself, and the list follows it.
pub fn select_section(ctx: &egui::Context, scope: egui::Id, id: &'static str) {
    ctx.data_mut(|data| data.insert_temp(scope.with(SELECTED_ID), Some(id)));
}

/// Picks `section` and opens `folder` (a tree row key), for a window coming
/// back from a search: the open topic is the picked row, its folder open.
pub fn reveal_section(
    ctx: &egui::Context,
    scope: egui::Id,
    section: &'static str,
    folder: &'static str,
) {
    select_section(ctx, scope, section);
    let collapsed_key = scope.with(COLLAPSED_ID);
    let mut collapsed: HashSet<&'static str> = ctx
        .data(|data| data.get_temp(collapsed_key))
        .unwrap_or_default();
    if collapsed.remove(folder) {
        ctx.data_mut(|data| data.insert_temp(collapsed_key, collapsed));
    }
}

fn render_nav_inner<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
    scope: Option<egui::Id>,
    changes: Option<&Ctx>,
) -> NavOutput {
    render_nav_styled(ui, tree, query, persisted_scale, scope, changes, false, None)
}

fn render_nav_styled<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    persisted_scale: f32,
    scope: Option<egui::Id>,
    changes: Option<&Ctx>,
    topics: bool,
    topic_options: Option<&crate::settings_topics::TopicOptions>,
) -> NavOutput {
    let key = |name: &str| scope.map_or_else(|| egui::Id::unique(name), |scope| scope.with(name));
    // The shared region handler owns the keys, the wheel, the lagging-saved
    // value base, and the zoom claim (`claim_zoom_input` while the pointer
    // is over the list). It decides focus from the focused widget inside
    // the clip rect when there is no pointer, which is the `was_focused`
    // rule this list used to keep for itself. Its result lands in the one
    // store `scale` and `scoped_scale` read (`region_scale_input_scoped`),
    // so this list keeps no mirror copy of its own.
    let scale = region_scale_input_scoped(
        ui,
        persisted_scale,
        Some(ui.clip_rect()),
        DEFAULT_SCALE,
        scope,
    );

    let mut nav = build_nav_inner(tree, query, changes);
    if topics {
        for page in nav.iter_mut().flat_map(|topic| &mut topic.children) {
            // Command Options is a branch of command pages, four levels deep;
            // every other page is a single page and shows no children.
            if page.id != DEFAULT_COMMAND_OPTIONS_FOLDER_ID {
                page.children.clear();
            }
        }
    }
    let searching = !query.trim().is_empty();
    let collapsed_key = key(COLLAPSED_ID);
    let selected_key = key(SELECTED_ID);
    // Read and write the same type: the selected id is stored as an
    // `Option`, so a plain `&str` read would never see a click's write.
    let mut collapsed: HashSet<&'static str> = ui
        .memory(|m| m.data.get_temp(collapsed_key))
        .unwrap_or_default();
    let mut selected: Option<&'static str> = ui
        .memory(|m| m.data.get_temp::<Option<&'static str>>(selected_key))
        .flatten();
    let metrics = Metrics::new(ui, scale);
    // The root capsule is centred on its row and, at a larger Text Size,
    // taller than it, so it pokes above the scroll viewport. Give the clip
    // room for it rather than moving the rows down (which would break the
    // approved 8 points under the search box). Every Settings list comes
    // through here.
    let f = metrics.scale * crate::theme::current_text_scale(ui);
    let capsule_h = crate::tree_branches::ROOT_ROW_HEIGHT * f;
    let over = ((capsule_h - metrics.row_h) * 0.5).max(0.0) + 1.0;
    let clip = ui.clip_rect();
    ui.set_clip_rect(egui::Rect::from_min_max(
        egui::pos2(clip.left(), clip.top() - over),
        clip.max,
    ));
    let mut chosen = None;
    let goto_key = key(GOTO_ID);
    let mut goto: Option<&'static str> = None;
    let focus_row: Option<&'static str> = ui.memory_mut(|m| m.data.remove_temp(goto_key));

    {
        let mut cx = TreeCtx {
            collapsed: &mut collapsed,
            selected: &mut selected,
            chosen: &mut chosen,
            searching,
            search_query: searching.then_some(query),
            focus_row,
            goto: &mut goto,
            scroll_to: None,
            depth_cap: usize::MAX,
            report_shortfall: true,
            context_menu: None,
            rows: None,
        };
        if topics {
            crate::settings_topics::draw_topics(ui, &nav, &metrics, &mut cx, topic_options.expect("topic options are provided"));
        }
        for (i, root) in nav.iter().enumerate().filter(|_| !topics) {
            if i > 0 {
                ui.add_space(metrics.row_h * 0.3);
            }
            draw_node(ui, root, 0, None, &metrics, &mut cx);
        }
    }

    ui.memory_mut(|m| {
        if let Some(row) = goto {
            m.data.insert_temp(goto_key, row);
        }
        m.data.insert_temp(collapsed_key, collapsed);
        m.data.insert_temp(selected_key, selected);
    });
    NavOutput {
        chosen,
        selected,
        scale: (scale != persisted_scale).then_some(scale),
        current_scale: scale,
    }
}

/// What the navigation reports back each frame.
pub struct NavOutput {
    /// The section the user chose this frame.
    pub chosen: Option<&'static str>,
    /// The currently selected section, including a prior click.
    pub selected: Option<&'static str>,
    /// The new list scale when it changed, to be persisted.
    pub scale: Option<f32>,
    /// The current navigation scale for a pinned zoom caption.
    pub current_scale: f32,
}

/// What the shared tree drawer needs to know about a row. The Settings and Help
/// hierarchies use [`NavNode`]; the Navigator's group tree (TASK-314) uses its own
/// node type, so both get the same elbows, chevrons, keys and density.
pub trait TreeItem: Sized {
    /// Stable identity of a row: fold state, selection and keyboard moves key on it.
    type Key: Clone + Eq + std::hash::Hash + std::fmt::Debug + Send + Sync + 'static;
    fn key(&self) -> Self::Key;
    fn label(&self) -> &str;
    fn children(&self) -> &[Self];
    /// Search hits at or under this row (0 without a query).
    fn count(&self) -> usize {
        0
    }
    /// Where the query sits in the row's own title.
    fn title_match(&self) -> Option<std::ops::Range<usize>> {
        None
    }
    fn has_changes(&self) -> bool {
        false
    }
    /// Whether the row shows its count all the time, not only while searching
    /// (the Symbol Navigator's groups always show theirs).
    fn shows_count(&self) -> bool {
        false
    }
    /// Whether a click selects the row. A heading can opt out and only toggle.
    fn selectable(&self) -> bool {
        true
    }
    /// Whether the row has a right-click menu.
    fn has_context_menu(&self) -> bool {
        true
    }
    /// The stable anchor key a guide can point at (TASK-373), if any.
    fn anchor_key(&self) -> Option<String> {
        None
    }
    /// Whether this node's children start one branch arm right of the trunk
    /// (only the Command Options branch needs the room for its fold arrows;
    /// other trees keep egui's own indent).
    fn branch_arm_indent(&self) -> bool {
        false
    }
}

impl TreeItem for NavNode {
    type Key = &'static str;
    fn key(&self) -> &'static str {
        self.id
    }
    fn label(&self) -> &str {
        self.label
    }
    fn children(&self) -> &[NavNode] {
        &self.children
    }
    fn count(&self) -> usize {
        self.count
    }
    fn title_match(&self) -> Option<std::ops::Range<usize>> {
        self.title_match.clone()
    }
    fn has_changes(&self) -> bool {
        self.has_changes
    }
    /// Command Options and its command groups are branches, not pages: a
    /// click only opens or folds them.
    fn selectable(&self) -> bool {
        self.id != DEFAULT_COMMAND_OPTIONS_FOLDER_ID && !self.id.starts_with("commands.")
    }
    fn branch_arm_indent(&self) -> bool {
        self.id == "user.group.commands"
            || self.id == DEFAULT_COMMAND_OPTIONS_FOLDER_ID
            || self.id.starts_with("commands.")
    }
    fn anchor_key(&self) -> Option<String> {
        Some(format!("nav.{}", self.id))
    }
}

/// Per-frame state shared by every row of one tree.
pub struct TreeCtx<'a, K> {
    pub collapsed: &'a mut HashSet<K>,
    pub selected: &'a mut Option<K>,
    pub chosen: &'a mut Option<K>,
    pub searching: bool,
    /// Query text for the shared, padded match treatment; absent for trees
    /// that do not participate in search (for example the group navigator).
    pub search_query: Option<&'a str>,
    /// The row that takes keyboard focus this frame (set by Left-to-parent last frame).
    pub focus_row: Option<K>,
    /// Set when Left asks to move focus to a parent row; applied next frame.
    pub goto: &'a mut Option<K>,
    /// The row to scroll into view this frame.
    pub scroll_to: Option<K>,
    /// Depth from which rows stop indenting and show their depth number instead.
    pub depth_cap: usize,
    /// Report labels cut short so the host can widen the list (the Settings
    /// navigation, TASK-453); other trees keep their own width.
    pub report_shortfall: bool,
    /// Optional right-click menu for rows, receiving the row label and key.
    /// The Settings tree leaves it empty; the Navigator's group tree uses it
    /// for its external-save action (TASK-526).
    pub context_menu: Option<&'a mut dyn FnMut(&mut egui::Ui, &str, &K)>,
    /// Selectable rows drawn this frame, for a host that runs its own keyboard
    /// navigation over them (the Symbol Navigator's list navigation).
    pub rows: Option<&'a mut Vec<TreeRow<K>>>,
}

/// One selectable row as drawn, for a host's keyboard navigation.
pub struct TreeRow<K> {
    pub key: K,
    pub id: egui::Id,
    pub selected: bool,
    pub focused: bool,
    pub label: String,
}

/// Whether `node`'s children are drawn (see [`is_expanded`]), for any node type.
pub fn tree_expanded<N: TreeItem>(node: &N, cx: &TreeCtx<'_, N::Key>) -> bool {
    !node.children().is_empty()
        && ((cx.searching && node.count() > 0) || !cx.collapsed.contains(&node.key()))
}

/// Draws one node and its visible descendants; returns the node's row
/// midline (y), which its parent's branch connects to, and the row's rect.
pub fn draw_node<N: TreeItem>(
    ui: &mut egui::Ui,
    node: &N,
    depth: usize,
    parent: Option<N::Key>,
    m: &Metrics,
    cx: &mut TreeCtx<'_, N::Key>,
) -> (f32, egui::Rect) {
    let key = node.key();
    let expandable = !node.children().is_empty();
    let expanded = tree_expanded(node, cx);
    let capped = depth >= cx.depth_cap;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, m.row_h), egui::Sense::hover());
    if let Some(anchor) = node.anchor_key() {
        crate::tooltips::mark_anchor(ui.ctx(), &anchor, rect);
    }
    let chevron_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + if depth == 0 { 8.0 } else { 0.0 }, rect.top()),
        egui::vec2(m.chevron + 4.0, m.row_h),
    );
    let label_left = chevron_rect.right() + 2.0;
    let label_rect = egui::Rect::from_min_max(egui::pos2(label_left, rect.top()), rect.max);

    let id = ui.scope_id().with(("settings_nav_row", &key));
    let label_resp = ui.interact(label_rect, id, egui::Sense::click());
    let chevron_resp =
        expandable.then(|| ui.interact(chevron_rect, id.with("chevron"), egui::Sense::click()));
    if cx.focus_row.as_ref() == Some(&key) {
        label_resp.request_focus();
        cx.focus_row = None;
    }
    if cx.scroll_to.as_ref() == Some(&key) {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
        cx.scroll_to = None;
    }
    let mut toggle = chevron_resp.as_ref().is_some_and(|r| r.clicked());
    // A heading that is not selectable toggles on its label, as the kit tree
    // does; a selectable row selects instead.
    if expandable && !node.selectable() {
        toggle |= label_resp.clicked();
    }
    if label_resp.has_focus() || chevron_resp.as_ref().is_some_and(|r| r.has_focus()) {
        // Left collapses an open row, otherwise moves to the parent; Right
        // expands a closed row; once per press.
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if expandable {
            toggle |= (left && expanded) || (right && !expanded);
        }
        if left
            && !(expandable && expanded)
            && let Some(parent) = &parent
        {
            *cx.goto = Some(parent.clone());
        }
    }
    if toggle && !(cx.searching && node.count() > 0) {
        if expanded {
            cx.collapsed.insert(key.clone());
        } else {
            cx.collapsed.remove(&key);
        }
    }
    if label_resp.clicked() && node.selectable() {
        *cx.chosen = Some(key.clone());
        *cx.selected = Some(key.clone());
    }
    label_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, node.label().to_owned())
    });
    if let Some(rows) = cx.rows.as_mut()
        && node.selectable()
    {
        rows.push(TreeRow {
            key: key.clone(),
            id,
            selected: cx.selected.as_ref() == Some(&key),
            focused: label_resp.has_focus(),
            label: node.label().to_owned(),
        });
    }

    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let painter = ui.painter();
        let is_selected = cx.selected.as_ref() == Some(&key);
        let f = m.scale * crate::theme::current_text_scale(ui);
        if depth == 0 {
            // The one shared root capsule (Chris, 2026-12-12): 20 tall,
            // corner 4, 4 in from the list's frame on both sides.
            let cap = crate::tree_branches::root_row_capsule(ui.max_rect(), rect, f);
            crate::tree_branches::paint_root_row_capsule(ui, cap, f);
        }
        if is_selected {
            // The picked row is plain gray, radius 5, with no highlight frame
            // (the one look's settled answer). Same gray as the shared list.
            let gray = match crate::interface_tokens::theme_colors(ui) {
                Some(colors) => colors.chip_hover,
                None => v.widgets.hovered.weak_bg_fill,
            };
            painter.rect_filled(rect, (5.0 * f).round(), gray);
        }
        if label_resp.hovered() || label_resp.has_focus() {
            painter.rect_filled(
                label_rect.shrink2(egui::vec2(0.0, 2.0)),
                4.0,
                v.widgets.hovered.weak_bg_fill,
            );
        }
        if expandable {
            // The one shared fold arrow (TASK-350, TASK-927): the same size the
            // Link Manager draws, from one constant.
            paint_fold_arrow(ui, chevron_rect.center(), f, expanded);
        }
        let dimmed = cx.searching && node.count() == 0;
        let text_color = if dimmed {
            v.weak_text_color()
        } else if depth == 0 {
            v.strong_text_color()
        } else {
            v.text_color()
        };
        // The right end of the row holds the count (the hit count while
        // searching, or always for a row that asks), or the depth number once
        // the row has stopped indenting.
        let hit_count = if cx.searching {
            Some(node.count()).filter(|count| *count > 0)
        } else if node.shows_count() {
            Some(node.count())
        } else {
            None
        };
        let changed_mark_space = if node.has_changes() {
            m.row_h * 0.7
        } else {
            0.0
        };
        let count_w = if let Some(count) = hit_count.filter(|_| cx.searching) {
            let g =
                painter.layout_no_wrap(count.to_string(), m.font.clone(), v.strong_text_color());
            let badge = egui::Rect::from_center_size(
                egui::pos2(
                    rect.right() - 6.0 - changed_mark_space - g.size().x / 2.0 - 4.0,
                    rect.center().y,
                ),
                g.size() + egui::vec2(8.0, 3.0),
            );
            painter.rect_filled(badge, 4.0, v.selection.bg_fill.gamma_multiply(0.18));
            painter.rect_stroke(
                badge,
                4.0,
                egui::Stroke::new(1.0, v.selection.bg_fill),
                egui::StrokeKind::Inside,
            );
            painter.galley(badge.center() - g.size() / 2.0, g, v.strong_text_color());
            badge.width() + 4.0
        } else if let Some(count) = hit_count {
            // An always-shown count is a quiet number, not a search badge.
            let g = painter.layout_no_wrap(count.to_string(), m.font.clone(), v.weak_text_color());
            painter.galley(
                egui::pos2(
                    rect.right() - 6.0 - changed_mark_space - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                ),
                g.clone(),
                v.weak_text_color(),
            );
            g.size().x + 8.0
        } else if capped {
            let text = (depth + 1).to_string();
            let g = painter.layout_no_wrap(text, m.font.clone(), v.weak_text_color());
            painter.galley(
                egui::pos2(
                    rect.right() - 6.0 - changed_mark_space - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                ),
                g.clone(),
                v.weak_text_color(),
            );
            g.size().x + 8.0
        } else {
            0.0
        };
        // One line, ending in an ellipsis rather than clipped mid-letter. A
        // title hit is marked like a matching row label on the page.
        let label = node.label();
        let mut job = if cx.searching && node.title_match().is_some() {
            crate::search::marked_job(
                label,
                cx.search_query.unwrap_or_default(),
                None,
                m.font.clone(),
                text_color,
                v.selection.bg_fill,
            )
        } else {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                label,
                0.0,
                egui::TextFormat::simple(m.font.clone(), text_color),
            );
            job
        };
        job.wrap = egui::text::TextWrapping {
            max_width: (rect.right() - label_left - 6.0 - count_w).max(20.0),
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('\u{2026}'),
        };
        let room = job.wrap.max_width;
        let galley = painter.layout_job(job);
        if galley.elided && cx.report_shortfall {
            // TASK-453: report how much wider the list must be for this label
            // to fit; Settings widens its navigation panel by the largest
            // shortfall next frame, so names are not cut with "...".
            let natural = painter
                .layout_no_wrap(label.to_owned(), m.font.clone(), text_color)
                .size()
                .x;
            note_label_shortfall(ui.ctx(), natural - room + 1.0);
        }
        let text_pos = egui::pos2(label_left + 2.0, rect.center().y - galley.size().y / 2.0);
        painter.galley(text_pos, galley, text_color);
        if node.has_changes() {
            crate::settings::paint_changed_dot(
                ui,
                egui::pos2(rect.right() - 7.0, rect.center().y),
            );
        }
    }

    if let Some(menu) = cx.context_menu.as_mut()
        && node.has_context_menu()
    {
        // TASK-488.4: every right-click menu goes through the shared frame;
        // egui's raw popup drifted from the approved canvas-menu look.
        label_resp.context_menu(|ui| menu(ui, node.label(), &key));
    }

    let mid_y = rect.center().y;
    if expanded {
        if depth + 1 >= cx.depth_cap {
            // Past the cap rows stop indenting (and drawing elbows): they stay
            // at one column and carry their depth number instead.
            for child in node.children() {
                draw_node(ui, child, depth + 1, Some(key.clone()), m, cx);
            }
            return (mid_y, rect);
        }
        // Children sit under the parent's label; one trunk runs down from the
        // parent and an elbow turns into each child.
        draw_children(
            ui,
            node,
            depth,
            egui::pos2(chevron_rect.center().x, rect.bottom() - 2.0),
            m,
            cx,
        );
    }
    (mid_y, rect)
}

/// Draws an open row's children, indented, with the branch that joins them to
/// it: `trunk` is where the branch leaves the parent row.
pub fn draw_children<N: TreeItem>(
    ui: &mut egui::Ui,
    node: &N,
    depth: usize,
    trunk: egui::Pos2,
    m: &Metrics,
    cx: &mut TreeCtx<'_, N::Key>,
) {
    let key = node.key();
    let f = m.scale * crate::theme::current_text_scale(ui);
    let branch_arm = node.branch_arm_indent();
    let mut child_rows: Vec<(f32, egui::Rect)> = Vec::new();
    ui.scope(|ui| {
        // The branch is drawn below; egui's own indent line would double it.
        ui.visuals_mut().indent_has_left_vline = false;
        if branch_arm {
            // Like tree_style::branch_children: rows start one arm right of
            // the trunk, so the branch never runs through a child's fold arrow.
            let left = ui.cursor().min.x;
            let want = (trunk.x - left) + 8.0 * f;
            if want.is_finite() && want > 0.0 {
                ui.spacing_mut().indent = want;
            }
        }
        ui.indent(("settings_nav_children", &key), |ui| {
            for child in node.children() {
                child_rows.push(draw_node(ui, child, depth + 1, Some(key.clone()), m, cx));
            }
        });
    });
    if let Some(&(last, _)) = child_rows.last() {
        let stroke = egui::Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.6));
        let painter = ui.painter();
        let r = 5.0_f32.min(m.row_h * 0.4);
        for &(mid, child_rect) in &child_rows {
            let end = if branch_arm {
                (child_rect.left() - f).max(trunk.x + r + 1.0)
            } else {
                trunk.x + 16.0 * m.scale * 0.8
            };
            crate::tree_branches::paint_elbow(painter, trunk.x, mid, end, r, stroke);
        }
        painter.line_segment([trunk, egui::pos2(trunk.x, last - r)], stroke);
    }
}




/// Paints the common right/down disclosure mark from theme text ink.
fn paint_fold_arrow(ui: &egui::Ui, center: egui::Pos2, scale: f32, expanded: bool) {
    let d = 3.0 * scale;
    let points = if expanded { vec![egui::pos2(center.x - d, center.y - d * 0.5), egui::pos2(center.x + d, center.y - d * 0.5), egui::pos2(center.x, center.y + d)] } else { vec![egui::pos2(center.x - d * 0.5, center.y - d), egui::pos2(center.x - d * 0.5, center.y + d), egui::pos2(center.x + d, center.y)] };
    ui.painter().add(egui::Shape::convex_polygon(points, ui.visuals().weak_text_color(), egui::Stroke::NONE));
}




