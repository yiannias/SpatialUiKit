//! Browser presentation. The host supplies content and handles requests
//! returned after rendering.

use super::{Activation, DirectoryEntry, FileWindowState, ListingRequest, ReadRequest};
use crate::{sketch, window_zoom};
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Id, Layout, Rect, Sense, Stroke, TextureId, Ui,
    UiBuilder,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

mod controls;
mod panes;
#[cfg(test)]
mod tests;

/// A location in the navigation pane. Paths are never displayed in place of labels.
#[derive(Clone, Debug)]
pub struct Place {
    /// Short display name, including any volume label.
    pub label: String,
    /// Full target used for visits, opens, and stars.
    pub path: PathBuf,
    /// A folder navigates instead of choosing a file.
    pub is_folder: bool,
    /// Mark this path in the toolbar and directory too.
    pub starred: bool,
}

/// One collapsible section, in the host's preferred order.
pub struct PlaceGroup {
    /// Visible section heading.
    pub title: String,
    /// Locations in display order.
    pub places: Vec<Place>,
    /// Use volume icons and substitute the drive name in breadcrumbs.
    pub drives: bool,
}

/// A texture already uploaded by the owner.
#[derive(Clone, Copy)]
pub struct PreviewImage {
    /// Texture for this frame.
    pub texture: TextureId,
    /// Source dimensions for fitting without distortion, if known.
    pub size: Option<egui::Vec2>,
}

/// The host chooses the content of the third column.
pub enum Preview<'a> {
    /// Explain what to select while there is no preview.
    Empty(&'a str),
    /// A fitted picture or document icon followed by metadata.
    Document {
        /// The host can name the current document differently in Save As.
        title: &'a str,
        /// Optional lines in display order, such as time, units, and scale.
        details: &'a [&'a str],
        /// Omit for files without a stored picture.
        image: Option<PreviewImage>,
    },
    /// Supply a specialized pane, for example a table of pen widths.
    Custom(&'a dyn Fn(&mut Ui, Rect, f32)),
}

/// The state belonging to a particular host implementation.
pub type Browser<H> = FileWindowState<
    <H as FileWindowHost>::Kind,
    <H as FileWindowHost>::Metadata,
    <H as FileWindowHost>::Thumbnail,
>;

/// Button intent before the browser validates a filename or constructs a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooterAction {
    /// Close without submitting the name.
    Cancel,
    /// Submit the name using the current mode and file type.
    Primary,
}

/// Application data and styling for a browser. Complete reads on the state
/// before rendering and dispatch the returned requests once after the frame.
pub trait FileWindowHost: Sized {
    /// The ordering used by the Kind column.
    type Kind: Ord;
    /// Host-specific preview data.
    type Metadata;
    /// Cached source data from which the host can prepare textures.
    type Thumbnail;

    /// Stable key for this window's separately remembered zoom.
    fn zoom_key(&self) -> &str {
        "file_window"
    }
    /// Sections such as starred locations, recent folders, and drives.
    fn places(&self) -> &[PlaceGroup] {
        &[]
    }
    /// Use the host's glyph set for navigation, stars, folders, and files.
    fn icon(&self, ui: &Ui, bounds: Rect, key: &str, ink: Color32);
    /// Wording of the primary action, such as Open, Save, or Import.
    fn primary_label(&self) -> &str;
    /// Additional suffixes to replace alongside the standard save formats.
    fn known_extensions(&self) -> &[&str] {
        &[]
    }
    /// Select how the footer normalizes typed names in Save mode.
    fn save_extension(&self) -> super::SaveExtension<'_> {
        super::SaveExtension::Known(self.known_extensions())
    }
    /// Color the stars in the places sidebar independently of the toolbar.
    fn sidebar_star_ink(&self, ui: &Ui) -> Color32 {
        self.accent(ui)
    }
    /// Human-readable name of a file category.
    fn kind_label(&self, kind: &Self::Kind) -> &str;
    /// Short fallback when a file has no thumbnail.
    fn tile_label(&self, kind: &Self::Kind) -> &str {
        self.kind_label(kind)
    }
    /// Format a time in the user's conventions.
    fn modified(&self, time: SystemTime) -> String;
    /// Whether selecting this kind should dispatch a metadata request.
    fn reads_preview(&self, _kind: &Self::Kind) -> bool {
        true
    }
    /// Whether the host can load thumbnails for this kind.
    fn reads_thumbnail(&self, _kind: &Self::Kind) -> bool {
        false
    }
    /// Texture for a tile, when ready.
    fn texture(&self, _path: &Path) -> Option<TextureId> {
        None
    }
    /// Provide a preview for the selected item or the current document.
    fn preview<'a>(&'a self, state: &'a Browser<Self>) -> Preview<'a>;
    /// List-only pickers can use the switch's space for search.
    fn allow_tiles(&self) -> bool {
        true
    }
    /// Draw an optional built-in choice at the start of the scrolling list.
    fn leading_row(&mut self, _ui: &mut Ui, _state: &mut Browser<Self>, _zoom: f32) {}
    /// Place mode-specific controls above the primary and Cancel actions.
    fn options(&mut self, _ui: &mut Ui, _area: Rect, _zoom: f32) {}
    /// Draw Cancel and the primary button in the strip below the preview.
    /// Override to reuse the application's footer. Return only the clicked
    /// action so validation and event delivery stay with the browser.
    fn footer_actions(&self, ui: &mut Ui, strip: Rect, zoom: f32) -> Option<FooterAction> {
        controls::default_actions(ui, strip, zoom, self.primary_label())
    }
    /// Optional explanatory line for a non-save picker.
    fn footer_hint(&self) -> Option<&str> {
        None
    }
    /// Additional outstanding host work that should keep the window polling.
    fn busy(&self) -> bool {
        false
    }
    /// Allow an existing app to keep its scrollbar spacing.
    fn scroll_style(&self, ui: &mut Ui, zoom: f32) {
        crate::manager_window::scroll_style(ui, zoom);
    }
    /// Accent for the current place and the path's filled star.
    fn accent(&self, ui: &Ui) -> Color32 {
        sketch::colors(ui).primary
    }
}

/// Intent only. Confirmation, writes, and persistent changes belong to the host.
#[derive(Debug, PartialEq, Eq)]
pub enum FileWindowEvent {
    /// Close without selecting a file.
    Cancel,
    /// Read an existing path using the active command.
    Open(PathBuf),
    /// Proposed output path before any overwrite decision.
    Save(PathBuf),
    /// Toggle a file or folder in the host's saved locations.
    ToggleStar(PathBuf),
    /// Show the target in the system file browser.
    Reveal(PathBuf),
    /// Ask for a replacement name.
    Rename(PathBuf),
    /// Ask before removing this item.
    Delete(PathBuf),
    /// Ask for a folder name in the current directory.
    NewFolder,
}

/// Work produced by one draw. Return each read request with its result.
#[derive(Default, Debug)]
#[must_use]
pub struct FileWindowOutput {
    /// User actions, in the order they occurred.
    pub events: Vec<FileWindowEvent>,
    /// Updated zoom for the host to persist.
    pub scale: Option<f32>,
    /// Directory requested by navigation or a type change.
    pub listing: Option<ListingRequest>,
    /// Metadata requested by selection.
    pub preview: Option<ReadRequest>,
    /// New thumbnail reads, excluding cached and pending paths.
    pub thumbnails: Vec<ReadRequest>,
}

impl FileWindowOutput {
    fn activate(&mut self, action: Option<Activation>) {
        match action {
            Some(Activation::Open(path)) => self.events.push(FileWindowEvent::Open(path)),
            Some(Activation::Navigate(request)) => {
                self.listing = Some(request);
                self.preview = None;
                self.thumbnails.clear();
            }
            None => {}
        }
    }
}

struct Panes {
    bounds: Rect,
    places: Rect,
    list: Rect,
    preview: Rect,
    z: f32,
}

impl Panes {
    fn new(bounds: Rect, z: f32) -> Self {
        let inner = bounds.shrink2(vec2(24.0 * z, 0.0));
        let gap = (bounds.width() * 0.08 - 56.0 * z).clamp(8.0 * z, 24.0 * z);
        let top = inner.top() + 66.0 * z;
        let bottom = (inner.bottom() - 132.0 * z).max(top);
        let col = |left: f32, right: f32| {
            Rect::from_min_max(pos2(left, top), pos2(right.max(left), bottom))
        };
        let sidebar = (inner.width() * 0.22).clamp(170.0 * z, 255.0 * z);
        let right = (inner.width() * 0.26).clamp(272.0 * z - gap, 299.0 * z);
        let places = col(inner.left(), inner.left() + sidebar);
        let preview = col(inner.right() - right, inner.right());
        let list = col(places.right() + gap, preview.left() - gap);
        Self {
            bounds,
            places,
            list,
            preview,
            z,
        }
    }
}

fn child(ui: &mut Ui, rect: Rect, layout: Layout) -> Ui {
    ui.new_child(UiBuilder::new().max_rect(rect).layout(layout))
}

fn outline(ui: &Ui, rect: Rect, radius: f32) {
    let v = ui.visuals();
    ui.painter().rect_filled(rect, radius, v.extreme_bg_color);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
}

fn shorten(ui: &Ui, text: &str, size: f32, room: f32) -> String {
    sketch::truncate_end_with(text, room.max(0.0), |s| {
        ui.painter()
            .layout_no_wrap(
                s.into(),
                FontId::proportional(size),
                ui.visuals().text_color(),
            )
            .size()
            .x
    })
}

/// Draw inside the host window's remaining space. The caller supplies the
/// saved zoom and owns the native window, worker pool, and any confirmations.
pub fn render_contents<H: FileWindowHost>(
    ui: &mut Ui,
    state: &mut Browser<H>,
    host: &mut H,
    saved_zoom: f32,
) -> FileWindowOutput {
    let area = ui.available_rect_before_wrap();
    let z = window_zoom::input(ui, Id::unique(host.zoom_key()), area, saved_zoom);
    let mut out = FileWindowOutput {
        scale: (z != saved_zoom).then_some(z),
        ..Default::default()
    };
    let panes = Panes::new(area, z);
    let mut body = child(ui, area, Layout::top_down(Align::Min));
    window_zoom::apply(&mut body, z);
    controls::toolbar(&mut body, &panes, state, host, &mut out);
    outline(&body, panes.places, 6.0);
    outline(&body, panes.list, 6.0);
    body.painter().vline(
        (panes.list.right() + panes.preview.left()) * 0.5,
        panes.preview.y_range(),
        Stroke::new(
            1.0,
            body.visuals()
                .widgets
                .noninteractive
                .bg_stroke
                .color
                .gamma_multiply(0.6),
        ),
    );
    panes::places(&mut body, &panes, state, host, &mut out);
    panes::listing(&mut body, &panes, state, host, &mut out);
    panes::preview(&mut body, &panes, state, host);
    controls::footer(&mut body, &panes, state, host, &mut out);
    if state.loading() || state.preview_pending() || host.busy() || state.thumbnails_pending() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    ui.allocate_rect(area, Sense::hover());
    out
}
