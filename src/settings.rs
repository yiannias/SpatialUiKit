//! Declarative settings/preferences tree, generic over an app-supplied
//! action type `A` and context type `Ctx` -- same shape as [`crate::menu`].
//!
//! Concept and layout notes: `docs/Sketches/Prefs Panel.md` (and the sketch
//! it transcribes). Key requirements from that sketch this module is built
//! around:
//!
//! - One tree of data drives **two** renderings: a left-hand navigation
//!   outline (labels only) and a right-hand pane that renders every
//!   section's fields in one continuous scroll, grouped under headers.
//!   Clicking a nav entry scrolls the content pane to that section rather
//!   than switching to an isolated sub-view -- see [`render_nav`] /
//!   [`render_content`].
//! - The three settings tiers (Application-Wide, User-Specific, Project) are
//!   just top-level [`SettingsNode::Section`] entries built by each app; this
//!   crate has no opinion on tier names or which fields belong where.
//! - Each leaf field reads its live value from `Ctx` and, on edit, produces
//!   an app-supplied action `A` -- the app owns the actual state mutation,
//!   mirroring how [`crate::menu::MenuNode::Item`] fires an action rather
//!   than mutating anything itself.
//!
//! What stays app-specific: native file/folder picker dialogs for path
//! fields, via [`SettingsHost::browse_path`] -- the same reasoning
//! `menu::MenuHost` and `ribbon::RibbonHost` use for icon lookup.
//!
//! Deferred (per the sketch's own "to be investigated later" note): a
//! dedicated presentation for long tabular lists (e.g. a variable-length set
//! of library search paths) as a popup/expandable list instead of inline
//! rows. Not modeled here yet -- build repeated `Path` fields under a
//! `Group` in the meantime.

/// Cumulative detail levels and temporary search reveals.
pub mod levels;
/// Page-order search hits and section counts for the settings tree.
pub mod search;
/// Two-column preferences window with topic navigation and a draft footer.
pub mod window;

/// Reads a field's current value out of the app's context each frame.
pub type ReadFn<Ctx, T> = Box<dyn Fn(&Ctx) -> T + Send + Sync>;

pub enum SettingsNode<A, Ctx> {
    /// Top-level tier or major subsection (e.g. "Application-Wide Settings",
    /// "Auto Save & Directories"). Appears as a branch in the left-hand nav
    /// tree and a header in the right-hand content pane.
    Section {
        id: &'static str,
        label: &'static str,
        children: Vec<SettingsNode<A, Ctx>>,
    },
    /// A lighter-weight header within a `Section` that doesn't get its own
    /// nav-tree entry (e.g. "Support Directories & Paths" nested under
    /// "Auto Save & Directories") -- content-pane grouping only.
    Group {
        label: &'static str,
        children: Vec<SettingsNode<A, Ctx>>,
    },
    Field(Field<A, Ctx>),
    /// Escape hatch for a control shape the declarative `Field` kinds don't
    /// cover -- a variable-length list with per-row remove + an "add" capture
    /// flow (e.g. the host app's pan/zoom trigger chip-lists). Renders as a raw
    /// closure over the same `ui`/`ctx`/`actions` every `Field` gets; owns no
    /// state itself (apps needing capture/edit state across frames should use
    /// `ui.memory_mut` the way `Field`-based rows never need to).
    Custom {
        label: &'static str,
        render: Box<dyn Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync>,
        /// TASK-489: draw at the same left edge as a `Field` label instead of
        /// at the panel's raw left margin. `custom()` leaves this false, so
        /// existing full-bleed rows are unchanged.
        indented: bool,
    },
}

/// Default comparison and reset action for one editable Settings field.
///
/// A field's default is app-specific, but every visual override should use
/// the same mark and reset control ([`changed_mark`]). Keeping the
/// comparison and action beside the field lets the shared renderer apply
/// that treatment to every control kind without teaching the kit what an
/// app's settings mean.
pub struct ChangedRow<A, Ctx> {
    is_changed: Box<dyn Fn(&Ctx) -> bool + Send + Sync>,
    reset: Box<dyn Fn(&Ctx) -> A + Send + Sync>,
    /// The default as the row shows it ("100%"), for the mark's hint.
    default_text: Option<Box<dyn Fn(&Ctx) -> String + Send + Sync>>,
}

impl<A, Ctx> SettingsNode<A, Ctx> {
    pub fn custom(
        label: &'static str,
        render: impl Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync + 'static,
    ) -> Self {
        SettingsNode::Custom {
            label,
            render: Box::new(render),
            indented: false,
        }
    }

    /// Like [`Self::custom`], but indented to the section's field-label column
    /// (TASK-489). Use for content subordinate to a heading -- an intro
    /// sentence or a cluster of widgets that isn't naturally one `Field` row.
    pub fn custom_indented(
        label: &'static str,
        render: impl Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync + 'static,
    ) -> Self {
        SettingsNode::Custom {
            label,
            render: Box::new(render),
            indented: true,
        }
    }
    pub fn section(
        id: &'static str,
        label: &'static str,
        children: Vec<SettingsNode<A, Ctx>>,
    ) -> Self {
        SettingsNode::Section {
            id,
            label,
            children,
        }
    }

    pub fn group(label: &'static str, children: Vec<SettingsNode<A, Ctx>>) -> Self {
        SettingsNode::Group { label, children }
    }

    /// Adds the app's default comparison and reset action to a field.
    ///
    /// This is a builder on the node returned by [`Field`] constructors so
    /// existing Settings trees remain source-compatible. The shared renderer
    /// draws the same changed mark ([`changed_mark`]) for every field type.
    /// Non-field nodes are returned unchanged.
    pub fn with_changed_row(
        self,
        is_changed: impl Fn(&Ctx) -> bool + Send + Sync + 'static,
        reset: impl Fn(&Ctx) -> A + Send + Sync + 'static,
    ) -> Self {
        self.changed_row(Box::new(is_changed), Box::new(reset), None)
    }

    /// [`Self::with_changed_row`], plus the default as the row would show it
    /// ("100%"), which the mark's hint names: "Changed from default (100%).
    /// Click to reset."
    pub fn with_changed_row_default(
        self,
        is_changed: impl Fn(&Ctx) -> bool + Send + Sync + 'static,
        reset: impl Fn(&Ctx) -> A + Send + Sync + 'static,
        default_text: impl Fn(&Ctx) -> String + Send + Sync + 'static,
    ) -> Self {
        self.changed_row(
            Box::new(is_changed),
            Box::new(reset),
            Some(Box::new(default_text)),
        )
    }

    fn changed_row(
        self,
        is_changed: Box<dyn Fn(&Ctx) -> bool + Send + Sync>,
        reset: Box<dyn Fn(&Ctx) -> A + Send + Sync>,
        default_text: Option<Box<dyn Fn(&Ctx) -> String + Send + Sync>>,
    ) -> Self {
        match self {
            Self::Field(mut field) => {
                field.changed_row = Some(ChangedRow {
                    is_changed,
                    reset,
                    default_text,
                });
                Self::Field(field)
            }
            other => other,
        }
    }
}

/// One editable control, e.g. "AutoSave Enabled" or "Template Location".
pub struct Field<A, Ctx> {
    /// Stable id, unique across the tree (used as the egui widget id salt).
    pub id: &'static str,
    pub label: &'static str,
    pub hover: Option<&'static str>,
    pub enabled: bool,
    pub disabled_hint: Option<&'static str>,
    /// Drawn as a sub-setting of the field above it (label indented) --
    /// e.g. Text Size under Interface Scale, whose value it refines.
    pub nested: bool,
    /// Overrides the label's colour (the host colour-codes rows this way);
    /// `None` keeps the panel's standard label colour.
    pub label_color: Option<egui::Color32>,
    pub control: FieldControl<A, Ctx>,
    /// Optional app-owned comparison with its factory default and reset
    /// action. `None` preserves the older, undecorated field behavior.
    pub changed_row: Option<ChangedRow<A, Ctx>>,
    /// Whether a `Text` control holds what is typed as a draft and sends it
    /// once, when the edit ends (see [`SettingsNode::commit_on_enter`]).
    /// `false` for every existing caller: each keystroke still applies.
    pub commit_text: bool,
}

/// The control kinds shown in the sketch: a toggle (AutoSave Enabled), a
/// free-text value (AutoSave Schedule, "30 min"), a dropdown (Notification
/// Method), and a path field with a browse ("...") button (AutoSave
/// Location, Template Location, Library Search Paths).
pub enum FieldControl<A, Ctx> {
    Toggle {
        value: ReadFn<Ctx, bool>,
        on_change: Box<dyn Fn(bool) -> A + Send + Sync>,
    },
    Text {
        value: ReadFn<Ctx, String>,
        on_change: Box<dyn Fn(String) -> A + Send + Sync>,
    },
    Dropdown {
        value: ReadFn<Ctx, &'static str>,
        options: &'static [&'static str],
        on_change: Box<dyn Fn(&'static str) -> A + Send + Sync>,
    },
    /// A text field plus a browse button. `on_change` handles the field
    /// being typed/pasted into directly; `on_browse` fires when the user
    /// clicks "..." and [`SettingsHost::browse_path`] returns a chosen path.
    Path {
        value: ReadFn<Ctx, String>,
        on_change: Box<dyn Fn(String) -> A + Send + Sync>,
        on_browse: Box<dyn Fn(String) -> A + Send + Sync>,
    },
    /// A single button with no editable value of its own -- for a field row
    /// that navigates elsewhere (e.g. "open the full keybindings panel")
    /// rather than reading/writing a setting.
    Action {
        button_label: &'static str,
        on_click: Box<dyn Fn(&Ctx) -> A + Send + Sync>,
    },
    /// A horizontal slider for a numeric range. Emits the action only when the
    /// value changes (`response.changed()`) to avoid setting the same value
    /// repeatedly during a no-op drag. For Interface Scale specifically: to avoid
    /// rescaling the UI under the cursor mid-drag, emits only on drag release or
    /// when changed by keyboard/click, not during the drag itself.
    Slider {
        value: ReadFn<Ctx, f32>,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        suffix: &'static str,
        on_change: Box<dyn Fn(f32) -> A + Send + Sync>,
    },
    /// A read-only value -- no widget, just text in the control column, for
    /// rows that report something (GPU adapter name, backend, ...) rather
    /// than edit it. Added so those rows can live in the same label/control
    /// grid as everything else instead of a hand-rolled `Custom` row that
    /// couldn't share the grid's column alignment.
    Static { value: ReadFn<Ctx, String> },
    /// App-drawn control for a row the kit has no kind for (a colour swatch,
    /// say). It draws in the control column of the shared grid, so the row
    /// gets the same label colour, column alignment, separator and help text
    /// as every other field -- unlike a `SettingsNode::Custom`, which is
    /// drawn outside the grid.
    Custom {
        render: Box<dyn Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync>,
    },
    /// Like `Dropdown`, but the option list is computed from `Ctx` each frame
    /// instead of being a fixed `&'static [&'static str]` -- for a picker
    /// whose choices come from runtime data (e.g. the GPU adapters actually
    /// present on this machine). `on_change` gets both the chosen label and
    /// `Ctx`, since recovering the underlying value from the label alone
    /// often needs looking the label back up in that same runtime data.
    DynamicDropdown {
        value: ReadFn<Ctx, String>,
        options: Box<dyn Fn(&Ctx) -> Vec<String> + Send + Sync>,
        on_change: Box<dyn Fn(&str, &Ctx) -> A + Send + Sync>,
    },
}

impl<A, Ctx> Field<A, Ctx> {
    fn base(id: &'static str, label: &'static str, control: FieldControl<A, Ctx>) -> Self {
        Field {
            id,
            label,
            hover: None,
            enabled: true,
            disabled_hint: None,
            nested: false,
            label_color: None,
            control,
            changed_row: None,
            commit_text: false,
        }
    }

    pub fn toggle(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> bool + Send + Sync + 'static,
        on_change: impl Fn(bool) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Toggle {
                value: Box::new(value),
                on_change: Box::new(on_change),
            },
        ))
    }

    pub fn text(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> String + Send + Sync + 'static,
        on_change: impl Fn(String) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Text {
                value: Box::new(value),
                on_change: Box::new(on_change),
            },
        ))
    }

    pub fn dropdown(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> &'static str + Send + Sync + 'static,
        options: &'static [&'static str],
        on_change: impl Fn(&'static str) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Dropdown {
                value: Box::new(value),
                options,
                on_change: Box::new(on_change),
            },
        ))
    }

    /// A field whose control is drawn by the app; see [`FieldControl::Custom`].
    pub fn custom(
        id: &'static str,
        label: &'static str,
        render: impl Fn(&mut egui::Ui, &Ctx, &mut Vec<A>) + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Custom {
                render: Box::new(render),
            },
        ))
    }

    pub fn action(
        id: &'static str,
        label: &'static str,
        button_label: &'static str,
        on_click: impl Fn(&Ctx) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Action {
                button_label,
                on_click: Box::new(on_click),
            },
        ))
    }

    pub fn path(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> String + Send + Sync + 'static,
        on_change: impl Fn(String) -> A + Send + Sync + 'static,
        on_browse: impl Fn(String) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Path {
                value: Box::new(value),
                on_change: Box::new(on_change),
                on_browse: Box::new(on_browse),
            },
        ))
    }

    pub fn slider(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> f32 + Send + Sync + 'static,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        suffix: &'static str,
        on_change: impl Fn(f32) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Slider {
                value: Box::new(value),
                range,
                step,
                suffix,
                on_change: Box::new(on_change),
            },
        ))
    }

    pub fn static_text(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> String + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::Static {
                value: Box::new(value),
            },
        ))
    }

    pub fn dynamic_dropdown(
        id: &'static str,
        label: &'static str,
        value: impl Fn(&Ctx) -> String + Send + Sync + 'static,
        options: impl Fn(&Ctx) -> Vec<String> + Send + Sync + 'static,
        on_change: impl Fn(&str, &Ctx) -> A + Send + Sync + 'static,
    ) -> SettingsNode<A, Ctx> {
        SettingsNode::Field(Self::base(
            id,
            label,
            FieldControl::DynamicDropdown {
                value: Box::new(value),
                options: Box::new(options),
                on_change: Box::new(on_change),
            },
        ))
    }
}

impl<A, Ctx> SettingsNode<A, Ctx> {
    pub fn hover(mut self, text: &'static str) -> Self {
        if let SettingsNode::Field(f) = &mut self {
            f.hover = Some(text);
        }
        self
    }

    /// Marks this field as a refinement of the field above it; see [`Field::nested`].
    pub fn nested(mut self) -> Self {
        if let SettingsNode::Field(f) = &mut self {
            f.nested = true;
        }
        self
    }

    /// Makes this `Text` row send its value once, when the edit is done,
    /// instead of on every keystroke: Enter, Tab, or a click away sends it
    /// (only if the text changed); Escape sends nothing and the old value
    /// shows again. A click selects the whole value, and Backspace, Delete
    /// and the arrow keys edit the draft. A value changed from elsewhere
    /// shows as soon as the box is not focused, and a draft is dropped (never
    /// sent late) when its window closes or its page changes. Non-text fields
    /// are returned unchanged, and a text row without this keeps applying
    /// each keystroke as before.
    pub fn commit_on_enter(mut self) -> Self {
        if let SettingsNode::Field(f) = &mut self {
            f.commit_text = true;
        }
        self
    }

    pub fn disabled(mut self, hint: &'static str) -> Self {
        if let SettingsNode::Field(f) = &mut self {
            f.enabled = false;
            f.disabled_hint = Some(hint);
        }
        self
    }

    /// Colours every field label under this node with `color_of(field id)`
    /// (`None` leaves a label at the standard colour).
    pub fn tint_labels(&mut self, color_of: &dyn Fn(&'static str) -> Option<egui::Color32>) {
        match self {
            SettingsNode::Field(f) => f.label_color = color_of(f.id),
            SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
                for c in children {
                    c.tint_labels(color_of);
                }
            }
            SettingsNode::Custom { .. } => {}
        }
    }
}

/// App-specific rendering hook a settings tree needs but this crate can't
/// provide generically: the native file/folder picker behind a `Path`
/// field's "..." button. Mirrors `menu::MenuHost` / `ribbon::RibbonHost`.
pub trait SettingsHost {
    /// Draw the "..." browse button next to a path field and, if clicked,
    /// run the app's native picker. Returns `Some(new_path)` the frame the
    /// user confirms a choice.
    fn browse_path(&self, ui: &mut egui::Ui, current: &str) -> Option<String>;

    /// Whether field names carry a right-click menu this frame (default: no).
    fn label_menu_enabled(&self, _ctx: &egui::Context) -> bool {
        false
    }

    /// Contents of the right-click menu on the field named `field_id`; only
    /// called while [`Self::label_menu_enabled`] is true.
    fn label_context_menu(&self, _ui: &mut egui::Ui, _field_id: &'static str) {}

    /// Whether on/off ([`FieldControl::Toggle`]) rows draw the compact
    /// Off | On switch ([`crate::off_on_switch`]) instead of a checkbox.
    /// Default: checkbox, as always (SDB TASK-418 opts in).
    fn toggles_as_switches(&self) -> bool {
        false
    }

    /// One value column for the whole page (default: off, each tier sizes its
    /// own). On, every tier's controls start at the same x, wide enough for the
    /// widest label actually drawn last frame as well as the measured one, so a
    /// label never pushes its own run's column out of line (SDB TASK-453).
    fn one_value_column(&self) -> bool {
        false
    }

    /// A fixed label-column width, in body-text heights, shared by every tier
    /// (default: `None`, each tier sizes the column to its widest label).
    /// With `Some`, the column does not change width when the reader moves
    /// between tiers, and a label wider than it wraps onto further lines.
    fn label_column_units(&self) -> Option<f32> {
        None
    }

    /// Search-hit marking for the row keyed `key` (a field id, or a custom
    /// row's label); `None` (the default) draws the row normally. Called only
    /// for rows actually drawn, so a host may treat `scroll_to` as "the row
    /// is on screen now" and clear its request.
    fn row_mark(&self, _ctx: &egui::Context, _key: &'static str) -> Option<RowMark> {
        None
    }

    /// The page is drawn as a tree like the list beside it (default: no).
    /// `one_value_column` and `label_column_units` are then not used, because
    /// the tree has one control column of its own.
    fn page_as_tree(&self) -> bool {
        false
    }
}

/// Compatibility re-exports. New code should use the shared search module.
pub use crate::search::{match_range, RowMark};

fn label_contains(label: &str, filter_lower: &str) -> bool {
    label.to_ascii_lowercase().contains(filter_lower)
}

/// Whether `node` or any of its descendants (by label) matches `filter_lower`
/// (already-lowercased) -- used by [`render_nav`] to decide whether a
/// `Section` row (or one of its ancestors) should still show while filtering.
fn node_matches<A, Ctx>(node: &SettingsNode<A, Ctx>, filter_lower: &str) -> bool {
    match node {
        SettingsNode::Section {
            label, children, ..
        }
        | SettingsNode::Group { label, children } => {
            label_contains(label, filter_lower)
                || children.iter().any(|c| node_matches(c, filter_lower))
        }
        SettingsNode::Field(f) => label_contains(f.label, filter_lower),
        SettingsNode::Custom { label, .. } => label_contains(label, filter_lower),
    }
}

/// Render the left-hand navigation outline for a settings tree: one row per
/// `Section` (nested sections indent), skipping `Group`/`Field` entries so
/// the nav stays a table of contents rather than mirroring every control.
/// Returns the `id` of the section the user clicked this frame, if any --
/// the caller feeds that into [`render_content`]'s `scroll_to` to jump the
/// content pane there.
///
/// `filter`: when non-empty, a `Section` row (and its subtree) only shows if
/// its own label or some descendant's label contains it (case-insensitive).
/// The content pane is deliberately *not* filtered the same way -- it stays
/// the sketch's single continuous document; search only narrows which nav
/// rows you can jump from, matching the sketch's own "search box narrows
/// the tree" framing rather than hiding content.
pub fn render_nav<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    filter: &str,
) -> Option<&'static str> {
    let filter_lower = filter.to_ascii_lowercase();
    render_nav_filtered(ui, tree, &filter_lower, 0, None)
}

/// [`render_nav`], with the changed mark's dot ([`paint_changed_dot`]) at the
/// end of each page row that holds a setting changed from its default
/// ([`section_has_changes`]), so changes are findable from anywhere.
pub fn render_nav_with_changes<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    filter: &str,
    ctx: &Ctx,
) -> Option<&'static str> {
    let filter_lower = filter.to_ascii_lowercase();
    render_nav_filtered(ui, tree, &filter_lower, 0, Some(ctx))
}

/// Whether `node`, or anything under it, is a field whose value differs from
/// its default (its [`SettingsNode::with_changed_row`] comparison says so).
/// For a page list that marks pages holding changes.
pub fn section_has_changes<A, Ctx>(node: &SettingsNode<A, Ctx>, ctx: &Ctx) -> bool {
    match node {
        SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
            children.iter().any(|c| section_has_changes(c, ctx))
        }
        SettingsNode::Field(f) => f
            .changed_row
            .as_ref()
            .is_some_and(|row| (row.is_changed)(ctx)),
        SettingsNode::Custom { .. } => false,
    }
}

fn render_nav_filtered<A, Ctx>(
    ui: &mut egui::Ui,
    tree: &[SettingsNode<A, Ctx>],
    filter_lower: &str,
    depth: usize,
    changes: Option<&Ctx>,
) -> Option<&'static str> {
    let mut clicked = None;
    for node in tree {
        if let SettingsNode::Section {
            id,
            label,
            children,
        } = node
        {
            if !filter_lower.is_empty() && !node_matches(node, filter_lower) {
                continue;
            }
            // TASK-123: the tree uses the same modest outline scale as the
            // page -- one step between a tier and its sections, with
            // indentation carrying the rest of the hierarchy.
            let size = row_unit(ui)
                * if depth == 0 {
                    OUTLINE_TIER_SIZE
                } else {
                    OUTLINE_ROW_SIZE
                };
            let mut text = egui::RichText::new(*label).size(size);
            if depth == 0 {
                text = text.strong();
            }
            let row = ui.selectable_label(false, text);
            if row.clicked() {
                clicked = Some(*id);
            }
            if changes.is_some_and(|ctx| section_has_changes(node, ctx)) {
                let x = ui.max_rect().right() - row_unit(ui) * 0.6;
                paint_changed_dot(ui, egui::pos2(x, row.rect.center().y));
            }
            ui.indent(*id, |ui| {
                if let Some(child_clicked) =
                    render_nav_filtered(ui, children, filter_lower, depth + 1, changes)
                {
                    clicked = Some(child_clicked);
                }
            });
        }
    }
    clicked
}

/// Fixed width of an actual control widget (dropdown/text field/slider) --
/// Chris, round 2 of the restyle: the *column* should take the content
/// pane's remaining width (see [`ColumnWidths::control`]), but a control
/// widget stretched to that width would look like a pile of full-bleed bars
/// rather than the ribbon pods' consistent control sizing language
/// (docs/design/2026-09-24_ribbon-pods-spec.md). So the column is wide but
/// each widget inside it stays this width, left-aligned in the space.
const CONTROL_WIDGET_WIDTH: f32 = 280.0;

/// The three widths [`render_field_row`] needs, computed once per tier by
/// [`measure_column_widths`] and threaded down through
/// [`render_section_body`]/[`render_content`] rather than recomputed (or
/// hardcoded) per row:
/// - `label`: the widest label in the tier, so every row's label column
///   lines up (see that function's doc comment on why this isn't done via
///   `Grid::min_col_width`).
/// - `control`: the *column's* width -- the content pane's remaining width
///   after the label column, minus a right margin -- which is what the
///   help text wraps to. Individual control widgets stay at
///   [`CONTROL_WIDGET_WIDTH`] regardless; only help text (and the
///   `Static`/read-only value) actually uses the full column.
/// - `help_cap`: a comfortable reading measure (~70 characters) that further
///   caps help text's wrap width -- a very wide content pane would otherwise
///   stretch a one-line hint into a hard-to-track full-bleed sentence.
#[derive(Clone, Copy)]
struct ColumnWidths {
    label: f32,
    control: f32,
    help_cap: f32,
}

/// One "row unit" derived from the current body text size rather than a bare
/// pixel constant, so every space/gap in the panel keeps its proportions as
/// Interface Scale or Text Size change (Text Size only touches font metrics,
/// not spacing -- see `theme::apply_text_scale` -- so anything that should
/// track it has to be computed from a text height, not hardcoded).
fn row_unit(ui: &egui::Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Body)
}

/// Outline scale and indent step (TASK-123): descriptions are the bottom
/// tier, each level steps up modestly, and the indent -- not the type size --
/// carries the hierarchy. Defined once here for the page body, the left tree
/// and every pop-out (which all render through this module).
const OUTLINE_HELP_SIZE: f32 = 0.85;
const OUTLINE_ROW_SIZE: f32 = 1.0;
const OUTLINE_GROUP_SIZE: f32 = 1.0;
const OUTLINE_SECTION_SIZE: f32 = 1.02;
const OUTLINE_TIER_SIZE: f32 = 1.02;
/// One outline level's indent, in row units.
const OUTLINE_INDENT_UNITS: f32 = 1.2;
/// Section-body rows sit three levels in (tier, section, group, row).
const SECTION_ROW_LABEL_INDENT: f32 = OUTLINE_INDENT_UNITS * 3.5;

/// A field explicitly marked `nested` refines another setting and gets one
/// further step beyond the normal section-row indent.
const NESTED_ROW_LABEL_INDENT: f32 = OUTLINE_INDENT_UNITS;

/// The shared section-row left edge: where every `Field` label and every
/// indented `Custom` row starts (TASK-489). Public so hosts drawing their own
/// composite rows can line up with the declarative ones.
pub fn section_row_label_indent(ui: &egui::Ui) -> f32 {
    row_unit(ui) * SECTION_ROW_LABEL_INDENT
}

fn field_label_indent(ui: &egui::Ui, field: &Field<impl Sized, impl Sized>) -> f32 {
    section_row_label_indent(ui)
        + row_unit(ui)
            * if field.nested {
                NESTED_ROW_LABEL_INDENT
            } else {
                0.0
            }
}

fn density_key() -> egui::Id {
    egui::Id::unique("spatial_ui_kit_settings_density")
}

/// Sets how tightly the settings content page packs its *vertical* gaps
/// (above and below headers, between rows, under a field's help text):
/// `1.0` is the shipped spacing, `0.78` removes about 22% of it. Font sizes
/// and column widths are never affected -- density is not zoom. Stored in
/// `ctx` memory like [`crate::motion::set_reduce_motion`]; an app that never
/// calls this gets exactly the old spacing, so other hosts are unchanged.
/// Clamped to `0.5..=1.5` so a bad value cannot collapse rows onto each other.
pub fn set_density(ctx: &egui::Context, density: f32) {
    ctx.data_mut(|d| d.insert_temp(density_key(), density.clamp(0.5, 1.5)));
}

fn density(ui: &egui::Ui) -> f32 {
    ui.ctx().data(|d| d.get_temp(density_key())).unwrap_or(1.0)
}

fn help_settle_key() -> egui::Id {
    egui::Id::unique("spatial_ui_kit_settings_help_settle")
}

/// Sets the gap, in points at 100% text, from a settings control's bottom
/// edge to the middle of its help text's first line on the tree settings
/// page. The default is 7.2; Spatial Drawing Board wants 12.0. Only the help
/// moves: the space kept under the help before the next row does not change,
/// so the row simply grows. Stored in `ctx` memory like [`set_density`]; an
/// app that never calls this gets the default, so other apps are unchanged.
/// Clamped to `0.0..=40.0`.
pub fn set_help_settle(ctx: &egui::Context, points: f32) {
    ctx.data_mut(|d| d.insert_temp(help_settle_key(), points.clamp(0.0, 40.0)));
}

/// The help settle in points at 100% text; [`set_help_settle`] sets it.
fn help_settle(ui: &egui::Ui) -> f32 {
    ui.ctx()
        .data(|d| d.get_temp(help_settle_key()))
        .unwrap_or(tree_page::HELP_SETTLE)
}

/// [`row_unit`] scaled by the density: the base of every vertical gap.
/// Font sizes keep using [`row_unit`] directly.
fn space_unit(ui: &egui::Ui) -> f32 {
    row_unit(ui) * density(ui)
}

/// The label's actual font size (as opposed to [`row_unit`], a *line
/// height*, always somewhat taller than the font itself) -- the base every
/// other text size in a row is stated as a fraction of, per Chris's round-2
/// note that help text should be "one step smaller than the labels."
fn label_font_size(ui: &egui::Ui) -> f32 {
    egui::TextStyle::Body.resolve(ui.style()).size
}

/// Help/hint text size: 0.85x the label's own font size (egui's built-in
/// `TextStyle::Small` is a fixed 10.0 regardless of body size, which
/// wouldn't track Text Size scaling the way every other size in this module
/// does).
fn help_font_size(ui: &egui::Ui) -> f32 {
    label_font_size(ui) * OUTLINE_HELP_SIZE
}

/// Secondary/help text color with enough contrast against the panel
/// background to stay readable (targets WCAG >= 4.5:1) -- egui's own
/// `weak_text_color()` is tuned for de-emphasis against arbitrary content
/// and skews too faint for a full sentence of help text. Splits dark/light
/// rather than reading `weak_text_color()`, matching the ribbon pods'
/// secondary-text value in dark mode (`#7F8088`) and a comparably-toned
/// mid-grey in light mode.
fn help_text_color(ui: &egui::Ui) -> egui::Color32 {
    if let Some(c) = crate::interface_tokens::theme_colors(ui) {
        c.text_muted
    } else {
        egui::Color32::from_rgb(0x5B, 0x5D, 0x66)
    }
}

/// A disabled row's hint should read as clearly dimmer than ordinary help
/// text, not just the same weak color reused -- otherwise a disabled field
/// and an enabled one with a hover hint look identically "quiet" and the eye
/// has nothing to tell them apart with.
fn disabled_hint_color(ui: &egui::Ui) -> egui::Color32 {
    if let Some(c) = crate::interface_tokens::theme_colors(ui) {
        c.text_disabled
    } else {
        egui::Color32::from_rgb(0xA8, 0xA9, 0xAE)
    }
}

/// Primary label color -- brighter than egui's default body text in a few
/// visuals presets, and stated explicitly here (rather than left to
/// `ui.visuals().text_color()`) so field labels are always the panel's
/// brightest, most legible text, per the readability pass this module went
/// through (labels were reading as dim grey against help text that was
/// nearly as bright).
fn label_color(ui: &egui::Ui) -> egui::Color32 {
    if let Some(c) = crate::interface_tokens::theme_colors(ui) {
        c.text_strong
    } else {
        egui::Color32::from_rgb(0x10, 0x10, 0x14)
    }
}

/// Between-row separator color: deliberately very low contrast against the
/// panel surface -- a guide the eye can use to track label -> control across
/// a row, not a divider meant to be noticed on its own (that's what the
/// tier rule and section/group headers are for). Dark is `#26272C` on the
/// ribbon pods' `#1E1E23`-ish surface; light is the equivalent few-percent
/// step off that theme's surface tone.
fn row_rule_color(ui: &egui::Ui) -> egui::Color32 {
    if let Some(c) = crate::interface_tokens::theme_colors(ui) {
        c.chip_pressed
    } else {
        egui::Color32::from_rgb(0xE3, 0xE4, 0xE8)
    }
}

/// Tier header: "Application Settings" / "User-Specific Settings" / "Project
/// Settings" -- the top level of the settings tree's three-level hierarchy
/// (tier / section / group). Large, bold, no box, generous space above, and
/// a thin full-width rule below it, so a tier reads as a hard break rather
/// than another box the same weight as everything under it.
fn tier_header(ui: &mut egui::Ui, label: &str, open: bool) -> (egui::Response, bool) {
    let unit = row_unit(ui);
    let gap = space_unit(ui);
    ui.add_space(gap * 1.6);
    let (resp, toggled) = collapsible_label(
        ui,
        egui::RichText::new(label)
            // TASK-149: the top level is the same size as a section heading
            // ("General"), bold -- orientation comes from the outline, not
            // from a big type jump. `section_header` states the same size.
            .size(unit * OUTLINE_TIER_SIZE)
            .strong()
            .color(label_color(ui)),
        open,
        0.0,
    );
    ui.add_space(gap * 0.5);
    let rule_rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rule_rect.x_range(),
        rule_rect.top(),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
    ui.add_space(gap * 0.7);
    (resp, toggled)
}

/// A heading with a leading chevron; clicking either folds or unfolds what is
/// under it. Returns the heading's response and whether it was clicked.
fn collapsible_label(
    ui: &mut egui::Ui,
    text: egui::RichText,
    open: bool,
    indent: f32,
) -> (egui::Response, bool) {
    let side = row_unit(ui) * 0.9;
    let color = ui.visuals().weak_text_color();
    let inner = ui.horizontal(|ui| {
        ui.add_space(indent);
        let (rect, chevron) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
        let c = rect.center();
        let s = side * 0.22;
        let pts = if open {
            [
                c + egui::vec2(-s, -s * 0.5),
                c + egui::vec2(0.0, s * 0.5),
                c + egui::vec2(s, -s * 0.5),
            ]
        } else {
            [
                c + egui::vec2(-s * 0.5, -s),
                c + egui::vec2(s * 0.5, 0.0),
                c + egui::vec2(-s * 0.5, s),
            ]
        };
        ui.painter().add(egui::Shape::line(
            pts.to_vec(),
            egui::Stroke::new(1.5, color),
        ));
        let label = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        if chevron.hovered() || label.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        (label.clone(), chevron.clicked() || label.clicked())
    });
    inner.inner
}

/// Section header: "Themes", "Visual Fidelity", "GPU & Rendering" -- medium
/// semibold, no box, one level down from a tier.
fn section_header(ui: &mut egui::Ui, label: &str, open: bool) -> (egui::Response, bool) {
    let unit = row_unit(ui);
    let gap = space_unit(ui);
    ui.add_space(gap * 1.0);
    let out = collapsible_label(
        ui,
        egui::RichText::new(label)
            .size(unit * OUTLINE_SECTION_SIZE)
            .strong()
            .color(label_color(ui)),
        open,
        unit * OUTLINE_INDENT_UNITS,
    );
    ui.add_space(gap * 0.45);
    out
}

type Collapsed = std::collections::HashSet<&'static str>;

fn collapsed_key() -> egui::Id {
    egui::Id::unique("spatial_ui_kit_settings_collapsed")
}

/// Unfolds every section on the path to `target`, so a jump to it is visible.
fn expand_path<A, Ctx>(
    nodes: &[SettingsNode<A, Ctx>],
    target: &str,
    collapsed: &mut Collapsed,
) -> bool {
    let mut found = false;
    for n in nodes {
        match n {
            SettingsNode::Section { id, children, .. } => {
                if *id == target || expand_path(children, target, collapsed) {
                    collapsed.remove(id);
                    found = true;
                }
            }
            SettingsNode::Group { children, .. } => {
                found |= expand_path(children, target, collapsed);
            }
            _ => {}
        }
    }
    found
}

/// Group header: "Selection Highlight", "Spacing" -- smaller semibold, in
/// the help-text color rather than the label color, so it reads as a quiet
/// subdivision of the section above it instead of competing with it.
fn group_header(ui: &mut egui::Ui, label: &str) {
    let unit = row_unit(ui);
    let gap = space_unit(ui);
    ui.add_space(gap * 0.6);
    ui.horizontal(|ui| {
        ui.add_space(unit * OUTLINE_INDENT_UNITS * 2.5);
        ui.label(
            egui::RichText::new(label)
                .size(unit * OUTLINE_GROUP_SIZE)
                .strong()
                .color(help_text_color(ui)),
        );
    });
    ui.add_space(gap * 0.3);
}

/// A comfortable reading measure, in points, approximating ~70 characters
/// of body text -- measured against a real mixed-case pangram fragment
/// rather than guessed from a per-character average, so it tracks the
/// actual font/Text Size rather than an assumed average glyph width.
/// Chris, round 2: help text should wrap to this even when the control
/// column itself is much wider (a very wide content pane would otherwise
/// stretch a one-line hint into a hard-to-track full-bleed sentence).
fn comfortable_reading_width(ui: &egui::Ui) -> f32 {
    // ~70 characters, mixed-case with a realistic mix of narrow/wide glyphs
    // -- close enough to a body sentence's actual character mix that
    // measuring it beats guessing a single "average character width".
    const SAMPLE_70_CHARS: &str =
        "Sphinx of black quartz, judge my vows: pack my boxes with five dozen";
    let font_id = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(SAMPLE_70_CHARS.to_string(), font_id, egui::Color32::WHITE)
        .size()
        .x
}

/// The widest a tier's `Field` labels get, in points, measured with the
/// current body font -- nested fields (whose label renders indented) count
/// their indent as part of their width. [`render_field_row`] pins the label
/// cell to exactly this width (`ui.set_width`, not a `Grid`-level
/// `min_col_width`) -- a `Grid`'s own column-width memory is keyed by its
/// id, and each run of consecutive `Field`s gets its own id (see
/// [`render_section_body`]) rather than sharing one id across the whole
/// tier, since reusing one `Grid` id for several `Grid::show` calls at
/// different rects in the same frame is exactly egui's own "ID clash"
/// antipattern (`Context::warn_on_id_clash`) and did in fact paint its red
/// "First use of Grid ID" debug overlay all over this panel before this
/// measurement approach replaced it. Per-cell fixed widths sidestep that
/// entirely: the `Grid` just measures whatever width each cell's content
/// claims, which is this value every time.
///
/// `control`, the column's width, is the content pane's remaining width
/// after the label column and inter-column spacing, minus a right margin of
/// one more such gap (so the column doesn't run flush to the scrollbar) --
/// Chris, round 2: "the control/help column should take the remaining width
/// of the content pane," not the previous fixed 240pt. Individual control
/// widgets stay narrow inside it (see [`CONTROL_WIDGET_WIDTH`]); only help
/// text and a `Static` read-only value actually use the full column, and
/// even help text further caps at [`comfortable_reading_width`].
fn label_cell_ids() -> (egui::Id, egui::Id) {
    (
        egui::Id::unique("spatial_ui_kit_settings_label_cell_seen"),
        egui::Id::unique("spatial_ui_kit_settings_label_cell_next"),
    )
}

/// Records one drawn label cell's width for [`SettingsHost::one_value_column`].
fn note_label_cell(ctx: &egui::Context, width: f32) {
    let (_, next) = label_cell_ids();
    ctx.data_mut(|d| {
        let widest = d.get_temp::<f32>(next).unwrap_or(0.0);
        d.insert_temp(next, widest.max(width));
    });
}

fn measure_column_widths<A, Ctx>(
    ui: &egui::Ui,
    host: &impl SettingsHost,
    tree: &[SettingsNode<A, Ctx>],
) -> ColumnWidths {
    fn walk<A, Ctx>(
        ui: &egui::Ui,
        font_id: &egui::FontId,
        tree: &[SettingsNode<A, Ctx>],
        max_w: &mut f32,
    ) {
        for node in tree {
            match node {
                SettingsNode::Section { children, .. } | SettingsNode::Group { children, .. } => {
                    walk(ui, font_id, children, max_w);
                }
                SettingsNode::Field(f) => {
                    let w = ui
                        .painter()
                        .layout_no_wrap(f.label.to_string(), font_id.clone(), egui::Color32::WHITE)
                        .size()
                        .x;
                    let w = w + field_label_indent(ui, f);
                    *max_w = max_w.max(w);
                }
                SettingsNode::Custom { .. } => {}
            }
        }
    }
    let font_id = egui::TextStyle::Body.resolve(ui.style());
    let mut max_w: f32 = 0.0;
    walk(ui, &font_id, tree, &mut max_w);
    if host.one_value_column() {
        let (seen, _) = label_cell_ids();
        let drawn: f32 = ui.ctx().data(|d| d.get_temp(seen)).unwrap_or(0.0);
        // `drawn` already includes the 4-pt allowance added below.
        max_w = max_w.max(drawn - 4.0);
    }
    let unit = row_unit(ui);
    let label = match host.label_column_units() {
        // Half the pane at most, so a narrow window keeps room for controls.
        Some(units) => (units * unit).min(ui.available_width() * 0.5),
        None => max_w + 4.0,
    };

    let col_spacing = unit * 1.3;
    let right_margin = col_spacing;
    let control =
        (ui.available_width() - label - col_spacing - right_margin).max(CONTROL_WIDGET_WIDTH);

    ColumnWidths {
        label,
        control,
        help_cap: comfortable_reading_width(ui),
    }
}

/// Render the single continuously-scrolling content pane: every `Section`
/// and `Group` as a heading followed by its fields, all in one column. When
/// `scroll_to` names a `Section` id, that heading's rect is scrolled into
/// view this frame (see the sketch's "spatial continuity" rationale in
/// `docs/Sketches/Prefs Panel.md` -- clicking the nav walks you to a
/// section, it doesn't isolate it).
///
/// Three heading weights: a tier (Application-Wide/User/Project) gets
/// [`tier_header`]; a nested `Section` (Themes, GPU & Rendering, ...) gets
/// [`section_header`]; a `Group` (Selection Highlight, Spacing, ...) gets
/// [`group_header`]. Every `Field` row anywhere under one tier -- across
/// every nested `Section` and `Group` -- lines up its label/control columns
/// with every other one in that tier, via [`measure_column_widths`] rather
/// than a shared `Grid` id (see that function's doc comment for why).
pub fn render_content<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl SettingsHost,
    tree: &[SettingsNode<A, Ctx>],
    scroll_to: Option<&'static str>,
    actions: &mut Vec<A>,
) {
    if host.page_as_tree() {
        tree_page::render(ui, ctx, host, tree, scroll_to, actions);
        return;
    }
    // Fold state lives in ctx memory (session-only), keyed by section id.
    let mut collapsed: Collapsed = ui
        .ctx()
        .memory(|m| m.data.get_temp(collapsed_key()))
        .unwrap_or_default();
    if let Some(target) = scroll_to {
        expand_path(tree, target, &mut collapsed);
    }
    for node in tree {
        match node {
            SettingsNode::Section {
                id,
                label,
                children,
            } => {
                let open = !collapsed.contains(id);
                let (resp, toggled) = tier_header(ui, label, open);
                if toggled && open {
                    collapsed.insert(id);
                } else if toggled {
                    collapsed.remove(id);
                }
                if scroll_to == Some(*id) {
                    ui.scroll_to_rect(resp.rect, Some(egui::Align::TOP));
                }
                if open {
                    let widths = if host.one_value_column() {
                        measure_column_widths(ui, host, tree)
                    } else {
                        measure_column_widths(ui, host, children)
                    };
                    render_section_body(
                        ui,
                        ctx,
                        host,
                        widths,
                        children,
                        scroll_to,
                        &mut collapsed,
                        actions,
                    );
                }
            }
            // Each app's tree root is a flat list of tier `Section`s, so
            // `Group`/`Field`/`Custom` shouldn't appear here in practice --
            // handled via the same body renderer for robustness.
            _ => {
                let single = std::slice::from_ref(node);
                let widths = measure_column_widths(ui, host, single);
                render_section_body(
                    ui,
                    ctx,
                    host,
                    widths,
                    single,
                    scroll_to,
                    &mut collapsed,
                    actions,
                );
            }
        }
    }
    ui.ctx()
        .memory_mut(|m| m.data.insert_temp(collapsed_key(), collapsed));
    if host.one_value_column() {
        // This frame's widest drawn label becomes next frame's floor.
        let (seen, next) = label_cell_ids();
        ui.ctx().data_mut(|d| {
            if let Some(widest) = d.remove_temp::<f32>(next) {
                d.insert_temp(seen, widest);
            }
        });
    }
}

/// Walks one tier's subtree, rendering nested `Section`/`Group` headings
/// inline and feeding every `Field` run into its own `egui::Grid` (a unique
/// id per run, per egui's own id-clash rule -- see [`measure_column_widths`]),
/// each cell pinned to `widths` so every run's columns line up regardless of
/// which run it's in.
#[allow(clippy::too_many_arguments)]
fn render_section_body<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl SettingsHost,
    widths: ColumnWidths,
    tree: &[SettingsNode<A, Ctx>],
    scroll_to: Option<&'static str>,
    collapsed: &mut Collapsed,
    actions: &mut Vec<A>,
) {
    let mut i = 0;
    while i < tree.len() {
        match &tree[i] {
            SettingsNode::Section {
                id,
                label,
                children,
            } => {
                let open = !collapsed.contains(id);
                let (resp, toggled) = section_header(ui, label, open);
                if toggled && open {
                    collapsed.insert(id);
                } else if toggled {
                    collapsed.remove(id);
                }
                if scroll_to == Some(*id) {
                    ui.scroll_to_rect(resp.rect, Some(egui::Align::TOP));
                }
                if open {
                    render_section_body(
                        ui, ctx, host, widths, children, scroll_to, collapsed, actions,
                    );
                }
                i += 1;
            }
            SettingsNode::Group { label, children } => {
                group_header(ui, label);
                render_section_body(
                    ui, ctx, host, widths, children, scroll_to, collapsed, actions,
                );
                i += 1;
            }
            SettingsNode::Custom {
                label,
                render,
                indented,
            } => {
                let mark = host.row_mark(ui.ctx(), label);
                let slot = mark.as_ref().map(|_| crate::search::reserve_row_band(ui));
                let rect = ui
                    .scope(|ui| {
                        crate::search::apply_row_dim(ui, mark.as_ref());
                        if *indented {
                            // A child Ui shifted right keeps multi-line widget
                            // clusters in one vertical column, at the exact
                            // left edge a Field label uses (TASK-489).
                            let mut child_rect = ui.available_rect_before_wrap();
                            child_rect.min.x += section_row_label_indent(ui);
                            // `scope_builder`, not a bare `new_child`: a bare
                            // child never advances the parent cursor, so the
                            // next row drew on top of this one.
                            ui.scope_builder(egui::UiBuilder::new().max_rect(child_rect), |ui| {
                                render(ui, ctx, actions);
                            });
                        } else {
                            render(ui, ctx, actions);
                        }
                    })
                    .response
                    .rect;
                if let (Some(mark), Some(slot)) = (&mark, slot) {
                    crate::search::paint_row_band(ui, slot, rect, mark);
                }
                i += 1;
            }
            SettingsNode::Field(_) => {
                let start = i;
                while i < tree.len() && matches!(tree[i], SettingsNode::Field(_)) {
                    i += 1;
                }
                let unit = row_unit(ui);
                // Unique id per run (the first field's own stable id) --
                // never a shared per-tier id; see `measure_column_widths`'s
                // doc comment for why that's an egui id-clash bug, not
                // harmless reuse. No `min_col_width` here either: each cell
                // claims its exact width itself (`render_field_row`), which
                // is what the `Grid` actually measures.
                let run_id = match &tree[start] {
                    SettingsNode::Field(f) => f.id,
                    _ => unreachable!(),
                };
                let mut row_rects: Vec<egui::Rect> = Vec::new();
                let grid = egui::Grid::new(run_id)
                    .num_columns(2)
                    .spacing([unit * 1.3, space_unit(ui) * 0.5])
                    .show(ui, |ui| {
                        for node in &tree[start..i] {
                            if let SettingsNode::Field(field) = node {
                                row_rects
                                    .push(render_field_row(ui, ctx, host, field, widths, actions));
                            }
                        }
                    });
                // Subdued between-row separators -- a guide for the eye to
                // track label -> control across a row, never above a run's
                // first row or below its last, never a background stripe (see
                // `row_rule_color`). Painted after the Grid from each row's
                // *measured* rect, midway through the gap between rows: the
                // earlier in-Grid version read the Grid's cursor after
                // `end_row()`, which isn't reliable for rows whose wrapped
                // help text changes height, so some rows got a rule and
                // others didn't (Chris, 2026-09-24 review).
                let left = grid.response.rect.left();
                let right = left + widths.label + unit * 1.3 + widths.control;
                for pair in row_rects.windows(2) {
                    let y = ((pair[0].bottom() + pair[1].top()) * 0.5).round() + 0.5;
                    ui.painter()
                        .hline(left..=right, y, egui::Stroke::new(1.0, row_rule_color(ui)));
                }
            }
        }
    }
}

/// The changed mark's colour: the theme highlight (the platform link colour
/// for the built-in Light look), darkened only when too faint to read, by the
/// same rule as an on icon button ([`crate::icon_button::on_color`]).
pub fn changed_mark_color(ui: &egui::Ui) -> egui::Color32 {
    let highlight = crate::interface_tokens::theme_colors(ui)
        .map_or(ui.visuals().hyperlink_color, |c| c.highlight);
    crate::icon_button::on_color(ui.visuals(), highlight)
}

/// The changed mark at rest: a small dot in [`changed_mark_color`] centred
/// on `center`. A host's own page list or row draws this one.
pub fn paint_changed_dot(ui: &egui::Ui, center: egui::Pos2) {
    ui.painter()
        .circle_filled(center, row_unit(ui) * 0.17, changed_mark_color(ui));
}

/// Where the changed mark sits for a label whose text starts at
/// `label_left_top`: just before it, centred on its first line.
pub fn changed_mark_center(ui: &egui::Ui, label_left_top: egui::Pos2) -> egui::Pos2 {
    let unit = row_unit(ui);
    egui::pos2(
        label_left_top.x - unit * CHANGED_MARK_OFFSET,
        label_left_top.y + unit * 0.5,
    )
}

/// How far before a label the changed mark's centre sits, in row units.
const CHANGED_MARK_OFFSET: f32 = 0.8;

/// The changed mark's hover hint, naming the default when known.
fn changed_mark_hint(default_text: Option<&str>) -> String {
    match default_text {
        Some(d) => format!("Changed from default ({d}). Click to reset."),
        None => "Changed from default. Click to reset.".to_owned(),
    }
}

/// The id the kit's Settings renderer gives a field's changed mark.
fn changed_mark_id(field_id: &'static str) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit_settings_changed_mark", field_id))
}

/// The id of a commit-on-enter text box: the field's own id within the
/// current ui scope, so it stays put across frames and layout changes, and
/// two rows or two windows never share a draft.
fn text_commit_id(ui: &egui::Ui, field_id: &'static str) -> egui::Id {
    ui.make_persistent_id(("spatial_ui_kit_settings_text_commit", field_id))
}

/// The one mark for a setting changed from its default (Chris 2026-12-06,
/// SDB design note 2026-12-06_settings-changed-mark, option A with reset
/// variant 2). At rest a small highlight-coloured dot at `center` (see
/// [`changed_mark_center`]); while the pointer is anywhere on `row`, or the
/// mark has keyboard focus, the dot turns into the reset arrow in the same
/// colour. Its hint reads "Changed from default (`default_text`). Click to
/// reset."; the returned response is `clicked()` when the user resets (a
/// click, or Enter or Space with focus). Call it after the row is drawn, so
/// `row` is known.
pub fn changed_mark(
    ui: &mut egui::Ui,
    id: egui::Id,
    center: egui::Pos2,
    row: egui::Rect,
    default_text: Option<&str>,
) -> egui::Response {
    changed_mark_with_arrow_at(ui, id, center, center, row, default_text)
}

/// [`changed_mark`] whose reset arrow is centred on `arrow_center`, not on the
/// dot's `center`: a mark at the edge of a control keeps its dot where it is
/// and moves only the arrow, so the arrow's right end stays inside (see
/// [`reset_arrow_reach`]).
pub fn changed_mark_with_arrow_at(
    ui: &mut egui::Ui,
    id: egui::Id,
    center: egui::Pos2,
    arrow_center: egui::Pos2,
    row: egui::Rect,
    default_text: Option<&str>,
) -> egui::Response {
    use crate::tooltips::ResponseTooltipExt;

    let side = row_unit(ui);
    let rect = egui::Rect::from_center_size(center, egui::vec2(side, side));
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Reset to default")
    });
    let armed = response.hovered() || response.has_focus() || ui.rect_contains_pointer(row);
    let color = changed_mark_color(ui);
    if armed {
        paint_reset_arrow(ui.painter(), arrow_center, side * 0.36, color);
    } else {
        paint_changed_dot(ui, center);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            3.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    response.hover_hint(changed_mark_hint(default_text))
}

/// How far the painted reset arrow reaches to the right of its centre, stroke
/// included, in points: what a host keeps clear to the right of the centre.
pub fn reset_arrow_reach(ui: &egui::Ui) -> f32 {
    let (arc, head) = reset_arrow_points(egui::Pos2::ZERO, row_unit(ui) * 0.36);
    let far = arc
        .iter()
        .chain(head.iter())
        .map(|p| p.x)
        .fold(0.0, f32::max);
    far + crate::glyphs::stroke::REGULAR / 2.0
}

/// The reset arrow: a three-quarter circle of `radius` round `center`, with
/// its head at the open end.
fn paint_reset_arrow(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    color: egui::Color32,
) {
    let (arc, head) = reset_arrow_points(center, radius);
    let stroke = egui::Stroke::new(crate::glyphs::stroke::REGULAR, color);
    painter.add(egui::Shape::line(arc, stroke));
    painter.add(egui::Shape::line(head, stroke));
}

/// The arrow's arc and its head, as points.
fn reset_arrow_points(center: egui::Pos2, radius: f32) -> (Vec<egui::Pos2>, Vec<egui::Pos2>) {
    let points: Vec<egui::Pos2> = (0..=18)
        .map(|i| {
            let angle =
                -std::f32::consts::FRAC_PI_2 - std::f32::consts::TAU * 0.78 * i as f32 / 18.0;
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    let end = *points.last().expect("reset arrow has an arc endpoint");
    let angle = -std::f32::consts::FRAC_PI_2 - std::f32::consts::TAU * 0.78;
    let tangent = egui::vec2(angle.sin(), -angle.cos());
    let normal = egui::vec2(-tangent.y, tangent.x);
    let tip = end + tangent * (radius * 0.35);
    let back = end - tangent * (radius * 0.25);
    let head = vec![
        back + normal * (radius * 0.5),
        tip,
        back - normal * (radius * 0.5),
    ];
    (points, head)
}

/// The widths one control draws at: the old page passes [`ControlSizes::old_page`],
/// the tree page its own scaled sizes.
#[derive(Clone, Copy)]
pub(crate) struct ControlSizes {
    pub width: f32,
    pub slider_track: f32,
    pub slider_box: f32,
    pub path_field: f32,
    /// The "..." button's size; `None` keeps the button's natural size.
    pub browse: Option<egui::Vec2>,
}

impl ControlSizes {
    /// The sizes the flow-layout page has always drawn controls at.
    pub(crate) fn old_page() -> Self {
        Self {
            width: CONTROL_WIDGET_WIDTH,
            slider_track: CONTROL_WIDGET_WIDTH - 70.0,
            slider_box: 56.0,
            path_field: CONTROL_WIDGET_WIDTH - 28.0,
            browse: None,
        }
    }
}

/// Draws one field's control (the widget itself, no label or help) into `ui`.
fn draw_control<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl SettingsHost,
    field: &Field<A, Ctx>,
    sizes: &ControlSizes,
    label_col: egui::Color32,
    actions: &mut Vec<A>,
) {
    match &field.control {
        FieldControl::Toggle { value, on_change } => {
            let mut val = value(ctx);
            let changed = if host.toggles_as_switches() {
                crate::off_on_switch::off_on_switch(ui, &mut val, field.label)
                    .changed()
            } else {
                ui.checkbox(&mut val, "").changed()
            };
            if changed {
                actions.push(on_change(val));
            }
        }
        FieldControl::Text { value, on_change } => {
            let current = value(ctx);
            if field.commit_text {
                let id = text_commit_id(ui, field.id);
                let (_, edit) = crate::value_field::draft_text(
                    ui,
                    id,
                    &current,
                    sizes.width,
                    None,
                    None,
                );
                if let crate::value_field::DraftEdit::Commit(text) = edit {
                    // Only text that differs from what the
                    // setting says now is worth an action.
                    if text != current {
                        actions.push(on_change(text));
                    }
                }
            } else {
                let mut val = current;
                if ui
                    .add(
                        crate::value_field::ValueField::singleline(&mut val)
                            .with(|e| e.desired_width(sizes.width)),
                    )
                    .changed()
                {
                    actions.push(on_change(val));
                }
            }
        }
        FieldControl::Dropdown {
            value,
            options,
            on_change,
        } => {
            let current = value(ctx);
            if let Some(opt) = crate::dropdown::Dropdown::new(field.id)
                .selected_text(current)
                .width(sizes.width)
                .show_items(
                    ui,
                    options.iter().copied(),
                    |o| o.to_string(),
                    |o| current == *o,
                )
            {
                actions.push(on_change(opt));
            }
        }
        FieldControl::DynamicDropdown {
            value,
            options,
            on_change,
        } => {
            let current = value(ctx);
            let opts = options(ctx);
            if let Some(opt) = crate::dropdown::Dropdown::new(field.id)
                .selected_text(current.clone())
                .width(sizes.width)
                .show_items(
                    ui,
                    opts.iter().cloned(),
                    |o| o.clone(),
                    |o| &current == o,
                )
            {
                actions.push(on_change(&opt, ctx));
            }
        }
        FieldControl::Static { value } => {
            // Unlike an editable control, a read-only value is
            // allowed to actually use the full (wide) column -- it's
            // exactly the kind of content [`ColumnWidths::control`]
            // exists for.
            ui.add(
                egui::Label::new(egui::RichText::new(value(ctx)).color(label_col))
                    .wrap(),
            );
        }
        FieldControl::Custom { render } => render(ui, ctx, actions),
        FieldControl::Path {
            value,
            on_change,
            on_browse,
        } => {
            ui.horizontal(|ui| {
                if sizes.browse.is_some() {
                    ui.spacing_mut().item_spacing.x = 6.0;
                }
                let mut val = value(ctx);
                if ui
                    .add(
                        crate::value_field::ValueField::singleline(&mut val)
                            .with(|e| e.desired_width(sizes.path_field)),
                    )
                    .changed()
                {
                    actions.push(on_change(val));
                }
                // `browse_path` opens a blocking native file dialog --
                // must only fire on an actual "..." button click, not
                // every frame this field renders (a bug this fixed:
                // the dialog previously reopened continuously the
                // instant the field was on screen, since there was no
                // button here gating the call at all).
                let browse = match sizes.browse {
                    Some(size) => ui.add_sized(size, egui::Button::new("...")),
                    None => ui.button("..."),
                };
                if browse.clicked() {
                    if let Some(picked) = host.browse_path(ui, &value(ctx)) {
                        actions.push(on_browse(picked));
                    }
                }
            });
        }
        FieldControl::Action {
            button_label,
            on_click,
        } => {
            if ui.button(*button_label).clicked() {
                actions.push(on_click(ctx));
            }
        }
        FieldControl::Slider {
            value,
            range,
            step,
            suffix,
            on_change,
        } => {
            // The kit's NumberSlider: egui's track with a typed
            // NumberField beside it, not egui's own value box
            // (DragValue), which committed and clamped on every
            // keystroke, so typing 120 into Interface Scale applied 1
            // (clamped to 75%), re-zoomed, and ended at 200%
            // (TASK-800). It holds a drag's value itself, so applying
            // Interface Scale only on Done does not rescale the UI
            // under the cursor. The suffix (e.g. "110%") draws past
            // the track, so the track is narrower than the full width.
            let mut val = value(ctx) as f64;
            let out = crate::number_slider::NumberSlider::new(
                &mut val,
                *range.start() as f64..=*range.end() as f64,
            )
            .step(*step as f64)
            .suffix(suffix)
            .slider_width(sizes.slider_track)
            .box_width(sizes.slider_box)
            .id(egui::Id::unique(("settings_slider_drag", field.id)))
            .box_id(egui::Id::unique(("settings_slider_value", field.id)))
            .show_edit(ui);
            if out.edit == crate::value_field::NumberEdit::Done {
                actions.push(on_change(val as f32));
            }
        }
    }
}

fn render_field_row<A: Clone, Ctx>(
    ui: &mut egui::Ui,
    ctx: &Ctx,
    host: &impl SettingsHost,
    field: &Field<A, Ctx>,
    widths: ColumnWidths,
    actions: &mut Vec<A>,
) -> egui::Rect {
    let mark = host.row_mark(ui.ctx(), field.id);
    let changed_row = field
        .changed_row
        .as_ref()
        .filter(|row| (row.is_changed)(ctx));
    let label_col = label_color(ui);
    let name_col = if mark.as_ref().is_some_and(|mark| mark.dim) {
        ui.visuals().weak_text_color()
    } else {
        field.label_color.unwrap_or(label_col)
    };
    let label_indent = field_label_indent(ui, field);
    let slot = mark.as_ref().map(|_| crate::search::reserve_row_band(ui));
    let mut name_rect = egui::Rect::NOTHING;
    let label_rect = ui
        .add_enabled_ui(field.enabled, |ui| {
            ui.scope(|ui| {
                // Exact width, not just a minimum -- this is what the `Grid`
                // actually measures for the column (see `measure_column_widths`).
                ui.set_width((widths.label - label_indent).max(0.0));
                let text: egui::WidgetText = match &mark {
                    Some(m) => crate::search::marked_job(
                        field.label,
                        &m.query,
                        m.current.then_some(0),
                        egui::FontId::proportional(egui::TextStyle::Body.resolve(ui.style()).size),
                        name_col,
                        ui.visuals().selection.bg_fill,
                    )
                    .into(),
                    None => egui::RichText::new(field.label).color(name_col).into(),
                };
                let menu = host.label_menu_enabled(ui.ctx());
                let name = |ui: &mut egui::Ui| -> egui::Rect {
                    if menu {
                        let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
                        r.context_menu(|ui| host.label_context_menu(ui, field.id));
                        r.rect
                    } else {
                        ui.label(text).rect
                    }
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(label_indent);
                    name_rect = name(ui);
                });
            });
        })
        .response
        .rect;
    if host.one_value_column() {
        note_label_cell(ui.ctx(), label_rect.width());
    }

    let control_rect = ui
        .add_enabled_ui(field.enabled, |ui| {
            ui.horizontal_top(|ui| {
                let content_width = widths.control;
                ui.vertical(|ui| {
                    crate::search::apply_row_dim(ui, mark.as_ref());
                    // The *column* takes the remaining content-pane width; each
                    // widget below stays at `CONTROL_WIDGET_WIDTH` regardless (see
                    // `ColumnWidths::control`'s doc comment) -- only help text and a
                    // `Static` value actually use the full column.
                    ui.set_width(content_width);
                    draw_control(
                        ui,
                        ctx,
                        host,
                        field,
                        &ControlSizes::old_page(),
                        label_col,
                        actions,
                    );

                    // Help/disabled-hint text wraps to the narrower of the column's
                    // own width and a comfortable reading measure -- the column can
                    // be much wider than one sentence wants to be (see
                    // `ColumnWidths::help_cap`'s doc comment).
                    let help_width = content_width.min(widths.help_cap);
                    if let Some(hint) = field.disabled_hint {
                        if !field.enabled {
                            ui.add_space(space_unit(ui) * 0.15);
                            ui.scope(|ui| {
                                ui.set_max_width(help_width);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(hint)
                                            .size(help_font_size(ui))
                                            .color(disabled_hint_color(ui)),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    } else if let Some(text) = field.hover {
                        ui.add_space(space_unit(ui) * 0.15);
                        ui.scope(|ui| {
                            ui.set_max_width(help_width);
                            let help_color = if mark.as_ref().is_some_and(|mark| mark.dim) {
                                ui.visuals().weak_text_color()
                            } else {
                                help_text_color(ui)
                            };
                            let help: egui::WidgetText = match &mark {
                                Some(m) => crate::search::marked_job(
                                    text,
                                    &m.query,
                                    (m.current && match_range(field.label, &m.query).is_none())
                                        .then_some(0),
                                    egui::FontId::proportional(help_font_size(ui)),
                                    help_color,
                                    ui.visuals().selection.bg_fill,
                                )
                                .into(),
                                None => egui::RichText::new(text)
                                    .size(help_font_size(ui))
                                    .color(help_color)
                                    .into(),
                            };
                            ui.add(egui::Label::new(help).wrap());
                        });
                    }
                });
            });
        })
        .response
        .rect;

    let row = label_rect.union(control_rect);
    if let Some(changed_row) = changed_row {
        let center = changed_mark_center(ui, name_rect.left_top());
        let default_text = changed_row.default_text.as_ref().map(|text| text(ctx));
        if field.enabled {
            let mark = changed_mark(
                ui,
                changed_mark_id(field.id),
                center,
                row,
                default_text.as_deref(),
            );
            if mark.clicked() {
                actions.push((changed_row.reset)(ctx));
            }
        } else {
            paint_changed_dot(ui, center);
        }
    }
    if let (Some(mark), Some(slot)) = (&mark, slot) {
        crate::search::paint_row_band(ui, slot, row, mark);
    }
    ui.end_row();
    row
}

#[cfg(test)]
mod changed_row_tests {
    use super::*;

    #[test]
    fn changed_row_hook_keeps_comparison_and_reset_app_owned() {
        let field = Field::<u8, bool>::toggle("enabled", "Enabled", |ctx| *ctx, |_| 1)
            .with_changed_row(|ctx| *ctx, |_| 7);
        let SettingsNode::Field(field) = field else {
            panic!("field builder changed the node kind");
        };
        let row = field.changed_row.expect("hook is attached to the field");
        assert!((row.is_changed)(&true));
        assert!(!(row.is_changed)(&false));
        assert_eq!((row.reset)(&true), 7);
    }
}

#[cfg(test)]
mod density_tests {
    use super::*;

    #[test]
    fn density_defaults_to_one_and_is_clamped() {
        let ctx = egui::Context::default();
        let read = || -> f32 { ctx.data(|d| d.get_temp(density_key())).unwrap_or(1.0) };
        assert_eq!(read(), 1.0);
        set_density(&ctx, 0.78);
        assert_eq!(read(), 0.78);
        set_density(&ctx, 0.0);
        assert_eq!(read(), 0.5);
        set_density(&ctx, 9.0);
        assert_eq!(read(), 1.5);
    }
}

#[cfg(test)]
mod label_column_tests {
    use super::*;

    struct Fixed(Option<f32>);
    impl SettingsHost for Fixed {
        fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
            None
        }
        fn label_column_units(&self) -> Option<f32> {
            self.0
        }
    }

    fn tier(label: &'static str) -> Vec<SettingsNode<(), ()>> {
        vec![SettingsNode::section(
            "a",
            "Alpha",
            vec![Field::static_text("f", label, |_: &()| String::new())],
        )]
    }

    fn label_width(host: &Fixed, label: &'static str) -> f32 {
        let ctx = egui::Context::default();
        let mut out = 0.0;
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| {
                out = measure_column_widths(ui, host, &tier(label)).label;
            },
        )
        .drop_without_applying_deltas();
        out
    }

    #[test]
    fn fixed_label_column_is_the_same_for_every_tier() {
        let host = Fixed(Some(16.0));
        let short = label_width(&host, "Name");
        let long = label_width(
            &host,
            "A very long setting label that would otherwise widen the column",
        );
        assert_eq!(short, long);
    }

    #[test]
    fn default_label_column_still_follows_the_widest_label() {
        let host = Fixed(None);
        assert!(label_width(&host, "A much longer label") > label_width(&host, "Hi"));
    }
}

#[cfg(test)]
mod collapse_tests {
    use super::*;

    struct Host;
    impl SettingsHost for Host {
        fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
            None
        }
    }

    fn tree() -> Vec<SettingsNode<(), ()>> {
        vec![SettingsNode::section(
            "a",
            "Alpha",
            vec![Field::static_text("f", "Field", |_: &()| String::new())],
        )]
    }

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> Collapsed {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| {
            let mut actions: Vec<()> = Vec::new();
            render_content(ui, &(), &Host, &tree(), None, &mut actions);
        })
        .drop_without_applying_deltas();
        ctx.memory(|m| m.data.get_temp::<Collapsed>(collapsed_key()))
            .unwrap_or_default()
    }

    /// Clicking a section heading folds it, clicking again unfolds it.
    #[test]
    fn clicking_a_heading_folds_and_unfolds_its_section() {
        let ctx = egui::Context::default();
        let at = egui::pos2(60.0, 30.0);
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, vec![]);
        frame(&ctx, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, vec![click(true)]);
        let folded = frame(&ctx, vec![click(false)]);
        assert!(
            folded.contains("a"),
            "heading click did not fold: {folded:?}"
        );
        frame(&ctx, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, vec![click(true)]);
        let open = frame(&ctx, vec![click(false)]);
        assert!(!open.contains("a"));
    }
}

#[cfg(test)]
mod row_indent_tests {
    use super::*;

    struct Host;
    impl SettingsHost for Host {
        fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
            None
        }
    }

    fn text_x(shape: &egui::Shape, target: &str) -> Option<f32> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == target => Some(text.pos.x),
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_x(shape, target)),
            _ => None,
        }
    }

    fn text_y(shape: &egui::Shape, target: &str) -> Option<f32> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == target => Some(text.pos.y),
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_y(shape, target)),
            _ => None,
        }
    }

    fn heading_to_row_gap(scale: f32) -> (f32, f32) {
        let ctx = egui::Context::default();
        let tree = vec![SettingsNode::section(
            "section",
            "Drawing Aids",
            vec![Field::toggle(
                "grid.visible",
                "Grid Visible",
                |_: &()| true,
                |_| (),
            )],
        )];
        let mut body_size = 0.0;
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 760.0),
                )),
                ..Default::default()
            },
            |ui| {
                {
                    let style = ui.style_mut();
                    for font in style.text_styles.values_mut() {
                        font.size *= scale;
                    }
                    style.spacing.item_spacing *= scale;
                    style.spacing.interact_size *= scale;
                }
                body_size = ui.text_style_height(&egui::TextStyle::Body);
                let mut actions = Vec::new();
                render_content(ui, &(), &Host, &tree, Some("section"), &mut actions);
            },
        ));
        let heading_x = output
            .shapes
            .iter()
            .find_map(|shape| text_x(&shape.shape, "Drawing Aids"))
            .expect("section heading is rendered");
        let row_x = output
            .shapes
            .iter()
            .find_map(|shape| text_x(&shape.shape, "Grid Visible"))
            .expect("setting row is rendered");
        (row_x - heading_x, body_size)
    }

    #[test]
    fn setting_rows_are_two_characters_right_of_section_headings_at_100_and_125_percent() {
        for scale in [1.0, 1.25] {
            let (gap, body_size) = heading_to_row_gap(scale);
            assert!(
                gap >= body_size,
                "at {scale:.0}% the row label should start at least two characters after the heading; gap={gap:.1}, body={body_size:.1}"
            );
        }
    }

    /// TASK-489: content that isn't a `Field` (an intro sentence, a cluster of
    /// widgets under its own sub-heading) can opt into the same section-row
    /// indent, so it sits under the heading instead of at the panel's left
    /// edge. `custom()` deliberately keeps the old full-bleed behaviour.
    #[test]
    fn indented_custom_rows_line_up_with_field_labels() {
        let ctx = egui::Context::default();
        let tree = vec![SettingsNode::section(
            "profiles",
            "Interaction Profiles",
            vec![
                Field::toggle("grid.visible", "Grid Visible", |_: &()| true, |_| ()),
                SettingsNode::custom_indented("intro", |ui, _: &(), _| {
                    ui.label("Choose a profile");
                }),
                SettingsNode::custom("note", |ui, _: &(), _| {
                    ui.label("Full bleed note");
                }),
            ],
        )];
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 760.0),
                )),
                ..Default::default()
            },
            |ui| {
                let mut actions = Vec::new();
                render_content(ui, &(), &Host, &tree, Some("profiles"), &mut actions);
            },
        ));
        let x = |target| {
            output
                .shapes
                .iter()
                .find_map(|shape| text_x(&shape.shape, target))
                .unwrap_or_else(|| panic!("{target} is rendered"))
        };
        let y = |target| {
            output
                .shapes
                .iter()
                .find_map(|shape| text_y(&shape.shape, target))
                .unwrap_or_else(|| panic!("{target} is rendered"))
        };
        assert!(
            y("Full bleed note") > y("Choose a profile") + 5.0,
            "the row after a custom_indented row must start below it"
        );
        let heading = x("Interaction Profiles");
        let field = x("Grid Visible");
        let indented = x("Choose a profile");
        let plain = x("Full bleed note");
        assert!(
            (indented - field).abs() <= 1.0,
            "indented custom {indented:.1} should line up with the field label {field:.1}"
        );
        assert!(
            indented > heading,
            "indented custom {indented:.1} should sit right of the heading {heading:.1}"
        );
        assert!(
            plain < indented,
            "plain custom rows stay full-bleed: {plain:.1} vs {indented:.1}"
        );
    }
}

#[cfg(test)]
mod heading_scale_tests {
    use super::*;

    struct Host;
    impl SettingsHost for Host {
        fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
            None
        }
    }

    fn text_height(shape: &egui::Shape, target: &str) -> Option<f32> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == target => Some(text.galley.size().y),
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_height(shape, target)),
            _ => None,
        }
    }

    /// TASK-149: the top-level heading ("Application Settings") is the same
    /// size as a section heading ("General"), and both stay bold. The old
    /// 1.3x tier size made the top level a headline far above its sections.
    #[test]
    fn top_level_heading_matches_section_heading_size_at_100_and_125_percent() {
        for scale in [1.0, 1.25] {
            let ctx = egui::Context::default();
            let tree = vec![SettingsNode::section(
                "application",
                "Application Settings",
                vec![SettingsNode::section(
                    "application.general",
                    "General",
                    vec![Field::toggle(
                        "settings.startup",
                        "Startup File",
                        |_: &()| true,
                        |_| (),
                    )],
                )],
            )];
            let output = crate::layout_output(ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    {
                        let style = ui.style_mut();
                        for font in style.text_styles.values_mut() {
                            font.size *= scale;
                        }
                        style.spacing.item_spacing *= scale;
                        style.spacing.interact_size *= scale;
                    }
                    let mut actions = Vec::new();
                    render_content(ui, &(), &Host, &tree, None, &mut actions);
                },
            ));
            let tier = output
                .shapes
                .iter()
                .find_map(|shape| text_height(&shape.shape, "Application Settings"))
                .expect("tier heading is rendered");
            let section = output
                .shapes
                .iter()
                .find_map(|shape| text_height(&shape.shape, "General"))
                .expect("section heading is rendered");
            assert!(
                (tier - section).abs() < 0.6,
                "at {scale:.0}% the top-level heading ({tier:.1}) must match the section heading ({section:.1})"
            );
        }
    }
}

#[cfg(test)]
mod outline_hierarchy_tests {
    use super::*;

    struct Host;
    impl SettingsHost for Host {
        fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
            None
        }
    }

    fn text(shape: &egui::Shape, target: &str) -> Option<(egui::Pos2, f32)> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == target => {
                Some((t.pos, t.galley.job.sections[0].format.font_id.size))
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| text(s, target)),
            _ => None,
        }
    }

    fn outline_tree() -> Vec<SettingsNode<(), ()>> {
        vec![SettingsNode::section(
            "application",
            "Application Settings",
            vec![SettingsNode::section(
                "application.general",
                "General",
                vec![SettingsNode::group(
                    "Spacing",
                    vec![
                        Field::toggle("settings.startup", "Startup File", |_: &()| true, |_| ())
                            .hover("A short hint."),
                    ],
                )],
            )],
        )]
    }

    /// TASK-123: indentation carries the outline at every level, and the type
    /// scale only steps up modestly -- descriptions at the bottom, then rows,
    /// groups, sections and the tier, with no reverse steps.
    #[test]
    fn outline_indents_each_level_and_steps_type_size_modestly() {
        let ctx = egui::Context::default();
        let tree = outline_tree();
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 900.0),
                )),
                ..Default::default()
            },
            |ui| {
                let mut actions = Vec::new();
                render_content(ui, &(), &Host, &tree, None, &mut actions);
            },
        ));
        let find = |want: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| text(&s.shape, want))
                .unwrap_or_else(|| panic!("{want:?} is rendered"))
        };
        let tier = find("Application Settings");
        let section = find("General");
        let group = find("Spacing");
        let row = find("Startup File");
        let help = find("A short hint.");

        assert!(
            tier.0.x < section.0.x && section.0.x < group.0.x && group.0.x < row.0.x,
            "each outline level must indent past the one above it: tier {:?}, section {:?}, group {:?}, row {:?}",
            tier.0.x,
            section.0.x,
            group.0.x,
            row.0.x
        );
        assert!(
            help.1 < row.1 && row.1 <= group.1 && group.1 < section.1 && section.1 <= tier.1,
            "type size steps up from help to the tier with no reverse step: help {:.1}, row {:.1}, group {:.1}, section {:.1}, tier {:.1}",
            help.1,
            row.1,
            group.1,
            section.1,
            tier.1
        );
        assert!(
            section.1 / row.1 <= 1.25,
            "the step from a row to a section heading must stay modest: {:.2}x",
            section.1 / row.1
        );
    }

    /// TASK-123: the left tree uses the same modest step -- a tier is only a
    /// little larger than its sections, and stays indented above them.
    #[test]
    fn tree_steps_type_size_modestly_and_indents_nested_sections() {
        let ctx = egui::Context::default();
        let tree = outline_tree();
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(500.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| {
                let _ = render_nav(ui, &tree, "");
            },
        ));
        let find = |want: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| text(&s.shape, want))
                .unwrap_or_else(|| panic!("{want:?} is rendered in the tree"))
        };
        let tier = find("Application Settings");
        let section = find("General");
        assert!(
            tier.0.x < section.0.x,
            "the tree must indent a section under its tier: {:?} vs {:?}",
            tier.0.x,
            section.0.x
        );
        assert!(
            tier.1 > section.1 && tier.1 / section.1 <= 1.15,
            "the tree's tier-to-section type step must be modest: {:.1} vs {:.1}",
            tier.1,
            section.1
        );
    }
}

#[cfg(test)]
mod slider_row_tests;

#[cfg(test)]
mod changed_mark_tests;

#[cfg(test)]
mod text_commit_tests;

mod tree_page;

#[cfg(test)]
mod tree_page_tests;
