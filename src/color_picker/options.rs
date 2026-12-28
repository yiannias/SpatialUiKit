//! The plain data a host passes to the picker, and what it gets back.

use egui::Color32;

use super::PickerResult;

/// The picker's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerTab {
    /// Saturation and value field with a hue bar.
    Rgb,
    /// Hue and saturation field with a value bar.
    Hsv,
    /// The AutoCAD color index grid.
    Aci,
    /// The crayon box.
    Crayon,
}

/// One entry of the host's Saved Colors. The host owns the list, its order,
/// and its storage, and records applied colors in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedColor {
    /// The color. Only its RGB is used.
    pub color: Color32,
    /// Whether the swatch wears the pin ring.
    pub pinned: bool,
}

/// One extra footer button, left of Cancel, for an action only the host knows.
#[derive(Clone, Copy, Debug)]
pub struct Contextual<'a> {
    /// The button's caption.
    pub label: &'a str,
    /// Its hover hint.
    pub hint: &'a str,
}

/// The answer to the question Apply asks when a linked color has no exact ACI
/// equivalent. The third answer, Back, ends the question and reports nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkAnswer {
    /// Keep the link and let the host round to the nearest palette entry.
    StaySynced,
    /// Break the link and keep the exact color.
    Unlink,
}

/// The host's parts of the picker, built each frame. The default has none.
#[derive(Clone, Copy, Debug, Default)]
pub struct PickerOptions<'a> {
    pub(super) status: Option<&'a str>,
    pub(super) linked: bool,
    pub(super) contextual: Option<Contextual<'a>>,
    pub(super) recent: Option<&'a [Color32]>,
    pub(super) saved: Option<&'a [SavedColor]>,
    pub(super) clipboard: Option<super::fields::ClipboardText>,
}

impl<'a> PickerOptions<'a> {
    /// A hint line above the tabs, such as an AutoCAD link's state.
    pub fn status(mut self, text: impl Into<Option<&'a str>>) -> Self {
        self.status = text.into();
        self
    }

    /// The edited field follows an AutoCAD color index, so Apply asks before
    /// a color with no exact index is rounded.
    pub fn linked(mut self, linked: bool) -> Self {
        self.linked = linked;
        self
    }

    /// The extra footer button.
    pub fn contextual(mut self, action: impl Into<Option<Contextual<'a>>>) -> Self {
        self.contextual = action.into();
        self
    }

    /// Recent Colors, newest first.
    pub fn recent(mut self, colors: &'a [Color32]) -> Self {
        self.recent = Some(colors);
        self
    }

    /// Saved Colors, in the order to show them. An empty list shows empty slots.
    pub fn saved(mut self, colors: &'a [SavedColor]) -> Self {
        self.saved = Some(colors);
        self
    }

    /// The host's clipboard reader for Paste RGB Values, which takes the
    /// place of the built-in reader (only Windows has one). A reader that
    /// returns `None` pastes nothing. Without this, the menu row reads the
    /// clipboard as it always has.
    pub fn clipboard(mut self, read: fn() -> Option<String>) -> Self {
        self.clipboard = Some(read);
        self
    }

    /// The status line's height is set aside for every field of a host that
    /// keeps colors, so the page is one size with or without a status.
    pub(super) fn reserves_status(&self) -> bool {
        self.status.is_some() || self.saved.is_some()
    }
}

/// Everything the user did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PickerOutput {
    /// Apply or Cancel.
    pub result: Option<PickerResult>,
    /// With `Picked`: the unmultiplied channels, exact at any alpha.
    pub rgba: Option<[u8; 4]>,
    /// With `Picked` from the ACI tab: the palette index picked. A field that
    /// stores an index takes this; any other takes the color.
    pub aci: Option<u8>,
    /// With `Picked` after the rounding question: the answer.
    pub link: Option<LinkAnswer>,
    /// The contextual button was clicked. The host decides whether to close.
    pub contextual: bool,
    /// A Pin or Unpin from the Saved Colors menu: set this color to this
    /// pinned state.
    pub pin: Option<SavedColor>,
    /// The window's new zoom, to be saved.
    pub zoom: Option<f32>,
}
