use super::EntryFilter;
use std::{
    fmt,
    path::{Path, PathBuf},
};

/// One host-supplied type picker row. Place the default first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileType {
    /// Wording displayed in the picker.
    pub label: String,
    /// Semicolon-separated suffixes in display order, with leading dots.
    pub extensions: String,
}

// File suffixes recognized by Save As.
const SAVE_SUFFIXES: &[&str] = &[
    "bak", "bmp", "csv", "ctb", "dwg", "dws", "dwt", "dxf", "gif", "jpeg", "jpg", "json", "lin",
    "pat", "pdf", "png", "sds", "stb", "sv$", "svg", "tif", "tiff", "txt", "webp",
];

/// Which final suffix a save picker may replace.
#[derive(Clone, Copy, Debug)]
pub enum SaveExtension<'a> {
    /// Replace standard file suffixes and any additional host suffixes.
    Known(&'a [&'a str]),
    /// Replace every final extension. A leading dot alone still names a dotfile.
    Any,
}

impl FileType {
    /// Opening accepts every extension in the group.
    pub fn filter(&self) -> EntryFilter {
        EntryFilter::new(self.extensions.split(';'))
    }

    /// Saving uses the first suffix. Host endings supplement the standard
    /// formats and backups. Unrecognized endings such as revisions stay intact.
    pub fn apply_extension(&self, name: &str, known: &[&str]) -> String {
        self.apply_extension_with(name, SaveExtension::Known(known))
    }

    /// Normalize a save name using the selected suffix replacement policy.
    pub fn apply_extension_with(&self, name: &str, policy: SaveExtension<'_>) -> String {
        let first = self.extensions.split(';').next().unwrap_or_default();
        let suffix = first.trim_start_matches('.');
        if suffix.is_empty() {
            return name.into();
        }
        let path = Path::new(name);
        let replace = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| match policy {
                SaveExtension::Any => true,
                SaveExtension::Known(known) => {
                    ext.eq_ignore_ascii_case(suffix)
                        || SAVE_SUFFIXES
                            .iter()
                            .chain(known)
                            .any(|k| k.trim_start_matches('.').eq_ignore_ascii_case(ext))
                }
            });
        let mut base = name;
        if replace {
            if let Some((stem, _)) = name.rsplit_once('.') {
                base = stem;
            }
        }
        // Collapse repeated dotted and dotless endings without consuming the entire stem.
        while base.len() > suffix.len() {
            let cut = base.len() - suffix.len();
            if !base.as_bytes()[cut..].eq_ignore_ascii_case(suffix.as_bytes()) {
                break;
            }
            let prefix = &base[..cut];
            let shorter = prefix.strip_suffix('.').unwrap_or(prefix);
            if shorter.is_empty() {
                break;
            }
            base = shorter;
        }
        format!("{base}.{suffix}")
    }
}

/// Validation failures in the order shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileNameError {
    /// No non-whitespace character.
    Empty,
    /// Distinct unsupported characters in encounter order.
    IllegalCharacters(String),
    /// A Windows device name, optionally followed by an extension.
    ReservedName(String),
    /// Windows would silently trim this ending.
    TrailingSpaceOrDot,
    /// Component exceeds the browser's byte limit.
    TooLong,
}

const MAX_NAME: usize = 255;

impl fmt::Display for FileNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("File name cannot be empty"),
            Self::IllegalCharacters(chars) => {
                write!(f, "File name contains illegal characters: {chars}")
            }
            Self::ReservedName(name) => write!(f, "File name '{name}' is reserved by Windows"),
            Self::TrailingSpaceOrDot => f.write_str("File name cannot end with a space or dot"),
            Self::TooLong => write!(
                f,
                "File name exceeds the maximum length of {MAX_NAME} characters"
            ),
        }
    }
}
impl std::error::Error for FileNameError {}

/// Validate a single typed component before joining it to the current folder.
pub fn validate_file_name(name: &str) -> Result<(), FileNameError> {
    use FileNameError::*;
    if name.trim().is_empty() {
        return Err(Empty);
    }
    let mut invalid = String::new();
    for c in name.chars() {
        if (c < ' ' || "<>:\"/\\|?*".contains(c)) && !invalid.contains(c) {
            invalid.push(c);
        }
    }
    if !invalid.is_empty() {
        return Err(IllegalCharacters(invalid));
    }
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .to_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    {
        return Err(ReservedName(name.into()));
    }
    if name.ends_with([' ', '.']) {
        return Err(TrailingSpaceOrDot);
    }
    if name.len() > MAX_NAME {
        return Err(TooLong);
    }
    Ok(())
}

/// A path proposal never grants permission to overwrite a file.
#[derive(Debug, PartialEq, Eq)]
pub enum SaveDecision {
    /// The host reported no existing file.
    Save(PathBuf),
    /// Ask about the final normalized target.
    NeedsReplaceConfirmation(PathBuf),
}

/// Defer the existence check and any actual write to the host.
pub fn decide_save(
    folder: &Path,
    name: &str,
    kind: &FileType,
    known: &[&str],
    exists: impl FnOnce(&Path) -> bool,
) -> Result<SaveDecision, FileNameError> {
    decide_save_with(folder, name, kind, SaveExtension::Known(known), exists)
}

/// Check for an existing file after applying the save picker's suffix policy.
pub fn decide_save_with(
    folder: &Path,
    name: &str,
    kind: &FileType,
    policy: SaveExtension<'_>,
    exists: impl FnOnce(&Path) -> bool,
) -> Result<SaveDecision, FileNameError> {
    validate_file_name(name)?;
    let path = folder.join(kind.apply_extension_with(name, policy));
    Ok(if exists(&path) {
        SaveDecision::NeedsReplaceConfirmation(path)
    } else {
        SaveDecision::Save(path)
    })
}
