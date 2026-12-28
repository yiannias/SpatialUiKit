//! The one dropdown every Spatial app uses (SDB panels, the Pattern Editor,
//! the FILL ribbon's Type grid).
//!
//! # What it looks like
//!
//! Closed, it is a rounded control showing the current value (optionally with
//! a thumbnail) and a small arrow. Open, the control and its list become ONE
//! rounded box: the box starts exactly at the control's rectangle, the
//! control's own row stays at the top of the box (highlighted, because it is
//! the current selection) and the remaining options hang directly beneath it.
//! There is no second box, no gap and no shadow, so the edges and corners of
//! control and list are the same edges and corners. Colours come from the
//! theme ([`DropdownStyle::from_visuals`] / [`DropdownStyle::from_palette`]);
//! the highlight is a lighter/darker tint of the text colour, never a hue.
//!
//! In [`DropdownLayout::Grid`] the box holds a grid of tiles (for example the
//! FILL ribbon's Type picker) below the same control row, with the current
//! tile highlighted.
//!
//! # Where it opens
//!
//! Down, from the control, and up only when the list does not fit below but
//! does fit above ([`choose_direction`]); if it fits neither way it opens on
//! the roomier side and scrolls. The space it is measured against is the
//! `bounds` rectangle ([`Dropdown::bounds`]), which defaults to the window's
//! content rectangle. **egui paints every popup inside its OS window**, so
//! that is the most a popup can use; see
//! `docs/design/2026-10-18_dropdown-design.md` in SpatialDrawingBoard for why
//! the list is not opened in a borderless child window instead, and what
//! passing the monitor rectangle as `bounds` would take.
//!
//! # Keyboard
//!
//! The closed control takes focus (Tab) and draws a focus ring. Enter, Space
//! or a click opens it. Open: Up/Down (and Left/Right in a grid) move the
//! highlight, Home/End jump, Enter/Space choose, Esc closes, and typing a
//! letter jumps to the next option starting with it. A click anywhere outside
//! closes it. Every control and row announces itself to accessibility tools
//! (`widget_info`).
//!
//! # Custom contents
//!
//! [`Dropdown::custom_body`] fills the box below the control row with the
//! caller's own contents (swatches, a slider, hint lines, a footer) instead
//! of options: the same merged box, placement, width (the control's, or
//! [`Dropdown::min_popup_width`]), opening and closing, and layer. There are
//! no options, so the only key is Esc, which closes it; a press outside the
//! box closes it too, and the body closes it with [`DropdownBody::close`].

use egui::{
    Align, Align2, Color32, CornerRadius, Event, EventFilter, FontId, Id, Key, Layout, Modifiers,
    Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
};

use crate::sketch::truncate_middle_with;
use crate::theme::ThemePalette;

/// Paints one option's thumbnail into the rect it is given.
pub type ThumbPaint<'a> = Box<dyn Fn(&Ui, Rect) + 'a>;

/// A small picture before the control's text (a colour swatch, a line sample),
/// `width` x `height` points at 100% text. When the control is too narrow it
/// gives way before the text is cut: a sample with no [`Self::shrinks_to`]
/// goes first; one that shrinks keeps the smaller width, and only then is the
/// name cut in the middle (see [`sample_fit`]).
pub struct ControlSample<'a> {
    /// Width at 100% text.
    pub width: f32,
    /// Height at 100% text.
    pub height: f32,
    /// The narrower width at 100% text, if the sample shrinks and stays.
    pub shrunk: Option<f32>,
    paint: ThumbPaint<'a>,
}

impl<'a> ControlSample<'a> {
    /// A sample drawn by `paint` into the rectangle it is given.
    pub fn new(width: f32, height: f32, paint: impl Fn(&Ui, Rect) + 'a) -> Self {
        Self {
            width,
            height,
            shrunk: None,
            paint: Box::new(paint),
        }
    }

    /// Keeps `width` (at 100% text) instead of going when the control is narrow.
    pub fn shrinks_to(mut self, width: f32) -> Self {
        self.shrunk = Some(width);
        self
    }

    /// A colour swatch, 24 x 12 with radius 3, shrinking to 18 when narrow.
    pub fn swatch(color: Color32) -> Self {
        Self::new(24.0, 12.0, move |ui, rect| {
            let scale = crate::theme::current_text_scale(ui);
            crate::swatch::paint_swatch(ui, rect, color, 3.0 * scale);
        })
        .shrinks_to(18.0)
    }

    /// A 24 wide line `thickness` points thick (at 100% text). It goes first
    /// when the control is narrow.
    pub fn line(thickness: f32, color: Color32) -> Self {
        Self::new(24.0, 12.0, move |ui, rect| {
            let scale = crate::theme::current_text_scale(ui);
            ui.painter().line_segment(
                [rect.left_center(), rect.right_center()],
                Stroke::new(thickness * scale, color),
            );
        })
    }
}

/// The sample's width at the control's room: `room` is what is left between
/// the text inset and the arrow, `text` the name's width, `gap` the space
/// after the sample, `scale` the text scale. `None` when the sample goes.
pub fn sample_fit(
    room: f32,
    text: f32,
    gap: f32,
    sample: &ControlSample<'_>,
    scale: f32,
) -> Option<f32> {
    let full = sample.width * scale;
    let with_text = if text > 0.0 { gap + text } else { 0.0 };
    if full + with_text <= room {
        return Some(full);
    }
    sample.shrunk.map(|w| w * scale)
}

/// One entry of a [`Dropdown`].
pub struct DropdownOption<'a> {
    /// The text shown for the entry.
    pub text: String,
    /// Optional thumbnail painter, called for the closed control (when this is
    /// the current option) and for the entry's own row or tile.
    pub thumb: Option<ThumbPaint<'a>>,
    /// Extra left indent in points (nested categories).
    pub indent: f32,
    /// Draw the text in italics.
    pub italic: bool,
    /// Tooltip; by default a text that had to be shortened shows in full.
    pub tooltip: Option<String>,
    /// A section heading: a muted, non-selectable row in a list.
    pub heading: bool,
}

impl<'a> DropdownOption<'a> {
    /// A plain text option.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            thumb: None,
            indent: 0.0,
            italic: false,
            tooltip: None,
            heading: false,
        }
    }
    /// A section heading row ("Other"): shown muted, never selectable, skipped
    /// by the keyboard and type-ahead. List layout only.
    pub fn heading(text: impl Into<String>) -> Self {
        Self {
            heading: true,
            ..Self::new(text)
        }
    }
    /// Adds a thumbnail painter.
    pub fn with_thumb(mut self, paint: impl Fn(&Ui, Rect) + 'a) -> Self {
        self.thumb = Some(Box::new(paint));
        self
    }
    /// Indents the row by `points`.
    pub fn indent(mut self, points: f32) -> Self {
        self.indent = points;
        self
    }
    /// Draws the text in italics.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }
    /// Sets the hover tooltip.
    pub fn tooltip(mut self, tip: impl Into<String>) -> Self {
        self.tooltip = Some(tip.into());
        self
    }
}

impl From<&str> for DropdownOption<'_> {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}
impl From<String> for DropdownOption<'_> {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

/// How the options are laid out under the control row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropdownLayout {
    /// One option per row.
    List,
    /// Tiles (thumbnail over name), `columns` per row, each `tile` points.
    Grid {
        /// Tiles per row.
        columns: usize,
        /// Size of one tile in points.
        tile: Vec2,
    },
}

/// Colours and shape of a dropdown, derived from the theme.
#[derive(Clone, Debug, PartialEq)]
pub struct DropdownStyle {
    /// Closed control fill.
    pub control_fill: Color32,
    /// Closed control fill while hovered.
    pub control_fill_hovered: Color32,
    /// Fill of the open box behind the rows.
    pub box_fill: Color32,
    /// Outline of the closed control and of the open box.
    pub border: Color32,
    /// Outline while open.
    pub border_strong: Color32,
    /// Outline while hovered and closed. Equal to `border_strong` except in
    /// the dark well look, where a resting or hovered control has no outline.
    pub border_hover: Color32,
    /// Text and arrow colour.
    pub text: Color32,
    /// Fill of the current selection's row.
    pub selected_fill: Color32,
    /// Fill of the row under the pointer or the keyboard cursor.
    pub hover_fill: Color32,
    /// Focus ring (keyboard focus on the control, cursor row).
    pub focus: Stroke,
    /// Corner radius of the control and the box.
    pub corner_radius: u8,
}

impl DropdownStyle {
    /// Derives the style from egui visuals, which already carry the theme,
    /// with the built-in dark interface colours on a dark theme. Prefer
    /// [`Self::for_ui`] (the published theme's colours) where a `Ui` is at hand.
    pub fn from_visuals(v: &egui::Visuals) -> Self {
        let dark = v
            .dark_mode
            .then(crate::interface_tokens::InterfaceColors::dark_default);
        Self::from_visuals_with(v, dark.as_ref())
    }

    /// [`Self::from_visuals`] with a theme's interface colours (SDB TASK-384):
    /// `Some` gives the dark-well look in those colours, `None` the plain
    /// look derived from `v` (the light theme).
    pub fn from_visuals_with(
        v: &egui::Visuals,
        interface: Option<&crate::interface_tokens::InterfaceColors>,
    ) -> Self {
        let text = v.widgets.inactive.fg_stroke.color;
        let box_fill = v.extreme_bg_color;
        let r = v.widgets.inactive.corner_radius.nw.max(3);
        let mut s = Self {
            control_fill: v.widgets.inactive.weak_bg_fill,
            control_fill_hovered: v.widgets.hovered.weak_bg_fill,
            box_fill,
            border: v.widgets.inactive.bg_stroke.color,
            border_strong: v.widgets.hovered.bg_stroke.color,
            border_hover: v.widgets.hovered.bg_stroke.color,
            text,
            selected_fill: box_fill.lerp_to_gamma(text, 0.36),
            hover_fill: box_fill.lerp_to_gamma(text, 0.11),
            focus: v.selection.stroke,
            corner_radius: r,
        };
        if let Some(c) = interface {
            // Chris, 2026-11-09 theming pass: a closed dropdown is a dark
            // well with no outline (it is a different kind of control from a
            // button chip), brightening a step on hover; only the open box
            // gets a hairline.
            s.control_fill = c.well;
            s.control_fill_hovered = c.well_hover;
            s.border = Color32::TRANSPARENT;
            s.border_hover = Color32::TRANSPARENT;
            s.border_strong = c.outline_hover;
            s.corner_radius = 5;
            s.text = c.text;
        }
        s
    }

    /// The style a dropdown drawn in `ui` uses when its caller sets none: the
    /// **window's theme** (the context's visuals), not `ui`'s local visuals.
    ///
    /// A host often scopes a row with transparent widget chrome so a stock
    /// `DragValue` can sit inside its own field frame (SDB's style managers do,
    /// for every property row). Read from that scope, the dropdown's box fill
    /// (`extreme_bg_color`) and control fill were transparent too, so the open
    /// list drew its rows straight over the rows beneath it (Text Style Manager,
    /// 2026-10-19 review) and the closed control lost its box. One dropdown style
    /// everywhere means the theme decides, not the row it happens to sit in.
    pub fn for_ui(ui: &Ui) -> Self {
        let v = &ui.ctx().global_style().visuals;
        let interface =
            crate::interface_tokens::published_interface_colors(ui.ctx()).or_else(|| {
                v.dark_mode
                    .then_some(crate::interface_tokens::InterfaceColors::DARK)
            });
        Self::from_visuals_with(v, interface.as_ref())
    }

    /// This style with a fully opaque box fill. The open list is a popup over
    /// other content; a translucent fill (a theme colour with alpha, a caller's
    /// override) lets the content beneath show through its rows. Falls back to
    /// the opaque colour of the same hue.
    pub fn with_opaque_box(mut self) -> Self {
        self.box_fill = opaque(self.box_fill);
        // Row highlights are painted over the box, so they may stay translucent.
        self
    }

    /// Takes the control and surface colours from a [`ThemePalette`]'s tokens
    /// (`control.cap_*` for the control, `surface.background` for the box),
    /// with text and focus ring from `v`.
    pub fn from_palette(p: &ThemePalette, v: &egui::Visuals) -> Self {
        let mut s = Self::from_visuals(v);
        if let (Ok(cap), Ok(cap_border), Ok(cap_hot), Ok(surface)) = (
            p.control.cap_background.color32(),
            p.control.cap_border.color32(),
            p.control.cap_border_hovered.color32(),
            p.surface.background.color32(),
        ) {
            s.control_fill = cap;
            s.control_fill_hovered = cap.lerp_to_gamma(s.text, 0.08);
            s.box_fill = surface;
            s.border = cap_border;
            s.border_strong = cap_hot;
            s.border_hover = cap_hot;
            s.selected_fill = surface.lerp_to_gamma(s.text, 0.36);
            s.hover_fill = surface.lerp_to_gamma(s.text, 0.11);
        }
        s
    }
}

/// `c` with full alpha. A fully transparent colour has no hue to keep, so it
/// becomes a neutral dark surface rather than black.
fn opaque(c: Color32) -> Color32 {
    match c.a() {
        255 => c,
        0 => Color32::from_gray(30),
        _ => c.to_opaque(),
    }
}

/// Rows a list shows before it scrolls, unless [`Dropdown::max_popup_height`]
/// says otherwise.
pub const DEFAULT_VISIBLE_ROWS: f32 = 10.0;

/// Widest a list grows to fit its longest option (points); longer names are
/// shortened in the middle.
pub const LONGEST_OPTION_CAP: f32 = 380.0;

/// Which way the open box extends from the control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The box's top edge is the control's top edge; the list is below.
    Down,
    /// The box's bottom edge is the control's bottom edge; the list is above.
    Up,
}

/// Where the open box goes, from [`choose_direction`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Direction the box extends from the control.
    pub direction: Direction,
    /// Height of the box, including the control row. Less than the wanted
    /// height when the list has to scroll.
    pub height: f32,
}

/// Decides which way the open box extends. `control` is the closed control's
/// rectangle, `wanted_height` the full height of the box (control row plus
/// all options), `bounds` the region the box may use (the monitor's work area
/// where a popup can leave its window, otherwise the window's content
/// rectangle) and `min_below` the least height (control row plus about four
/// rows) worth opening downward at.
///
/// Always down while at least `min_below` fits below the control's top edge,
/// shrinking the box (it scrolls) when the whole list does not fit. Only when
/// less than that fits below, and above has more room, does it flip up.
pub fn choose_direction(
    control: Rect,
    wanted_height: f32,
    bounds: Rect,
    min_below: f32,
) -> Placement {
    let below = (bounds.bottom() - control.top()).max(0.0);
    let above = (control.bottom() - bounds.top()).max(0.0);
    let min_below = min_below.max(control.height());
    if wanted_height <= below {
        Placement {
            direction: Direction::Down,
            height: wanted_height,
        }
    } else if below >= min_below || below >= above {
        Placement {
            direction: Direction::Down,
            height: below.max(control.height()),
        }
    } else {
        Placement {
            direction: Direction::Up,
            height: wanted_height.min(above).max(control.height()),
        }
    }
}

/// True while a dropdown of this window is open (or was last frame). Escape
/// handlers that run before the dropdown draws (global cancel, window close)
/// must skip their action while this is true: the dropdown closes itself on
/// that Escape. A stale stamp expires after one frame.
pub fn dropdown_owns_escape(ctx: &egui::Context) -> bool {
    if crate::ribbon::flyout_latched(ctx) {
        return true;
    }
    let now = ctx.cumulative_frame_nr();
    // Take the id before the lock: `open_stamp_id` reads the viewport id,
    // which takes the same lock again.
    let id = open_stamp_id(ctx);
    ctx.memory(|m| m.data.get_temp::<u64>(id))
        .is_some_and(|stamp| stamp.saturating_add(1) >= now)
}

/// Marks a popup of this window as open this frame, so
/// [`dropdown_owns_escape`] holds for any popup that closes on Escape (the
/// font picker uses it too).
pub(crate) fn mark_open(ctx: &egui::Context) {
    let now = ctx.cumulative_frame_nr();
    let id = open_stamp_id(ctx);
    ctx.memory_mut(|m| m.data.insert_temp(id, now));
}

fn open_stamp_id(ctx: &egui::Context) -> Id {
    Id::unique(("spatial_ui_kit_dropdown_open", ctx.viewport_id()))
}

/// Corner radii for a row that may touch the box's top and/or bottom edge.
pub fn row_rounding(radius: u8, touches_top: bool, touches_bottom: bool) -> CornerRadius {
    CornerRadius {
        nw: if touches_top { radius } else { 0 },
        ne: if touches_top { radius } else { 0 },
        sw: if touches_bottom { radius } else { 0 },
        se: if touches_bottom { radius } else { 0 },
    }
}

/// Index of the next option after `from` (wrapping) whose text starts with
/// `typed`, ignoring case. `None` when nothing matches.
pub fn type_ahead(texts: &[&str], from: Option<usize>, typed: char) -> Option<usize> {
    let n = texts.len();
    let typed = typed.to_lowercase().next()?;
    let start = from.map_or(0, |f| f + 1);
    (0..n).map(|k| (start + k) % n).find(|&i| {
        texts[i]
            .chars()
            .next()
            .and_then(|c| c.to_lowercase().next())
            == Some(typed)
    })
}

#[derive(Clone, Default)]
struct State {
    open: bool,
    cursor: Option<usize>,
    /// The cursor is shown only after a key moved it, not while the pointer drives.
    kbd: bool,
    scroll_to_cursor: bool,
    /// Letters typed so far to find an option (forgotten after a pause).
    find: crate::type_find::TypeFind,
    /// Frame number of the last frame the control was drawn.
    seen: u64,
}

/// What [`Dropdown::show`] returns.
pub struct DropdownResponse {
    /// The closed control's response (hover, focus, rect).
    pub response: egui::Response,
    /// The option chosen this frame, if any.
    pub chosen: Option<usize>,
    /// The open box's rectangle, when open (control row included).
    pub popup_rect: Option<Rect>,
    /// Which way the box extends, when open.
    pub direction: Option<Direction>,
}

/// Paints the control row's contents: the row's rect, and whether the box is
/// open (see [`Dropdown::face`]).
pub type FacePaint<'a> = Box<dyn Fn(&Ui, Rect, bool) + 'a>;

/// What a [`Dropdown::custom_body`] can ask of its dropdown.
#[derive(Debug, Default)]
pub struct DropdownBody {
    close: bool,
}

impl DropdownBody {
    /// Closes the box after this frame (a pick was made, "Full Color
    /// Picker..." opened another window).
    pub fn close(&mut self) {
        self.close = true;
    }
}

/// The caller's contents of a custom box, drawn only while it is open.
type CustomBody<'a> = Box<dyn FnOnce(&mut Ui, &mut DropdownBody) + 'a>;

/// Builds the options (and the selected index) only once the list is open.
type LazyOptions<'a> = Box<dyn FnOnce() -> (Vec<DropdownOption<'a>>, Option<usize>) + 'a>;

/// The shared dropdown. Build it, add options, call [`Self::show`].
///
/// ```ignore
/// let out = Dropdown::new("units").options(["mm", "cm", "m"]).selected(Some(i)).show(ui);
/// if let Some(i) = out.chosen { value = i; }
/// ```
pub struct Dropdown<'a> {
    id_salt: Id,
    text: Option<String>,
    italic_text: bool,
    text_color: Option<Color32>,
    followed: bool,
    control_thumb: Option<ThumbPaint<'a>>,
    control_sample: Option<ControlSample<'a>>,
    options: Vec<DropdownOption<'a>>,
    lazy: Option<LazyOptions<'a>>,
    selected: Option<usize>,
    width: Option<f32>,
    min_popup_width: f32,
    truncate: bool,
    layout: DropdownLayout,
    font: Option<FontId>,
    tile_font: Option<FontId>,
    row_height: Option<f32>,
    thumb_side: Option<f32>,
    rect: Option<Rect>,
    max_popup_height: Option<f32>,
    empty_text: String,
    bounds: Option<Rect>,
    style: Option<DropdownStyle>,
    custom: Option<(f32, CustomBody<'a>)>,
    face: Option<FacePaint<'a>>,
}

impl<'a> Dropdown<'a> {
    /// A dropdown with a unique id source.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            text: None,
            italic_text: false,
            text_color: None,
            followed: false,
            control_thumb: None,
            control_sample: None,
            options: Vec::new(),
            lazy: None,
            selected: None,
            width: None,
            min_popup_width: 0.0,
            truncate: false,
            layout: DropdownLayout::List,
            font: None,
            tile_font: None,
            row_height: None,
            thumb_side: None,
            rect: None,
            max_popup_height: None,
            empty_text: "No options".to_owned(),
            bounds: None,
            style: None,
            custom: None,
            face: None,
        }
    }
    /// Text of the closed control; by default the selected option's text.
    pub fn selected_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }
    /// Draws the control's text in italics ("Multiple").
    pub fn italic_text(mut self, italic: bool) -> Self {
        self.italic_text = italic;
        self
    }
    /// Colour of the control row's text (state colour, e.g. an active mode).
    pub fn text_color(mut self, color: Color32) -> Self {
        self.text_color = Some(color);
        self
    }
    /// The value follows its category or style: the control's text is the
    /// theme's followed gray (see [`crate::followed`]), at least 4.5 to 1 on
    /// the closed control's fill, at rest and hovered; open, it is full text
    /// color. A `text_color` set on the dropdown wins. Clear it when the value
    /// is set on its own.
    pub fn followed(mut self, followed: bool) -> Self {
        self.followed = followed;
        self
    }
    /// Thumbnail for the control row (closed and open) when it should differ
    /// from the selected option's, e.g. an inherited value that is not itself
    /// an option.
    pub fn control_thumb(mut self, paint: impl Fn(&Ui, Rect) + 'a) -> Self {
        self.control_thumb = Some(Box::new(paint));
        self
    }
    /// A swatch or line before the control's text, which gives way when the
    /// control is narrow (see [`ControlSample`]). A cut name shows in full in
    /// the control's hint.
    pub fn control_sample(mut self, sample: ControlSample<'a>) -> Self {
        self.control_sample = Some(sample);
        self
    }
    /// Adds one option.
    pub fn option(mut self, option: impl Into<DropdownOption<'a>>) -> Self {
        self.options.push(option.into());
        self
    }
    /// Adds options.
    pub fn options<I>(mut self, options: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<DropdownOption<'a>>,
    {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }
    /// Index of the current option (highlighted, shown first in a list).
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    /// Minimum width of the control (the box matches it).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// The box is at least this wide even when the control is narrower.
    pub fn min_popup_width(mut self, width: f32) -> Self {
        self.min_popup_width = width;
        self
    }
    /// Keep the control at `width` and shorten its text instead of widening.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
    /// Lay the options out as a grid of tiles.
    pub fn grid(mut self, columns: usize, tile: Vec2) -> Self {
        self.layout = DropdownLayout::Grid {
            columns: columns.max(1),
            tile,
        };
        self
    }
    /// Font for the control and the rows (default: the button font).
    pub fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }
    /// Font for tile names in grid mode (default: the control's font).
    pub fn tile_font(mut self, font: FontId) -> Self {
        self.tile_font = Some(font);
        self
    }
    /// Height of one list row (default: from the font).
    pub fn row_height(mut self, h: f32) -> Self {
        self.row_height = Some(h);
        self
    }
    /// Side of the square thumbnail in the control and in list rows.
    pub fn thumb_side(mut self, side: f32) -> Self {
        self.thumb_side = Some(side);
        self
    }
    /// Place the control at an explicit rectangle instead of allocating one.
    pub fn at_rect(mut self, rect: Rect) -> Self {
        self.rect = Some(rect);
        self
    }
    /// Tallest the box grows before its options scroll.
    pub fn max_popup_height(mut self, h: f32) -> Self {
        self.max_popup_height = Some(h);
        self
    }
    /// Message shown when there are no options.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = text.into();
        self
    }
    /// Region the open box must fit in (default: the window's content
    /// rectangle). See [`choose_direction`].
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }
    /// Overrides the theme-derived style.
    pub fn style(mut self, style: DropdownStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// The caller paints the control row's contents: `paint(ui, rect,
    /// open)` is called for the closed control and, while open, for the
    /// box's top row, and the kit paints no text, thumbnail or arrow in
    /// either. The fill, outline, hover and focus looks, hit area, keys and
    /// click-to-close stay the kit's. For controls that keep their own face
    /// open and closed (SDB's Properties pods: label left, preview right).
    pub fn face(mut self, paint: impl Fn(&Ui, Rect, bool) + 'a) -> Self {
        self.face = Some(Box::new(paint));
        self
    }

    /// Fills the box below the control row with `body` instead of options
    /// (see "Custom contents" above). `height` is the body's natural height:
    /// the box asks for it and scrolls the body when less fits. `body` runs
    /// only while the box is open, inside it, at the box's width; give the
    /// closed control its text with [`Self::selected_text`] (and
    /// [`Self::control_thumb`]). Options added as well are ignored.
    pub fn custom_body(
        mut self,
        height: f32,
        body: impl FnOnce(&mut Ui, &mut DropdownBody) + 'a,
    ) -> Self {
        self.custom = Some((height.max(0.0), Box::new(body)));
        self
    }

    /// Shows the dropdown over `items` and returns the item chosen this frame.
    /// `label` names each item and `is_current` marks the current one (shown
    /// on top, highlighted). The convenience form for a list of values (enum
    /// variants, units) where the caller maps the pick back to the value.
    pub fn show_items<T: Clone>(
        mut self,
        ui: &mut Ui,
        items: impl IntoIterator<Item = T>,
        label: impl Fn(&T) -> String,
        is_current: impl Fn(&T) -> bool,
    ) -> Option<T> {
        let items: Vec<T> = items.into_iter().collect();
        self.selected = items.iter().position(&is_current);
        self.options
            .extend(items.iter().map(|t| DropdownOption::new(label(t))));
        self.show(ui).chosen.map(|i| items[i].clone())
    }

    /// [`Self::show_items`] for editing a value in place: shows the dropdown
    /// over `items`, writes a different pick into `value` and returns whether
    /// it changed.
    pub fn show_value<T: Clone + PartialEq>(
        self,
        ui: &mut Ui,
        value: &mut T,
        items: impl IntoIterator<Item = T>,
        label: impl Fn(&T) -> String,
    ) -> bool {
        let current = value.clone();
        match self.show_items(ui, items, label, |t| *t == current) {
            Some(t) if t != current => {
                *value = t;
                true
            }
            _ => false,
        }
    }

    /// Supplies the options only when the list is open, so a closed dropdown
    /// costs no allocation: `build` returns the options and the index of the
    /// current one. Give the closed control its text with
    /// [`Self::selected_text`] (and [`Self::control_thumb`] for a thumbnail).
    pub fn lazy_options(
        mut self,
        build: impl FnOnce() -> (Vec<DropdownOption<'a>>, Option<usize>) + 'a,
    ) -> Self {
        self.lazy = Some(Box::new(build));
        self
    }

    /// [`Self::show_items`] with the item list built only when open. Returns
    /// the dropdown's response and the item chosen this frame.
    pub fn show_items_lazy<T: Clone + 'a>(
        mut self,
        ui: &mut Ui,
        items: impl FnOnce() -> Vec<T> + 'a,
        label: impl Fn(&T) -> String + 'a,
        is_current: impl Fn(&T) -> bool + 'a,
    ) -> (DropdownResponse, Option<T>) {
        let store: std::rc::Rc<std::cell::RefCell<Vec<T>>> = Default::default();
        let sink = store.clone();
        self.lazy = Some(Box::new(move || {
            let items = items();
            let selected = items.iter().position(&is_current);
            let options = items
                .iter()
                .map(|t| DropdownOption::new(label(t)))
                .collect();
            *sink.borrow_mut() = items;
            (options, selected)
        }));
        let out = self.show(ui);
        let picked = out.chosen.and_then(|i| store.borrow().get(i).cloned());
        (out, picked)
    }

    fn materialise(&mut self) {
        if let Some(build) = self.lazy.take() {
            let (options, selected) = build();
            self.options.extend(options);
            if selected.is_some() {
                self.selected = selected;
            }
        }
    }

    /// Draws the control and, while open, the box. Returns the choice made
    /// this frame.
    pub fn show(mut self, ui: &mut Ui) -> DropdownResponse {
        let id = ui.make_persistent_id(self.id_salt);
        let enabled = ui.is_enabled();
        let now = ui.ctx().cumulative_frame_nr();
        let mut st: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let custom_h = self.custom.as_ref().map(|(h, _)| *h);
        let mut custom = self.custom.take();
        if custom_h.is_some() {
            self.options.clear();
            self.lazy = None;
            self.selected = None;
            self.layout = DropdownLayout::List;
        }
        // Closed when disabled, or when the control was not drawn for a frame
        // (its panel closed or scrolled away while the list was open).
        if st.open && (!enabled || now > st.seen.saturating_add(1)) {
            st.open = false;
        }
        st.seen = now;
        if st.open {
            self.materialise();
        }
        // The corner radius scales with the text (5 at 100%).
        let text_scale = crate::theme::current_text_scale(ui);
        let mut style = self
            .style
            .clone()
            .unwrap_or_else(|| DropdownStyle::for_ui(ui))
            .with_opaque_box();
        style.corner_radius = (f32::from(style.corner_radius) * text_scale).round() as u8;
        let font = self
            .font
            .clone()
            .unwrap_or_else(|| crate::spacing::row_text_font(ui));
        let n = self.options.len();
        let selected = self.selected.filter(|&s| s < n);
        let list_mode = self.layout == DropdownLayout::List;
        let row_h = self
            .row_height
            .unwrap_or_else(|| ui.spacing().interact_size.y.max(font.size + 8.0));
        let ctrl_h = self
            .rect
            .map(|r| r.height())
            .unwrap_or_else(|| crate::spacing::row_control_height(ui, &font));
        let thumb_side = self.thumb_side.unwrap_or(ctrl_h - 6.0).min(row_h - 2.0);
        // The text inset and the arrow's room scale with the text (8 and 22
        // at 100%: the arrow's centre sits 11 in from the right).
        let pad = 8.0 * text_scale;
        let arrow_w = 22.0 * text_scale;

        let text = self
            .text
            .clone()
            .or_else(|| selected.map(|s| self.options[s].text.clone()))
            .unwrap_or_default();
        let has_header_thumb = list_mode
            && (self.control_thumb.is_some()
                || selected.is_some_and(|s| self.options[s].thumb.is_some()));
        let text_w = ui
            .painter()
            .layout_no_wrap(text.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let thumb_w = if has_header_thumb {
            thumb_side + 6.0
        } else {
            0.0
        } + self
            .control_sample
            .as_ref()
            .map_or(0.0, |c| (c.width + 6.0) * text_scale);
        let natural_w = pad + thumb_w + text_w + arrow_w;

        let control = match self.rect {
            Some(r) => r,
            None => {
                let base = self.width.unwrap_or(ui.spacing().combo_width);
                let w = if self.truncate {
                    base
                } else {
                    base.max(natural_w)
                };
                ui.allocate_space(Vec2::new(w, ctrl_h)).1
            }
        };
        let response = ui.interact(
            control,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, enabled, &text));
        let mut chosen = None;

        let mut just_opened = false;
        if enabled && response.clicked() && !st.open {
            just_opened = true;
            st.open = true;
            st.kbd = false;
            response.request_focus();
            self.materialise();
        }
        // Options are known now (built lazily on the frame that opens).
        let n = self.options.len();
        let selected = self.selected.filter(|&s| s < n);
        let header_is_option = list_mode && selected.is_some();
        if just_opened {
            st.cursor = selected;
        }
        // A cursor left over from a longer list, or on a heading, is dropped.
        if st.cursor.is_some_and(|c| c >= n || self.options[c].heading) {
            st.cursor = None;
        }
        let header_thumb = if list_mode {
            self.control_thumb
                .as_ref()
                .or_else(|| selected.and_then(|s| self.options[s].thumb.as_ref()))
        } else {
            None
        };

        // Geometry of the open box.
        let bounds = self.bounds.unwrap_or_else(|| ui.ctx().content_rect());
        let others: Vec<usize> = if header_is_option {
            (0..n).filter(|&i| Some(i) != selected).collect()
        } else {
            (0..n).collect()
        };
        let (cols, tile) = match self.layout {
            DropdownLayout::Grid { columns, tile } => (columns, tile),
            DropdownLayout::List => (1, Vec2::ZERO),
        };
        let grid_gap = 4.0;
        let grid_pad = 4.0;
        let body_h = if let Some(h) = custom_h {
            h
        } else if n == 0 {
            row_h
        } else if list_mode {
            others.len() as f32 * row_h
        } else {
            let rows = n.div_ceil(cols);
            2.0 * grid_pad + rows as f32 * tile.y + (rows.saturating_sub(1)) as f32 * grid_gap
        };
        let grid_w = if list_mode {
            0.0
        } else {
            2.0 * grid_pad + cols as f32 * tile.x + (cols - 1) as f32 * grid_gap + 2.0
        };
        let longest = if st.open && list_mode {
            let mut w = 0.0f32;
            for o in &self.options {
                let tw = ui
                    .painter()
                    .layout_no_wrap(o.text.clone(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                let thumb = if o.thumb.is_some() {
                    thumb_side + 6.0
                } else {
                    0.0
                };
                w = w.max(2.0 * pad + o.indent + thumb + tw + 2.0);
            }
            w.min(LONGEST_OPTION_CAP)
        } else {
            0.0
        };
        let popup_w = control
            .width()
            .max(self.min_popup_width)
            .max(grid_w)
            .max(longest);
        // A list shows at most `DEFAULT_VISIBLE_ROWS` rows and scrolls beyond
        // that, so a long list still opens downward where a short window could
        // not hold it whole; a grid is capped by its caller.
        let cap = self.max_popup_height.unwrap_or(if custom_h.is_some() {
            f32::INFINITY
        } else if list_mode {
            ctrl_h + DEFAULT_VISIBLE_ROWS * row_h + 1.0
        } else {
            f32::INFINITY
        });
        let wanted = (ctrl_h + body_h + 1.0).min(cap.max(ctrl_h + row_h));
        let min_below = ctrl_h
            + if let Some(h) = custom_h {
                h.min(4.0 * row_h)
            } else if list_mode {
                4.0 * row_h
            } else {
                tile.y + 2.0 * grid_pad
            }
            + 1.0;
        let placement = choose_direction(control, wanted, bounds, min_below);
        let up = placement.direction == Direction::Up;
        let mut x = control.left();
        if x + popup_w > bounds.right() {
            x = (bounds.right() - popup_w).max(bounds.left());
        }
        let box_rect = if up {
            Rect::from_min_max(
                Pos2::new(x, control.bottom() - placement.height),
                Pos2::new(x + popup_w, control.bottom()),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(x, control.top()),
                Vec2::new(popup_w, placement.height),
            )
        };
        let header_rect = if up {
            Rect::from_min_size(
                Pos2::new(x, control.bottom() - ctrl_h),
                Vec2::new(popup_w, ctrl_h),
            )
        } else {
            Rect::from_min_size(box_rect.min, Vec2::new(popup_w, ctrl_h))
        };
        let body_rect = if up {
            Rect::from_min_max(
                Pos2::new(x, box_rect.top() + 1.0),
                Pos2::new(x + popup_w, header_rect.top()),
            )
        } else {
            Rect::from_min_max(
                Pos2::new(x, header_rect.bottom()),
                Pos2::new(x + popup_w, box_rect.bottom() - 1.0),
            )
        };

        // Visual (top to bottom) order of list rows, header included when it
        // is the current option.
        // Reading order both ways: a list that flips up keeps its options in
        // the same top-to-bottom order as one that opens down (the current one
        // stays highlighted in the control row, now at the bottom). Mirroring
        // them made the Text Style Manager's Leader Attachment list read
        // "Bottom of text" first (2026-10-19 review).
        let visual_rows = others.clone();
        let nav: Vec<usize> = if list_mode {
            let mut v: Vec<usize> = visual_rows
                .iter()
                .copied()
                .filter(|&i| !self.options[i].heading)
                .collect();
            if let Some(s) = selected {
                if up {
                    v.push(s);
                } else {
                    v.insert(0, s);
                }
            }
            v
        } else {
            (0..n).collect()
        };

        // Keyboard. (Not on the frame that opened it: the Enter or Space that
        // opened it is still in this frame's input.)
        // A custom box: Esc or a press outside closes it. Its body may hold
        // focus (a slider, a field), so the control's focus is not required.
        if st.open && !just_opened && custom_h.is_some() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                st.open = false;
            }
            if st.open && ui.input(|i| i.pointer.any_pressed()) {
                if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                    if !box_rect.contains(p) {
                        st.open = false;
                    }
                }
            }
        }
        if st.open && !just_opened && custom_h.is_none() {
            // Keys act only while the control has focus. A press or hover in
            // the box keeps (re-takes) it; focus moved elsewhere closes the list.
            let pointer_in = ui
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| box_rect.contains(p));
            if !response.has_focus() {
                if pointer_in {
                    response.request_focus();
                } else {
                    st.open = false;
                }
            }
        }
        if st.open && !just_opened && custom_h.is_none() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
            let (down_k, up_k, left_k, right_k, home_k, end_k, enter_k, space_k, esc_k, typed) = ui
                .input_mut(|i| {
                    let m = Modifiers::NONE;
                    let typed: String = i
                        .events
                        .iter()
                        .filter_map(|e| match e {
                            Event::Text(t) => Some(t.as_str()),
                            _ => None,
                        })
                        .collect();
                    (
                        i.consume_key(m, Key::ArrowDown),
                        i.consume_key(m, Key::ArrowUp),
                        i.consume_key(m, Key::ArrowLeft),
                        i.consume_key(m, Key::ArrowRight),
                        i.consume_key(m, Key::Home),
                        i.consume_key(m, Key::End),
                        i.consume_key(m, Key::Enter),
                        i.consume_key(m, Key::Space),
                        i.consume_key(m, Key::Escape),
                        typed,
                    )
                });
            let before = st.cursor;
            if list_mode {
                if down_k {
                    st.cursor = crate::list_nav::step(&nav, st.cursor, 1);
                }
                if up_k {
                    st.cursor = crate::list_nav::step(&nav, st.cursor, -1);
                }
                if home_k {
                    st.cursor = nav.first().copied();
                }
                if end_k {
                    st.cursor = nav.last().copied();
                }
            } else if n > 0 {
                let cur = st.cursor.unwrap_or(0) as isize;
                let mut next = None;
                let c = cols as isize;
                if st.cursor.is_none() && (down_k || up_k || left_k || right_k) {
                    next = Some(0);
                } else if down_k {
                    next = Some((cur + c).min(n as isize - 1));
                } else if up_k {
                    next = Some((cur - c).max(0));
                } else if right_k {
                    next = Some((cur + 1).min(n as isize - 1));
                } else if left_k {
                    next = Some((cur - 1).max(0));
                } else if home_k {
                    next = Some(0);
                } else if end_k {
                    next = Some(n as isize - 1);
                }
                if let Some(nx) = next {
                    st.cursor = Some(nx as usize);
                }
            }
            let now = ui.input(|i| i.time);
            if st.find.feed(&typed, now) {
                let texts: Vec<&str> = self
                    .options
                    .iter()
                    .map(|o| if o.heading { "" } else { o.text.as_str() })
                    .collect();
                if let Some(i) = st.find.find(&texts, st.cursor) {
                    st.cursor = Some(i);
                }
            }
            if st.cursor != before {
                st.kbd = true;
                st.scroll_to_cursor = true;
            }
            if esc_k {
                st.open = false;
            } else if enter_k || space_k {
                match st.cursor {
                    Some(c) if header_is_option && Some(c) == selected => st.open = false,
                    Some(c) => {
                        chosen = Some(c);
                        st.open = false;
                    }
                    None => st.open = false,
                }
            }
            // A press outside both the box and the control closes it.
            if st.open && ui.input(|i| i.pointer.any_pressed()) {
                if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                    if !box_rect.contains(p) {
                        st.open = false;
                    }
                }
            }
            if ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                st.kbd = false;
            }
        }

        // The closed face is always painted; when open the box covers it.
        let focus = response.has_focus();
        let followed_text = if self.followed {
            crate::followed::followed_ink_over(
                ui,
                &[style.control_fill, style.control_fill_hovered],
            )
        } else {
            style.text
        };
        {
            let fill = if response.hovered() && enabled {
                style.control_fill_hovered
            } else {
                style.control_fill
            };
            let r = style.corner_radius;
            ui.painter().rect_filled(control, r, fill);
            let face = Face {
                text: &text,
                italic: self.italic_text,
                font: &font,
                color: if enabled {
                    self.text_color.unwrap_or(followed_text)
                } else {
                    style.text.gamma_multiply(0.6)
                },
                thumb: header_thumb,
                sample: self.control_sample.as_ref(),
                scale: text_scale,
                thumb_side,
                arrow: Some(false),
                pad,
                arrow_w,
                arrow_color: arrow_color(ui, style.text),
            };
            match &self.face {
                Some(paint) => paint(ui, control, false),
                None => {
                    let shown = paint_face(ui, control, &face);
                    if face.sample.is_some() && shown != text && !st.open {
                        crate::tooltips::ResponseTooltipExt::hover_hint(
                            response.clone(),
                            text.clone(),
                        );
                    }
                }
            }
            // The one control outline (Chris, 2026-12-12): the number field's
            // 1 point line, drawn last so the face never covers it. Open and
            // hovered keep their own stronger outline where the style has one.
            let rest = crate::sketch::control_line(ui);
            let stroke = if st.open {
                style.border_strong
            } else if response.hovered() && enabled && style.border_hover != Color32::TRANSPARENT {
                style.border_hover
            } else {
                rest
            };
            ui.painter()
                .rect_stroke(control, r, Stroke::new(1.0, stroke), StrokeKind::Inside);
            if focus && !st.open {
                ui.painter().rect_stroke(
                    control.expand(1.0),
                    r + 1,
                    style.focus,
                    StrokeKind::Outside,
                );
            }
        }

        let mut popup_rect = None;
        if st.open {
            popup_rect = Some(box_rect);
            let mut close = false;
            let mut hovered_any = None;
            let viewport_rect = ui.ctx().content_rect();
            let parent_layer = ui.layer_id();
            let shown = egui::Area::new(id.with("box"))
                .order(crate::layers::popup_order(parent_layer))
                // A list appears solid at once: egui fades a new area in, and a
                // screenshot or a quick look caught it see-through (Reviewer,
                // 2026-12-06, the internal units dialog).
                .fade_in(false)
                .fixed_pos(box_rect.min)
                .constrain(false)
                .sense(Sense::hover())
                .show(ui.ctx(), |pui| {
                    // A dropdown is a floating popup, so it must escape the
                    // caller's panel/scroll-area clip while remaining inside
                    // the native viewport. Intersecting with the inherited
                    // clip cut off long lists at the bottom of Properties.
                    pui.set_clip_rect(box_rect.expand(2.0).intersect(viewport_rect));
                    let r = style.corner_radius;
                    let ri = r.saturating_sub(1);
                    pui.painter().rect_filled(box_rect, r, style.box_fill);

                    // Header row: the control itself, at the box's edge.
                    let inner_header = header_rect.shrink(1.0);
                    let h_resp = pui.interact(header_rect, id.with("header"), Sense::CLICK);
                    let has_body = custom_h.is_some()
                        || (n > 0 && (!list_mode || !others.is_empty() || !header_is_option));
                    let head_round = row_rounding(ri, !up || !has_body, up || !has_body);
                    if header_is_option || !list_mode {
                        pui.painter()
                            .rect_filled(inner_header, head_round, style.selected_fill);
                    } else if h_resp.hovered() {
                        pui.painter()
                            .rect_filled(inner_header, head_round, style.hover_fill);
                    }
                    if header_is_option && st.kbd && st.cursor == selected && focus {
                        pui.painter().rect_stroke(
                            inner_header,
                            head_round,
                            style.focus,
                            StrokeKind::Inside,
                        );
                    }
                    let face = Face {
                        text: &text,
                        italic: self.italic_text,
                        font: &font,
                        // Open, the control is a chooser: full text color.
                        color: self.text_color.unwrap_or(style.text),
                        thumb: header_thumb,
                        sample: self.control_sample.as_ref(),
                        scale: text_scale,
                        thumb_side,
                        arrow: Some(true),
                        pad,
                        arrow_w,
                        arrow_color: arrow_color(pui, style.text),
                    };
                    match &self.face {
                        Some(paint) => paint(pui, header_rect, true),
                        None => {
                            paint_face(pui, header_rect, &face);
                        }
                    }
                    h_resp.widget_info(|| {
                        WidgetInfo::selected(Role::Button, true, header_is_option, &text)
                    });
                    if h_resp.clicked() {
                        close = true;
                    }

                    // Body.
                    let mut body = pui.new_child(
                        UiBuilder::new()
                            .max_rect(body_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    body.set_clip_rect(body_rect.intersect(pui.clip_rect()));
                    let visible_h = body_rect.height();
                    if let Some((_, paint)) = custom.take() {
                        // The caller's own contents, at the box's width; a
                        // scrollbar only when the body does not fit.
                        egui::ScrollArea::vertical()
                            .id_salt(id.with("scroll"))
                            .max_height(visible_h)
                            .auto_shrink([false, false])
                            .stick_to_bottom(up)
                            .show(&mut body, |sui| {
                                let mut ctl = DropdownBody::default();
                                paint(sui, &mut ctl);
                                if ctl.close {
                                    close = true;
                                }
                            });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt(id.with("scroll"))
                            .max_height(visible_h)
                            // A scrollable dropdown needs an always-visible cue;
                            // relying on the platform's hover-only scrollbar made
                            // the remainder of long choice lists look unavailable.
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .auto_shrink([false, false])
                            // Opening upward, the options nearest the control are at
                            // the bottom: start there.
                            .stick_to_bottom(up)
                            .show(&mut body, |sui| {
                                sui.spacing_mut().item_spacing = Vec2::ZERO;
                                if n == 0 {
                                    let (rect, _) = sui.allocate_exact_size(
                                        Vec2::new(popup_w - 2.0, row_h),
                                        Sense::hover(),
                                    );
                                    sui.painter().text(
                                        Pos2::new(rect.left() + pad, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &self.empty_text,
                                        font.clone(),
                                        style.text.gamma_multiply(0.6),
                                    );
                                } else if list_mode {
                                    let m = visual_rows.len();
                                    for (k, &i) in visual_rows.iter().enumerate() {
                                        let opt = &self.options[i];
                                        if opt.heading {
                                            let (rect, _) = sui.allocate_exact_size(
                                                Vec2::new(popup_w - 2.0, row_h),
                                                Sense::hover(),
                                            );
                                            sui.painter().text(
                                                Pos2::new(rect.left() + pad + 1.0, rect.center().y),
                                                Align2::LEFT_CENTER,
                                                &opt.text,
                                                FontId::proportional((font.size * 0.85).max(8.0)),
                                                style.text.gamma_multiply(0.55),
                                            );
                                            continue;
                                        }
                                        let (rect, row) = sui.allocate_exact_size(
                                            Vec2::new(popup_w - 2.0, row_h),
                                            Sense::CLICK,
                                        );
                                        let rect = rect.translate(Vec2::new(1.0, 0.0));
                                        let round =
                                            row_rounding(ri, up && k == 0, !up && k == m - 1);
                                        let is_cursor = st.kbd && st.cursor == Some(i);
                                        if row.hovered() {
                                            hovered_any = Some(i);
                                        }
                                        if row.hovered() || is_cursor {
                                            sui.painter().rect_filled(
                                                rect,
                                                round,
                                                style.hover_fill,
                                            );
                                        }
                                        if is_cursor && focus {
                                            sui.painter().rect_stroke(
                                                rect,
                                                round,
                                                style.focus,
                                                StrokeKind::Inside,
                                            );
                                        }
                                        if is_cursor && st.scroll_to_cursor {
                                            sui.scroll_to_rect(rect, None);
                                        }
                                        let mut left = rect.left() + pad + opt.indent;
                                        if let Some(paint) = &opt.thumb {
                                            let t = Rect::from_min_size(
                                                Pos2::new(left, rect.center().y - thumb_side / 2.0),
                                                Vec2::splat(thumb_side),
                                            );
                                            paint(sui, t);
                                            left = t.right() + 6.0;
                                        }
                                        let shown = paint_text(
                                            sui,
                                            Pos2::new(left, rect.center().y),
                                            rect.right() - left - pad,
                                            &opt.text,
                                            opt.italic,
                                            &font,
                                            style.text,
                                        );
                                        row.widget_info(|| {
                                            WidgetInfo::selected(
                                                Role::Button,
                                                true,
                                                false,
                                                &opt.text,
                                            )
                                        });
                                        let row = if let Some(tip) = &opt.tooltip {
                                            row.on_hover_text(tip)
                                        } else if shown != opt.text {
                                            row.on_hover_text(&opt.text)
                                        } else {
                                            row
                                        };
                                        if row.clicked() {
                                            chosen = Some(i);
                                            close = true;
                                        }
                                    }
                                } else {
                                    let rows = n.div_ceil(cols);
                                    let grid_h = 2.0 * grid_pad
                                        + rows as f32 * tile.y
                                        + (rows.saturating_sub(1)) as f32 * grid_gap;
                                    let (area, _) = sui.allocate_exact_size(
                                        Vec2::new(popup_w - 2.0, grid_h),
                                        Sense::hover(),
                                    );
                                    let origin = area.min + Vec2::new(grid_pad + 1.0, grid_pad);
                                    for (i, opt) in self.options.iter().enumerate() {
                                        let (cx, cy) = (i % cols, i / cols);
                                        let tr = Rect::from_min_size(
                                            origin
                                                + Vec2::new(
                                                    cx as f32 * (tile.x + grid_gap),
                                                    cy as f32 * (tile.y + grid_gap),
                                                ),
                                            tile,
                                        );
                                        let resp =
                                            sui.interact(tr, id.with(("tile", i)), Sense::CLICK);
                                        let is_cur = Some(i) == selected;
                                        let is_cursor = st.kbd && st.cursor == Some(i);
                                        if resp.hovered() {
                                            hovered_any = Some(i);
                                        }
                                        if is_cur {
                                            sui.painter().rect_filled(tr, 4.0, style.selected_fill);
                                        } else if resp.hovered() || is_cursor {
                                            sui.painter().rect_filled(tr, 4.0, style.hover_fill);
                                        }
                                        if is_cur || is_cursor {
                                            let stroke = if is_cursor && focus {
                                                style.focus
                                            } else {
                                                Stroke::new(1.5, style.text.gamma_multiply(0.85))
                                            };
                                            sui.painter().rect_stroke(
                                                tr,
                                                4.0,
                                                stroke,
                                                StrokeKind::Inside,
                                            );
                                        }
                                        if is_cursor && st.scroll_to_cursor {
                                            sui.scroll_to_rect(tr, None);
                                        }
                                        let tfont = self.tile_font.as_ref().unwrap_or(&font);
                                        let label_h = tfont.size + 6.0;
                                        if let Some(paint) = &opt.thumb {
                                            let t = Rect::from_min_max(
                                                tr.min + Vec2::splat(3.0),
                                                Pos2::new(tr.right() - 3.0, tr.bottom() - label_h),
                                            );
                                            paint(sui, t);
                                            paint_text_centered(
                                                sui,
                                                Rect::from_min_max(
                                                    Pos2::new(
                                                        tr.left() + 2.0,
                                                        tr.bottom() - label_h,
                                                    ),
                                                    Pos2::new(tr.right() - 2.0, tr.bottom()),
                                                ),
                                                &opt.text,
                                                tfont,
                                                style.text,
                                            );
                                        } else {
                                            paint_text_centered(
                                                sui,
                                                tr.shrink2(Vec2::new(2.0, 0.0)),
                                                &opt.text,
                                                tfont,
                                                style.text,
                                            );
                                        }
                                        resp.widget_info(|| {
                                            WidgetInfo::selected(
                                                Role::Button,
                                                true,
                                                is_cur,
                                                &opt.text,
                                            )
                                        });
                                        let resp = resp.on_hover_text(
                                            opt.tooltip.as_deref().unwrap_or(&opt.text),
                                        );
                                        if resp.clicked() {
                                            chosen = Some(i);
                                            close = true;
                                        }
                                    }
                                }
                            });
                    }
                    // The body is drawn in child uis, which do not grow the
                    // Area: without this it registered no size, so the box was
                    // no hit target and the wheel scrolled the page behind it
                    // (Coder-4, 2026-12-05).
                    pui.expand_to_include_rect(box_rect);
                    // Outline last, so rows never poke past the rounded corners.
                    pui.painter().rect_stroke(
                        box_rect,
                        r,
                        Stroke::new(1.0, style.border_strong),
                        StrokeKind::Inside,
                    );
                });
            crate::layers::keep_above(ui.ctx(), parent_layer, shown.response.layer_id);
            let _ = hovered_any;
            st.scroll_to_cursor = false;
            if close {
                st.open = false;
            }
        }
        if chosen.is_some() {
            st.open = false;
        }
        let mut response = response;
        if chosen.is_some() {
            response.mark_changed();
        }
        let direction = popup_rect.map(|_| placement.direction);
        if st.open {
            mark_open(ui.ctx());
        }
        ui.data_mut(|d| d.insert_temp(id, st));
        DropdownResponse {
            response,
            chosen,
            popup_rect,
            direction,
        }
    }
}

struct Face<'a, 'b> {
    text: &'a str,
    italic: bool,
    font: &'a FontId,
    color: Color32,
    thumb: Option<&'b ThumbPaint<'b>>,
    sample: Option<&'b ControlSample<'b>>,
    scale: f32,
    thumb_side: f32,
    /// `Some(open)`: draw the arrow, pointing up when open.
    arrow: Option<bool>,
    pad: f32,
    arrow_w: f32,
    /// Chevron colour: muted in the dark well look, the text colour otherwise.
    arrow_color: Color32,
}

/// Paints the control row: thumbnail or sample, text, arrow. Returns the text
/// actually painted.
fn paint_face(ui: &Ui, rect: Rect, face: &Face<'_, '_>) -> String {
    let mut left = rect.left() + face.pad;
    if let Some(paint) = face.thumb {
        let t = Rect::from_min_size(
            Pos2::new(left, rect.center().y - face.thumb_side / 2.0),
            Vec2::splat(face.thumb_side),
        );
        paint(ui, t);
        left = t.right() + 6.0;
    }
    if let Some(sample) = face.sample {
        let gap = 6.0 * face.scale;
        let text_w = ui
            .painter()
            .layout_no_wrap(
                face.text.to_owned(),
                face.font.clone(),
                Color32::PLACEHOLDER,
            )
            .size()
            .x;
        let room = rect.right() - left - face.arrow_w;
        if let Some(w) = sample_fit(room, text_w, gap, sample, face.scale) {
            let r = Rect::from_min_size(
                Pos2::new(left, rect.center().y - sample.height * face.scale / 2.0),
                Vec2::new(w, sample.height * face.scale),
            );
            (sample.paint)(ui, r);
            left = r.right() + gap;
        }
    }
    let avail = rect.right() - left - face.arrow_w;
    let shown = paint_text(
        ui,
        Pos2::new(left, rect.center().y),
        avail,
        face.text,
        face.italic,
        face.font,
        face.color,
    );
    if let Some(open) = face.arrow {
        paint_arrow(
            ui,
            Pos2::new(rect.right() - face.arrow_w * 0.5, rect.center().y),
            open,
            face.arrow_color,
        );
    }
    shown
}

/// The control's arrow centred on `c`, pointing up while the list is open.
pub(crate) fn paint_arrow(ui: &Ui, c: Pos2, open: bool, color: Color32) {
    crate::glyphs::chevron(
        ui.painter(),
        Rect::from_center_size(c, Vec2::splat(12.0 * crate::theme::current_text_scale(ui))),
        if open {
            crate::glyphs::Dir::Up
        } else {
            crate::glyphs::Dir::Down
        },
        color,
    );
}

/// Left-aligned, vertically centred at `pos`, middle-shortened to `max_w`.
/// Returns the text actually painted.
pub(crate) fn paint_text(
    ui: &Ui,
    pos: Pos2,
    max_w: f32,
    text: &str,
    italic: bool,
    font: &FontId,
    color: Color32,
) -> String {
    let shown = truncate_middle_with(text, max_w.max(0.0), |s| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    });
    let galley = layout(ui, &shown, italic, font, color);
    // Centred by the lowercase middle, not the line box (Chris, 2026-12-12).
    // Centred by what is in it: its digits, its lowercase letters, or the mark.
    let top = crate::text_centre::line_top_for_text(ui, font, &shown, pos.y);
    ui.painter().galley(Pos2::new(pos.x, top), galley, color);
    shown
}

fn paint_text_centered(ui: &Ui, rect: Rect, text: &str, font: &FontId, color: Color32) {
    let shown = truncate_middle_with(text, rect.width(), |s| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    });
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        shown,
        font.clone(),
        color,
    );
}

fn layout(
    ui: &Ui,
    text: &str,
    italic: bool,
    font: &FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    if italic {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color,
                italics: true,
                ..Default::default()
            },
        );
        ui.painter().layout_job(job)
    } else {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), color)
    }
}

#[cfg(test)]
mod sample_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod tests;

/// The chevron colour: the theme's muted text tier on the dark well, else the text colour.
fn arrow_color(ui: &Ui, text: Color32) -> Color32 {
    crate::interface_tokens::theme_colors(ui).map_or(text, |c| c.text_muted)
}

#[cfg(test)]
mod lock_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// `dropdown_owns_escape` runs inside frames while another thread keeps
    /// asking for repaints on the same context, which takes the context's
    /// write lock. Before the fix it re-entered the read lock through
    /// `viewport_id` while holding it, so this could hang or panic.
    #[test]
    fn owns_escape_does_not_reenter_the_context_lock() {
        let ctx = egui::Context::default();
        let stop = Arc::new(AtomicBool::new(false));
        let repaint = {
            let ctx = ctx.clone();
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    ctx.request_repaint();
                }
            })
        };
        for _ in 0..200 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                for _ in 0..50 {
                    let _ = dropdown_owns_escape(ui.ctx());
                    let _ = crate::style_list::rename_editor_owns_escape(ui.ctx());
                }
                mark_open(ui.ctx());
                assert!(dropdown_owns_escape(ui.ctx()));
            });
            // Nothing applies the texture changes here, and TexturesDelta panics on drop if not cleared.
            out.textures_delta.clear();
        }
        stop.store(true, Ordering::Relaxed);
        repaint.join().expect("repaint thread panicked");
    }
}
