//! Topic-based Settings window adapted from SpatialDrawingBoard's
//! settings/{shell,pages,hosts}.rs and settings_levels.rs (TASK-1100).
//! Each top-level section is a topic and each section below it is a page.
//! Hosts with folders or previews can override routing and page drawing.
//! Apply page edits before handling the returned window requests.

use super::levels::{filter_tree, hidden_matches, DetailLevel, HiddenMatch, SettingsLevelState};
use super::search::{
    build_nav, find_matches, match_count_text, normalize_query, step_match, MatchKind,
};
use super::{RowMark, SettingsHost, SettingsNode};
use crate::manager_window::ManagerOutput;
use crate::nav_tree;
use crate::tooltips::ResponseTooltipExt;
use egui::{Context, Id, Ui};

mod topics;

/// Shared query key for docked and floating views of the same preferences.
pub const SETTINGS_SEARCH_MEMORY_KEY: &str = "sdb_settings_nav_search";
/// One-shot section request, stored as an owned String for external callers.
pub const SETTINGS_PENDING_SCROLL_MEMORY_KEY: &str = "sdb_settings_pending_scroll_to";
const LEVEL_STATE_ID: &str = "sdb_settings_level_state";
const LEVEL_MENU_ON_ID: &str = "sdb_settings_level_menu_on";
const LEVEL_MENU_REQUEST_ID: &str = "sdb_settings_level_menu_request";
const SEARCH_MARKS_ID: &str = "sdb_settings_search_marks";
const SEARCH_NAV_ID: &str = "sdb_settings_search_nav";
const PAGE_ID: &str = "sdb_settings_page";
const HELD_ID: &str = "sdb_settings_page_held";

/// Ask the next frame to leave the current page and reveal a section.
pub fn request_section(ctx: &Context, id: impl Into<String>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(SETTINGS_PENDING_SCROLL_MEMORY_KEY), id.into()));
}

/// Lets a host's label menu follow the current Developer level.
pub fn level_menu_enabled(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(Id::unique(LEVEL_MENU_ON_ID)))
        .unwrap_or(false)
}

/// Queue a label-menu change. None restores the host's default level.
pub fn request_row_level(ctx: &Context, key: impl Into<String>, level: Option<DetailLevel>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(LEVEL_MENU_REQUEST_ID), (key.into(), level)));
}

/// Persisted values at the start of a frame.
#[derive(Clone, Copy, Debug)]
pub struct WindowInput {
    /// Minimum visibility filter chosen by the user.
    pub level: DetailLevel,
    /// Saved manager window scale.
    pub zoom: f32,
    /// Whether edits are already waiting for Apply.
    pub dirty: bool,
}
impl Default for WindowInput {
    fn default() -> Self {
        Self {
            level: DetailLevel::Simple,
            zoom: 1.0,
            dirty: false,
        }
    }
}

/// The host owns the picker and the file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRequest {
    /// Load preferences from a file.
    Import,
    /// Save preferences to a file.
    Export,
}

/// Handle after page edits, in the order zoom, file, reset, apply, close,
/// row level, and detail level. The host handles unsaved changes on close.
#[derive(Debug, Default, PartialEq)]
pub struct WindowOutput {
    /// Leading means Reset, primary means Apply.
    pub manager: ManagerOutput,
    /// Which file button was pressed.
    pub file: Option<FileRequest>,
    /// A label menu requested a minimum level or reset to default.
    pub row_level: Option<(String, Option<DetailLevel>)>,
    /// Persist this level when the switch changes.
    pub level: Option<DetailLevel>,
}

/// Topic IDs and their page IDs before filtering, for level fallback.
pub type Topics = Vec<(&'static str, Vec<&'static str>)>;

/// A resolved destination in the host's hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// Root section to open.
    pub topic: &'static str,
    /// Page to display.
    pub page: &'static str,
    /// Section within the page, if any.
    pub heading: Option<&'static str>,
    /// Optional grouping branch above a page.
    pub folder: Option<&'static str>,
}

/// Geometry and scroll intent for a custom page renderer.
#[derive(Debug, Clone, Copy)]
pub struct PageRequest {
    /// Destination in the filtered tree.
    pub place: Place,
    /// Reset scrolling on a page change or explicit page jump.
    pub to_top: bool,
    /// Heading to reveal before the current row scrolls into view.
    pub scroll_to: Option<&'static str>,
    /// Control height for the current font and scale.
    pub control: f32,
    /// Manager zoom used by the surrounding frames.
    pub scale: f32,
}

/// Application content and policy. The standard implementation handles
/// topics containing ordinary pages, each with any number of nested sections.
pub trait SettingsWindowHost<A: Clone, C>: SettingsHost + Sized {
    /// Build a fresh tree from the draft each frame.
    fn tree(&self, ui: &Ui, ctx: &C) -> Vec<SettingsNode<A, C>>;

    /// Return aliases for a section, field, group, or custom row.
    fn aliases(&self, _key: &str) -> &'static [&'static str] {
        &[]
    }

    /// Resolve minimum visibility, including any user overrides.
    fn level_of(&self, _key: &str) -> DetailLevel {
        DetailLevel::Simple
    }

    /// Ignore edits that round-trip to their current value.
    fn changes_draft(&self, _ctx: &C, _action: &A) -> bool {
        true
    }

    /// Muted label color when a theme is installed.
    fn muted_color(&self, ui: &Ui) -> egui::Color32 {
        crate::manager_window::muted_ink(ui)
    }

    /// Override for a custom accent or a host-specific help tip.
    fn level_switch(&self, ui: &mut Ui, level: DetailLevel) -> DetailLevel {
        let mut chosen = level.index();
        crate::slide_choice::slide_choice(
            ui,
            ui.scope_id().with("settings_detail_level"),
            &mut chosen,
            &DetailLevel::ALL.map(DetailLevel::label),
        );
        DetailLevel::from_index(chosen)
    }

    /// Include pages nested under host-specific folders here.
    fn topics(&self, tree: &[SettingsNode<A, C>]) -> Topics {
        sections(tree)
            .map(|(id, _, pages)| (id, sections(pages).map(|(page, _, _)| page).collect()))
            .collect()
    }

    /// Resolve a topic to its first page, or a heading to its enclosing page.
    fn place_of(&self, tree: &[SettingsNode<A, C>], id: &str) -> Option<Place> {
        for (topic, _, pages) in sections(tree) {
            for (page, _, rows) in sections(pages) {
                let heading = heading_in(rows, id);
                if topic == id || page == id || heading.is_some() {
                    return Some(Place {
                        topic,
                        page,
                        heading,
                        folder: None,
                    });
                }
            }
        }
        None
    }

    /// Open any application-specific branches after a jump.
    fn open_folder(&self, _ctx: &Context, _folder: Option<&'static str>) {}

    /// Label above a run of topics. Moving to an unlabeled run draws a divider.
    fn topic_group(&self, _id: &str) -> Option<&'static str> {
        None
    }

    /// Paint the host's artwork in the reserved topic icon slot.
    fn topic_icon(
        &self,
        _ui: &Ui,
        _id: &str,
        _rect: egui::Rect,
        _ink: egui::Color32,
        _dimmed: bool,
    ) {
    }

    /// Folders keep their child pages in the list. Ordinary pages hide their headings.
    fn is_folder(&self, _id: &str) -> bool {
        false
    }

    /// A host can give folder rows toggle-only clicks and extra branch clearance.
    fn section_behavior(&self, id: &str) -> nav_tree::RowBehavior {
        nav_tree::section_behavior(id)
    }

    /// Draw the topic list and return only a new click.
    fn draw_topics(
        &self,
        ui: &mut Ui,
        ctx: &C,
        tree: &[SettingsNode<A, C>],
        query: &str,
        current: Option<&'static str>,
    ) -> Option<&'static str> {
        let hits = find_matches(tree, query, &|key| self.aliases(key));
        let mut nav = build_nav(tree, query, &hits, Some(ctx));
        for page in nav.iter_mut().flat_map(|topic| &mut topic.children) {
            if !self.is_folder(page.id) {
                page.children.clear();
            }
        }
        nav_tree::render_sections(ui, query, 1.0, None, |ui, metrics, state| {
            *state.selected = current;
            metrics.configure_sections(&nav, &|id| self.section_behavior(id));
            topics::draw_topics(self, ui, &nav, metrics, state);
        })
        .chosen
    }

    /// Hosts with previews or custom layouts can draw the page themselves.
    /// Use [row_mark] in SettingsHost::row_mark when rendering custom pages.
    fn draw_page(
        &self,
        ui: &mut Ui,
        ctx: &C,
        tree: &mut [SettingsNode<A, C>],
        request: PageRequest,
        actions: &mut Vec<A>,
    ) {
        let Some((_, topic, pages)) = sections(tree).find(|(id, _, _)| *id == request.place.topic)
        else {
            return;
        };
        let (title, rows) = if let Some(folder_id) = request.place.folder {
            let Some((_, folder, groups)) = sections(pages).find(|(id, _, _)| *id == folder_id)
            else {
                return;
            };
            let Some((page, rows)) = nested_page(groups, request.place.page) else {
                return;
            };
            (format!("{topic}  >  {folder}  >  {page}"), rows)
        } else {
            let Some((_, page, rows)) =
                sections(pages).find(|(id, _, _)| *id == request.place.page)
            else {
                return;
            };
            (format!("{topic}  >  {page}"), rows)
        };
        let rect = heading(ui, &title);
        if request.to_top {
            ui.style_mut().scroll_animation = egui::style::ScrollAnimation::none();
            ui.scroll_to_rect(rect, Some(egui::Align::TOP));
        }
        ui.spacing_mut().interact_size.y = request.control;
        super::render_content(ui, ctx, &WindowRows(self), rows, request.scroll_to, actions);
    }
}

fn sections<A, C>(
    nodes: &[SettingsNode<A, C>],
) -> impl Iterator<Item = (&'static str, &'static str, &[SettingsNode<A, C>])> {
    nodes.iter().filter_map(|node| match node {
        SettingsNode::Section {
            id,
            label,
            children,
        } => Some((*id, *label, children.as_slice())),
        _ => None,
    })
}

// Intermediate sections group commands in the navigator. Only the folder
// and destination page belong in the heading, as in SDB's pages::contents.
fn nested_page<'a, A, C>(
    nodes: &'a [SettingsNode<A, C>],
    want: &str,
) -> Option<(&'static str, &'a [SettingsNode<A, C>])> {
    sections(nodes).find_map(|(id, label, children)| {
        if id == want {
            Some((label, children))
        } else {
            nested_page(children, want)
        }
    })
}

fn heading_in<A, C>(nodes: &[SettingsNode<A, C>], want: &str) -> Option<&'static str> {
    nodes.iter().find_map(|node| match node {
        SettingsNode::Section { id, .. } if *id == want => Some(*id),
        SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
            heading_in(children, want)
        }
        _ => None,
    })
}

fn remember(ctx: &Context, place: Place, topics: &Topics) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(PAGE_ID), place.page));
    nav_tree::fold_topics_except(ctx, topics.iter().map(|(topic, _)| *topic), place.topic);
}

fn current<A: Clone, C>(
    ctx: &Context,
    host: &impl SettingsWindowHost<A, C>,
    tree: &[SettingsNode<A, C>],
    all: &Topics,
    saved: Option<&'static str>,
) -> Option<Place> {
    let place = saved
        .and_then(|page| {
            host.place_of(tree, page).or_else(|| {
                let (topic, _) = all.iter().find(|(_, pages)| pages.contains(&page))?;
                host.place_of(tree, topic)
            })
        })
        .or_else(|| sections(tree).find_map(|(topic, _, _)| host.place_of(tree, topic)))?;
    if saved.is_none() {
        remember(ctx, place, all);
    }
    Some(Place {
        heading: None,
        ..place
    })
}

// Match SDB text_roles::strong_color, including its opaque ink and 12-step
// search for the smallest adjustment that meets the text contrast floor.
fn heading_ink(ui: &Ui) -> egui::Color32 {
    use crate::interface_tokens::{theme_colors, InterfaceColors};
    use crate::os_style::contrast_ratio;
    let ink = theme_colors(ui)
        .map_or_else(|| ui.visuals().text_color(), |c| c.text_strong)
        .to_opaque();
    let panel = ui.visuals().panel_fill;
    if contrast_ratio(ink, panel) >= 4.5 {
        return ink;
    }
    let dark = ink.gamma_multiply(0.0).to_opaque();
    let light = InterfaceColors::DARK.text_strong.to_opaque();
    let target = if contrast_ratio(dark, panel) >= contrast_ratio(light, panel) {
        dark
    } else {
        light
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let mid = (low + high) * 0.5;
        if contrast_ratio(ink.lerp_to_gamma(target, mid), panel) >= 4.5 {
            high = mid;
        } else {
            low = mid;
        }
    }
    ink.lerp_to_gamma(target, high)
}

fn heading(ui: &mut Ui, text: &str) -> egui::Rect {
    let s = crate::theme::current_text_scale(ui);
    let label = ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(egui::FontId::proportional(16.0 * s))
                .color(heading_ink(ui)),
        )
        .selectable(false),
    );
    let (line, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    let mut stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    stroke.width = 1.0;
    stroke.color = stroke.color.gamma_multiply(1.5);
    ui.painter()
        .hline(line.x_range(), line.center().y.round() + 0.5, stroke);
    label.rect.union(line)
}

#[derive(Clone, Default)]
struct SearchMarks {
    query: String,
    rows: Vec<&'static str>,
    current: Option<&'static str>,
    scroll: Option<&'static str>,
}

#[derive(Clone, Default)]
struct SearchNav {
    last_query: String,
    current: Option<usize>,
    scroll_row: Option<&'static str>,
    settle: u8,
}

/// Return the search treatment for a row as it draws. Only the target row
/// consumes the pending scroll, which may have started on a different page.
pub fn row_mark(ctx: &Context, key: &'static str) -> Option<RowMark> {
    let id = Id::unique(SEARCH_MARKS_ID);
    ctx.data_mut(|d| {
        let mut marks = d.get_temp::<SearchMarks>(id)?;
        if marks.query.is_empty() {
            return None;
        }
        let hit = marks.rows.contains(&key);
        let scroll_to = hit && marks.scroll == Some(key);
        let mark = RowMark {
            query: if hit {
                marks.query.clone()
            } else {
                String::new()
            },
            current: hit && marks.current == Some(key),
            scroll_to,
            hit,
            dim: !hit,
        };
        if scroll_to {
            marks.scroll = None;
            d.insert_temp(id, marks);
        }
        Some(mark)
    })
}

// Supply search marks to ordinary pages without changing SettingsHost's
// defaults for standalone settings trees and popups.
struct WindowRows<'a, H>(&'a H);
impl<H: SettingsHost> SettingsHost for WindowRows<'_, H> {
    fn browse_path(&self, ui: &mut Ui, current: &str) -> Option<String> {
        self.0.browse_path(ui, current)
    }
    fn label_menu_enabled(&self, ctx: &Context) -> bool {
        self.0.label_menu_enabled(ctx)
    }
    fn label_context_menu(&self, ui: &mut Ui, id: &'static str) {
        self.0.label_context_menu(ui, id);
    }
    fn toggles_as_switches(&self) -> bool {
        self.0.toggles_as_switches()
    }
    fn one_value_column(&self) -> bool {
        self.0.one_value_column()
    }
    fn label_column_units(&self) -> Option<f32> {
        self.0.label_column_units()
    }
    fn page_as_tree(&self) -> bool {
        self.0.page_as_tree()
    }
    fn row_mark(&self, ctx: &Context, key: &'static str) -> Option<RowMark> {
        self.0.row_mark(ctx, key).or_else(|| row_mark(ctx, key))
    }
}

/// Draw a single Settings window. Pass the draft snapshot and its edit buffer.
/// Process the returned requests after the buffer, including on a page change.
pub fn show_window<A: Clone, C>(
    ui: &mut egui::Ui,
    host: &impl SettingsWindowHost<A, C>,
    ctx: &C,
    actions: &mut Vec<A>,
    input: WindowInput,
) -> WindowOutput {
    ui.spacing_mut().interact_size.y = crate::spacing::ROW_HEIGHT_COMPACT;
    ui.spacing_mut().item_spacing.y = crate::spacing::SPACE_2;
    ui.style_mut().text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::proportional(crate::spacing::HELPER_TEXT_SIZE),
    );
    if crate::interface_tokens::theme_colors(ui).is_some() {
        let muted = host.muted_color(ui);
        ui.visuals_mut().weak_text_color = Some(muted);
    }
    let tree = host.tree(ui, ctx);
    let search_id = egui::Id::unique(SETTINGS_SEARCH_MEMORY_KEY);
    let mut query = ui
        .memory(|m| m.data.get_temp::<String>(search_id))
        .unwrap_or_default();
    // The right-click level menu is a Developer-level tool.
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(LEVEL_MENU_ON_ID),
            input.level == DetailLevel::Developer,
        )
    });
    let level_id = egui::Id::unique(LEVEL_STATE_ID);
    let mut level_state = ui
        .memory(|m| m.data.get_temp::<SettingsLevelState>(level_id))
        .unwrap_or_default();
    // The persisted level is the source of truth; the memory
    // copy only carries the temporary reveals.
    level_state.set_level(input.level);
    // The section to show this frame: its page, and its place on that page.
    let mut go_to: Option<&'static str> = None;
    let mut jump: Option<Place> = None;

    // Take an external jump once, before the outgoing page draws.
    if let Some(target) = ui.memory_mut(|m| {
        m.data
            .remove_temp::<String>(egui::Id::unique(SETTINGS_PENDING_SCROLL_MEMORY_KEY))
    }) {
        jump = host.place_of(&tree, &target);
        // The jump came from outside the page, so a box being typed in still
        // has focus. Leaving it makes it send its text.
        ui.memory_mut(|m| {
            if let Some(focused) = m.focused() {
                m.surrender_focus(focused);
            }
        });
    }

    // Search spans every level, so look for matches the level hides on the
    // full tree, then filter the tree the panel actually draws.
    if query.trim().is_empty() {
        level_state.search_cleared();
    }
    let hidden = hidden_matches(
        &tree,
        &query,
        level_state.level,
        &|key| host.level_of(key),
        &|key| host.aliases(key),
    );
    let topics = host.topics(&tree);
    let mut tree = filter_tree(tree, &|key| level_state.shows(key, |id| host.level_of(id)));
    if let Some(jump) = jump {
        // When the level hides the section, its page, or else its topic's
        // first page, is as near as the window can get.
        go_to = [jump.heading, Some(jump.page), Some(jump.topic)]
            .into_iter()
            .flatten()
            .find(|id| host.place_of(&tree, id).is_some());
    }
    let saved = ui.data(|d| d.get_temp::<&'static str>(Id::unique(PAGE_ID)));
    let first_showing = saved.is_none();
    let mut place = current(ui.ctx(), host, &tree, &topics, saved);
    let shown_before = place;
    // A page change asked for last frame, held until the page had drawn.
    let held = ui.data_mut(|d| d.remove_temp::<&'static str>(Id::unique(HELD_ID)));
    go_to = go_to.or(held);
    let mut revealed_pick: Option<HiddenMatch> = None;
    let mut new_level = level_state.level;

    // Hits the page shows (rows hidden by the level are offered separately and
    // are not part of the Enter cycle). A new query starts on its first hit.
    let entries = find_matches(&tree, &query, &|key| host.aliases(key));
    let query_norm = normalize_query(&query);
    let nav_id = egui::Id::unique(SEARCH_NAV_ID);
    let mut nav_state = ui
        .memory(|m| m.data.get_temp::<SearchNav>(nav_id))
        .unwrap_or_default();
    let mut step: Option<bool> = None;
    let mut land_on_current = false;
    if query_norm != nav_state.last_query {
        nav_state.last_query = query_norm.clone();
        nav_state.current = step_match(None, entries.len(), true);
        land_on_current = true;
    }

    // The shared manager window (TASK-921 C): the level switch over the list's
    // frame, the search and the tree in it, the page in its own frame with the
    // scroll bar inside, and the one footer (zoom text, Import, Export, Reset,
    // Close, Apply).
    use crate::manager_window::{
        natural_buttons, BodyState, Footer, ListButton, ListColumn, ManagerWindow,
    };
    // The list has the manager window's one width now, so it no longer widens.
    let _ = nav_tree::take_label_shortfall(ui.ctx());
    let marks_id = egui::Id::unique(SEARCH_MARKS_ID);
    let window_id = ui.make_persistent_id("settings_manager_window");
    let mut file = None;
    let mut extra = |ui: &mut egui::Ui| {
        let buttons = [ListButton::new("Import..."), ListButton::new("Export...")];
        match natural_buttons(ui, &buttons) {
            Some(0) => file = Some(FileRequest::Import),
            Some(1) => file = Some(FileRequest::Export),
            _ => {}
        }
    };
    let output = ManagerWindow::new(window_id, input.zoom)
        .footer(Footer {
            leading: Some("Reset"),
            // The host asks about unapplied changes itself.
            ask_on_close: false,
            // The same words the other windows put in their footer.
            message: if input.dirty {
                "Unsaved changes"
            } else {
                "Saved"
            },
            ..Footer::default()
        })
        .footer_extra(&mut extra)
        .show(ui, |ui, body| {
            let s = body.scale();
            let parts = body.parts();
            // On the heading line the other manager windows put their heading on.
            let control = crate::spacing::row_control_height(
                ui,
                &crate::spacing::row_text_font(ui),
            );
            let heading_gap = crate::manager_window::FRAME_TOP
                - crate::manager_window::HEADING_Y;
            let switch_at = egui::Rect::from_min_size(
                egui::pos2(
                    parts.list.left(),
                    parts.list.top() - heading_gap * s - control / 2.0,
                ),
                egui::vec2(parts.list.width(), control),
            );
            let switch = ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(switch_at)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| host.level_switch(ui, level_state.level),
            );
            new_level = switch.inner;
            crate::tooltips::mark_anchor(
                ui.ctx(),
                "settings.levels",
                switch.response.rect,
            );
            let room = body.list_frame(
                ui,
                ListColumn {
                    heading: "",
                    search: None,
                    view: None,
                    button_rows: 0,
                },
            );
            let search_at = egui::Rect::from_min_size(
                room.min,
                egui::vec2((room.width() - 8.0 * s).max(0.0), control),
            );
            // The search field's own height can exceed the row it was given a
            // place for (it never draws under the settings' 32-point row
            // height); the gap below is measured from what it painted.
            let mut search_bottom = search_at.bottom();
            ui.scope_builder(egui::UiBuilder::new().max_rect(search_at), |ui| {
                let search_top = ui.cursor().min.y;
                // Same height as the level switch above it.
                let search = ui.push_id("settings_search", |ui| {
                    crate::search::render_field(
                        ui,
                        &mut query,
                        crate::search::SearchFieldOptions {
                            hint: "Search settings",
                            height: crate::spacing::ROW_CONTROL_HEIGHT,
                            count: crate::search::SearchCount::Hits {
                                current: nav_state.current,
                                total: entries.len(),
                            },
                        },
                    )
                }).inner;
                search_bottom = ui.min_rect().bottom();
                crate::tooltips::mark_anchor(
                    ui.ctx(),
                    "settings.search",
                    egui::Rect::from_x_y_ranges(
                        ui.max_rect().x_range(),
                        search_top..=search_bottom,
                    ),
                );
                match search.action {
                    Some(crate::search::SearchAction::Next) => step = Some(true),
                    Some(crate::search::SearchAction::Previous) => step = Some(false),
                    Some(crate::search::SearchAction::Clear) | None => {}
                }
            });
            // The first row's capsule sits one point inside its row: 7 + 1 is
            // the 8 points between the search box and that capsule.
            let mut below = search_bottom + (8.0 * s - 1.0).max(0.0);
            if !query_norm.is_empty() {
                let count = ui.put(
                    egui::Rect::from_min_size(
                        egui::pos2(room.left(), below - 2.0 * s),
                        egui::vec2(room.width(), 14.0 * s),
                    ),
                    egui::Label::new(
                        egui::RichText::new(match_count_text(entries.len()))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    ),
                );
                below = count.rect.bottom() + 4.0 * s;
            }
            let nav_room = egui::Rect::from_min_max(
                egui::pos2(room.left(), below),
                egui::pos2(room.right(), room.bottom().max(below)),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(nav_room), |ui| {
                crate::manager_window::solid_scroll_style(ui);
                egui::ScrollArea::vertical()
                    .id_salt("settings_nav_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.set_max_width(nav_room.width() - 16.0 * s);
                        for m in &hidden {
                            let text = format!("{}  ({})", m.label, m.level.label());
                            if ui
                                .selectable_label(false, text)
                                .hover_hint(format!(
                                    "Hidden at this level; shows it until the search is cleared. Available in {}.",
                                    m.level.label()
                                ))
                                .clicked()
                            {
                                revealed_pick = Some(m.clone());
                            }
                        }
                        if !hidden.is_empty() {
                            ui.separator();
                        }
                        // Only overrides `go_to` when the list was
                        // actually clicked this frame -- otherwise this
                        // (`None` on every non-click frame) would stomp a
                        // pending CLI-driven jump before the page below
                        // ever sees it.
                        if let Some(clicked) = host.draw_topics(
                            ui, ctx, &tree, &query, place.map(|place| place.page),
                        ) {
                            go_to = Some(clicked);
                        }
                    });
            });

            if let Some(forward) = step {
                nav_state.current = step_match(nav_state.current, entries.len(), forward);
                land_on_current = true;
            }
            if land_on_current {
                // The count line changes the search panel's height, so the layout a
                // scroll targets is only right a frame later: ask for the jump again
                // on the next frame too. A change of page takes one frame more.
                nav_state.settle = 3;
            }
            let current_entry = nav_state.current.and_then(|i| entries.get(i));
            if nav_state.settle > 0 {
                // A search jump lands at once: the hit and its band are in view on
                // the next frame, not part-way through a scroll animation.
                ui.style_mut().scroll_animation = egui::style::ScrollAnimation::none();
                nav_state.settle -= 1;
                ui.ctx().request_repaint();
                if let Some(e) = current_entry {
                    // Show the hit's page and its section, then scroll to the hit itself:
                    // the row is drawn after its heading, so its request wins. Both
                    // are asked for on every settling frame, because the count line
                    // moves the page.
                    go_to = Some(e.section());
                    ui.data_mut(|d| d.remove::<std::collections::HashSet<Id>>(Id::unique("spatial_ui_kit_settings_tree_folded_groups")));
                    nav_state.scroll_row = (e.kind == MatchKind::Row).then_some(e.key);
                }
            }
            let marks = SearchMarks {
                query: query_norm,
                rows: entries
                    .iter()
                    .filter(|e| e.kind == MatchKind::Row)
                    .map(|e| e.key)
                    .collect(),
                current: current_entry
                    .filter(|e| e.kind == MatchKind::Row)
                    .map(|e| e.key),
                scroll: nav_state.scroll_row,
            };
            ui.memory_mut(|m| m.data.insert_temp(marks_id, marks));
            let mut scroll_to = None;
            let mut target = go_to.and_then(|id| host.place_of(&tree, id));
            if let Some(next) = target.filter(|next| {
                held.is_none() && !first_showing
                    && shown_before.is_some_and(|shown| shown.page != next.page)
            })
            {
                // A box sends its typed text when it next draws after losing
                // focus, so the page on show draws once more before it goes.
                ui.data_mut(|d| d.insert_temp(Id::unique(HELD_ID), next.heading.unwrap_or(next.page)));
                ui.ctx().request_repaint();
                target = None;
                go_to = None;
            }
            if let Some(target) = target {
                remember(ui.ctx(), target, &topics);
                host.open_folder(ui.ctx(), target.folder);
                scroll_to = target.heading;
                place = Some(target);
                // The list was drawn before the page changed.
                ui.ctx().request_repaint();
            }
            // A new page starts at its top; so does a jump to the page itself.
            let to_top = (place.map(|p| p.page) != shown_before.map(|p| p.page)
                || go_to.is_some())
                && scroll_to.is_none();
            // The page, in its own frame with the bar inside it.
            let before = actions.len();
            body.side(ui, |ui| {
                if let Some(place) = place {
                    host.draw_page(ui, ctx, &mut tree, PageRequest {
                        place, to_top, scroll_to, control, scale: s,
                    }, actions);
                }
            });
            // A control touched this frame is a change even before the host
            // has folded it into the draft. The round-trip a slider reports on
            // its first frame is not (see `matches_current_setting`).
            let dirty = input.dirty
                || actions[before..]
                    .iter()
                    .any(|a| host.changes_draft(ctx, a));
            BodyState {
                // Apply is gray and inert until the draft differs from the
                // saved settings.
                ready: dirty,
                not_ready_hint: if dirty {
                    String::new()
                } else {
                    "No changes to apply".to_owned()
                },
                unsaved: dirty,
            }
        });

    // The scroll request is spent once the row was drawn (see `row_mark`).
    nav_state.scroll_row = ui
        .memory(|m| m.data.get_temp::<SearchMarks>(marks_id))
        .and_then(|m| m.scroll);
    ui.memory_mut(|m| m.data.insert_temp(nav_id, nav_state));

    let row_level = ui.ctx().data_mut(|d| {
        d.remove_temp::<(String, Option<DetailLevel>)>(egui::Id::unique(LEVEL_MENU_REQUEST_ID))
    });
    let level = (new_level != level_state.level).then_some(new_level);
    level_state.set_level(new_level);
    if let Some(m) = revealed_pick {
        level_state.reveal(m.key);
        // The section may not be drawn until the reveal lands next frame, so
        // hand the jump to the one-shot request read at the top of a frame.
        request_section(ui.ctx(), m.section);
    }
    ui.memory_mut(|m| {
        m.data.insert_temp(level_id, level_state);
        m.data.insert_temp(search_id, query);
    });
    WindowOutput {
        manager: output,
        file,
        row_level,
        level,
    }
}

#[cfg(test)]
mod tests;
