use super::{
    validate_file_name, Direction, DirectoryEntry, EntryFilter, FileNameError, FileType,
    NavHistory, SaveExtension, Sort, SortKey,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Hosts map their commands to one of two type-picker behaviors.
#[derive(Clone, Debug)]
pub enum Mode {
    /// The picker limits the visible files.
    Open,
    /// The picker controls output only. The supplied filter stays fixed.
    Save(EntryFilter),
}

/// A clone retains identity across a worker round trip. Reopening even the
/// same path creates a distinct request, including across browser instances.
#[derive(Clone, Debug)]
pub struct ReadRequest(Arc<PathBuf>);

impl ReadRequest {
    fn new(path: PathBuf) -> Self {
        Self(Arc::new(path))
    }
    /// Exact path to read, independent of the row's display text.
    pub fn path(&self) -> &Path {
        self.0.as_path()
    }
    fn matches(&self, pending: Option<&Self>) -> bool {
        pending.is_some_and(|other| Arc::ptr_eq(&self.0, &other.0))
    }
}

/// Snapshot for a host directory worker. Return this ticket with its result.
#[derive(Clone, Debug)]
pub struct ListingRequest {
    folder: ReadRequest,
    filter: EntryFilter,
    sort: Sort,
}

impl ListingRequest {
    /// Directory to enumerate.
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }
    /// The host may skip nonmatching files during enumeration.
    pub fn filter(&self) -> &EntryFilter {
        &self.filter
    }
    /// Requested order at dispatch. The header can change during a read.
    pub fn sort(&self) -> Sort {
        self.sort
    }
}

/// The host either opens a file or reads the newly selected folder.
#[derive(Debug)]
pub enum Activation {
    /// Ask the host to enumerate this location.
    Navigate(ListingRequest),
    /// Report the existing path to the host without changing its extension.
    Open(PathBuf),
}

/// Optional reads caused by selecting a different file.
#[derive(Debug, Default)]
pub struct Selection {
    /// Host metadata request for the current selection.
    pub preview: Option<ReadRequest>,
    /// Thumbnail shared by the preview and tiles.
    pub thumbnail: Option<ReadRequest>,
}

/// Window-local state. K orders the host's kinds, P is preview metadata,
/// and T is a cached thumbnail. Neither image decoding nor file I/O lives here.
pub struct FileWindowState<K, P = (), T = Vec<u8>> {
    history: NavHistory,
    mode: Mode,
    types: Vec<FileType>,
    type_index: usize,
    listing: Option<ReadRequest>,
    sort: Sort,
    entries: Vec<DirectoryEntry<K>>,
    selected: Option<PathBuf>,
    preview_request: Option<ReadRequest>,
    preview: Option<P>,
    pending: HashMap<PathBuf, ReadRequest>,
    cache: HashMap<PathBuf, Option<T>>,
    /// Name field contents survive navigation to another folder.
    pub file_name: String,
    /// Save windows request the name field on their first frame.
    pub focus_file_name: bool,
    /// Search is applied without discarding the underlying listing.
    pub search: String,
    /// Tile mode requests thumbnails for eligible files.
    pub thumbnails: bool,
    /// Current host error. A new listing clears it.
    pub error: Option<String>,
}

impl<K: Ord, P, T> FileWindowState<K, P, T> {
    /// Resolve the initial folder without canonicalizing it. Keep the supplied
    /// path if the current working directory is unavailable.
    /// An empty type list adds no suffix. Save still uses its listing filter.
    pub fn new(folder: PathBuf, mode: Mode, types: Vec<FileType>) -> (Self, ListingRequest) {
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        let mut state = Self {
            history: NavHistory::new(folder),
            focus_file_name: matches!(mode, Mode::Save(_)),
            mode,
            types,
            type_index: 0,
            listing: None,
            sort: Sort::default(),
            entries: Vec::new(),
            selected: None,
            preview_request: None,
            preview: None,
            pending: HashMap::new(),
            cache: HashMap::new(),
            file_name: String::new(),
            search: String::new(),
            thumbnails: false,
            error: None,
        };
        let request = state.refresh();
        (state, request)
    }

    /// Read the path and available arrows without bypassing refresh.
    pub fn history(&self) -> &NavHistory {
        &self.history
    }
    /// Whether the primary action proposes a new filename.
    pub fn is_save(&self) -> bool {
        matches!(self.mode, Mode::Save(_))
    }
    /// Host-supplied type choices in display order.
    pub fn file_types(&self) -> &[FileType] {
        &self.types
    }
    /// Current picker index, zero for an empty picker.
    pub fn type_index(&self) -> usize {
        self.type_index
    }
    /// Change the listing only when the active input filter changes.
    pub fn choose_type(&mut self, index: usize) -> Option<ListingRequest> {
        if index == self.type_index || index >= self.types.len() {
            return None;
        }
        self.type_index = index;
        (!self.is_save()).then(|| self.refresh())
    }

    /// A typed Open name stays literal. Save recognizes standard and host suffixes.
    pub fn target(&self, known: &[&str]) -> Result<PathBuf, FileNameError> {
        self.target_with(SaveExtension::Known(known))
    }

    /// Propose the typed path using the host's save suffix policy.
    pub fn target_with(&self, policy: SaveExtension<'_>) -> Result<PathBuf, FileNameError> {
        validate_file_name(&self.file_name)?;
        let folder = self.history.current();
        match (&self.mode, self.types.get(self.type_index)) {
            (Mode::Save(_), Some(kind)) => {
                Ok(folder.join(kind.apply_extension_with(&self.file_name, policy)))
            }
            _ => Ok(folder.join(&self.file_name)),
        }
    }

    /// Visiting the current directory rereads it without duplicating history.
    pub fn visit(&mut self, path: PathBuf) -> ListingRequest {
        self.history.visit(path);
        self.refresh()
    }
    /// Disabled arrows leave the current listing untouched.
    pub fn navigate(&mut self, dir: Direction) -> Option<ListingRequest> {
        self.history.navigate(dir)?;
        Some(self.refresh())
    }

    /// Activating a folder navigates in both modes. Double-clicking a file
    /// in Save mode cannot confirm a write.
    pub fn activate_row(&mut self, index: usize) -> Option<Activation> {
        let row = self.entries.get(index)?;
        if row.is_dir {
            let folder = row.path.clone();
            Some(Activation::Navigate(self.visit(folder)))
        } else {
            (!self.is_save()).then(|| Activation::Open(row.path.clone()))
        }
    }

    /// A starred file in Save mode supplies its folder and suggested name.
    pub fn activate_place(&mut self, path: PathBuf, is_folder: bool) -> Option<Activation> {
        if is_folder {
            return Some(Activation::Navigate(self.visit(path)));
        }
        if !self.is_save() {
            return Some(Activation::Open(path));
        }
        let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty())?;
        let request = self.visit(parent.to_owned());
        if let Some(name) = path.file_name() {
            self.file_name = name.to_string_lossy().into_owned();
        }
        Some(Activation::Navigate(request))
    }

    /// Invalidate all folder-bound work, including cached thumbnail misses.
    pub fn refresh(&mut self) -> ListingRequest {
        self.entries.clear();
        self.clear_selection();
        self.pending.clear();
        self.cache.clear();
        self.error = None;
        let folder = ReadRequest::new(self.history.current().to_owned());
        self.listing = Some(folder.clone());
        let filter = match &self.mode {
            Mode::Open => self
                .types
                .get(self.type_index)
                .map(FileType::filter)
                .unwrap_or_default(),
            Mode::Save(filter) => filter.clone(),
        };
        ListingRequest {
            folder,
            filter,
            sort: self.sort,
        }
    }

    /// True while waiting for the current folder only.
    pub fn loading(&self) -> bool {
        self.listing.is_some()
    }
    /// Reject stale and duplicate replies, including errors. Apply the live sort.
    pub fn finish_listing(
        &mut self,
        request: &ListingRequest,
        result: Result<Vec<DirectoryEntry<K>>, String>,
    ) -> bool {
        if !request.folder.matches(self.listing.as_ref()) {
            return false;
        }
        self.listing = None;
        match result {
            Ok(mut rows) => {
                rows.retain(|row| request.filter.accepts(row));
                self.sort.apply(&mut rows);
                self.entries = rows;
            }
            Err(message) => self.error = Some(message),
        }
        true
    }
    /// The active column and direction for painting the header.
    pub fn sort(&self) -> Sort {
        self.sort
    }
    /// Resort in memory, including while a fresh listing is pending.
    pub fn sort_by(&mut self, key: SortKey) {
        self.sort = self.sort.clicked(key);
        self.sort.apply(&mut self.entries);
    }
    /// Complete filtered directory, before text search.
    pub fn entries(&self) -> &[DirectoryEntry<K>] {
        &self.entries
    }
    /// Search without renumbering rows. Pass the returned index to select.
    pub fn visible(&self) -> impl Iterator<Item = (usize, &DirectoryEntry<K>)> {
        self.entries.iter().enumerate().filter(|(_, item)| {
            self.search.is_empty()
                || !crate::search::match_ranges(&item.name, &self.search).is_empty()
        })
    }

    /// Current highlight, including a selected folder.
    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }
    /// Keep the typed name when switching to a built-in item or reloading.
    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.preview_request = None;
        self.preview = None;
    }
    /// Select by listing index. The host decides which kinds support each read.
    /// Folders preserve the name field and never start preview work.
    pub fn select(&mut self, index: usize, preview: bool, thumbnail: bool) -> Selection {
        let Some(row) = self.entries.get(index) else {
            return Selection::default();
        };
        self.select_target(
            row.path.clone(),
            (!row.is_dir).then(|| row.name.clone()),
            preview,
            thumbnail,
        )
    }

    /// Select supplied metadata even if the entry is absent from the listing.
    /// Folders preserve the name field and never start preview work.
    pub fn select_entry(
        &mut self,
        entry: &DirectoryEntry<K>,
        preview: bool,
        thumbnail: bool,
    ) -> Selection {
        self.select_target(
            entry.path.clone(),
            (!entry.is_dir).then(|| entry.name.clone()),
            preview,
            thumbnail,
        )
    }

    fn select_target(
        &mut self,
        path: PathBuf,
        file_name: Option<String>,
        preview: bool,
        thumbnail: bool,
    ) -> Selection {
        if self.selected() == Some(path.as_path()) {
            return Selection::default();
        }
        let file = file_name.is_some();
        if let Some(name) = file_name {
            self.file_name = name;
        }
        self.selected = Some(path.clone());
        self.preview = None;
        self.preview_request = (file && preview).then(|| ReadRequest::new(path.clone()));
        Selection {
            preview: self.preview_request.clone(),
            thumbnail: if file && thumbnail {
                self.request_thumbnail(path)
            } else {
                None
            },
        }
    }
    /// Keep polling while the host has outstanding thumbnail requests.
    pub fn thumbnails_pending(&self) -> bool {
        !self.pending.is_empty()
    }
    /// True when the current selection still needs a preview.
    pub fn preview_pending(&self) -> bool {
        self.preview_request.is_some()
    }
    /// Metadata for the active file. Look up its thumbnail separately so
    /// either worker can finish first without overwriting the other result.
    pub fn preview(&self) -> Option<&P> {
        self.preview.as_ref()
    }
    /// Ignore replies for selections that have since changed.
    pub fn finish_preview(&mut self, request: &ReadRequest, result: Result<P, String>) -> bool {
        if !request.matches(self.preview_request.as_ref()) {
            return false;
        }
        self.preview_request = None;
        match result {
            Ok(value) => self.preview = Some(value),
            Err(message) => self.error = Some(message),
        }
        true
    }

    /// Request a tile or external preview once per listing, even on a cache miss.
    pub fn request_thumbnail(&mut self, path: PathBuf) -> Option<ReadRequest> {
        queue_thumbnail(&self.cache, &mut self.pending, &path)
    }
    /// Request uncached eligible files when switching to the tile view.
    pub fn missing_thumbnails(&mut self, eligible: impl Fn(&K) -> bool) -> Vec<ReadRequest> {
        if !self.thumbnails {
            return Vec::new();
        }
        // Called on each tile frame. Only allocate paths for new work.
        self.entries
            .iter()
            .filter(|e| !e.is_dir && eligible(&e.kind))
            .filter_map(|row| queue_thumbnail(&self.cache, &mut self.pending, &row.path))
            .collect()
    }
    /// Release a failed dispatch so a later frame can retry it.
    pub fn cancel_thumbnail(&mut self, request: &ReadRequest) -> bool {
        if !request.matches(self.pending.get(request.path())) {
            return false;
        }
        self.pending.remove(request.path());
        true
    }
    /// A successful lookup with no image is cached until refresh.
    pub fn finish_thumbnail(&mut self, request: &ReadRequest, image: Option<T>) -> bool {
        if !self.cancel_thumbnail(request) {
            return false;
        }
        self.cache.insert(request.path().to_owned(), image);
        true
    }
    /// The host can drop obsolete textures by comparing against these paths.
    pub fn thumbnail_cache(&self) -> &HashMap<PathBuf, Option<T>> {
        &self.cache
    }
}

fn queue_thumbnail<T>(
    cache: &HashMap<PathBuf, Option<T>>,
    pending: &mut HashMap<PathBuf, ReadRequest>,
    path: &Path,
) -> Option<ReadRequest> {
    if cache.contains_key(path) || pending.contains_key(path) {
        return None;
    }
    let request = ReadRequest::new(path.to_owned());
    pending.insert(path.to_owned(), request.clone());
    Some(request)
}
