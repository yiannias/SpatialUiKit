//! The kit's own guard scan (SDB TASK-488 step 2). SDB's every-window guards
//! scan only the apps, so a private copy inside a kit went unseen (a kit tree
//! still drew square corners after `tree_branches` existed). This test scans
//! the kit's own live code with the same rules.
//!
//! Each rule counts uses per file. A file with uses must be in that rule's
//! allow list with exactly that count: a new use fails, and a fix fails too
//! until the entry is lowered, so the lists only shrink. "stays" marks the
//! rule's owner or a use the rule allows; anything else names its step or
//! says "follow-up" (no move-order step yet).

use std::path::{Path, PathBuf};

type Allowed = (&'static str, usize, &'static str);

struct Rule {
    name: &'static str,
    use_instead: &'static str,
    needles: &'static [&'static str],
    allowed: &'static [Allowed],
}

const FOLLOW_UP_LAYER: &str =
    "follow-up: the part picks its own egui order; name a `layers::Layer` instead";
const FOLLOW_UP_HOVER: &str =
    "follow-up: hover text that skips the app-wide tooltip switch; use `tooltips`";

const RULES: &[Rule] = &[
    Rule {
        name: "dashed or dotted outline",
        use_instead: "`outline::paint_outline`",
        needles: &[concat!("dashed", "_line("), concat!("dotted", "_line(")],
        allowed: &[
            ("outline.rs", 2, "stays: the owner"),
            ("link_lists/key.rs", 1, "follow-up: the Link Lists key swatch"),
            ("link_lists/paint.rs", 3, "follow-up: the Link Lists row frame and link line; move to `outline` when that part is next touched"),
        ],
    },
    Rule {
        name: "layer",
        use_instead: "`layers::Layer`",
        needles: &[concat!("egui::Order", "::")],
        allowed: &[
            ("layers.rs", 4, "stays: the owner"),
            ("dock.rs", 1, FOLLOW_UP_LAYER),
            ("idle_input.rs", 1, FOLLOW_UP_LAYER),
            ("modal.rs", 1, FOLLOW_UP_LAYER),
            ("ribbon.rs", 1, FOLLOW_UP_LAYER),
            ("style_list.rs", 1, FOLLOW_UP_LAYER),
            ("window_chrome.rs", 2, FOLLOW_UP_LAYER),
        ],
    },
    Rule {
        name: "hover",
        use_instead: "`tooltips::ResponseTooltipExt`",
        needles: &[
            concat!(".on_hover", "_text("),
            concat!(".on_disabled", "_hover_text("),
            concat!(".on_hover", "_text_at_pointer("),
            concat!(".on_hover", "_ui("),
            concat!(".on_disabled", "_hover_ui("),
        ],
        allowed: &[
            ("tooltips.rs", 5, "stays: the owner (the plain fallback of hover_hint_with_diagram too)"),
            (
                "off_on_switch.rs",
                1,
                "stays: the position switch's own card names it; a switch that sets the                  help level must not hide behind the tooltip switch",
            ),
            ("command_status_panel.rs", 2, FOLLOW_UP_HOVER),
            ("dropdown.rs", 3, FOLLOW_UP_HOVER),
            ("menu.rs", 3, FOLLOW_UP_HOVER),
            ("mini_ribbon.rs", 1, FOLLOW_UP_HOVER),
            ("search.rs", 2, FOLLOW_UP_HOVER),
            ("sketch.rs", 3, FOLLOW_UP_HOVER),
            ("style_list.rs", 2, FOLLOW_UP_HOVER),
        ],
    },
    Rule {
        name: "dropdown",
        use_instead: "`dropdown::Dropdown`",
        needles: &[
            concat!("ComboBox", "::from_"),
            concat!("ComboBox", "::new("),
            concat!("popup_below", "_widget("),
        ],
        allowed: &[],
    },
    Rule {
        name: "checkbox",
        use_instead: "`off_on_switch::knob_switch` for a setting",
        needles: &[concat!(".check", "box("), concat!("Checkbox", "::new(")],
        allowed: &[
            (
                "command_status_panel.rs",
                1,
                "stays: a right-click menu row",
            ),
            ("menu.rs", 1, "stays: a menu row"),
            (
                "print_window/paper_sizes.rs",
                2,
                "stays: picking standard and custom paper sizes",
            ),
            (
                "settings.rs",
                1,
                "follow-up: Settings toggles for an app that has not turned on switches \
                 (SketchPad, LayerHerder; SDB TASK-418), until they take the kit look",
            ),
        ],
    },
    Rule {
        name: "on/off painter",
        use_instead: "`off_on_switch`",
        needles: &[
            concat!("fn", "paint_toggle"),
            concat!("fn", "toggle_switch"),
            concat!("fn", "position_switch("),
        ],
        allowed: &[("off_on_switch.rs", 1, "stays: the owner")],
    },
    Rule {
        name: "tree branch",
        use_instead: "`tree_branches`",
        needles: &[
            concat!("fn", "elbow_points("),
            concat!("fn", "paint_elbow("),
            concat!("FRAC_PI_2*kasf32", "/4.0"),
            concat!("fn", "paint_guides("),
        ],
        allowed: &[
            ("tree_branches.rs", 3, "stays: the owner"),
            (
                "navigation.rs",
                1,
                "step 14: `paint_guides` draws square corners; the one nav uses `tree_branches`",
            ),
        ],
    },
    Rule {
        name: "view switch",
        use_instead: "`style_list::view_mode_switch` (or `view_mode_switch_at`)",
        needles: &[
            concat!("fn", "two_position_toggle("),
            concat!("fn", "draw_folder_tabs("),
            concat!("fn", "view_mode_dropdown("),
            concat!("fn", "paint_view_mode_glyph("),
            concat!("fn", "paint_view_glyph("),
            concat!("\"List\",", "\"Thumbnails\""),
            concat!("\"Thumbnails", "\")"),
        ],
        allowed: &[
            ("style_list.rs", 1, "stays: the owner paints the view glyphs"),
        ],
    },
    Rule {
        name: "icon button",
        use_instead: "`icon_button::IconButton` (or `icon_button::paint_state` for a host that paints its own content)",
        // The on-state 1 px frame in 70% of the highlight: only a copy of
        // the icon button's look draws it.
        needles: &[
            concat!("gamma_multiply(0.7)),egui::", "StrokeKind::Inside"),
            concat!("gamma_multiply(0.7)),", "StrokeKind::Inside"),
        ],
        allowed: &[],
    },
    Rule {
        name: "value field",
        use_instead: "`value_field::ValueField` (a click or Tab into it selects the whole value, SDB TASK-800)",
        needles: &[
            concat!("TextEdit::", "singleline("),
            concat!("TextEdit::", "multiline("),
        ],
        allowed: &[("value_field.rs", 2, "stays: the owner")],
    },
    Rule {
        name: "number box",
        use_instead: "`value_field::NumberField` (commits once on Enter, Tab, or a click away, and scrubs with `.drag(..)`; egui's `DragValue` commits and clamps on every keystroke, SDB TASK-800 and TASK-846)",
        needles: &[concat!("DragValue", "::new(")],
        allowed: &[],
    },
    Rule {
        name: "slider",
        use_instead: "`number_slider::NumberSlider` (its number box is a `NumberField`; egui's own slider draws a `DragValue`)",
        needles: &[
            concat!("egui::Slider", "::new("),
            concat!("add(Slider", "::new("),
        ],
        allowed: &[
            ("slider.rs", 1, "stays: the owner"),
            (
                "command_status_panel.rs",
                1,
                "stays: a right-click menu row with no number box (`show_value(false)`)",
            ),
        ],
    },
    Rule {
        name: "changed mark",
        use_instead: "`settings::changed_mark` (a dot before the label that turns into the reset arrow; Chris 2026-12-06)",
        needles: &[
            concat!("paint_changed_row", "_frame("),
            concat!("changed_row_reset", "_button("),
        ],
        allowed: &[],
    },
    Rule {
        name: "search field",
        use_instead: "`search::render_field`",
        needles: &[
            concat!("hint_text(\"Search", ""),
            concat!("hint_text(format!(\"Search", ""),
            concat!("glyphs::", "magnifier("),
            concat!("fn", "paint_search_icon("),
        ],
        allowed: &[
            ("search.rs", 2, "stays: the owner paints the magnifier"),
        ],
    },
    Rule {
        name: "footer",
        use_instead: "the shared footer (`style_list` footer, SDB `footer_bar`)",
        needles: &[
            concat!("Ctrl+/-or", "Ctrl+wheel"),
            concat!("button(\"", "Apply\")"),
            concat!("button(\"", "Close\")"),
            concat!("Button::new(\"", "Apply\")"),
            concat!("Button::new(\"", "Close\")"),
        ],
        allowed: &[(
            "style_list.rs",
            1,
            "the shared footer's Close helper itself (`close_button`)",
        )],
    },
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src is readable").flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The source without `#[cfg(test)]` items and `//` comments, whitespace
/// removed so a call split over lines matches a one-line needle.
fn live_compact(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    let mut depth = 0_i32;
    let mut opened = false;
    for line in text.lines() {
        if !skipping && line.trim_start().starts_with("#[cfg(test)]") {
            skipping = true;
            depth = 0;
            opened = false;
            continue;
        }
        if skipping {
            for ch in line.chars() {
                match ch {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if (opened && depth <= 0) || (!opened && line.trim_end().ends_with(';')) {
                skipping = false;
            }
            continue;
        }
        let code = match line.find("//") {
            Some(at) if line[..at].matches('"').count() % 2 == 0 => &line[..at],
            _ => line,
        };
        out.extend(code.chars().filter(|ch| !ch.is_whitespace()));
    }
    out
}

/// (path under `src/`, compact live code) for every kit source file.
fn kit_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(
        files.len() > 10,
        "the scan found only {} files",
        files.len()
    );
    files.sort();
    files
        .into_iter()
        // A `tests.rs` is a `#[cfg(test)] mod tests;` file: test code only.
        .filter(|path| path.file_name().is_none_or(|name| name != "tests.rs"))
        .map(|path| {
            let name = path
                .strip_prefix(&src)
                .expect("under src/")
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            let text = std::fs::read_to_string(&path).expect("source is UTF-8");
            (name, live_compact(&text))
        })
        .collect()
}

#[test]
fn no_kit_part_builds_a_private_copy_of_another() {
    let files = kit_files();
    let mut problems = Vec::new();
    for rule in RULES {
        let found: Vec<(&str, usize)> = files
            .iter()
            .map(|(name, code)| {
                let uses = rule.needles.iter().map(|n| code.matches(n).count()).sum();
                (name.as_str(), uses)
            })
            .filter(|(_, uses)| *uses > 0)
            .collect();
        for (name, uses) in &found {
            let kept = rule
                .allowed
                .iter()
                .find(|(file, _, _)| file == name)
                .map_or(0, |(_, count, _)| *count);
            if *uses > kept {
                problems.push(format!(
                    "{}: {name} has {uses}, {kept} allowed (new breach; use {})",
                    rule.name, rule.use_instead
                ));
            }
        }
        for (file, count, why) in rule.allowed {
            let uses = found
                .iter()
                .find(|(name, _)| name == file)
                .map_or(0, |(_, uses)| *uses);
            if uses < *count {
                problems.push(format!(
                    "{}: {file} now has {uses}, allow list says {count} ({why}); lower the entry",
                    rule.name
                ));
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
