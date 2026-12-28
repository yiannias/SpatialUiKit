//! Settings search adapted from SpatialDrawingBoard's settings_nav.rs.
//! Hosts supply the vocabulary. The same ordered hits drive stepping and counts.

use super::{match_range, SettingsNode};
use std::collections::HashSet;

/// Lookup by field or section ID, or by group or custom row label.
/// Aliases use the same ASCII case folding as labels. Return an empty slice for an unknown key.
pub type Aliases<'a> = dyn Fn(&str) -> &'a [&'a str] + 'a;

pub(super) fn alias_matches(aliases: &Aliases<'_>, key: &str, query: &str) -> bool {
    aliases(key)
        .iter()
        .any(|alias| match_range(alias, query).is_some())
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
    /// Headers jump to a section, while rows can receive a search mark.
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
pub fn find_matches<A, Ctx>(
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    aliases: &Aliases<'_>,
) -> Vec<MatchEntry> {
    fn walk<A, Ctx>(
        nodes: &[SettingsNode<A, Ctx>],
        q: &str,
        aliases: &Aliases<'_>,
        chain: &mut Vec<&'static str>,
        out: &mut Vec<MatchEntry>,
    ) {
        let hit = |text: &str| match_range(text, q).is_some();
        let alias_hit = |key: &str| alias_matches(aliases, key, q);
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
                    walk(children, q, aliases, chain, out);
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
                    walk(children, q, aliases, chain, out);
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
        walk(tree, &q, aliases, &mut Vec::new(), &mut out);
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

/// One navigable section, with only its sub-sections as children.
#[derive(Debug, PartialEq, Eq)]
pub struct NavNode {
    /// Stable section key used for collapse state.
    pub id: &'static str,
    /// Section title used for highlighting.
    pub label: &'static str,
    /// Nested sections in page order, including those inside groups.
    pub children: Vec<NavNode>,
    /// Search hits at or under this section (0 without a query).
    pub count: usize,
    /// Where the query sits in this section's own title, if it does.
    pub title_match: Option<std::ops::Range<usize>>,
    /// Whether this page or a descendant has a setting changed from default.
    pub has_changes: bool,
}

/// The section hierarchy for `tree`. A query never removes a row: it only
/// sets each section's hit count and title match.
/// Pass the results of [`find_matches`] for this query and the optional change context.
pub fn build_nav<A, Ctx>(
    tree: &[SettingsNode<A, Ctx>],
    query: &str,
    entries: &[MatchEntry],
    changes: Option<&Ctx>,
) -> Vec<NavNode> {
    let q = normalize_query(query);
    build_nav_nodes(tree, &q, entries, changes)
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
                has_changes: changes.is_some_and(|ctx| super::section_has_changes(node, ctx)),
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

#[cfg(test)]
mod tests;
