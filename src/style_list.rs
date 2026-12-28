//! One list behaviour for every manager: the style list with in-place rename,
//! the right-click menu, the List / Thumbnails icon switch, and the shared
//! Cancel / Reset / Apply / OK footer.
//!
//! Every app's style, pattern or category manager shows the same left-hand
//! list, and the user expects the same gestures in all of them (walkthrough
//! item 21): double-click, F2 or the right-click menu renames the row where it
//! stands; a New or Duplicate opens the editor on the new row; the two small
//! icons in the list header switch between rows and thumbnails. This module is
//! that behaviour, once. A host supplies row data ([`ListRow`]), a name
//! validation callback and which menu items are allowed, and acts on the
//! [`ListEvent`]s it gets back. Nothing here knows what a style is.
//!
//! The rows are painted by [`crate::sketch::style_list`] except while a rename
//! is open, when the active view is painted here and the renamed row's text is
//! swapped for a field.
//!
//! Escape and F2 ownership work through `egui` memory, like
//! [`crate::dropdown::dropdown_owns_escape`]: [`rename_editor_owns_escape`] tells a
//! global Escape handler that runs before the panels paint to leave the key to
//! the open editor, and F2 belongs to the one list the user is working in.

use crate::sketch::{colors, ButtonKind, SketchFrame};
use crate::sketch::{
    palette, style_list_thumbnail_cell, style_list_thumbnail_layout, truncate_middle,
    StyleListMode, StyleListResponse, StyleListRow, ThumbnailPaint,
};
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

// ---------------------------------------------------------------------------
// The List / Thumbnails icon switch
// ---------------------------------------------------------------------------

/// The switch's rect in `area` at `scale`: [`crate::choice_toggle::icon_choice_toggle_size`]
/// for two segments (56 x 24 at scale 1), packed against `area`'s top right.
fn view_mode_switch_rect(area: Rect, scale: f32) -> Rect {
    let size = crate::choice_toggle::icon_choice_toggle_size(2, scale);
    Rect::from_min_size(Pos2::new(area.right() - size.x, area.top()), size)
}

/// The two segment rects of [`view_mode_switch`] (list, thumbnails) in
/// `area`: the switch is packed against `area`'s top right.
pub fn view_mode_switch_rects(sk: &SketchFrame, area: Rect) -> [Rect; 2] {
    let segments =
        crate::choice_toggle::icon_choice_segments(view_mode_switch_rect(area, sk.len(1.0)), 2);
    [segments[0], segments[1]]
}

/// Where the switch sits in a list `frame`: 4 sketch points below the frame's
/// top edge and 7 short of its right edge, inside the header band the frame
/// leaves empty for it.
pub fn view_mode_switch_area(sk: &SketchFrame, frame: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(frame.right() - sk.len(157.0), frame.top() + sk.len(4.0)),
        Pos2::new(frame.right() - sk.len(7.0), frame.top() + sk.len(24.0)),
    )
}

/// A view a list can show: the glyphs and hover hints of the view switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewChoice {
    /// One name per row.
    List,
    /// Thumbnail previews.
    Thumbnails,
    /// A table: a name and its values on each row.
    Details,
}

impl ViewChoice {
    /// The hover hint (and accessibility label).
    pub fn hint(self) -> &'static str {
        match self {
            ViewChoice::List => "List",
            ViewChoice::Thumbnails => "Thumbnails",
            ViewChoice::Details => "Details",
        }
    }
}

impl From<StyleListMode> for ViewChoice {
    fn from(mode: StyleListMode) -> Self {
        match mode {
            StyleListMode::List => ViewChoice::List,
            StyleListMode::Thumbnails => ViewChoice::Thumbnails,
        }
    }
}

/// Paints a view's glyph in `rect`, in a 100-unit box: List three rules,
/// Thumbnails 2x2 squares, Details two columns of short rules (Chris
/// 2026-12-05, icon A). Stroke weight ~7% of the icon side, never under a
/// pixel.
pub fn paint_view_glyph(painter: &egui::Painter, rect: Rect, view: ViewChoice, color: Color32) {
    let size = rect.width().min(rect.height());
    let stroke = Stroke::new((size * 0.072).max(1.0), color);
    let at = |x: f32, y: f32| rect.center() + Vec2::new(x - 50.0, y - 50.0) * (size / 100.0);
    match view {
        ViewChoice::List => {
            for y in [30.0, 50.0, 70.0] {
                painter.line_segment([at(22.0, y), at(78.0, y)], stroke);
            }
        }
        ViewChoice::Thumbnails => {
            for (x, y) in [(22.0, 22.0), (54.0, 22.0), (22.0, 54.0), (54.0, 54.0)] {
                painter.rect_stroke(
                    Rect::from_min_max(at(x, y), at(x + 24.0, y + 24.0)),
                    CornerRadius::ZERO,
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        ViewChoice::Details => {
            for y in [30.0, 50.0, 70.0] {
                painter.line_segment([at(18.0, y), at(46.0, y)], stroke);
                painter.line_segment([at(56.0, y), at(82.0, y)], stroke);
            }
        }
    }
}

/// The one view switch with any set of views (the Library Manager's List,
/// Thumbnails and Details), drawn in `rect`: the kit
/// [`crate::choice_toggle::icon_choice_toggle`] with [`paint_view_glyph`] and
/// each view's hint. Size `rect` with
/// [`crate::choice_toggle::icon_choice_toggle_size`] (82 x 24 for three; a
/// taller rect, such as 82 x 28, is fine). Returns whether the view changed.
pub fn view_choice_switch_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    current: &mut ViewChoice,
    views: &[ViewChoice],
) -> bool {
    let painters: Vec<_> = views
        .iter()
        .map(|&view| move |p: &egui::Painter, r: Rect, c: Color32| paint_view_glyph(p, r, view, c))
        .collect();
    let options: Vec<crate::choice_toggle::IconChoice<'_, ViewChoice>> = views
        .iter()
        .zip(&painters)
        .map(|(&view, paint)| crate::choice_toggle::IconChoice {
            value: view,
            hint: view.hint(),
            icon: paint,
        })
        .collect();
    crate::choice_toggle::icon_choice_toggle(ui, rect, id, current, &options).changed()
}

/// The one List / Thumbnails switch (SDB TASK-488 step 6, Chris 2026-12-05
/// option A): the kit [`crate::choice_toggle::icon_choice_toggle`] with the
/// list and thumbnails glyphs and the hover hints "List" and "Thumbnails",
/// 56 x 24 sketch points in the top right of `area`. Returns whether the mode
/// changed this frame.
pub fn view_mode_switch(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    area: Rect,
    mode: &mut StyleListMode,
) -> bool {
    let rect = view_mode_switch_rect(area, sk.len(1.0));
    let id = ui.scope_id().with("style_list_view_mode");
    view_mode_switch_at(ui, rect, id, mode)
}

/// [`view_mode_switch`] in a given `rect` (size it with
/// [`crate::choice_toggle::icon_choice_toggle_size`] for 2 segments), for a
/// host that is not a sketch-frame list, such as a file window's toolbar.
pub fn view_mode_switch_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    mode: &mut StyleListMode,
) -> bool {
    let mut view = ViewChoice::from(*mode);
    let changed = view_choice_switch_at(
        ui,
        rect,
        id,
        &mut view,
        &[ViewChoice::List, ViewChoice::Thumbnails],
    );
    *mode = match view {
        ViewChoice::Thumbnails => StyleListMode::Thumbnails,
        _ => StyleListMode::List,
    };
    changed
}

/// The List / Thumbnails switch as one control in a row of controls: as tall
/// as a row control ([`crate::spacing::row_control_height`]) at its own shape
/// (width over height as the 2 segment icon toggle). Allocates its own place
/// in the current layout. Returns whether the mode changed.
pub fn view_mode_switch_in_row(ui: &mut egui::Ui, id: egui::Id, mode: &mut StyleListMode) -> bool {
    let font = crate::spacing::row_text_font(ui);
    let height = crate::spacing::row_control_height(ui, &font);
    let natural = crate::choice_toggle::icon_choice_toggle_size(2, 1.0);
    let size = natural * (height / natural.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    view_mode_switch_at(ui, rect, id, mode)
}

// ---------------------------------------------------------------------------
// The three-stop switch (List, Thumbnails, Thumbnails with Names)
// ---------------------------------------------------------------------------

/// The three-stop switch's height in points, so it fits a card's title row.
pub const THREE_STOP_SWITCH_HEIGHT: f32 = 20.0;

/// The stops of [`view_three_stop_switch_at`], in the order the picture shows
/// them. A separate type from [`StyleListMode`] and [`ViewChoice`], so the
/// existing switches and their callers do not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThreeStop {
    /// One name per row.
    #[default]
    List,
    /// Thumbnail previews.
    Thumbnails,
    /// Thumbnail previews, each with its name under it.
    ThumbnailsWithNames,
}

impl ThreeStop {
    /// The hover hint (and accessibility label).
    pub fn hint(self) -> &'static str {
        match self {
            ThreeStop::List => "List",
            ThreeStop::Thumbnails => "Thumbnails",
            ThreeStop::ThumbnailsWithNames => "Thumbnails with Names",
        }
    }
}

/// The size of the three-stop switch at `scale`: 82 points wide (three
/// 26-point segments in a 2-point pad) and [`THREE_STOP_SWITCH_HEIGHT`] high.
pub fn three_stop_switch_size(scale: f32) -> Vec2 {
    Vec2::new(
        crate::choice_toggle::icon_choice_toggle_size(3, scale).x,
        THREE_STOP_SWITCH_HEIGHT * scale,
    )
}

/// Paints the "Thumbnails with Names" glyph in `rect`, in the same 100-unit
/// box as [`paint_view_glyph`]: two small sheets side by side, each with a
/// short line under it.
pub fn paint_names_glyph(painter: &egui::Painter, rect: Rect, color: Color32) {
    let size = rect.width().min(rect.height());
    let stroke = Stroke::new((size * 0.072).max(1.0), color);
    let at = |x: f32, y: f32| rect.center() + Vec2::new(x - 50.0, y - 50.0) * (size / 100.0);
    for x in [12.0, 54.0] {
        painter.rect_stroke(
            Rect::from_min_max(at(x, 20.0), at(x + 34.0, 62.0)),
            CornerRadius::ZERO,
            stroke,
            StrokeKind::Middle,
        );
        painter.line_segment([at(x, 76.0), at(x + 24.0, 76.0)], stroke);
    }
}

/// The three-stop switch drawn in `rect` (size it with
/// [`three_stop_switch_size`]): the kit icon choice toggle with the List and
/// Thumbnails glyphs of [`paint_view_glyph`], the names glyph of
/// [`paint_names_glyph`], and the hover hints of [`ThreeStop::hint`]. Returns
/// whether the stop changed.
pub fn view_three_stop_switch_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    mode: &mut ThreeStop,
) -> bool {
    let paint_list = |p: &egui::Painter, r: Rect, c: Color32| {
        paint_view_glyph(p, r, ViewChoice::List, c)
    };
    let paint_thumbs = |p: &egui::Painter, r: Rect, c: Color32| {
        paint_view_glyph(p, r, ViewChoice::Thumbnails, c)
    };
    let paint_names = |p: &egui::Painter, r: Rect, c: Color32| paint_names_glyph(p, r, c);
    let stops = [
        ThreeStop::List,
        ThreeStop::Thumbnails,
        ThreeStop::ThumbnailsWithNames,
    ];
    let painters: [&dyn Fn(&egui::Painter, Rect, Color32); 3] =
        [&paint_list, &paint_thumbs, &paint_names];
    let options: Vec<crate::choice_toggle::IconChoice<'_, ThreeStop>> = stops
        .iter()
        .zip(painters)
        .map(|(&stop, paint)| crate::choice_toggle::IconChoice {
            value: stop,
            hint: stop.hint(),
            icon: paint,
        })
        .collect();
    crate::choice_toggle::icon_choice_toggle(ui, rect, id, mode, &options).changed()
}

// ---------------------------------------------------------------------------
// Row data and events
// ---------------------------------------------------------------------------

/// What a row stands for, which decides what the rename gestures do on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A named entry that can be renamed in place.
    Style,
    /// A named entry whose name cannot be changed here (a saved pattern other
    /// things refer to). Rename gestures report [`ListEvent::RenameDenied`]
    /// instead of opening an editor; Duplicate and Delete still apply.
    Locked,
    /// A row that names an absence or an action (`none`, `...new`): no editor,
    /// no context menu.
    Placeholder,
}

/// One entry in a [`StyleList`].
pub struct ListRow<'a> {
    /// The entry's name; identifies it for rename, Duplicate and Delete.
    pub name: &'a str,
    /// Text shown after the name, e.g. `*` for unapplied edits. Never part of
    /// the name an event carries.
    pub marker: Option<&'a str>,
    /// Paints this row's thumbnail in [`StyleListMode::Thumbnails`] (`None`
    /// leaves the empty outlined square) and, with
    /// [`StyleList::wide_samples`], its sample in List mode.
    pub thumbnail: Option<ThumbnailPaint<'a>>,
    /// Draw the name in italics (a built-in the user cannot change).
    pub italic: bool,
    /// What the row stands for.
    pub kind: RowKind,
    /// The entry has unapplied changes: the shared changed dot after its name,
    /// with [`UNSAVED_HINT`] on the dot. Off by default, so a row that does
    /// not ask looks exactly as it did before.
    pub unsaved: bool,
}

impl<'a> ListRow<'a> {
    /// A renamable row with no thumbnail.
    pub fn style(name: &'a str) -> Self {
        Self {
            name,
            marker: None,
            thumbnail: None,
            italic: false,
            kind: RowKind::Style,
            unsaved: false,
        }
    }

    /// A row that only reports clicks (`none`, `...new`).
    pub fn placeholder(name: &'a str) -> Self {
        Self {
            kind: RowKind::Placeholder,
            ..Self::style(name)
        }
    }

    /// A named row whose name cannot be edited.
    pub fn locked(mut self) -> Self {
        self.kind = RowKind::Locked;
        self
    }

    /// Thumbnail painted by `paint` in Thumbnails mode.
    pub fn with_thumbnail(mut self, paint: impl Fn(&egui::Ui, Rect) + 'a) -> Self {
        self.thumbnail = Some(Box::new(paint));
        self
    }

    /// Text after the name (e.g. `*` for unsaved edits).
    pub fn marker(mut self, marker: &'a str) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Name in italics.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// The entry has unapplied changes: a dot after its name, with
    /// [`UNSAVED_HINT`] on the dot. The host says which entries are unsaved;
    /// the dot, its colour and its hint are the shared list's.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }
}

/// The hover hint on an unsaved row's dot.
pub const UNSAVED_HINT: &str = "Changed, not applied yet";

/// How far past a name's end a row's unsaved dot sits: its centre, in points
/// at scale 1.
pub(crate) const DOT_GAP: f32 = 5.0;
/// The room a name leaves for its unsaved dot: the centre offset plus half
/// the dot's hover slot, in points at scale 1.
pub(crate) const DOT_ROOM: f32 = 12.0;
/// The side of an unsaved dot's hover slot, in points at scale 1.
pub(crate) const DOT_SLOT: f32 = 14.0;

/// Paints a row's unsaved dot at `center` and gives the slot around it the
/// [`UNSAVED_HINT`] hover hint. The dot itself is the kit's changed mark
/// ([`crate::settings::paint_changed_dot`]): the same green dot, radius and
/// colour included, that SDB already paints for a changed field, so this one
/// matches it by construction rather than by copying its numbers. `slot` is
/// the hover slot's side; whichever row painter calls this owns the scale.
/// Returns the slot's response, so the caller can keep the row's own hint
/// (a cut-off name) from showing while the pointer is on the dot.
pub(crate) fn paint_unsaved_dot(
    ui: &mut egui::Ui,
    index: usize,
    center: Pos2,
    slot: f32,
) -> egui::Response {
    use crate::tooltips::ResponseTooltipExt as _;
    let rect = Rect::from_center_size(center, Vec2::splat(slot));
    let response = ui.interact(
        rect,
        ui.scope_id().with(("style_list_unsaved_dot", index)),
        Sense::hover(),
    );
    crate::settings::paint_changed_dot(ui, center);
    response.hover_hint(UNSAVED_HINT)
}

/// What the user did in a [`StyleList`] this frame, in the order the host
/// should apply it (a rename lands before the click that ended it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListEvent {
    /// A row was clicked (index into the rows given).
    Select(usize),
    /// A rename passed validation: `(old, new)`. The host performs it.
    RenameRequested(String, String),
    /// An earlier `RenameRequested` did not take effect (the old row is still
    /// listed, the new one never appeared). The editor reopens with a message;
    /// a host that moved its selection to `new` should move it back to `old`.
    RenameRefused(String, String),
    /// A rename gesture hit a [`RowKind::Locked`] row (index).
    RenameDenied(usize),
    /// Duplicate chosen from the right-click menu, with the entry's name.
    Duplicate(String),
    /// Delete chosen from the right-click menu, with the entry's name.
    Delete(String),
    /// The List / Thumbnails mode changed (by the switch, or because a rename
    /// needs List rows). The `mode` passed in already holds the new value.
    ViewModeChanged(StyleListMode),
    /// "Set Current" was pressed on a row's pill or chosen from its menu, with
    /// the entry's name. Only a list built with [`StyleList::current_style`]
    /// reports it. It never comes with a [`ListEvent::Select`] of that press.
    SetCurrent(String),
}

/// The result of [`StyleList::show`].
#[derive(Default)]
pub struct ListOutput {
    /// What happened, in order.
    pub events: Vec<ListEvent>,
    /// First and last row index the viewport showed (see
    /// [`StyleListResponse::shown`]).
    pub shown: Option<(usize, usize)>,
}

impl ListOutput {
    /// Index of the row clicked this frame.
    pub fn selected(&self) -> Option<usize> {
        self.events.iter().find_map(|e| match e {
            ListEvent::Select(i) => Some(*i),
            _ => None,
        })
    }
    /// `(old, new)` of a rename to perform.
    pub fn rename_requested(&self) -> Option<(&str, &str)> {
        self.events.iter().find_map(|e| match e {
            ListEvent::RenameRequested(a, b) => Some((a.as_str(), b.as_str())),
            _ => None,
        })
    }
    /// `(old, new)` of a rename the host's command refused.
    pub fn rename_refused(&self) -> Option<(&str, &str)> {
        self.events.iter().find_map(|e| match e {
            ListEvent::RenameRefused(a, b) => Some((a.as_str(), b.as_str())),
            _ => None,
        })
    }
    /// Name chosen for Duplicate from the menu.
    pub fn duplicate(&self) -> Option<&str> {
        self.events.iter().find_map(|e| match e {
            ListEvent::Duplicate(n) => Some(n.as_str()),
            _ => None,
        })
    }
    /// Name chosen for Delete from the menu.
    pub fn delete(&self) -> Option<&str> {
        self.events.iter().find_map(|e| match e {
            ListEvent::Delete(n) => Some(n.as_str()),
            _ => None,
        })
    }
    /// Name of the entry whose "Set Current" was pressed.
    pub fn set_current(&self) -> Option<&str> {
        self.events.iter().find_map(|e| match e {
            ListEvent::SetCurrent(n) => Some(n.as_str()),
            _ => None,
        })
    }
    /// Index of a row whose rename was denied.
    pub fn rename_denied(&self) -> Option<usize> {
        self.events.iter().find_map(|e| match e {
            ListEvent::RenameDenied(i) => Some(*i),
            _ => None,
        })
    }
}

// ---------------------------------------------------------------------------
// Rename state in egui memory
// ---------------------------------------------------------------------------

/// One open rename, kept in egui memory under the list's key.
#[derive(Clone, Debug, PartialEq)]
struct RenameEdit {
    original: String,
    text: String,
    error: Option<String>,
    /// Select the whole name and take focus on the next painted frame.
    fresh: bool,
    /// The field has held focus since it was (re)opened, so losing it now is a
    /// click elsewhere rather than the frame before focus arrives.
    focused: bool,
    /// A row carrying `original` has been listed. Until then the edit is only
    /// waiting for the command that creates the entry (a New) to run, and the
    /// list is left alone.
    seen: bool,
    /// `egui` input time when the edit was requested; an entry that has not
    /// shown up within [`PENDING_RENAME_SECS`] never will (the command failed).
    started: f64,
}

/// How long a rename may wait for its row to be listed.
const PENDING_RENAME_SECS: f64 = 2.0;
/// How long a committed rename may take to show its new name in the list
/// before it counts as refused by the command. The new name appearing is the
/// confirmation (the host's command result, as the list sees it); this is only a
/// safety net for a command that never reports, so it is long: a busy main
/// window can take seconds, and a premature "refused" moves the host's drafts
/// back to the old name. Even on expiry the list reports a refusal only while
/// the old name is still listed and the new one is not.
const RENAME_CONFIRM_SECS: f64 = 10.0;

impl RenameEdit {
    fn new(name: &str, now: f64) -> Self {
        Self {
            original: name.to_owned(),
            text: name.to_owned(),
            error: None,
            fresh: true,
            focused: false,
            seen: false,
            started: now,
        }
    }
}

fn rename_edit_id(key: &str) -> egui::Id {
    egui::Id::unique(("style_list_rename", key))
}

fn rename_menu_id(key: &str) -> egui::Id {
    egui::Id::unique(("style_list_menu", key))
}

/// Whether the right-click menu of the list identified by `key` is open. A
/// window's own Escape handler must leave Escape to the menu then: it closes
/// the menu and nothing else.
pub fn menu_is_open(ctx: &egui::Context, key: &str) -> bool {
    host_menu_is_open(ctx, key)
        || ctx
            .memory(|m| {
                m.data
                    .get_temp::<Option<(String, Pos2)>>(rename_menu_id(key))
            })
            .flatten()
            .is_some()
}

/// Clears the pending confirmation when a host has already saved this rename.
pub fn confirm_rename(ctx: &egui::Context, key: &str, old: &str, new: &str) {
    let id = rename_edit_id(key).with("committed");
    ctx.data_mut(|data| {
        let pending = data.get_temp::<Option<(String, String, f64)>>(id).flatten();
        if pending.is_some_and(|(a, b, _)| a == old && b == new) {
            data.remove::<Option<(String, String, f64)>>(id);
        }
    });
}

/// Opens the in-place editor on the row for `name` in the list identified by
/// `key`. Safe to call before the row exists (right after a New or Duplicate
/// command): the editor appears once a row with that name is listed.
pub fn start_rename(ctx: &egui::Context, key: &str, name: &str) {
    let edit = RenameEdit::new(name, ctx.input(|i| i.time));
    ctx.memory_mut(|m| m.data.insert_temp(rename_edit_id(key), Some(edit)));
    ctx.request_repaint();
}

/// Closes any rename editor (and a pending one) on the list identified by
/// `key`, e.g. when the thing the list belongs to is closed or retargeted.
pub fn cancel_rename(ctx: &egui::Context, key: &str) {
    ctx.memory_mut(|m| {
        m.data
            .insert_temp(rename_edit_id(key), Option::<RenameEdit>::None)
    });
}

/// Whether the list identified by `key` has a rename editor open.
pub fn rename_is_open(ctx: &egui::Context, key: &str) -> bool {
    ctx.memory(|m| m.data.get_temp::<Option<RenameEdit>>(rename_edit_id(key)))
        .flatten()
        .is_some()
}

fn rename_focus_stamp_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("style_list_rename_focus_stamp", ctx.viewport_id()))
}

/// True while a style-list rename field (or right-click menu) of this window holds the keyboard: it
/// was focused during the previous frame, so an Esc arriving now belongs to the
/// edit (which cancels itself) and must not also reach the canvas. A global
/// Escape handler runs *before* the panels paint, so it can only ask about last
/// frame; a stale stamp (the window was closed mid-edit) expires after one
/// frame.
pub fn rename_editor_owns_escape(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    // Build the id before `memory`: it reads the context, which that call holds locked.
    let id = rename_focus_stamp_id(ctx);
    ctx.memory(|m| m.data.get_temp::<u64>(id))
        .is_some_and(|stamp| stamp.saturating_add(1) >= now)
}

/// Marks this frame as one in which a text field of this window holds the
/// keyboard, so a global Escape handler (see [`rename_editor_owns_escape`])
/// leaves the key to it. For an in-place editor that is not a [`StyleList`] row,
/// such as a table cell's rename field: call it every frame the field has focus.
pub fn claim_escape(ctx: &egui::Context) {
    let frame_nr = ctx.cumulative_frame_nr();
    let stamp = rename_focus_stamp_id(ctx);
    ctx.memory_mut(|m| m.data.insert_temp(stamp, frame_nr));
}

fn row_menu_extension_id(ctx: &egui::Context, key: &str) -> egui::Id {
    egui::Id::unique(("style_list_row_menu_extension", ctx.viewport_id(), key))
}

/// Lets a fallback row menu accept clicks in an extra menu drawn outside its
/// bounds. Call from the extra popup after laying out its items.
pub fn keep_row_menu_open_over(ui: &egui::Ui, key: &str, rect: Rect) {
    if ui.rect_contains_pointer(rect) {
        let ctx = ui.ctx();
        let frame = ctx.cumulative_frame_nr();
        // Build the id before `data_mut`: it reads the context, which that
        // call holds locked.
        let id = row_menu_extension_id(ctx, key);
        ui.data_mut(|data| data.insert_temp(id, frame));
    }
}

enum EditResult {
    Open,
    Commit,
    Cancel,
}

fn always(_: &str) -> bool {
    true
}

// ---------------------------------------------------------------------------
// The widget
// ---------------------------------------------------------------------------

/// Where a list is drawn.
enum Place<'p> {
    /// The sketch's list in `frame`, its switch in the header band.
    Sketch { sk: &'p SketchFrame, frame: Rect },
    /// A manager window's list: the room the rows fill, and its scroll area.
    Window { space: in_window::Space },
    /// Rows that take their height in the caller's scroll area.
    Inline {
        scale: f32,
        tile_height: Option<f32>,
    },
}

impl Place<'_> {
    /// The area the pointer and F2 belong to.
    fn area(&self, ui: &egui::Ui) -> Rect {
        match self {
            Place::Sketch { frame, .. } => *frame,
            Place::Window { space } => space.room,
            Place::Inline { .. } => ui.min_rect().intersect(ui.clip_rect()),
        }
    }
}

/// Extra items a host adds to the right-click menu: gets the entry name and
/// returns true to close the menu.
pub type MenuExtra<'a> = &'a mut dyn FnMut(&mut egui::Ui, &str) -> bool;
type MenuOffer<'a> = &'a mut dyn FnMut(&MenuRequest) -> bool;
type MenuItems<'a> = &'a dyn Fn(&str) -> Vec<MenuItem>;
type MenuChoice<'a> = &'a mut dyn FnMut(u32, &str);

/// The row the keys asked the list to scroll to, for the frame it is drawn in.
fn reveal_id() -> egui::Id {
    egui::Id::unique("style_list_reveal_row")
}

/// Called by a list's row loop for every row, seen or not: scrolls the row
/// into view when the keys just moved the pick to it.
pub(crate) fn reveal(ui: &egui::Ui, index: usize, rect: Rect) {
    if ui.memory(|m| m.data.get_temp::<usize>(reveal_id())) == Some(index) {
        ui.scroll_to_rect(rect, None);
    }
}

/// Moves the pick by the keys pressed this frame, if the list `key` has the
/// keyboard: Up and Down, Home and End, and Left and Right when the rows are
/// tiles. Returns the new pick when it changed. The keys are taken only while
/// the user last pressed in this list, no text box or menu has the keyboard,
/// and there is something to pick; a rename box keeps its own keys.
fn move_pick(
    ui: &egui::Ui,
    key: &str,
    nav: &[usize],
    picked: Option<usize>,
    tiles: bool,
    find_names: Option<&[Option<&str>]>,
) -> Option<usize> {
    let mine = ui
        .memory(|m| m.data.get_temp::<String>(last_pressed_id()))
        .is_some_and(|k| k == key);
    let menu_open = menu_is_open(ui.ctx(), key);
    if !mine || menu_open || nav.is_empty() || ui.ctx().egui_wants_keyboard_input() {
        return None;
    }
    let keys = ui.input_mut(|i| {
        let m = egui::Modifiers::NONE;
        let (left, right) = if tiles {
            (
                i.consume_key(m, egui::Key::ArrowLeft),
                i.consume_key(m, egui::Key::ArrowRight),
            )
        } else {
            (false, false)
        };
        crate::list_nav::NavKeys {
            down: i.consume_key(m, egui::Key::ArrowDown) | right,
            up: i.consume_key(m, egui::Key::ArrowUp) | left,
            home: i.consume_key(m, egui::Key::Home),
            end: i.consume_key(m, egui::Key::End),
            ..Default::default()
        }
    });
    let next = if keys.any() {
        crate::list_nav::apply(nav, picked, keys, 1)
    } else {
        find_names.and_then(|names| type_pick(ui, key, names, picked))
    };
    next.filter(|next| Some(*next) != picked)
}

fn type_pick(
    ui: &egui::Ui,
    key: &str,
    names: &[Option<&str>],
    picked: Option<usize>,
) -> Option<usize> {
    let (now, typed) = ui.input(|i| {
        let typed: String = i
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        (i.time, typed)
    });
    if typed.is_empty() {
        return None;
    }
    let id = rename_edit_id(key).with("type_find");
    let mut find: crate::type_find::TypeFind = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if !find.feed(&typed, now) {
        return None;
    }
    let texts: Vec<_> = names.iter().map(|name| name.unwrap_or("")).collect();
    let next = find.find(&texts, picked);
    ui.data_mut(|d| d.insert_temp(id, find));
    next
}

fn last_pressed_id() -> egui::Id {
    egui::Id::unique("style_list_last_pressed")
}

/// The style list with in-place rename, right-click menu and the
/// List / Thumbnails switch. Build it with [`StyleList::new`], adjust it with
/// the builder methods, then call [`StyleList::show`].
///
/// A rename edits the name in place in whichever view is active.
pub struct StyleList<'a> {
    key: &'a str,
    validate: &'a dyn Fn(&str, &str) -> Result<(), String>,
    can_duplicate: Option<&'a dyn Fn(&str) -> bool>,
    can_delete: Option<&'a dyn Fn(&str) -> bool>,
    extra_menu: Option<MenuExtra<'a>>,
    host_menu: Option<MenuOffer<'a>>,
    host_menu_items: Option<(MenuItems<'a>, MenuChoice<'a>)>,
    switch: bool,
    wide_samples: bool,
    current: Option<Option<&'a str>>,
}

impl<'a> StyleList<'a> {
    /// A list identified by `key` (unique per manager, used for the memory the
    /// rename and menu keep). `validate(original, new)` decides whether `new`
    /// may name the entry now called `original`; its `Err` text is shown beside
    /// the editor and keeps it open. Unchanged and empty names never reach it.
    pub fn new(key: &'a str, validate: &'a dyn Fn(&str, &str) -> Result<(), String>) -> Self {
        Self {
            key,
            validate,
            can_duplicate: None,
            can_delete: None,
            extra_menu: None,
            host_menu: None,
            host_menu_items: None,
            switch: true,
            wide_samples: false,
            current: None,
        }
    }

    /// Offer Duplicate in the right-click menu.
    pub fn duplicate(mut self) -> Self {
        self.can_duplicate = Some(&always);
        self
    }

    /// Offer Duplicate, enabled per entry name.
    pub fn duplicate_if(mut self, allowed: &'a dyn Fn(&str) -> bool) -> Self {
        self.can_duplicate = Some(allowed);
        self
    }

    /// Offer Delete in the right-click menu; `allowed` says whether it is
    /// enabled for a given entry.
    pub fn delete_if(mut self, allowed: &'a dyn Fn(&str) -> bool) -> Self {
        self.can_delete = Some(allowed);
        self
    }

    /// Add host items to the right-click menu.
    pub fn extra_menu(mut self, extra: MenuExtra<'a>) -> Self {
        self.extra_menu = Some(extra);
        self
    }

    /// Offers the context menu to a host. Return true promptly to take over,
    /// then call [`reply_to_host_menu`] with the choice or dismissal. Returning
    /// false shows the list's usual menu.
    pub fn host_menu(mut self, offer: &'a mut dyn FnMut(&MenuRequest) -> bool) -> Self {
        self.host_menu = Some(offer);
        self
    }

    /// Supplies the host-drawn counterparts of [`Self::extra_menu`] items.
    /// Give each extra command its own ID. The reply calls `choose` on a later
    /// list frame with that ID and the original row name.
    pub fn host_menu_items(
        mut self,
        items: &'a dyn Fn(&str) -> Vec<MenuItem>,
        choose: &'a mut dyn FnMut(u32, &str),
    ) -> Self {
        self.host_menu_items = Some((items, choose));
        self
    }

    /// Do not draw the List / Thumbnails switch.
    pub fn without_switch(mut self) -> Self {
        self.switch = false;
        self
    }

    /// In List mode, use taller rows and call each row's thumbnail painter
    /// with a wide rect at the right of the row, beside the name: for entries
    /// that only read at length, such as line patterns. Thumbnails mode keeps
    /// its squares.
    pub fn wide_samples(mut self) -> Self {
        self.wide_samples = true;
        self
    }

    /// Turn on the current style, in a manager window's list (Dimension, Text,
    /// Leader, and Point Styles; Table Styles leaves it off). `current` is the
    /// name of the current style, if any. Its row says "Current" at the right,
    /// muted; another row shows the blue "Set Current" pill there while the
    /// pointer or the keyboard is on it, and the row's menu offers Set Current.
    /// Pressing either reports [`ListEvent::SetCurrent`]. In Thumbnails the
    /// current tile wears a "Current" tag over the bottom of its square, and a
    /// pointed tile the pill in its place. A name is cut short of the pill. Not
    /// drawn in a sketch's list, nor in wide samples.
    pub fn current_style(mut self, current: Option<&'a str>) -> Self {
        self.current = Some(current);
        self
    }

    /// Draws the list in `frame` (the framed region; the switch sits in its
    /// header band) and returns what the user did.
    pub fn show(
        self,
        ui: &mut egui::Ui,
        sk: &SketchFrame,
        frame: Rect,
        rows: Vec<ListRow<'_>>,
        selected: Option<usize>,
        mode: &mut StyleListMode,
    ) -> ListOutput {
        self.show_in(ui, Place::Sketch { sk, frame }, rows, selected, mode)
    }

    /// [`Self::show`] in a manager window's room, for [`ManagerBody::style_list`]:
    /// the same rename, F2, menu and events, drawn by [`in_window`].
    pub(crate) fn show_in_window(
        self,
        ui: &mut egui::Ui,
        space: in_window::Space,
        rows: Vec<ListRow<'_>>,
        selected: Option<usize>,
        mode: &mut StyleListMode,
    ) -> ListOutput {
        self.show_in(ui, Place::Window { space }, rows, selected, mode)
    }

    /// Draws rows or tiles directly in the caller's scroll area, using only
    /// their content height. The caller owns the view switch. Pass a tile
    /// height in unscaled points for three columns of wide pictures, or
    /// leave it unset for the manager's square tiles.
    pub fn show_inline(
        self,
        ui: &mut egui::Ui,
        scale: f32,
        rows: Vec<ListRow<'_>>,
        selected: Option<usize>,
        mode: &mut StyleListMode,
        tile_height: Option<f32>,
    ) -> ListOutput {
        ui.scope(|ui| {
            self.show_in(
                ui,
                Place::Inline { scale, tile_height },
                rows,
                selected,
                mode,
            )
        })
        .inner
    }

    fn show_in(
        self,
        ui: &mut egui::Ui,
        place: Place<'_>,
        rows: Vec<ListRow<'_>>,
        selected: Option<usize>,
        mode: &mut StyleListMode,
    ) -> ListOutput {
        let StyleList {
            key,
            validate,
            can_duplicate,
            can_delete,
            extra_menu: mut extra,
            host_menu: mut offer,
            host_menu_items: mut host_items,
            switch,
            wide_samples,
            current,
        } = self;
        let mode_before = *mode;
        let mut out = ListOutput::default();
        let edit_id = rename_edit_id(key);
        let mut edit: Option<RenameEdit> = ui
            .memory(|m| m.data.get_temp::<Option<RenameEdit>>(edit_id))
            .flatten();

        // What a name means: placeholders have none.
        let names: Vec<Option<&str>> = rows
            .iter()
            .map(|r| (r.kind != RowKind::Placeholder).then_some(r.name))
            .collect();
        let listed = |name: &str| names.iter().any(|n| *n == Some(name));
        let row_names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        let row_kinds: Vec<RowKind> = rows.iter().map(|r| r.kind).collect();
        let kind_of = |name: &str| {
            (0..row_kinds.len())
                .find(|&i| row_kinds[i] != RowKind::Placeholder && row_names[i] == name)
                .map(|i| row_kinds[i])
        };

        // Wide samples fill the row's right end, where "Set Current" goes.
        let mut marks = match (&place, current) {
            (Place::Window { .. } | Place::Inline { .. }, Some(name)) if !wide_samples => {
                Some(in_window::Marks {
                    current: name.and_then(|n| {
                        (0..row_names.len()).find(|&i| names[i].is_some() && row_names[i] == n)
                    }),
                    pressed: None,
                    named: names.iter().map(Option::is_some).collect(),
                })
            }
            _ => None,
        };
        let current_name = current.flatten();

        let mut switch_changed = false;
        if let (Place::Sketch { sk, frame }, true) = (&place, switch) {
            switch_changed = view_mode_switch(ui, sk, view_mode_switch_area(sk, *frame), mode);
        }

        // An edit whose row is not listed yet (a New whose command has not
        // run) is only waiting: the list stays as it is, in whatever mode, and
        // the wait is bounded by time, not by how many frames were painted.
        let now = ui.input(|i| i.time);
        if let Some(e) = edit.as_mut() {
            if listed(&e.original) {
                e.seen = true;
            } else if e.seen || now - e.started > PENDING_RENAME_SECS {
                edit = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
        }

        // A committed rename is confirmed when its new name is listed. If the
        // command refused it (the UI's check is a mirror, not the authority)
        // the old row is still there: say so, and give the user their text
        // back.
        let pending_id = edit_id.with("committed");
        let committed: Option<(String, String, f64)> = ui
            .memory(|m| m.data.get_temp::<Option<(String, String, f64)>>(pending_id))
            .flatten();
        let mut refused: Option<(String, String)> = None;
        let mut committed = committed.and_then(|(old, new, at)| {
            if listed(&new) {
                None
            } else if now - at <= RENAME_CONFIRM_SECS {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                Some((old, new, at))
            } else {
                if edit.is_none() && listed(&old) {
                    let mut reopened = RenameEdit::new(&old, now);
                    reopened.text = new.clone();
                    reopened.error = Some("The rename was refused".to_owned());
                    reopened.seen = true;
                    edit = Some(reopened);
                    refused = Some((old, new));
                }
                None
            }
        });
        let editor_open = edit.as_ref().is_some_and(|e| e.seen);

        // The keys: Up, Down, Home and End (and Left and Right in Thumbnails)
        // move the pick while this list has the keyboard.
        let mut selected = selected;
        let keyed = if editor_open {
            None
        } else {
            let nav: Vec<usize> = (0..names.len()).filter(|&i| names[i].is_some()).collect();
            let find_names = matches!(&place, Place::Inline { .. }).then_some(names.as_slice());
            move_pick(
                ui,
                key,
                &nav,
                selected,
                *mode == StyleListMode::Thumbnails,
                find_names,
            )
        };
        if let Some(index) = keyed {
            selected = Some(index);
            ui.memory_mut(|m| m.data.insert_temp(reveal_id(), index));
        }

        let mut renamed: Option<(String, String)> = None;
        let mut raw = StyleListResponse::default();
        // The rows as the kit's plain list wants them.
        let labels: Vec<String> = rows
            .iter()
            .map(|r| match r.marker {
                Some(m) => format!("{} {m}", r.name),
                None => r.name.to_owned(),
            })
            .collect();
        let plain: Vec<StyleListRow<'_>> = rows
            .into_iter()
            .zip(labels.iter())
            .map(|(r, label)| StyleListRow {
                name: label.as_str(),
                thumbnail: r.thumbnail,
                italic: r.italic,
                unsaved: r.unsaved,
            })
            .collect();

        let draw = |ui: &mut egui::Ui,
                    editor: Option<ListEditor<'_>>,
                    raw: &mut StyleListResponse,
                    marks: Option<&mut in_window::Marks>| {
            match (&place, *mode) {
                (Place::Sketch { sk, frame }, StyleListMode::List)
                    if wide_samples || editor.is_some() =>
                {
                    draw_list_rows(ui, sk, *frame, &plain, selected, wide_samples, editor, raw)
                }
                (Place::Sketch { sk, frame }, mode) => {
                    if let Some(editor) = editor {
                        draw_thumbnails_with_editor(ui, sk, *frame, &plain, selected, editor, raw);
                    } else {
                        *raw = crate::sketch::style_list(ui, sk, *frame, &plain, selected, mode);
                    }
                }
                (Place::Window { space }, StyleListMode::List) => in_window::rows(
                    ui,
                    space,
                    &plain,
                    selected,
                    wide_samples,
                    editor,
                    raw,
                    marks,
                ),
                (Place::Window { space }, StyleListMode::Thumbnails) => {
                    in_window::tiles(ui, space, &plain, selected, editor, raw, marks)
                }
                (Place::Inline { scale, .. }, StyleListMode::List) => in_window::rows_inline(
                    ui,
                    *scale,
                    &plain,
                    selected,
                    wide_samples,
                    editor,
                    raw,
                    marks,
                ),
                (Place::Inline { scale, tile_height }, StyleListMode::Thumbnails) => {
                    in_window::tiles_inline(
                        ui,
                        *scale,
                        &plain,
                        selected,
                        editor,
                        raw,
                        marks,
                        *tile_height,
                    );
                }
            }
        };

        if editor_open {
            let mut result = EditResult::Open;
            let mut message: Option<(Rect, String)> = None;
            let e = edit.as_mut().expect("checked above");
            let is_edited = |index: usize, original: &str| {
                row_kinds[index] != RowKind::Placeholder && row_names[index] == original
            };
            let editor = ListEditor {
                key,
                is_edited: &is_edited,
                edit: e,
                result: &mut result,
                message: &mut message,
            };
            draw(ui, Some(editor), &mut raw, marks.as_mut());
            match result {
                EditResult::Cancel => edit = None,
                EditResult::Commit => {
                    let e = edit.as_mut().expect("still open");
                    let new = e.text.trim().to_owned();
                    let verdict = if new == e.original {
                        Ok(())
                    } else if new.is_empty() {
                        Err("A name cannot be empty".to_owned())
                    } else {
                        validate(&e.original, &new)
                    };
                    if new == e.original {
                        edit = None;
                    } else if let Err(problem) = verdict {
                        e.error = Some(problem);
                        e.focused = false;
                        e.fresh = false;
                    } else {
                        committed = Some((e.original.clone(), new.clone(), now));
                        renamed = Some((e.original.clone(), new));
                        edit = None;
                    }
                }
                EditResult::Open => {}
            }
            if let (Some(e), Some((field, text))) = (&edit, message) {
                if e.error.is_some() {
                    let look = BubbleLook::for_place(ui, &place);
                    let clip = matches!(&place, Place::Inline { .. }).then(|| ui.clip_rect());
                    paint_error_bubble(ui, look, edit_id, field, &text, clip);
                }
            }
        } else {
            draw(ui, None, &mut raw, marks.as_mut());
        }
        out.shown = raw.shown;
        ui.memory_mut(|m| m.data.remove::<usize>(reveal_id()));

        // Triggers that open the editor.
        let mut start: Option<String> = None;
        if let Some(name) = raw
            .double_clicked
            .and_then(|i| names.get(i).copied().flatten())
        {
            start = Some(name.to_owned());
        }
        // F2 belongs to the one list the user is working in: the list the
        // pointer is over, or the one they last pressed in. It is consumed, so
        // neither a second open list nor a global F2 (rename the active sheet)
        // also reacts to the same keystroke.
        let area = place.area(ui);
        let pointer_over = ui.rect_contains_pointer(area);
        let last_pressed_id = last_pressed_id();
        if ui.input(|i| i.pointer.any_pressed()) {
            let mine = ui
                .memory(|m| m.data.get_temp::<String>(last_pressed_id))
                .is_some_and(|k| k == key);
            if pointer_over {
                ui.memory_mut(|m| m.data.insert_temp(last_pressed_id, key.to_owned()));
            } else if mine {
                ui.memory_mut(|m| m.data.remove::<String>(last_pressed_id));
            }
        }
        let focused_list = pointer_over
            || ui
                .memory(|m| m.data.get_temp::<String>(last_pressed_id))
                .is_some_and(|k| k == key);
        if !editor_open && start.is_none() && focused_list && !ui.ctx().egui_wants_keyboard_input()
            && !host_menu_is_open(ui.ctx(), key)
        {
            if let Some(name) = selected.and_then(|i| names.get(i).copied().flatten()) {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
                    start = Some(name.to_owned());
                }
            }
        }

        // Right-click menu.
        let menu_id = rename_menu_id(key);
        let mut menu: Option<(String, Pos2)> = ui
            .memory(|m| m.data.get_temp::<Option<(String, Pos2)>>(menu_id))
            .flatten();
        let menu_items = |name: &str, extras: Option<MenuItems<'_>>| {
            use MenuAction::*;
            let mut items = vec![MenuItem::action(Rename, "Rename", true)];
            if let Some(allowed) = can_duplicate {
                items.push(MenuItem::action(Duplicate, "Duplicate", allowed(name)));
            }
            if let Some(allowed) = can_delete {
                items.push(MenuItem::action(Delete, "Delete", allowed(name)));
            }
            if marks.is_some() {
                items.push(MenuItem::action(
                    SetCurrent,
                    "Set Current",
                    current_name != Some(name),
                ));
            }
            if let Some(extras) = extras {
                items.extend(extras(name));
            }
            items
        };
        // Read the old request before offering a new one, including hosts
        // that queue their reply during the offer callback.
        let reply = take_host_menu_reply(ui.ctx(), key);
        let mut context: Option<ListEvent> = None;
        if let Some(name) = raw
            .secondary_clicked
            .and_then(|i| names.get(i).copied().flatten())
        {
            let at = ui
                .input(|i| i.pointer.interact_pos())
                .unwrap_or(area.center());
            let taken = offer.as_mut().is_some_and(|offer| {
                let items = menu_items(name, host_items.as_ref().map(|(items, _)| *items));
                offer_host_menu(ui.ctx(), key, name.to_owned(), at, items, *offer)
            });
            menu = (!taken).then(|| (name.to_owned(), at));
        } else if let Some((name, action)) = reply {
            let items = host_items.as_ref().map(|(items, _)| *items);
            if listed(&name) && MenuItem::allows(&menu_items(&name, items), action) {
                match action {
                    MenuAction::Rename => start = Some(name),
                    MenuAction::Duplicate => context = Some(ListEvent::Duplicate(name)),
                    MenuAction::Delete => context = Some(ListEvent::Delete(name)),
                    MenuAction::SetCurrent => context = Some(ListEvent::SetCurrent(name)),
                    MenuAction::Extra(id) => {
                        if let Some((_, choose)) = &mut host_items {
                            choose(id, &name);
                        }
                    }
                }
            }
        }
        if host_menu_is_open(ui.ctx(), key) {
            claim_escape(ui.ctx());
        }
        if let Some((name, at)) = menu.clone() {
            // An open menu owns Escape for a global handler asking before the
            // panels paint, exactly like an open rename editor.
            let frame_nr = ui.ctx().cumulative_frame_nr();
            let stamp = rename_focus_stamp_id(ui.ctx());
            ui.memory_mut(|m| m.data.insert_temp(stamp, frame_nr));
            let mut close = false;
            let parent_layer = ui.layer_id();
            let area = egui::Area::new(menu_id.with("area"))
                .order(crate::layers::popup_order(parent_layer))
                // A list appears solid at once: egui fades a new area in, and a
                // screenshot or a quick look caught it see-through (Reviewer,
                // 2026-12-06, the internal units dialog).
                .fade_in(false)
                .fixed_pos(at)
                .show(ui.ctx(), |ui| {
                    egui::Frame::menu(ui.style()).show(ui, |ui| {
                        ui.set_min_width(110.0);
                        if ui.button("Rename").clicked() {
                            start = Some(name.clone());
                            close = true;
                        }
                        if let Some(allowed) = can_duplicate {
                            let ok = allowed(&name);
                            if ui.add_enabled(ok, egui::Button::new("Duplicate")).clicked() {
                                context = Some(ListEvent::Duplicate(name.clone()));
                                close = true;
                            }
                        }
                        if let Some(allowed) = can_delete {
                            let ok = allowed(&name);
                            if ui.add_enabled(ok, egui::Button::new("Delete")).clicked() {
                                context = Some(ListEvent::Delete(name.clone()));
                                close = true;
                            }
                        }
                        if marks.is_some() {
                            let ok = current_name != Some(name.as_str());
                            if ui
                                .add_enabled(ok, egui::Button::new("Set Current"))
                                .clicked()
                            {
                                context = Some(ListEvent::SetCurrent(name.clone()));
                                close = true;
                            }
                        }
                        if let Some(extra) = extra.as_mut() {
                            if extra(ui, &name) {
                                close = true;
                            }
                        }
                    });
                });
            crate::layers::keep_above(ui.ctx(), parent_layer, area.response.layer_id);
            // Build the id before `data`: it reads the context, which that call holds locked.
            let extension_id = row_menu_extension_id(ui.ctx(), key);
            let over_extension =
                ui.data(|data| data.get_temp::<u64>(extension_id)) == Some(frame_nr);
            let outside = !over_extension && ui.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !area.response.rect.contains(p))
            });
            if close || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                menu = None;
            }
        }
        ui.memory_mut(|m| m.data.insert_temp(menu_id, menu));

        // Events, in the order a host should apply them.
        if let Some((old, new)) = renamed {
            out.events.push(ListEvent::RenameRequested(old, new));
        }
        if let Some((old, new)) = refused {
            out.events.push(ListEvent::RenameRefused(old, new));
        }
        if let Some(i) = raw.clicked {
            out.events.push(ListEvent::Select(i));
        } else if let Some(i) = keyed {
            out.events.push(ListEvent::Select(i));
        }
        if let Some(event) = context {
            out.events.push(event);
        }
        if let Some(i) = marks.as_ref().and_then(|m| m.pressed) {
            if let Some(name) = names.get(i).copied().flatten() {
                out.events.push(ListEvent::SetCurrent(name.to_owned()));
            }
        }

        if let Some(name) = start {
            if kind_of(&name) == Some(RowKind::Locked) {
                if let Some(i) = names.iter().position(|n| *n == Some(name.as_str())) {
                    out.events.push(ListEvent::RenameDenied(i));
                }
            } else {
                edit = Some(RenameEdit::new(&name, now));
                ui.ctx().request_repaint();
            }
        }
        ui.memory_mut(|m| {
            m.data.insert_temp(edit_id, edit);
            m.data.insert_temp(pending_id, committed);
        });
        if switch_changed || *mode != mode_before {
            out.events.push(ListEvent::ViewModeChanged(*mode));
        }
        out
    }
}

/// How an error bubble under a rename field is drawn.
struct BubbleLook {
    font: FontId,
    fill: Color32,
    error: Color32,
    pad: Vec2,
    gap: f32,
    radius: CornerRadius,
}

impl BubbleLook {
    /// The sketch's bubble.
    fn sketch(ui: &egui::Ui, sk: &SketchFrame) -> Self {
        Self {
            font: sk.font(16.0),
            fill: colors(ui).well,
            error: colors(ui).error,
            pad: Vec2::new(sk.len(6.0), sk.len(3.0)),
            gap: sk.len(3.0),
            radius: sk.radius(6.0),
        }
    }

    /// A manager window's bubble at `scale`: 12 text on the opaque well.
    fn window(ui: &egui::Ui, scale: f32) -> Self {
        Self {
            font: FontId::proportional(12.0 * scale),
            fill: crate::manager_window::well_fill(ui),
            error: crate::interface_tokens::theme_colors(ui)
                .map_or(ui.visuals().error_fg_color, |c| c.error),
            pad: Vec2::new(6.0 * scale, 3.0 * scale),
            gap: 3.0 * scale,
            radius: CornerRadius::same((6.0 * scale).round().clamp(0.0, 255.0) as u8),
        }
    }

    fn for_place(ui: &egui::Ui, place: &Place<'_>) -> Self {
        match place {
            Place::Sketch { sk, .. } => Self::sketch(ui, sk),
            Place::Window { space } => Self::window(ui, space.scale),
            Place::Inline { scale, .. } => Self::window(ui, *scale),
        }
    }
}

fn paint_error_bubble(
    ui: &egui::Ui,
    look: BubbleLook,
    edit_id: egui::Id,
    field: Rect,
    text: &str,
    clip: Option<Rect>,
) {
    let mut painter = ui
        .ctx()
        .layer_painter(egui::LayerId::new(egui::Order::Tooltip, edit_id));
    let galley = painter.layout_no_wrap(text.to_owned(), look.font, look.error);
    let size = galley.size() + look.pad * 2.0;
    let mut at = field.left_bottom() + Vec2::new(0.0, look.gap);
    if let Some(clip) = clip {
        painter = painter.with_clip_rect(clip);
        at.x = at.x.min(clip.right() - size.x).max(clip.left());
        if at.y + size.y > clip.bottom() && field.top() - look.gap - size.y >= clip.top() {
            at.y = field.top() - look.gap - size.y;
        }
    }
    let bubble = Rect::from_min_size(at, size);
    painter.rect_filled(bubble, look.radius, look.fill);
    painter.rect_stroke(
        bubble,
        look.radius,
        Stroke::new(1.0, look.error),
        StrokeKind::Inside,
    );
    painter.galley(bubble.min + look.pad, galley, look.error);
}

/// Row height of the plain list and of [`StyleList::wide_samples`] rows, in
/// sketch points.
const ROW_HEIGHT: f32 = 24.2;
const SAMPLE_ROW_HEIGHT: f32 = 36.0;
/// How far across a [`StyleList::wide_samples`] row its sample starts.
const SAMPLE_START: f32 = 0.52;

/// An open rename, as [`draw_list_rows`] needs it.
struct ListEditor<'e> {
    key: &'e str,
    is_edited: &'e dyn Fn(usize, &str) -> bool,
    edit: &'e mut RenameEdit,
    result: &'e mut EditResult,
    message: &'e mut Option<(Rect, String)>,
}

/// List-mode rows painted here: while a rename is open (the renamed row's text
/// is swapped for a field) and always with wide samples. Geometry and painting
/// mirror [`crate::sketch::style_list`]'s List branch, including the
/// `style_list_scroll` salt, so the list does not jump when the editor opens.
#[allow(clippy::too_many_arguments)]
fn draw_list_rows(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    frame: Rect,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    samples: bool,
    mut editor: Option<ListEditor<'_>>,
    out: &mut StyleListResponse,
) {
    let font = sk.font(20.0);
    let inner = Rect::from_min_max(
        frame.min + Vec2::new(sk.len(8.0), sk.len(30.0)),
        frame.max - Vec2::new(sk.len(4.0), sk.len(8.0)),
    );
    let mut found = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("style_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_h = sk.len(if samples {
                    SAMPLE_ROW_HEIGHT
                } else {
                    ROW_HEIGHT
                });
                let width = ui.available_width();
                for (index, row) in rows.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                    reveal(ui, index, rect);
                    let visible = ui.is_rect_visible(rect);
                    if samples && visible {
                        let first = out.shown.map_or(index, |(first, _)| first);
                        out.shown = Some((first, index));
                    }
                    let editing_row = !found
                        && editor
                            .as_ref()
                            .is_some_and(|e| (e.is_edited)(index, &e.edit.original));
                    // A row scrolled out of view costs nothing: no text and no
                    // sample. (The edited row keeps its field alive.)
                    if samples && !visible && !editing_row {
                        continue;
                    }
                    let bar = rect.shrink2(Vec2::new(sk.len(2.0), 0.0));
                    let sample = samples.then(|| {
                        Rect::from_min_max(
                            Pos2::new(
                                rect.left() + rect.width() * SAMPLE_START,
                                rect.top() + sk.len(4.0),
                            ),
                            Pos2::new(rect.right() - sk.len(14.0), rect.bottom() - sk.len(4.0)),
                        )
                    });
                    let text_right = sample.map_or(rect.right(), |s| s.left());
                    if selected == Some(index) || editing_row {
                        ui.painter().rect_filled(
                            bar,
                            CornerRadius::same(palette::CHIP_RADIUS),
                            colors(ui).chip_hover,
                        );
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(bar, sk.radius(12.0), colors(ui).row_hover);
                    }
                    if let (Some(area), Some(paint)) = (sample, &row.thumbnail) {
                        paint(ui, area);
                    }
                    if editing_row {
                        found = true;
                        let e = editor.as_mut().expect("this row is being edited");
                        // Centred on the row at the plain row's height.
                        let height = sk.len(ROW_HEIGHT) - 2.0;
                        let field = Rect::from_min_max(
                            Pos2::new(rect.left() + sk.len(6.0), rect.center().y - height / 2.0),
                            Pos2::new(text_right - sk.len(6.0), rect.center().y + height / 2.0),
                        );
                        let look = FieldLook::sketch(ui, sk);
                        *e.result = rename_field(ui, &look, field, e.key, e.edit, false);
                        if let Some(error) = &e.edit.error {
                            *e.message = Some((field, error.clone()));
                        }
                        continue;
                    }
                    let text_x = rect.left() + sk.len(10.0);
                    let dot_room = if row.unsaved { sk.len(DOT_ROOM) } else { 0.0 };
                    let shown = truncate_middle(
                        ui,
                        row.name,
                        &font,
                        text_right - text_x - sk.len(8.0) - dot_room,
                    );
                    let truncated = shown != row.name;
                    let galley = ui
                        .painter()
                        .layout_job(egui::text::LayoutJob::single_section(
                            shown,
                            egui::TextFormat {
                                font_id: font.clone(),
                                color: colors(ui).text_strong,
                                italics: row.italic,
                                ..Default::default()
                            },
                        ));
                    let name_w = galley.size().x;
                    ui.painter().galley(
                        Pos2::new(text_x, rect.center().y - galley.size().y / 2.0),
                        galley,
                        colors(ui).text_strong,
                    );
                    let mut over_dot = false;
                    if row.unsaved {
                        let center = Pos2::new(text_x + name_w + sk.len(DOT_GAP), rect.center().y);
                        over_dot = paint_unsaved_dot(ui, index, center, sk.len(DOT_SLOT)).hovered();
                    }
                    if response.clicked() {
                        out.clicked = Some(index);
                    }
                    if response.double_clicked() {
                        out.double_clicked = Some(index);
                    }
                    if response.secondary_clicked() {
                        out.secondary_clicked = Some(index);
                    }
                    if samples && truncated && !over_dot {
                        response.on_hover_text(row.name);
                    }
                }
            });
    });
}

/// Thumbnail-mode rows with the renamed tile's label replaced by an editor.
/// Geometry comes from the same helpers as `crate::sketch::style_list`, so
/// opening an editor does not recenter or resize the browsable grid.
#[allow(clippy::too_many_arguments)]
fn draw_thumbnails_with_editor(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    frame: Rect,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    editor: ListEditor<'_>,
    out: &mut StyleListResponse,
) {
    let ListEditor {
        key,
        is_edited,
        edit,
        result,
        message,
    } = editor;
    let inner = Rect::from_min_max(
        frame.min + Vec2::new(sk.len(8.0), sk.len(30.0)),
        frame.max - Vec2::new(sk.len(4.0), sk.len(8.0)),
    );
    let mut found = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("style_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let layout = style_list_thumbnail_layout(sk, ui.available_width());
                let small = sk.font(14.0);
                for chunk_start in (0..rows.len()).step_by(layout.per_row) {
                    let count = (rows.len() - chunk_start).min(layout.per_row);
                    let (band, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), layout.cell.y),
                        Sense::hover(),
                    );
                    for (offset, row) in rows[chunk_start..].iter().take(count).enumerate() {
                        let index = chunk_start + offset;
                        let cell_rect = style_list_thumbnail_cell(band, layout.cell, offset, count);
                        reveal(ui, index, cell_rect);
                        let editing_row = !found && is_edited(index, &edit.original);
                        if !editing_row && !ui.is_rect_visible(cell_rect) {
                            continue;
                        }
                        let square = Rect::from_center_size(
                            Pos2::new(
                                cell_rect.center().x,
                                cell_rect.top() + sk.len(8.0) + layout.swatch / 2.0,
                            ),
                            Vec2::splat(layout.swatch),
                        );
                        let response = ui.interact(
                            cell_rect,
                            ui.scope_id().with(("style_thumb", index)),
                            Sense::click(),
                        );
                        if let Some(paint) = &row.thumbnail {
                            ui.painter()
                                .rect_filled(square, sk.radius(6.0), colors(ui).well);
                            paint(ui, square);
                        }
                        let is_selected = selected == Some(index) || editing_row;
                        ui.painter().rect_stroke(
                            square,
                            sk.radius(6.0),
                            if is_selected {
                                Stroke::new(sk.len(3.0), colors(ui).primary)
                            } else if response.hovered() {
                                Stroke::new(1.0, colors(ui).text_strong)
                            } else {
                                Stroke::new(1.0, colors(ui).field_border)
                            },
                            StrokeKind::Inside,
                        );
                        if editing_row {
                            found = true;
                            let field = Rect::from_min_size(
                                Pos2::new(
                                    cell_rect.left() + sk.len(2.0),
                                    square.bottom() + sk.len(3.0),
                                ),
                                Vec2::new((cell_rect.width() - sk.len(4.0)).max(1.0), sk.len(22.0)),
                            );
                            let look = FieldLook::sketch(ui, sk);
                            *result = rename_field(ui, &look, field, key, edit, true);
                            if let Some(error) = &edit.error {
                                *message = Some((field, error.clone()));
                            }
                            continue;
                        }
                        let dot_room = if row.unsaved { sk.len(DOT_ROOM) } else { 0.0 };
                        let shown = truncate_middle(
                            ui,
                            row.name,
                            &small,
                            layout.cell.x - sk.len(4.0) - dot_room,
                        );
                        let name_w = ui
                            .painter()
                            .layout_no_wrap(shown.clone(), small.clone(), colors(ui).text_muted)
                            .size()
                            .x;
                        let painted = ui.painter().text(
                            Pos2::new(cell_rect.center().x, square.bottom() + sk.len(8.0)),
                            egui::Align2::CENTER_TOP,
                            shown,
                            small.clone(),
                            colors(ui).text_muted,
                        );
                        let mut over_dot = false;
                        if row.unsaved {
                            let center = Pos2::new(
                                cell_rect.center().x + name_w / 2.0 + sk.len(DOT_GAP),
                                painted.center().y,
                            );
                            over_dot =
                                paint_unsaved_dot(ui, index, center, sk.len(DOT_SLOT)).hovered();
                        }
                        if response.clicked() {
                            out.clicked = Some(index);
                        }
                        if response.double_clicked() {
                            out.double_clicked = Some(index);
                        }
                        if response.secondary_clicked() {
                            out.secondary_clicked = Some(index);
                        }
                        if !over_dot {
                            response.on_hover_text(row.name);
                        }
                    }
                }
            });
    });
}

/// How a rename field is drawn: the sketch's, or a manager window's.
struct FieldLook {
    font: FontId,
    fill: Color32,
    outline: Stroke,
    radius: CornerRadius,
    /// Inside the field, at each side, before the text.
    inset: f32,
    ink: Color32,
}

impl FieldLook {
    /// The sketch's field.
    fn sketch(ui: &egui::Ui, sk: &SketchFrame) -> Self {
        Self {
            font: sk.font(20.0),
            fill: colors(ui).well,
            outline: Stroke::new(1.0, colors(ui).text_strong),
            radius: sk.radius(8.0),
            inset: sk.len(6.0),
            ink: colors(ui).text_strong,
        }
    }
}

/// The text field on the renamed row. Takes focus with the name selected,
/// commits on losing focus (Enter or a click elsewhere), cancels on Esc.
fn rename_field(
    ui: &mut egui::Ui,
    look: &FieldLook,
    field: Rect,
    key: &str,
    edit: &mut RenameEdit,
    center: bool,
) -> EditResult {
    let id = rename_edit_id(key).with("field");
    ui.painter().rect_filled(field, look.radius, look.fill);
    ui.painter()
        .rect_stroke(field, look.radius, look.outline, StrokeKind::Inside);
    if edit.fresh {
        edit.fresh = false;
        ui.scroll_to_rect(field, None);
        let end = edit.text.chars().count();
        let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(end),
            )));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    let mut response = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(field.shrink2(Vec2::new(look.inset, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            // Bare: the box is the one painted above, not a second one inside it.
            let field = crate::value_field::ValueField::singleline(&mut edit.text).bare();
            let text = field.with(|e| {
                let e = e
                    .id(id)
                    .font(look.font.clone())
                    .text_color(look.ink)
                    .frame(egui::Frame::NONE)
                    // The arrows belong to the text: egui would otherwise move
                    // the focus on Up or Down and end the rename.
                    .event_filter(egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    })
                    .desired_width(f32::INFINITY);
                if center {
                    e.align(egui::Align2::CENTER_CENTER)
                } else {
                    e
                }
            });
            response = Some(ui.add(text));
        },
    );
    let response = response.expect("field added");
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return EditResult::Cancel;
    }
    if response.has_focus() {
        edit.focused = true;
        let frame_nr = ui.ctx().cumulative_frame_nr();
        let stamp = rename_focus_stamp_id(ui.ctx());
        ui.memory_mut(|m| m.data.insert_temp(stamp, frame_nr));
        EditResult::Open
    } else if !edit.focused {
        // Not focused yet (first frame, or reopened after a refused name).
        ui.memory_mut(|m| m.request_focus(id));
        EditResult::Open
    } else {
        // Focus left: Enter, or a click elsewhere.
        EditResult::Commit
    }
}

// ---------------------------------------------------------------------------
// The shared footer: status text and Reset / Cancel / Apply / OK
// ---------------------------------------------------------------------------

/// Whether the work in a manager is safely applied, for the footer's status
/// text: "Saved" in the OK green, "Unsaved changes" in the warning orange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveStatus {
    /// Applied, and unchanged since.
    Saved,
    /// Changed since the last Apply.
    Unsaved,
    /// An Apply is waiting for the app's answer.
    Saving,
    /// A new entry nobody has applied yet.
    NotSavedYet,
}

impl SaveStatus {
    /// The status line.
    pub fn text(self) -> &'static str {
        match self {
            SaveStatus::Saved => "Saved",
            SaveStatus::Unsaved => "Unsaved changes: press Apply to save",
            SaveStatus::Saving => "Saving…",
            SaveStatus::NotSavedYet => "Not saved yet",
        }
    }

    /// The status colour: green for saved, orange for unsaved, muted
    /// otherwise.
    pub fn color(self, visuals: &egui::Visuals) -> Color32 {
        match self {
            SaveStatus::Saved => crate::theme::ok_color(visuals),
            SaveStatus::Unsaved => crate::theme::warning_color(visuals),
            SaveStatus::Saving | SaveStatus::NotSavedYet => visuals.weak_text_color(),
        }
    }
}

/// A footer button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterButton {
    /// Throw away unapplied edits, stay open.
    Reset,
    /// Throw away unapplied edits and close.
    Cancel,
    /// Save, stay open.
    Apply,
    /// Save and close.
    Ok,
}

/// The sketch-style footer row, Reset · Cancel · Apply · OK with OK primary,
/// across `rect`. `enabled` is in that order. Returns the button clicked.
pub fn footer_buttons(
    ui: &mut egui::Ui,
    sk: &SketchFrame,
    rect: Rect,
    enabled: [bool; 4],
) -> Option<FooterButton> {
    crate::sketch::footer_row(
        ui,
        sk,
        rect,
        15.0,
        &["Reset", "Cancel", "Apply", "OK"],
        &[
            ButtonKind::Normal,
            ButtonKind::Normal,
            ButtonKind::Normal,
            ButtonKind::Primary,
        ],
        &enabled,
    )
    .map(|i| {
        [
            FooterButton::Reset,
            FooterButton::Cancel,
            FooterButton::Apply,
            FooterButton::Ok,
        ][i]
    })
}

/// The footer's Close on its own, for a window whose only footer action is
/// Close (the Pattern Editor, which keeps Apply in the same row). A plain
/// button of the footer's 120 x 34 size, drawn as the manager windows draw
/// Close (SDB `manager_chrome::footer_bar`), so the two match.
pub fn close_button(ui: &mut egui::Ui) -> egui::Response {
    let scale = crate::theme::current_text_scale(ui);
    let size = Vec2::new(120.0 * scale, 34.0 * scale);
    // Centred in whatever layout the button sits in, or the caption would
    // hug the left of a top-down column.
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let builder =
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::TopDown,
            ));
    let response = ui
        .scope_builder(builder, |ui| {
            ui.add(egui::Button::new("Close").min_size(size))
        })
        .inner;
    crate::sketch::footer_frame(ui, response.rect);
    response
}

/// The label of the button that makes a copy of a list entry in the New / Edit /
/// Copy / Delete rows. The menu entry and the [`ListEvent`] keep the name
/// Duplicate; the button says Copy because "Duplicate" is too wide for the row.
pub const COPY_BUTTON_LABEL: &str = "Copy";

pub(crate) mod in_window;

mod host_menu;
pub use host_menu::{
    cancel_host_menu, host_menu_is_open, offer_host_menu, reply_to_host_menu, take_host_menu_reply,
    MenuAction, MenuItem, MenuRequest, MenuRequestId,
};

/// Shared drawing and layout for wide picture cards in an inline list.
pub mod wide_tiles;

#[cfg(test)]
mod tests;
