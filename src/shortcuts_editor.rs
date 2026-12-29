//! State and command-list logic for a keyboard shortcuts editor.

use std::collections::BTreeSet;

/// Maximum character count for an alias shown as an inline trigger.
pub const INLINE_TRIGGER_MAX_LEN: usize = 3;

/// Help shown when the editor's help control is open.
pub const SHORTCUTS_HELP: &str = "Search names, hotkeys and aliases. Select a menu group, or Changed or Conflicts, to narrow the table. Click + to add a binding; hover a chip to remove it.";

/// A key and its requested modifiers. The host interprets and formats the modifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyCombo {
    /// Control or the host's primary modifier.
    pub ctrl: bool,
    /// Shift modifier.
    pub shift: bool,
    /// Alt modifier.
    pub alt: bool,
    /// Host-defined key name.
    pub keycode: String,
}

impl KeyCombo {
    /// Create a combination from modifier flags and a host key name.
    pub fn new(ctrl: bool, shift: bool, alt: bool, keycode: &str) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            keycode: keycode.to_owned(),
        }
    }
}

/// The command metadata used by the table and search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandRow<'a> {
    /// Stable identifier for binding lookups and edits.
    pub id: &'a str,
    /// Display name in the command table.
    pub name: &'a str,
    /// Menu group containing the command.
    pub category: &'a str,
    /// Command-line syntax, if different from the identifier.
    pub cli_syntax: Option<&'a str>,
    /// Hint to display alongside the command-line syntax.
    pub cli_hint: &'a str,
}

/// The binding filter applied to the command list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommandListFilter {
    /// Show commands in the selected menu group.
    #[default]
    All,
    /// Show commands whose effective bindings differ from their defaults.
    Changed,
    /// Show commands with a conflicting key or alias.
    Conflicts,
}

/// The alias column that initiated an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasColumn {
    /// Short triggers that can be typed inline.
    Inline,
    /// Aliases displayed in the typed aliases column.
    Cli,
}

/// State that the host keeps across editor frames.
#[derive(Default)]
pub struct ShortcutsEditorState {
    /// Current command search.
    pub search: String,
    /// Index of the current search result.
    pub search_current: Option<usize>,
    /// Whether the current search result should be scrolled into view.
    pub search_scroll: bool,
    /// Command waiting for the next key event.
    pub capturing: Option<String>,
    /// Command whose aliases are being edited.
    pub editing_aliases: Option<String>,
    /// Pending alias text.
    pub new_alias_input: String,
    /// Whether the reset confirmation is open.
    pub reset_confirming: bool,
    /// Selected menu group, or empty to use the first group.
    pub category_filter: String,
    /// Selected binding filter.
    pub list_filter: CommandListFilter,
    /// Which alias column initiated the current edit.
    pub alias_edit_column: Option<AliasColumn>,
    /// Notice shown when an inline edit becomes a typed alias.
    pub alias_move_notice: Option<String>,
    /// Whether the toolbar help line is visible.
    pub help_open: bool,
}

impl ShortcutsEditorState {
    /// Set a new query and queue navigation to its first match.
    pub fn set_search_query(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.search_current = (!self.search.is_empty()).then_some(0);
        self.search_scroll = true;
    }
}

/// A request from the editor for the host to apply.
#[derive(Clone, Debug, PartialEq)]
pub enum ShortcutsEvent {
    /// Replace all hotkeys for the command.
    SetHotkeys(String, Vec<KeyCombo>),
    /// Replace all aliases for the command.
    SetAliases(String, Vec<String>),
    /// Restore the command's default hotkeys.
    RestoreHotkeyDefault(String),
    /// Restore the command's default aliases.
    RestoreAliasDefault(String),
    /// Restore all default hotkeys and aliases.
    RestoreAllDefaults,
    /// Save the current editor zoom.
    SetWindowScale(f32),
    /// Close the editor.
    Close,
    /// Return to the host's previous window.
    Back,
}

/// Mouse interaction reported by a binding box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyBox {
    /// The box itself was clicked.
    pub clicked: bool,
    /// The remove control was clicked.
    pub remove: bool,
}

/// Supplies command data, binding policy, and key formatting to the list logic.
pub trait ShortcutsHost {
    /// Menu groups in navigation order.
    fn categories(&self) -> &[&str];
    /// Command rows in display order.
    fn commands(&self) -> &[CommandRow<'_>];
    /// Effective hotkeys for the given command.
    fn effective_keys(&self, id: &str) -> Vec<KeyCombo>;
    /// Default hotkeys for the given command.
    fn default_keys(&self, id: &str) -> Vec<KeyCombo>;
    /// Effective aliases for the given command.
    fn effective_aliases(&self, id: &str) -> Vec<String>;
    /// Default aliases for the given command.
    fn default_aliases(&self, id: &str) -> Vec<String>;
    /// Other command ID using the key, if it conflicts under host policy.
    fn key_conflict(&self, key: &KeyCombo, id: &str) -> Option<&str>;
    /// Other command ID using the alias, if it conflicts under host policy.
    fn alias_conflict(&self, alias: &str, id: &str) -> Option<&str>;
    /// Format a hotkey as it appears in the editor.
    fn display_key(&self, id: &str, key: &KeyCombo) -> String;
}

/// Whether the effective keys or aliases differ from the defaults.
pub fn command_is_changed(host: &impl ShortcutsHost, command: &CommandRow<'_>) -> bool {
    host.effective_keys(command.id) != host.default_keys(command.id)
        || host.effective_aliases(command.id) != host.default_aliases(command.id)
}

/// Sorted, unique command pairs with a conflict involving a search match.
pub fn command_conflict_pairs(
    host: &impl ShortcutsHost,
    query: &str,
) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for command in host
        .commands()
        .iter()
        .filter(|command| merged_matches_search(host, command, query))
    {
        let keys = host.effective_keys(command.id);
        let aliases = host.effective_aliases(command.id);
        for other in keys
            .iter()
            .filter_map(|key| host.key_conflict(key, command.id))
            .chain(
                aliases
                    .iter()
                    .filter_map(|alias| host.alias_conflict(alias, command.id)),
            )
        {
            let (first, second) = if command.id < other {
                (command.id, other)
            } else {
                (other, command.id)
            };
            pairs.insert((first.to_owned(), second.to_owned()));
        }
    }
    pairs
}

/// Commands visible in the table, including the selected or default group.
pub fn shown_commands<'a>(
    host: &'a impl ShortcutsHost,
    state: &ShortcutsEditorState,
) -> Vec<&'a CommandRow<'a>> {
    let selected_category = picked_category(host, state);
    filtered_commands(host, state)
        .into_iter()
        .filter(|command| selected_category.is_none_or(|category| command.category == category))
        .collect()
}

/// The picked group's category, or none for Changed and Conflicts.
pub fn picked_category<'a>(
    host: &'a impl ShortcutsHost,
    state: &'a ShortcutsEditorState,
) -> Option<&'a str> {
    if state.list_filter != CommandListFilter::All {
        return None;
    }
    Some(if state.category_filter.is_empty() {
        host.categories().first().copied().unwrap_or("File")
    } else {
        state.category_filter.as_str()
    })
}

/// Table heading for the selected group or binding filter.
pub fn command_group_heading<'a>(
    host: &'a impl ShortcutsHost,
    state: &'a ShortcutsEditorState,
) -> &'a str {
    picked_category(host, state).unwrap_or(match state.list_filter {
        CommandListFilter::All => "Commands",
        CommandListFilter::Changed => "Changed",
        CommandListFilter::Conflicts => "Conflicts",
    })
}

/// Build an alias replacement from trimmed, uppercased input.
/// Inline edits replace the short triggers while preserving longer aliases.
pub fn alias_edit_action(
    command: &CommandRow<'_>,
    column: AliasColumn,
    input: &str,
    aliases: &[String],
) -> Option<ShortcutsEvent> {
    let input = input.trim().to_uppercase();
    if input.is_empty() {
        return None;
    }
    let mut next = aliases.to_vec();
    if column == AliasColumn::Inline {
        next.retain(|alias| alias.chars().count() > INLINE_TRIGGER_MAX_LEN);
    }
    next.push(input);
    Some(ShortcutsEvent::SetAliases(command.id.to_owned(), next))
}

/// Commands matching the query, explicit category, and binding filter.
pub fn filtered_commands<'a>(
    host: &'a impl ShortcutsHost,
    state: &ShortcutsEditorState,
) -> Vec<&'a CommandRow<'a>> {
    host.commands()
        .iter()
        .filter(|command| {
            (state.category_filter.is_empty() || command.category == state.category_filter)
                && merged_matches_search(host, command, &state.search)
                && match state.list_filter {
                    CommandListFilter::All => true,
                    CommandListFilter::Changed => command_is_changed(host, command),
                    CommandListFilter::Conflicts => {
                        host.effective_keys(command.id)
                            .iter()
                            .any(|key| host.key_conflict(key, command.id).is_some())
                            || host
                                .effective_aliases(command.id)
                                .iter()
                                .any(|alias| host.alias_conflict(alias, command.id).is_some())
                    }
                }
        })
        .collect()
}

/// Match command metadata, displayed hotkeys, and effective aliases.
pub fn merged_matches_search(
    host: &impl ShortcutsHost,
    command: &CommandRow<'_>,
    query: &str,
) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let needle = query.trim().to_lowercase();
    let keys = host
        .effective_keys(command.id)
        .iter()
        .map(|key| host.display_key(command.id, key))
        .collect::<Vec<_>>();
    let aliases = host.effective_aliases(command.id);
    let cli = command.cli_syntax.unwrap_or(command.id);
    std::iter::once(command.name)
        .chain(std::iter::once(command.id))
        .chain(std::iter::once(command.category))
        .chain(keys.iter().map(String::as_str))
        .chain(aliases.iter().map(String::as_str))
        .chain(std::iter::once(cli))
        .any(|candidate| candidate.to_lowercase().contains(&needle))
}

#[cfg(test)]
mod tests;
