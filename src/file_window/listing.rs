use std::{cmp::Ordering, path::PathBuf, time::SystemTime};

/// Metadata provided by the host. Its kind type defines the order of the Kind column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryEntry<K> {
    /// Label used for search and the name field.
    pub name: String,
    /// Original path for navigation, preview, and opening.
    pub path: PathBuf,
    /// Folders remain navigable under every type filter.
    pub is_dir: bool,
    /// Missing timestamps appear last even in descending order.
    pub modified: Option<SystemTime>,
    /// Byte count for numeric sorting.
    pub size: u64,
    /// Host-defined category, independent of the filename suffix.
    pub kind: K,
}

/// The list rounds partial kilobytes up and shows megabytes to one decimal.
pub fn format_size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes.div_ceil(1024)),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// An empty extension set includes all entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryFilter(Vec<String>);

impl EntryFilter {
    /// Accept extension names with or without leading dots.
    pub fn new(extensions: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        Self(
            extensions
                .into_iter()
                .filter_map(|ext| {
                    let suffix = ext.as_ref().trim_start_matches('.');
                    (!suffix.is_empty()).then(|| suffix.to_ascii_lowercase())
                })
                .collect(),
        )
    }

    /// Check the actual path so a shortened label cannot change filtering.
    pub fn accepts<K>(&self, row: &DirectoryEntry<K>) -> bool {
        row.is_dir
            || self.0.is_empty()
            || row
                .path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| self.0.iter().any(|allowed| allowed.eq_ignore_ascii_case(s)))
    }
}

/// Column selected by the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortKey {
    /// Case-insensitive natural order.
    #[default]
    Name,
    /// Time of last change.
    Modified,
    /// Host category.
    Kind,
    /// Unrounded byte count.
    Size,
}

/// A new column starts ascending. Clicking the same column reverses it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sort {
    /// Active header.
    pub key: SortKey,
    /// Reverse known values within each folder or file group.
    pub descending: bool,
}

impl Sort {
    /// Apply a header click to the previous order.
    pub fn clicked(self, key: SortKey) -> Self {
        Self {
            key,
            descending: self.key == key && !self.descending,
        }
    }

    /// Preserve the order of equal rows, with folders above files.
    pub fn apply<K: Ord>(self, rows: &mut [DirectoryEntry<K>]) {
        rows.sort_by(|a, b| {
            if a.is_dir != b.is_dir {
                return b.is_dir.cmp(&a.is_dir);
            }
            let (left, right) = if self.descending { (b, a) } else { (a, b) };
            match self.key {
                SortKey::Name => natural(&left.name, &right.name),
                SortKey::Size => left.size.cmp(&right.size),
                SortKey::Kind => left.kind.cmp(&right.kind),
                SortKey::Modified => a
                    .modified
                    .is_none()
                    .cmp(&b.modified.is_none())
                    .then_with(|| left.modified.cmp(&right.modified)),
            }
        });
    }
}

// Compare significant digits as slices so even very long numbers cannot overflow.
fn number<'a>(tail: &mut &'a [u8]) -> &'a [u8] {
    let end = tail
        .iter()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(tail.len());
    let (digits, rest) = tail.split_at(end);
    *tail = rest;
    let skip = digits.iter().take_while(|&&b| b == b'0').count();
    &digits[skip..]
}

fn natural(left: &str, right: &str) -> Ordering {
    let (left, right) = (left.to_lowercase(), right.to_lowercase());
    let (mut a, mut b) = (left.as_bytes(), right.as_bytes());
    while let ([x, xs @ ..], [y, ys @ ..]) = (a, b) {
        let result = if x.is_ascii_digit() && y.is_ascii_digit() {
            let (n, m) = (number(&mut a), number(&mut b));
            n.len().cmp(&m.len()).then_with(|| n.cmp(m))
        } else {
            (a, b) = (xs, ys);
            x.cmp(y)
        };
        if !result.is_eq() {
            return result;
        }
    }
    a.len().cmp(&b.len())
}
