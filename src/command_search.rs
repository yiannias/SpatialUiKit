//! Pure command-search mechanics: the row data, query state, ranking and
//! activation policy for a "find and run any command" palette.
//!
//! Provenance: moved from the host application's `panels/find_commands.rs` into
//! this permissively licensed kit by the same original author, with no
//! third-party code. The host still owns its command registry, effective key and
//! alias overrides, legacy name vocabulary, availability rules, execution
//! dispatch, and the floating window shell. Keeping those host-specific pieces
//! outside this module lets any host drive the same palette with its own
//! command ids and its own action type.
//!
//! Matching is ASCII-only and stable: equal-ranked rows keep registry order.

use crate::tooltips::ResponseTooltipExt;

/// One runnable row, built by the host from its authoritative command registry
/// plus the user's effective bindings, so the palette never duplicates them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandEntry {
    /// The id the host dispatches (a registry id or a host-specific synthetic id).
    pub id: String,
    /// User-facing name.
    pub name: String,
    /// Category label (what the row's "where" reads).
    pub category: String,
    /// One concise line on what it does.
    pub purpose: String,
    /// The effective shortcut for the row, when one is bound.
    pub shortcut: Option<String>,
    /// Effective typed aliases (user overrides applied), for matching and display.
    pub aliases: Vec<String>,
    /// Extra words a renamed command is still known by. Matched in search,
    /// never shown as something to type.
    pub keywords: Vec<String>,
    /// False when the row cannot run right now; `unavailable_reason` says why.
    pub available: bool,
    /// Why the row cannot run right now, shown as a hover hint when unavailable.
    pub unavailable_reason: Option<String>,
}

/// The palette's query and highlight state, kept by the host between frames.
#[derive(Clone, Debug, Default)]
pub struct CommandSearchState {
    /// Whether the palette is currently shown.
    pub open: bool,
    /// What the user has typed into the search field.
    pub query: String,
    /// Selected row index into the current search results.
    pub selected: usize,
    /// Command ids of recently run commands, most recent first, capped at 8.
    pub recents: Vec<String>,
    /// Set on open so the search field takes focus once on the next render.
    pub focus_pending: bool,
}

impl CommandSearchState {
    /// Opens with an empty query and the first row selected, asking for focus.
    /// Recents survive so the empty state still offers them.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus_pending = true;
    }

    /// Records a run so the empty state offers it again. Most recent first,
    /// one entry per command, capped at 8.
    pub fn note_run(&mut self, id: &str) {
        self.recents.retain(|existing| existing != id);
        self.recents.insert(0, id.to_string());
        self.recents.truncate(8);
    }
}

/// What activating a row does. A pure decision so click, Enter and every
/// future activation path agree: an unavailable row can only explain itself,
/// never run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowActivation {
    /// Run the command through the host's ordinary dispatch.
    Run,
    /// Select the row so its reason is shown; nothing executes.
    Explain,
}

/// Decides what activating `entry` does.
pub fn activation(entry: &CommandEntry) -> RowActivation {
    if entry.available {
        RowActivation::Run
    } else {
        RowActivation::Explain
    }
}

/// Plain requests emitted by the palette body. The host maps these onto its own
/// action type, so this kit never depends on a host action enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Run the command with this host id.
    Run(String),
    /// Close the palette.
    Close,
    /// Open the host's full commands and shortcuts list.
    OpenCommandsAndShortcuts,
}

/// Height of the compact headerless palette for its current result count.
/// Eight rows at most; the empty state is deliberately taller than one row
/// because it shows a message.
pub fn window_height(result_count: usize) -> f32 {
    let rows = if result_count == 0 {
        82.0
    } else {
        result_count.min(8) as f32 * 34.0
    };
    // The body sits inside its own card frame (10 pt on each side).
    32.0 + 22.0 + 24.0 + rows + 30.0 + 20.0 + 20.0
}

/// Ranks entries for `query` using ASCII trim and lowercase: exact
/// name/id/alias/keyword, then prefix, then contains, then purpose/category;
/// ties keep registry order. An empty query lists the recents first, then the
/// remaining commands in registry order (the approved short recent list).
pub fn search<'a>(
    entries: &'a [CommandEntry],
    query: &str,
    recents: &[String],
) -> Vec<&'a CommandEntry> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        let mut out: Vec<&CommandEntry> = Vec::new();
        for id in recents {
            if let Some(entry) = entries.iter().find(|entry| &entry.id == id) {
                out.push(entry);
            }
        }
        for entry in entries {
            if !out.iter().any(|seen| seen.id == entry.id) {
                out.push(entry);
            }
        }
        return out;
    }
    let mut scored: Vec<(u8, usize, &CommandEntry)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let name = entry.name.to_ascii_lowercase();
        let aliases: Vec<String> = entry
            .aliases
            .iter()
            .map(|alias| alias.to_ascii_lowercase())
            .collect();
        let id = entry.id.to_ascii_lowercase();
        let keywords: Vec<String> = entry
            .keywords
            .iter()
            .map(|keyword| keyword.to_ascii_lowercase())
            .collect();
        let score = if name == query
            || id == query
            || aliases.iter().any(|alias| *alias == query)
            || keywords.iter().any(|keyword| *keyword == query)
        {
            0
        } else if name.starts_with(&query)
            || id.starts_with(&query)
            || aliases.iter().any(|alias| alias.starts_with(&query))
            || keywords.iter().any(|keyword| keyword.starts_with(&query))
        {
            1
        } else if name.contains(&query)
            || id.contains(&query)
            || aliases.iter().any(|alias| alias.contains(&query))
            || keywords.iter().any(|keyword| keyword.contains(&query))
        {
            2
        } else if entry.purpose.to_ascii_lowercase().contains(&query)
            || entry.category.to_ascii_lowercase().contains(&query)
        {
            3
        } else {
            continue;
        };
        scored.push((score, index, entry));
    }
    scored.sort_by_key(|(score, index, _)| (*score, *index));
    scored.into_iter().map(|(_, _, entry)| entry).collect()
}

fn paint_keycap(ui: &mut egui::Ui, label: &str, compact: bool) {
    let tokens = crate::interface_tokens::interface_colors(ui.ctx());
    let font = egui::FontId::monospace(ui.text_style_height(&egui::TextStyle::Small));
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, tokens.text_strong);
    let pad = if compact {
        egui::vec2(5.0, 2.0)
    } else {
        egui::vec2(7.0, 3.0)
    };
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 3.0, tokens.well);
    ui.painter().rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.0, tokens.outline),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        tokens.text_strong,
    );
}

/// Renders the content-only command-search palette body inside its card frame
/// and returns any events triggered this frame. The host supplies the window
/// shell, dispatches the returned [`Event`] values, and provides `paint_icon`
/// so command ids and icon lookups stay out of the kit. Use
/// [`render_contents_with_opener_hint`] to advertise how the host opens it.
pub fn render_contents(
    ui: &mut egui::Ui,
    state: &mut CommandSearchState,
    entries: &[CommandEntry],
    paint_icon: impl Fn(&egui::Painter, egui::Rect, &str, egui::Color32),
) -> Vec<Event> {
    render_contents_with_opener_hint(ui, state, entries, None, paint_icon)
}

/// Renders the palette with the host's opener hint in the footer. Pass `None`
/// to omit the hint while keeping the palette's move, run, and close keys.
pub fn render_contents_with_opener_hint(
    ui: &mut egui::Ui,
    state: &mut CommandSearchState,
    entries: &[CommandEntry],
    opener_hint: Option<&str>,
    paint_icon: impl Fn(&egui::Painter, egui::Rect, &str, egui::Color32),
) -> Vec<Event> {
    let mut events = Vec::new();
    let window_fill = ui.visuals().window_fill();
    let window_stroke = ui.visuals().window_stroke();
    egui::Frame::new()
        .fill(window_fill)
        .stroke(egui::Stroke::new(1.0, window_stroke.color))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            render_contents_body(ui, state, entries, opener_hint, &paint_icon, &mut events)
        });
    events
}

// The quiet section heading color, kept readable against the panel fill.
fn heading_ink(ui: &egui::Ui) -> egui::Color32 {
    use crate::os_style::contrast_ratio;

    const MIN_CONTRAST: f32 = 4.5;
    let background = ui.visuals().panel_fill.to_opaque();
    let colors = crate::interface_tokens::theme_colors(ui);
    let strong = colors
        .map_or_else(|| ui.visuals().text_color(), |c| c.text_strong)
        .to_opaque();
    let muted = colors
        .map_or_else(|| ui.visuals().weak_text_color(), |c| c.text_muted)
        .to_opaque();
    let strong_ratio = contrast_ratio(strong, background);
    let muted_ratio = contrast_ratio(muted, background);
    if muted_ratio >= MIN_CONTRAST && muted_ratio < strong_ratio {
        return muted;
    }

    let strong = if strong_ratio >= MIN_CONTRAST {
        strong
    } else {
        let dark = strong.gamma_multiply(0.0).to_opaque();
        let light = crate::interface_tokens::InterfaceColors::DARK.text_strong;
        let target = if contrast_ratio(dark, background) >= contrast_ratio(light, background) {
            dark
        } else {
            light
        };
        crate::os_style::ensure_contrast(strong, background, target, MIN_CONTRAST)
    };

    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..16 {
        let middle = (low + high) * 0.5;
        if contrast_ratio(strong.lerp_to_gamma(background, middle), background) >= MIN_CONTRAST {
            low = middle;
        } else {
            high = middle;
        }
    }
    strong.lerp_to_gamma(background, low)
}

fn render_contents_body(
    ui: &mut egui::Ui,
    state: &mut CommandSearchState,
    entries: &[CommandEntry],
    opener_hint: Option<&str>,
    paint_icon: &dyn Fn(&egui::Painter, egui::Rect, &str, egui::Color32),
    events: &mut Vec<Event>,
) {
    ui.set_min_width(560.0);
    let field = ui
        .push_id("find_commands_search", |ui| {
            crate::search::render_field(
                ui,
                &mut state.query,
                crate::search::SearchFieldOptions {
                    hint: "Search tools and commands",
                    height: 30.0,
                    count: crate::search::SearchCount::Hidden,
                },
            )
        })
        .inner;
    if field.changed {
        state.selected = 0;
    }
    let results = search(entries, &state.query, &state.recents);
    if state.selected >= results.len() {
        state.selected = results.len().saturating_sub(1);
    }
    if state.focus_pending {
        field.text.request_focus();
        state.focus_pending = false;
    }
    ui.add_space(10.0);
    let tokens = crate::interface_tokens::interface_colors(ui.ctx());
    let heading = if state.query.trim().is_empty() {
        "RECENT".to_owned()
    } else {
        format!(
            "{} MATCH{}",
            results.len(),
            if results.len() == 1 { "" } else { "ES" }
        )
    };
    let mut job = crate::theme::section_label_job(ui, &heading);
    let ink = heading_ink(ui);
    for section in &mut job.sections {
        section.format.color = ink;
    }
    ui.label(job);
    ui.add_space(4.0);

    let mut run: Option<String> = None;
    let mut close = false;
    // Read arrow, page, and home/end keys once so highlight and scroll stay in sync.
    let nav_keys = crate::list_nav::consume_keys(ui);
    if results.is_empty() {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.label(format!("No command matches \"{}\".", state.query.trim()));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Try fewer letters, or open Commands & Shortcuts to see every command.",
                )
                .weak(),
            );
            ui.add_space(4.0);
            if ui
                .link(egui::RichText::new("Commands & Shortcuts…").color(tokens.primary))
                .clicked()
            {
                events.push(Event::OpenCommandsAndShortcuts);
            }
        });
        ui.add_space(20.0);
    } else {
        let old_item_spacing_y = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let scroll_selected = field.changed || nav_keys.any();
        crate::virtual_list::show(
            ui,
            "find-commands-results",
            results.len(),
            Some(results.len().min(8) as f32 * 34.0),
            scroll_selected.then_some(state.selected),
            |ui, index| {
                let entry = &results[index];
                let selected = index == state.selected;
                let width = ui.available_width();
                let row_height = 34.0;
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, row_height), egui::Sense::click());
                let response = if entry.available {
                    response
                } else {
                    response.hover_hint(
                        entry
                            .unavailable_reason
                            .clone()
                            .unwrap_or_else(|| "Not available right now.".to_string()),
                    )
                };
                let tokens = crate::interface_tokens::interface_colors(ui.ctx());
                let fill = if selected {
                    tokens.chip_hover
                } else if response.hovered() {
                    tokens.row_hover
                } else {
                    ui.visuals().panel_fill
                };
                ui.painter().rect_filled(rect, 3.0, fill);
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        3.0,
                        egui::Stroke::new(1.0, tokens.highlight),
                        egui::StrokeKind::Inside,
                    );
                }

                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.left() + 17.0, rect.center().y),
                    egui::vec2(18.0, 18.0),
                );
                let icon_color = if entry.available {
                    tokens.text_strong
                } else {
                    tokens.text_disabled
                };
                paint_icon(ui.painter(), icon_rect, &entry.id, icon_color);

                let shortcut_right = rect.right() - 10.0;
                let category_left = rect.right() - 205.0;
                let label_left = rect.left() + 34.0;
                let name_width = (category_left - label_left - 8.0).max(30.0);
                let name_color = if entry.available {
                    tokens.text_strong
                } else {
                    tokens.text_disabled
                };
                let name_font =
                    egui::FontId::proportional(ui.text_style_height(&egui::TextStyle::Button));
                let mut name_job = crate::search::marked_job(
                    &entry.name,
                    &state.query,
                    None,
                    name_font,
                    name_color,
                    tokens.highlight,
                );
                name_job.wrap.max_width = name_width;
                name_job.wrap.max_rows = 1;
                name_job.wrap.overflow_character = Some('…');
                let name_galley = ui.painter().layout_job(name_job);
                let name_pos = egui::pos2(label_left, rect.center().y - name_galley.size().y / 2.0);
                ui.painter()
                    .galley(name_pos, name_galley.clone(), name_color);
                if let Some(alias) = entry
                    .aliases
                    .iter()
                    .find(|alias| !alias.eq_ignore_ascii_case(&entry.name))
                {
                    let alias = alias.to_ascii_uppercase();
                    let alias_font =
                        egui::FontId::proportional(ui.text_style_height(&egui::TextStyle::Small));
                    let alias_galley =
                        ui.painter()
                            .layout_no_wrap(alias, alias_font, tokens.text_muted);
                    let alias_left = name_pos.x + name_galley.size().x + 7.0;
                    if alias_left + alias_galley.size().x < category_left - 6.0 {
                        ui.painter().galley(
                            egui::pos2(alias_left, rect.center().y - alias_galley.size().y / 2.0),
                            alias_galley,
                            tokens.text_muted,
                        );
                    }
                }

                let category_font =
                    egui::FontId::proportional(ui.text_style_height(&egui::TextStyle::Small));
                let category = ui.painter().layout_no_wrap(
                    entry.category.clone(),
                    category_font,
                    tokens.text_muted,
                );
                ui.painter().galley(
                    egui::pos2(
                        category_left + 8.0,
                        rect.center().y - category.size().y / 2.0,
                    ),
                    category,
                    tokens.text_muted,
                );
                if let Some(shortcut) = &entry.shortcut {
                    let font =
                        egui::FontId::monospace(ui.text_style_height(&egui::TextStyle::Small));
                    let galley =
                        ui.painter()
                            .layout_no_wrap(shortcut.clone(), font, tokens.text_strong);
                    let chip = egui::Rect::from_min_size(
                        egui::pos2(
                            shortcut_right - galley.size().x - 14.0,
                            rect.center().y - galley.size().y / 2.0 - 3.0,
                        ),
                        galley.size() + egui::vec2(10.0, 6.0),
                    );
                    ui.painter().rect_filled(chip, 3.0, tokens.well);
                    ui.painter().rect_stroke(
                        chip,
                        3.0,
                        egui::Stroke::new(1.0, tokens.outline),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().galley(
                        chip.center() - galley.size() / 2.0,
                        galley,
                        tokens.text_strong,
                    );
                }

                if response.clicked() {
                    state.selected = index;
                    if activation(entry) == RowActivation::Run {
                        run = Some(entry.id.clone());
                    }
                } else if response.hovered() {
                    state.selected = index;
                }
            },
        );
        ui.spacing_mut().item_spacing.y = old_item_spacing_y;
    }

    ui.add_space(5.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        paint_keycap(ui, "↑↓", true);
        ui.label(egui::RichText::new("move").small().color(tokens.text_muted));
        paint_keycap(ui, "Enter", true);
        ui.label(egui::RichText::new("run").small().color(tokens.text_muted));
        paint_keycap(ui, "Esc", true);
        ui.label(
            egui::RichText::new("close")
                .small()
                .color(tokens.text_muted),
        );
        if let Some(hint) = opener_hint {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(hint).small().color(tokens.text_muted));
            });
        }
    });

    let nav: Vec<usize> = (0..results.len()).collect();
    let page = results.len().min(8) as isize;
    if let Some(next) = crate::list_nav::apply(&nav, Some(state.selected), nav_keys, page) {
        state.selected = next;
    }
    if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        if let Some(entry) = results.get(state.selected) {
            if activation(entry) == RowActivation::Run {
                run = Some(entry.id.clone());
            }
        }
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if let Some(id) = run {
        events.push(Event::Run(id));
    }
    if close {
        events.push(Event::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        id: &str,
        name: &str,
        category: &str,
        purpose: &str,
        aliases: &[&str],
    ) -> CommandEntry {
        CommandEntry {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            purpose: purpose.into(),
            shortcut: None,
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            keywords: Vec::new(),
            available: true,
            unavailable_reason: None,
        }
    }

    fn registry() -> Vec<CommandEntry> {
        vec![
            entry("line", "Line", "Draw", "Draw straight segments", &["l"]),
            entry("copy", "Copy", "Modify", "Copy objects", &["cp"]),
            entry(
                "clipboard.copy",
                "Copy",
                "Edit",
                "Copy to the clipboard",
                &[],
            ),
            entry(
                "zoom_extents",
                "Zoom Extents",
                "View",
                "Fit the drawing",
                &["ze"],
            ),
            entry("circle", "Circle", "Draw", "Draw circles", &["c"]),
        ]
    }

    fn with_keywords(id: &str, name: &str, keywords: &[&str]) -> CommandEntry {
        let mut entry = entry(id, name, "Misc", "", &[]);
        entry.keywords = keywords.iter().map(|word| (*word).to_string()).collect();
        entry
    }

    fn ids(entries: &[CommandEntry], query: &str, recents: &[String]) -> Vec<String> {
        search(entries, query, recents)
            .into_iter()
            .map(|entry| entry.id.clone())
            .collect()
    }

    #[test]
    fn search_orders_exact_prefix_contains_then_purpose_and_category_with_registry_ties() {
        let entries = vec![
            entry("p0", "Replace Plan", "Misc", "", &[]),
            entry("p1", "Planner", "Misc", "", &[]),
            entry("plan", "Zed", "Misc", "", &[]),
            entry("p3", "Other", "Misc", "make a plan", &[]),
            entry("p4", "Plan", "Misc", "", &[]),
            entry("p5", "Other Two", "Plan Tools", "", &[]),
        ];

        assert_eq!(
            ids(&entries, "plan", &[]),
            ["plan", "p4", "p1", "p0", "p3", "p5"]
        );
        assert_eq!(
            ids(&entries, "  PLAN  ", &[]),
            ["plan", "p4", "p1", "p0", "p3", "p5"]
        );
    }

    #[test]
    fn search_ranks_alias_keyword_and_id_matches_like_names() {
        let entries = vec![
            entry("a0", "N0", "Misc", "", &["qqq"]),
            entry("a1", "N1", "Misc", "", &["xxqq"]),
            with_keywords("a2", "N2", &["qq"]),
            entry("a3", "N3", "Misc", "", &["QQ"]),
            entry("qq_id", "N4", "Misc", "", &[]),
            entry("xqq_id", "N5", "Misc", "", &[]),
        ];

        assert_eq!(
            ids(&entries, "qq", &[]),
            ["a2", "a3", "a0", "qq_id", "a1", "xqq_id"]
        );
    }

    #[test]
    fn ranking_ties_keep_registry_order_at_every_tier() {
        let entries = vec![
            entry("purpose_first", "Zebra", "Misc", "find a line", &[]),
            entry("contains_first", "Outline", "Misc", "", &[]),
            entry("prefix_first", "Line Weight", "Misc", "", &[]),
            entry("exact_alias", "Nothing", "Misc", "", &["LINE"]),
            entry("prefix_alias", "Other", "Misc", "", &["lines"]),
            entry("contains_keyword", "Another", "Misc", "", &[]),
            entry("exact_name", "Line", "Misc", "", &[]),
            entry("category_last", "Last", "Line Tools", "", &[]),
        ];
        let mut with_keyword = entries.clone();
        with_keyword[5].keywords = vec!["inline".into()];

        // Exact name and exact alias, then prefixes, then contains, then
        // purpose/category; within each tier the earlier registry row wins.
        assert_eq!(
            ids(&with_keyword, "line", &[]),
            [
                "exact_alias",
                "exact_name",
                "prefix_first",
                "prefix_alias",
                "contains_first",
                "contains_keyword",
                "purpose_first",
                "category_last"
            ]
        );
        // Duplicate names stay distinct and follow registry order.
        let duplicates = vec![
            entry("d0", "Copy", "One", "", &[]),
            entry("d1", "Copy", "Two", "", &[]),
            entry("d2", "Copy", "Three", "", &[]),
        ];
        assert_eq!(ids(&duplicates, "copy", &[]), ["d0", "d1", "d2"]);
    }

    #[test]
    fn empty_query_keeps_recent_order_skips_unknown_and_appends_remaining_registry() {
        let entries = registry();
        let recents = vec![
            "missing".to_string(),
            "circle".to_string(),
            "circle".to_string(),
            "line".to_string(),
        ];
        // `note_run` keeps recents unique; search itself repeats any duplicate
        // id it is handed and drops ids not present in the rows.
        assert_eq!(
            ids(&entries, "", &recents),
            [
                "circle",
                "circle",
                "line",
                "copy",
                "clipboard.copy",
                "zoom_extents"
            ]
        );
    }

    #[test]
    fn empty_query_lists_recents_first_without_duplicates() {
        let entries = registry();
        let recents = vec!["circle".to_string(), "line".to_string()];
        let results = search(&entries, "", &recents);
        assert_eq!(
            results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()[..2],
            ["circle", "line"]
        );
        assert_eq!(results.len(), entries.len());
    }

    #[test]
    fn exact_name_and_alias_match_first_then_prefix_then_contains() {
        let entries = registry();
        assert_eq!(ids(&entries, "line", &[])[0], "line");
        assert_eq!(ids(&entries, "ZE", &[])[0], "zoom_extents");
        // "cop" prefixes both Copy rows; registry order keeps Modify first.
        let prefix = ids(&entries, "cop", &[]);
        assert!(prefix.len() >= 2);
        assert_eq!(prefix[0], "copy");
        // Description/category matches rank last.
        assert_eq!(
            ids(&entries, "clipboard", &[]).last().unwrap(),
            "clipboard.copy"
        );
        assert_eq!(ids(&entries, "zoom_ext", &[])[0], "zoom_extents");
    }

    #[test]
    fn old_names_still_find_renamed_commands() {
        let mut fill = entry("fill_pattern", "Fill", "Create", "", &["H"]);
        fill.keywords = vec!["hatch".into()];
        let entries = vec![fill, entry("line", "Line", "Draw", "", &["L"])];

        let results = search(&entries, "hatch", &[]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "fill_pattern");
    }

    #[test]
    fn category_and_command_id_are_searchable() {
        let entries = registry();
        assert_eq!(ids(&entries, "zoom_ext", &[])[0], "zoom_extents");
        assert_eq!(ids(&entries, "modify", &[])[0], "copy");
    }

    #[test]
    fn no_match_is_empty_and_duplicate_names_stay_distinguishable() {
        let entries = registry();
        assert!(search(&entries, "definitely not a command", &[]).is_empty());
        let copies = search(&entries, "copy", &[]);
        assert_eq!(copies.len(), 2);
        assert_ne!(copies[0].category, copies[1].category);
    }

    #[test]
    fn unavailable_entries_are_kept_with_their_reason() {
        let mut entries = registry();
        entries[0].available = false;
        entries[0].unavailable_reason = Some("Finish the current command first".into());
        let results = search(&entries, "line", &[]);
        assert_eq!(results.len(), 1);
        assert!(!results[0].available);
        assert_eq!(
            results[0].unavailable_reason.as_deref(),
            Some("Finish the current command first")
        );
    }

    #[test]
    fn open_clears_query_selection_and_requests_focus_without_dropping_recents() {
        let mut state = CommandSearchState {
            open: false,
            query: "old".into(),
            selected: 4,
            recents: vec!["line".into()],
            focus_pending: false,
        };

        state.open();

        assert!(state.open);
        assert_eq!(state.query, "");
        assert_eq!(state.selected, 0);
        assert!(state.focus_pending);
        assert_eq!(state.recents, ["line"]);
    }

    #[test]
    fn note_run_moves_to_front_dedupes_and_caps_at_eight() {
        let mut state = CommandSearchState::default();
        for id in ["a", "b", "a", "c"] {
            state.note_run(id);
        }
        assert_eq!(state.recents, ["c", "a", "b"]);
        for index in 0..20 {
            state.note_run(&format!("id{index}"));
        }
        assert_eq!(state.recents.len(), 8);
        assert_eq!(state.recents[0], "id19");
    }

    #[test]
    fn recents_cap_survives_repeats_empty_and_non_ascii_ids() {
        let mut state = CommandSearchState::default();
        state.note_run("");
        state.note_run("日本語");
        state.note_run("");
        assert_eq!(state.recents, ["", "日本語"]);

        for index in 0..100 {
            state.note_run(&format!("cmd{index}"));
        }
        assert_eq!(state.recents.len(), 8);
        assert_eq!(
            state.recents,
            ["cmd99", "cmd98", "cmd97", "cmd96", "cmd95", "cmd94", "cmd93", "cmd92"]
        );
        // A repeat of an older id moves it to the front without growing the cap.
        state.note_run("cmd10");
        assert_eq!(state.recents[0], "cmd10");
        assert_eq!(state.recents.len(), 8);
        assert_eq!(state.recents.iter().filter(|id| *id == "cmd10").count(), 1);
    }

    #[test]
    fn activation_runs_available_rows_and_only_explains_unavailable_ones() {
        let mut unavailable = entry("entity.lock", "Lock", "Modify", "Lock objects", &[]);
        unavailable.available = false;
        unavailable.unavailable_reason = Some("Finish or cancel the current command first".into());
        assert_eq!(
            activation(&entry("line", "Line", "Draw", "", &[])),
            RowActivation::Run
        );
        assert_eq!(activation(&unavailable), RowActivation::Explain);
    }

    #[test]
    fn window_height_is_exact_and_caps_at_eight_rows() {
        // 32 + 22 + 24 + 30 + 20 + 20 of chrome, plus 82 for the empty state or
        // 34 per result row (at most eight).
        assert_eq!(window_height(0), 230.0);
        assert_eq!(window_height(1), 182.0);
        assert_eq!(window_height(2), 216.0);
        assert_eq!(window_height(7), 386.0);
        assert_eq!(window_height(8), 420.0);
        assert_eq!(window_height(9), 420.0);
        assert_eq!(window_height(usize::MAX), 420.0);
        // The empty state is deliberately taller than one row (it shows a
        // message); from one row on the palette only grows.
        let heights: Vec<f32> = (1..12).map(window_height).collect();
        assert!(
            heights.windows(2).all(|w| w[0] <= w[1]),
            "a longer result list must never shrink the palette: {heights:?}"
        );
    }

    #[test]
    fn search_treats_blank_queries_like_empty_and_ignores_hostile_text() {
        let entries = vec![
            entry("line", "Line", "Draw", "Draw segments", &["l"]),
            entry("zoom_extents", "Zoom Extents", "View", "Fit", &["ze"]),
        ];
        let recents = vec!["zoom_extents".to_owned()];
        // A query of nothing but spaces is the empty query: recents first.
        assert_eq!(
            ids(&entries, "   \t\n ", &recents),
            ids(&entries, "", &recents)
        );
        assert_eq!(ids(&entries, "  ", &recents), ["zoom_extents", "line"]);
        // Surrounding space and ASCII case never hide a match.
        assert_eq!(ids(&entries, "  ZE ", &recents)[0], "zoom_extents");
        // Non-ASCII, combining marks and a very long query simply match
        // nothing (folding is ASCII-only by design).
        assert!(ids(&entries, "日本語", &recents).is_empty());
        assert!(ids(&entries, "e\u{301}", &recents).is_empty());
        assert!(ids(&entries, &"a".repeat(100_000), &recents).is_empty());
    }

    #[test]
    fn search_survives_empty_entries_duplicate_ids_and_huge_strings() {
        assert!(search(&[], "line", &[]).is_empty());
        assert!(search(&[], "", &["line".to_owned()]).is_empty());

        let long = "x".repeat(20_000);
        let entries = vec![
            entry("", "", "", "", &[]),
            entry("dup", "Line", "", "", &[]),
            entry("dup", "Line", "", "", &[]),
            entry("long", &long, &long, &long, &[&long]),
            entry("non_ascii", "日本語", "図面", "線を描く", &["ライン"]),
        ];
        let recents = vec!["dup".to_owned(), "dup".to_owned(), "missing".to_owned()];
        let empty = ids(&entries, "", &recents);
        // Each recent id finds the first matching row, unknown ids are skipped,
        // and rows whose id is already present are not appended again.
        assert_eq!(&empty[..3], ["dup", "dup", ""]);
        assert_eq!(empty.len(), entries.len());

        assert_eq!(ids(&entries, "line", &[]), ["dup", "dup"]);
        assert_eq!(ids(&entries, &long, &[]), ["long"]);
        assert!(ids(&entries, "LINE", &[]).len() == 2, "ASCII case folds");
        assert_eq!(
            ids(&entries, "ライン", &[]),
            ["non_ascii"],
            "non-ASCII aliases match exactly"
        );
        assert!(
            ids(&entries, "ラインx", &[]).is_empty(),
            "no non-ASCII folding"
        );
    }

    struct Harness {
        ctx: egui::Context,
        frame: u32,
        screen: egui::Vec2,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(1.0);
            Self {
                ctx,
                frame: 0,
                screen: egui::vec2(640.0, 480.0),
            }
        }

        fn apply_dark_100(&self) {
            let palette = crate::theme::ThemePalette::dark();
            let interface = palette.interface_colors();
            let visuals = crate::os_style::platform_visuals_with(
                palette.base,
                egui::Color32::TRANSPARENT,
                interface.as_ref(),
            );
            self.ctx.set_visuals(visuals);
            crate::interface_tokens::set_interface_colors(&self.ctx, interface);
            crate::theme::apply_interface_scale(&self.ctx, crate::theme::InterfaceScale::new(100));
            crate::theme::apply_text_scale(&self.ctx, crate::theme::TextScale::new(100));
        }

        fn frame(
            &mut self,
            events: Vec<egui::Event>,
            ui_fn: &mut dyn FnMut(&mut egui::Ui),
        ) -> egui::FullOutput {
            self.frame += 1;
            crate::layout_output(self.ctx.run_ui(
                egui::RawInput {
                    time: Some(self.frame as f64 / 60.0),
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
                    ..Default::default()
                },
                ui_fn,
            ))
        }

        fn settle(&mut self, n: u32, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
            for _ in 0..n {
                self.frame(Vec::new(), ui_fn);
            }
        }

        fn click(&mut self, pos: egui::Pos2, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
            self.frame(vec![egui::Event::PointerMoved(pos)], ui_fn);
            for pressed in [true, false] {
                self.frame(
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ui_fn,
                );
            }
            self.settle(2, ui_fn);
        }

        fn key(&mut self, key: egui::Key, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
            for pressed in [true, false] {
                self.frame(
                    vec![egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ui_fn,
                );
            }
            self.settle(2, ui_fn);
        }
    }

    fn painted_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(text) => out.push((
                    text.galley.text().to_owned(),
                    egui::Rect::from_min_size(text.pos, text.galley.size()),
                )),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    fn text_center(output: &egui::FullOutput, want: &str) -> egui::Pos2 {
        painted_texts(output)
            .into_iter()
            .find(|(text, _)| text == want)
            .unwrap_or_else(|| panic!("{want:?} was not painted"))
            .1
            .center()
    }

    fn fake_icon(painter: &egui::Painter, rect: egui::Rect, id: &str, color: egui::Color32) {
        let _ = id;
        painter.rect_filled(rect.shrink(3.0), 2.0, color);
    }

    #[test]
    fn render_shows_heading_marks_aliases_shortcuts_and_footer() {
        let mut entries = vec![
            entry("file.open", "Open", "File", "Open a drawing", &["OPEN"]),
            entry("file.save", "Save Save", "File", "Save current", &["SV"]),
            entry("file.save_as", "Save As", "File", "Save a copy", &["SA"]),
        ];
        entries[1].shortcut = Some("Ctrl+S".into());
        let state = std::cell::RefCell::new(CommandSearchState::default());
        state.borrow_mut().open();
        let mut harness = Harness::new();
        let opener_hint = std::cell::Cell::new(Some("Ctrl+K"));
        let mut show = |ui: &mut egui::Ui| {
            let _ = render_contents_with_opener_hint(
                ui,
                &mut state.borrow_mut(),
                &entries,
                opener_hint.get(),
                fake_icon,
            );
        };
        harness.settle(2, &mut show);
        let texts: Vec<String> = painted_texts(&harness.frame(Vec::new(), &mut show))
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        for want in [
            "RECENT", "SV", "SA", "Ctrl+S", "↑↓", "move", "Enter", "run", "Esc", "close",
            "Ctrl+K",
        ] {
            assert!(texts.iter().any(|t| t == want), "{want:?}: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "OPEN"));
        assert!(!texts.iter().any(|t| t == "Shift+F1"));

        opener_hint.set(None);
        state.borrow_mut().query = "SAVE".into();
        let output = harness.frame(Vec::new(), &mut show);
        let texts: Vec<String> = painted_texts(&output).into_iter().map(|(t, _)| t).collect();
        assert!(texts.iter().any(|t| t == "2 MATCHES"), "{texts:?}");
        for unwanted in ["Ctrl+K", "Shift+F1"] {
            assert!(!texts.iter().any(|t| t == unwanted), "{texts:?}");
        }
        for key in ["↑↓", "Enter", "Esc"] {
            assert!(texts.iter().any(|t| t == key), "{texts:?}");
        }

        let mut jobs = Vec::new();
        fn visit(shape: &egui::Shape, out: &mut Vec<std::sync::Arc<egui::text::LayoutJob>>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| visit(s, out)),
                egui::Shape::Text(text) if text.galley.job.text.contains("Save Save") => {
                    out.push(text.galley.job.clone());
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            visit(&clipped.shape, &mut jobs);
        }
        let job = jobs
            .iter()
            .find(|job| {
                job.sections
                    .iter()
                    .filter(|s| s.format.underline.width > 0.0)
                    .count()
                    == 2
            })
            .expect("both SAVE occurrences are marked");
        assert_eq!(
            job.sections
                .iter()
                .filter(|s| s.format.background != egui::Color32::TRANSPARENT)
                .count(),
            2
        );
        let first_font = &job.sections[0].format.font_id;
        assert!(job.sections.iter().all(|s| s.format.font_id == *first_font));

        state.borrow_mut().query = "save as".into();
        let texts: Vec<String> = painted_texts(&harness.frame(Vec::new(), &mut show))
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert!(texts.iter().any(|t| t == "1 MATCH"), "{texts:?}");
    }

    #[test]
    fn opening_focuses_the_search_field() {
        let entries = registry();
        let mut state = CommandSearchState::default();
        state.open();
        let mut harness = Harness::new();
        let mut show = |ui: &mut egui::Ui| {
            let _ = render_contents(ui, &mut state, &entries, fake_icon);
        };
        harness.frame(Vec::new(), &mut show);
        harness.frame(vec![egui::Event::Text("line".into())], &mut show);
        assert!(!state.focus_pending);
        assert_eq!(state.query, "line", "typing on open goes to search");
    }

    #[test]
    fn key_set_click_enter_and_escape_drive_events() {
        let entries = registry();
        let state = std::cell::RefCell::new(CommandSearchState::default());
        state.borrow_mut().open();
        state.borrow_mut().focus_pending = false;
        let events = std::cell::RefCell::new(Vec::new());
        let mut harness = Harness::new();
        let mut show = |ui: &mut egui::Ui| {
            let emitted = render_contents(ui, &mut state.borrow_mut(), &entries, fake_icon);
            events.borrow_mut().extend(emitted);
        };
        harness.settle(2, &mut show);
        let last = entries.len() - 1;
        harness.key(egui::Key::End, &mut show);
        assert_eq!(state.borrow().selected, last);
        harness.key(egui::Key::Home, &mut show);
        assert_eq!(state.borrow().selected, 0);
        harness.key(egui::Key::PageDown, &mut show);
        assert_eq!(state.borrow().selected, last);
        harness.key(egui::Key::PageUp, &mut show);
        assert_eq!(state.borrow().selected, 0);
        harness.key(egui::Key::ArrowDown, &mut show);
        assert_eq!(state.borrow().selected, 1);
        harness.key(egui::Key::ArrowUp, &mut show);
        assert_eq!(state.borrow().selected, 0);
        harness.key(egui::Key::ArrowDown, &mut show);
        events.borrow_mut().clear();
        harness.key(egui::Key::Enter, &mut show);
        assert_eq!(*events.borrow(), vec![Event::Run("copy".into())]);

        let frame = harness.frame(Vec::new(), &mut show);
        let circle = text_center(&frame, "Circle");
        events.borrow_mut().clear();
        harness.click(circle, &mut show);
        assert_eq!(*events.borrow(), vec![Event::Run("circle".into())]);

        events.borrow_mut().clear();
        harness.key(egui::Key::Escape, &mut show);
        assert_eq!(*events.borrow(), vec![Event::Close]);
    }

    #[test]
    fn empty_state_shows_message_and_opens_commands_and_shortcuts() {
        let entries = registry();
        let state = std::cell::RefCell::new(CommandSearchState::default());
        state.borrow_mut().open();
        state.borrow_mut().query = "xqz".into();
        let events = std::cell::RefCell::new(Vec::new());
        let mut harness = Harness::new();
        let mut show = |ui: &mut egui::Ui| {
            let emitted = render_contents(ui, &mut state.borrow_mut(), &entries, fake_icon);
            events.borrow_mut().extend(emitted);
        };
        harness.settle(2, &mut show);
        let output = harness.frame(Vec::new(), &mut show);
        let texts: Vec<String> = painted_texts(&output).into_iter().map(|(t, _)| t).collect();
        assert!(texts.iter().any(|t| t == "0 MATCHES"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t == "No command matches \"xqz\"."),
            "{texts:?}"
        );
        let link = text_center(&output, "Commands & Shortcuts…");
        events.borrow_mut().clear();
        harness.click(link, &mut show);
        assert_eq!(*events.borrow(), vec![Event::OpenCommandsAndShortcuts]);
    }

    #[test]
    fn unavailable_row_selects_is_muted_and_never_runs() {
        let mut unavailable = entry("entity.lock", "Lock", "Modify", "Lock objects", &[]);
        unavailable.available = false;
        unavailable.unavailable_reason = Some("Finish or cancel the current command first".into());
        let entries = vec![
            entry("line", "Line", "Draw", "Draw segments", &[]),
            unavailable,
        ];
        let state = std::cell::RefCell::new(CommandSearchState::default());
        state.borrow_mut().open();
        let events = std::cell::RefCell::new(Vec::new());
        let painted_icons = std::cell::RefCell::new(Vec::new());
        let mut harness = Harness::new();
        harness.apply_dark_100();
        let tokens = crate::interface_tokens::interface_colors(&harness.ctx);
        let mut show = |ui: &mut egui::Ui| {
            let emitted = render_contents(
                ui,
                &mut state.borrow_mut(),
                &entries,
                |painter, rect, id, color| {
                    painted_icons.borrow_mut().push((id.to_owned(), color));
                    fake_icon(painter, rect, id, color);
                },
            );
            events.borrow_mut().extend(emitted);
        };
        harness.settle(2, &mut show);
        painted_icons.borrow_mut().clear();
        let output = harness.frame(Vec::new(), &mut show);
        assert!(painted_icons
            .borrow()
            .contains(&("line".into(), tokens.text_strong)));
        assert!(painted_icons
            .borrow()
            .contains(&("entity.lock".into(), tokens.text_disabled)));

        let lock = text_center(&output, "Lock");
        events.borrow_mut().clear();
        let button = |pressed| egui::Event::PointerButton {
            pos: lock,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        harness.frame(vec![egui::Event::PointerMoved(lock)], &mut show);
        harness.frame(vec![button(true)], &mut show);
        // Clear any selection made by hover and inspect the release frame itself.
        state.borrow_mut().selected = 0;
        harness.frame(vec![button(false)], &mut show);
        assert_eq!(state.borrow().selected, 1);
        assert!(events.borrow().is_empty());

        harness.key(egui::Key::Enter, &mut show);
        assert!(events.borrow().is_empty());
    }

    #[test]
    fn dark_100_offscreen_picture_checks_palette_and_tessellates() {
        let mut entries = vec![
            {
                let mut e = entry("file.save", "Save", "File", "Save drawing", &["S"]);
                e.shortcut = Some("Ctrl+S".into());
                e
            },
            {
                let mut e = entry("entity.lock", "Lock", "Modify", "Lock objects", &[]);
                e.available = false;
                e.unavailable_reason = Some("Finish active command".into());
                e
            },
        ];
        for i in 0..8 {
            entries.push(entry(
                &format!("cmd.{i}"),
                &format!("Command {i}"),
                "Draw",
                "Test row",
                &[],
            ));
        }
        let mut state = CommandSearchState::default();
        state.open();
        state.note_run("file.save");
        let mut harness = Harness::new();
        harness.apply_dark_100();
        let tokens = crate::interface_tokens::interface_colors(&harness.ctx);
        let mut show = |ui: &mut egui::Ui| {
            let _ = render_contents(ui, &mut state, &entries, fake_icon);
        };
        harness.settle(3, &mut show);
        let output = harness.frame(Vec::new(), &mut show);

        let mut rects = Vec::new();
        fn walk_rects(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk_rects(s, out)),
                egui::Shape::Rect(rect) => out.push(rect.clone()),
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk_rects(&clipped.shape, &mut rects);
        }
        let style = harness.ctx.global_style();
        assert!(rects.iter().any(|r| {
            r.fill == style.visuals.window_fill()
                && r.corner_radius == egui::CornerRadius::same(8)
                && r.stroke == egui::Stroke::new(1.0, style.visuals.window_stroke().color)
        }));
        assert!(rects.iter().any(|r| {
            r.fill == tokens.chip_hover
                && r.stroke.color == egui::Color32::TRANSPARENT
                && (r.rect.height() - 34.0).abs() < 0.5
        }));
        assert!(rects.iter().any(|r| {
            r.stroke.color == tokens.highlight
                && (r.stroke.width - 1.0).abs() < 0.01
                && (r.rect.height() - 34.0).abs() < 0.5
        }));
        assert!(rects.iter().any(|fill_rect| {
            fill_rect.fill == tokens.well
                && rects.iter().any(|stroke_rect| {
                    stroke_rect.stroke.color == tokens.outline
                        && (stroke_rect.stroke.width - 1.0).abs() < 0.01
                        && (stroke_rect.rect.center() - fill_rect.rect.center()).length() < 0.5
                })
        }));

        let texts: Vec<String> = painted_texts(&output).into_iter().map(|(t, _)| t).collect();
        assert!(texts.iter().any(|t| t == "RECENT"));
        assert!(texts.iter().any(|t| t == "Ctrl+S"));

        let meshes = harness.ctx.tessellate(output.shapes, 1.0);
        assert!(
            meshes.iter().any(|m| match &m.primitive {
                egui::epaint::Primitive::Mesh(mesh) => !mesh.indices.is_empty(),
                _ => false,
            }),
            "dark 100% offscreen frame must produce tessellated triangles"
        );
    }

    #[test]
    fn offscreen_headings_correct_low_contrast_theme_ink() {
        use crate::os_style::contrast_ratio;

        fn painted_ink(shape: &egui::Shape, heading: &str) -> Option<egui::Color32> {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| painted_ink(s, heading)),
                egui::Shape::Text(text) if text.galley.text() == heading => {
                    let ink = text.galley.job.sections.first()?.format.color;
                    let ink = if ink == egui::Color32::PLACEHOLDER {
                        text.fallback_color
                    } else {
                        ink
                    };
                    Some(text.override_text_color.unwrap_or(ink))
                }
                _ => None,
            }
        }

        let entries = registry();
        let mut state = CommandSearchState::default();
        state.open();
        let mut harness = Harness::new();
        harness.apply_dark_100();
        let panel = harness.ctx.global_style().visuals.panel_fill;
        let mut colors = crate::interface_tokens::interface_colors(&harness.ctx);
        colors.text_muted = panel;
        crate::interface_tokens::set_interface_colors(&harness.ctx, Some(colors));
        let strong_ratio = contrast_ratio(colors.text_strong, panel);
        assert!(strong_ratio > 4.5);

        for (query, heading) in [("", "RECENT"), ("circle", "1 MATCH")] {
            state.query = query.into();
            let output = harness.frame(Vec::new(), &mut |ui| {
                let _ = render_contents(ui, &mut state, &entries, fake_icon);
            });
            let ink = output
                .shapes
                .iter()
                .find_map(|shape| painted_ink(&shape.shape, heading))
                .unwrap_or_else(|| panic!("{heading} was not painted"));
            let ratio = contrast_ratio(ink, panel);
            assert!(ratio >= 4.5 && ratio < strong_ratio, "{heading}: {ratio}:1");
        }
    }
}
