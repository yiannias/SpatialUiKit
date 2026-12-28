//! Filesystem-independent browser behavior. The host supplies file kinds,
//! filters, and metadata, and performs every read and write. Send requests
//! to the host and return the original request with each reply.
//!
//! Keep the state in the window and move each request into its worker. A
//! completion for an earlier visit cannot replace the current listing,
//! even if the user navigated back to the same folder.
//!
//! ```
//! use spatial_ui_kit::file_window::{Direction, FileWindowState, Mode};
//!
//! let (mut browser, first) =
//!     FileWindowState::<()>::new("plans".into(), Mode::Open, vec![]);
//! let other = browser.visit("details".into());
//! let current = browser.navigate(Direction::Back).unwrap();
//! assert!(!browser.finish_listing(&first, Ok(vec![])));
//! assert!(!browser.finish_listing(&other, Err("late reply".into())));
//! assert!(browser.finish_listing(&current, Ok(vec![])));
//! assert!(!browser.loading());
//! ```
//!
//! Behavioral reference: SpatialDrawingBoard's file window and filename tests.
//! No application crates or operating-system services are needed.

mod listing;
mod names;
mod navigation;
mod state;
mod view;

pub use listing::{format_size, DirectoryEntry, EntryFilter, Sort, SortKey};
pub use names::{decide_save, validate_file_name, FileNameError, FileType, SaveDecision};
pub use navigation::{
    collapse_segments_by_width, pathbar_segments, Direction, NavHistory, PathSegment,
};
pub use state::{Activation, FileWindowState, ListingRequest, Mode, ReadRequest, Selection};
pub use view::{
    render_contents, Browser, FileWindowEvent, FileWindowHost, FileWindowOutput, FooterAction,
    Place, PlaceGroup, Preview, PreviewImage,
};

#[cfg(test)]
mod tests;
