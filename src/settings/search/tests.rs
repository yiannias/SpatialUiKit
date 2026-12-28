use super::*;
use crate::settings::Field;
type Node = SettingsNode<(), ()>;

fn tree() -> Vec<Node> {
    vec![
        Node::section(
            "application",
            "Application Settings",
            vec![Node::section(
                "application.gpu",
                "GPU & Rendering",
                vec![Node::group(
                    "Detail",
                    vec![Field::static_text("b", "Backend", |_: &()| String::new())],
                )],
            )],
        ),
        Node::section(
            "user",
            "User-Specific Settings",
            vec![Node::section(
                "user.themes",
                "Themes",
                vec![Field::static_text("a", "Interface Scale", |_: &()| {
                    String::new()
                })],
            )],
        ),
        Node::section("project", "Project Settings", vec![]),
    ]
}

#[test]
fn the_hierarchy_is_sections_only() {
    let nav = nav_for(&tree(), "");
    assert_eq!(nav.len(), 3);
    assert_eq!(nav[0].children.len(), 1);
    assert_eq!(nav[1].id, "user");
    assert_eq!(nav[1].children[0].id, "user.themes");
    assert!(nav[2].children.is_empty());
}

#[test]
fn changed_settings_mark_their_ancestor_sections() {
    let tree = vec![Node::section(
        "application",
        "Application",
        vec![Node::section(
            "application.input",
            "Input",
            vec![
                Field::static_text("changed", "Pick Box", |_: &()| String::new())
                    .with_changed_row(|_| true, |_| ()),
            ],
        )],
    )];
    let nav = build_nav(&tree, "", &[], Some(&()));
    assert!(nav[0].has_changes);
    assert!(nav[0].children[0].has_changes);
}
#[test]
fn a_field_match_counts_up_its_ancestor_chain() {
    let nav = nav_for(&tree(), "backend");
    assert_eq!(nav[0].count, 1);
    assert_eq!(nav[0].children[0].id, "application.gpu");
    assert_eq!(nav[0].children[0].count, 1);
    assert_eq!(nav[1].count, 0);
    assert_eq!(nav[2].count, 0);
}

fn section_ids(nav: &[NavNode], out: &mut Vec<&'static str>) {
    for n in nav {
        out.push(n.id);
        section_ids(&n.children, out);
    }
}

#[test]
fn a_search_never_removes_a_section_row() {
    let mut plain = Vec::new();
    section_ids(&nav_for(&tree(), ""), &mut plain);
    assert_eq!(plain.len(), 5);
    for q in ["backend", "does not match", "application settings", "  "] {
        let mut with = Vec::new();
        section_ids(&nav_for(&tree(), q), &mut with);
        assert_eq!(with, plain, "query {q:?}");
    }
}

#[test]
fn matches_are_case_insensitive_trimmed_and_empty_queries_match_nothing() {
    let tree = tree();
    let keys = |q: &str| -> Vec<&'static str> {
        find_matches(&tree, q, &|_| &[])
            .iter()
            .map(|e| e.key)
            .collect()
    };
    assert_eq!(keys(" BACKEND "), ["b"]);
    assert!(keys(" ").is_empty());
    assert!(keys("missing").is_empty());
}

#[test]
fn descriptions_and_section_titles_match() {
    let tree = vec![Node::section(
        "application",
        "Application Settings",
        vec![
            Node::section(
                "application.input",
                "Input",
                vec![Field::static_text("a", "Pick Box", |_: &()| String::new())
                    .hover("Size of the square used to select geometry.")],
            ),
            Node::group(
                "Snapping",
                vec![Field::static_text("c", "Radius", |_: &()| String::new())],
            ),
        ],
    )];
    let found = find_matches(&tree, "select", &|_| &[]);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].key, found[0].kind), ("a", MatchKind::Row));
    assert_eq!(found[0].section(), "application.input");
    // A section title, and a group title (which belongs to its section).
    let found = find_matches(&tree, "input", &|_| &[]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, MatchKind::Header);
    assert_eq!(found[0].key, "application.input");
    let found = find_matches(&tree, "snapping", &|_| &[]);
    assert_eq!(
        (found[0].key, found[0].section()),
        ("Snapping", "application")
    );
    // The title match is recorded on the nav row for marking.
    let nav = nav_for(&tree, "input");
    assert_eq!(nav[0].children[0].title_match, Some(0..5));
    assert_eq!(nav[0].children[0].count, 1);
    assert_eq!(nav[0].count, 1);
}

#[test]
fn matches_are_counted_per_section_and_in_total() {
    let tree = tree();
    // "e": four section titles, the group title, and three rows.
    let entries = find_matches(&tree, "e", &|_| &[]);
    assert_eq!(entries.len(), 8);
    let nav = nav_for(&tree, "e");
    assert_eq!(nav[0].count, 4);
    assert_eq!(nav[0].children[0].count, 3);
    assert_eq!(nav[1].count, 3);
    assert_eq!(nav[2].count, 1);
    assert_eq!(match_count_text(0), "No matches");
    assert_eq!(match_count_text(1), "1 match");
    assert_eq!(match_count_text(7), "7 matches");
}
#[test]
fn stepping_through_matches_wraps_both_ways() {
    assert_eq!(step_match(None, 0, true), None);
    assert_eq!(step_match(None, 3, true), Some(0));
    assert_eq!(step_match(None, 3, false), Some(2));
    assert_eq!(step_match(Some(0), 3, true), Some(1));
    assert_eq!(step_match(Some(2), 3, true), Some(0));
    assert_eq!(step_match(Some(0), 3, false), Some(2));
    assert_eq!(step_match(Some(2), 3, false), Some(1));
    // A stale index from before the list shrank still lands inside it.
    assert_eq!(step_match(Some(9), 3, false), Some(1));
}

#[test]
fn searching_expands_without_touching_stored_collapse_state() {
    let collapsed: HashSet<&'static str> = ["application", "project"].into();
    let nav = nav_for(&tree(), "backend");
    assert!(!is_expanded(&nav[0], &collapsed, false));
    // The branch holding the hit opens for the search.
    assert!(is_expanded(&nav[0], &collapsed, true));
    // A branch with no hit keeps its stored state.
    let none = nav_for(&tree(), "missing");
    assert!(!is_expanded(&none[0], &collapsed, true));
    // Leaves never expand.
    assert!(!is_expanded(&nav[2], &collapsed, true));
}

fn nav_for(tree: &[Node], query: &str) -> Vec<NavNode> {
    let hits = find_matches(tree, query, &|_| &[]);
    build_nav(tree, query, &hits, None)
}

#[test]
fn aliases_include_groups_sections_and_custom_rows_in_page_order() {
    let tree = vec![Node::section(
        "page",
        "General",
        vec![Node::group(
            "Options",
            vec![
                Node::custom("Choice", |_, _, _| {}),
                Field::static_text("value", "Search value", |_: &()| String::new())
                    .hover("Search help"),
            ],
        )],
    )];
    let words = ["search term"];
    let aliases = |_: &str| words.as_slice();
    let hits = find_matches(&tree, " SEARCH ", &aliases);
    assert_eq!(
        hits.iter().map(|h| (h.key, h.kind)).collect::<Vec<_>>(),
        [
            ("page", MatchKind::Header),
            ("Options", MatchKind::Header),
            ("Choice", MatchKind::Row),
            ("value", MatchKind::Row)
        ]
    );
    let nav = build_nav(&tree, " SEARCH ", &hits, None);
    assert_eq!(nav[0].count, 4);
    assert_eq!(nav[0].title_match, None);
}
