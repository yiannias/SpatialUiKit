//! Settings visibility adapted from SpatialDrawingBoard's settings_levels.rs.
//! The host assigns a minimum level to each leaf, including any overrides.
//! Search the original tree before filtering so a hidden row can be revealed.

use super::{
    search::{alias_matches, normalize_query, Aliases},
    SettingsNode,
};

/// Cumulative presentation levels in increasing order of detail.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum DetailLevel {
    #[default]
    Simple,
    Advanced,
    Developer,
}

impl DetailLevel {
    /// Display order for the detail selector.
    pub const ALL: [DetailLevel; 3] = [Self::Simple, Self::Advanced, Self::Developer];

    /// Caption used for both the selector and hidden hits.
    pub fn label(self) -> &'static str {
        match self {
            Self::Simple => "Simple",
            Self::Advanced => "Advanced",
            Self::Developer => "Developer",
        }
    }

    /// Position in the detail selector.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Resolve a selector position, clamping stale indices to the last level.
    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }
}

/// The level's color code: light, medium and dark tones of the Interface
/// Highlight, used for the switch's labels and for each setting's name, so
/// which level shows a setting can be read off the page. "Light" to "dark"
/// keeps its order in both themes (on a light surface all three are deeper
/// so the lightest stays legible).
pub fn level_tone(level: DetailLevel, dark_mode: bool, accent: egui::Color32) -> egui::Color32 {
    let hsva = egui::ecolor::Hsva::from(accent);
    let (s, v) = match (dark_mode, level) {
        (true, DetailLevel::Simple) => (hsva.s * 0.45, 1.0),
        (true, DetailLevel::Advanced) => (hsva.s, hsva.v.max(0.85)),
        (true, DetailLevel::Developer) => (hsva.s, 0.62),
        (false, DetailLevel::Simple) => (hsva.s * 0.7, 0.72),
        (false, DetailLevel::Advanced) => (hsva.s * 0.85, 0.55),
        (false, DetailLevel::Developer) => (hsva.s, 0.38),
    };
    egui::ecolor::Hsva::new(hsva.h, s.clamp(0.0, 1.0), v, 1.0).into()
}

/// The color of a setting's name (TASK-778). A dark theme tints it with the
/// level's tone; a light theme uses the theme's own text color, because the
/// accent's tints read as pale mint on a light panel. The switch labels still
/// use [`level_tone`] directly.
pub fn name_tone(
    level: DetailLevel,
    dark_mode: bool,
    accent: egui::Color32,
    theme_text: egui::Color32,
) -> egui::Color32 {
    if dark_mode {
        level_tone(level, true, accent)
    } else {
        theme_text
    }
}

fn node_key<A, Ctx>(node: &SettingsNode<A, Ctx>) -> Option<&'static str> {
    match node {
        SettingsNode::Field(f) => Some(f.id),
        SettingsNode::Custom { label, .. } => Some(label),
        SettingsNode::Section { .. } | SettingsNode::Group { .. } => None,
    }
}

/// `nodes` without the rows `visible` rejects, and without any group or
/// section left empty by that. Consumes the tree: it is rebuilt every frame.
pub fn filter_tree<A, Ctx>(
    nodes: Vec<SettingsNode<A, Ctx>>,
    visible: &dyn Fn(&str) -> bool,
) -> Vec<SettingsNode<A, Ctx>> {
    nodes
        .into_iter()
        .filter_map(|node| match node {
            SettingsNode::Section {
                id,
                label,
                children,
            } => {
                let children = filter_tree(children, visible);
                (!children.is_empty()).then_some(SettingsNode::Section {
                    id,
                    label,
                    children,
                })
            }
            SettingsNode::Group { label, children } => {
                let children = filter_tree(children, visible);
                (!children.is_empty()).then_some(SettingsNode::Group { label, children })
            }
            leaf => node_key(&leaf)
                .is_none_or(|key| visible(key))
                .then_some(leaf),
        })
        .collect()
}

/// A search match the current level hides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenMatch {
    /// Field id or custom-row label: what the host level lookup and the reveal use.
    pub key: &'static str,
    /// Display name to show even when the match came from an alias.
    pub label: &'static str,
    /// Minimum level required without an explicit reveal.
    pub level: DetailLevel,
    /// The enclosing section, to scroll to once the match is revealed.
    pub section: &'static str,
}

/// Hidden label and alias hits in tree order. Hover text only counts for visible rows.
/// Searches the whole tree, so run it on the *unfiltered* tree.
pub fn hidden_matches<A, Ctx>(
    nodes: &[SettingsNode<A, Ctx>],
    query: &str,
    level: DetailLevel,
    level_of: &dyn Fn(&str) -> DetailLevel,
    aliases: &Aliases<'_>,
) -> Vec<HiddenMatch> {
    let mut out = Vec::new();
    let query = normalize_query(query);
    if !query.is_empty() {
        collect_hidden(nodes, &query, level, "", level_of, aliases, &mut out);
    }
    out
}

fn collect_hidden<A, Ctx>(
    nodes: &[SettingsNode<A, Ctx>],
    query_lower: &str,
    level: DetailLevel,
    section: &'static str,
    level_of: &dyn Fn(&str) -> DetailLevel,
    aliases: &Aliases<'_>,
    out: &mut Vec<HiddenMatch>,
) {
    for node in nodes {
        match node {
            SettingsNode::Section { id, children, .. } => {
                collect_hidden(children, query_lower, level, id, level_of, aliases, out)
            }
            SettingsNode::Group { children, .. } => collect_hidden(
                children,
                query_lower,
                level,
                section,
                level_of,
                aliases,
                out,
            ),
            leaf => {
                let (Some(key), label) = (node_key(leaf), leaf_label(leaf)) else {
                    continue;
                };
                let needed = level_of(key);
                let aliased = alias_matches(aliases, key, query_lower);
                if needed > level && (label.to_ascii_lowercase().contains(query_lower) || aliased) {
                    out.push(HiddenMatch {
                        key,
                        label,
                        level: needed,
                        section,
                    });
                }
            }
        }
    }
}

fn leaf_label<A, Ctx>(node: &SettingsNode<A, Ctx>) -> &'static str {
    match node {
        SettingsNode::Field(f) => f.label,
        SettingsNode::Custom { label, .. } => label,
        SettingsNode::Section { label, .. } | SettingsNode::Group { label, .. } => label,
    }
}

/// The panel's level state, kept in egui memory like the search query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsLevelState {
    /// The chosen filter stays in effect while individual hits are revealed.
    pub level: DetailLevel,
    /// Hidden settings revealed from search. Cleared when the search is
    /// cleared or the level changes.
    pub revealed: Vec<&'static str>,
}

impl SettingsLevelState {
    /// A revealed setting remains visible until the level changes or search clears.
    pub fn shows(&self, key: &str, level_of: impl FnOnce(&str) -> DetailLevel) -> bool {
        level_of(key) <= self.level || self.revealed.contains(&key)
    }

    /// Discard temporary reveals only when the user changes level.
    pub fn set_level(&mut self, level: DetailLevel) {
        if level != self.level {
            self.level = level;
            self.revealed.clear();
        }
    }

    /// Show a hidden search result without changing the selected level.
    pub fn reveal(&mut self, key: &'static str) {
        if !self.revealed.contains(&key) {
            self.revealed.push(key);
        }
    }

    /// Restore the selected filter when search ends.
    pub fn search_cleared(&mut self) {
        self.revealed.clear();
    }
}

#[cfg(test)]
mod tests;
