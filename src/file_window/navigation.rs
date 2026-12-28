use std::path::{Path, PathBuf};

/// A breadcrumb's destination. The overflow marker has no destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSegment {
    /// Full label for measurement before any clipping.
    pub label: String,
    /// Retain the original path even for a lossy display label.
    pub target: Option<PathBuf>,
}

/// Build a trail without resolving the path or contacting a network share.
pub fn pathbar_segments(path: &Path) -> Vec<PathSegment> {
    let mut trail = Vec::new();
    for part in path.ancestors().take_while(|p| !p.as_os_str().is_empty()) {
        let mut label = part
            .file_name()
            .unwrap_or(part.as_os_str())
            .to_string_lossy()
            .into_owned();
        if part.parent().is_none() && label.starts_with(r"\\") {
            label.truncate(label.trim_end_matches('\\').len());
        }
        trail.push(PathSegment {
            label,
            target: Some(part.to_owned()),
        });
    }
    trail.reverse();
    trail
}

/// Keep as many trailing components as fit. An oversized leaf stays available
/// for clipping, with a marker if there were preceding folders.
pub fn collapse_segments_by_width(
    trail: &[PathSegment],
    available: f32,
    mut measure: impl FnMut(&str) -> f32,
    gap: f32,
) -> Vec<PathSegment> {
    if trail.len() < 2 {
        return trail.to_vec();
    }
    let widths: Vec<_> = trail.iter().map(|part| measure(&part.label)).collect();
    let width = widths.iter().sum::<f32>() + gap * (trail.len() - 1) as f32;
    if width <= available {
        return trail.to_vec();
    }
    let marker = measure("…");
    let last = trail.len() - 1;
    let mut start = last;
    let mut suffix = widths[last];
    while start > 1 && marker + gap + widths[start - 1] + gap + suffix <= available {
        start -= 1;
        suffix += gap + widths[start];
    }
    if marker + gap + suffix > available && widths[last] <= available {
        return trail[last..].to_vec();
    }
    let mut result = vec![PathSegment {
        label: "…".into(),
        target: None,
    }];
    result.extend_from_slice(&trail[start..]);
    result
}

/// A single cursor preserves forward history when revisiting the current folder.
#[derive(Debug, Clone)]
pub struct NavHistory {
    folders: Vec<PathBuf>,
    cursor: usize,
}

/// Toolbar actions share the same history as breadcrumb visits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Earlier folder in the current branch.
    Back,
    /// Later folder in the current branch.
    Forward,
    /// Parent of the current folder.
    Up,
}

impl NavHistory {
    /// Start at a host-selected folder.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folders: vec![folder],
            cursor: 0,
        }
    }

    /// The folder displayed in the path bar.
    pub fn current(&self) -> &Path {
        &self.folders[self.cursor]
    }

    /// A different destination starts a new branch.
    pub fn visit(&mut self, folder: PathBuf) {
        if self.current() != folder {
            self.cursor += 1;
            self.folders.truncate(self.cursor);
            self.folders.push(folder);
        }
    }

    /// Resolve an arrow before enabling it, without changing history.
    pub fn destination(&self, direction: Direction) -> Option<&Path> {
        match direction {
            Direction::Back => self
                .folders
                .get(self.cursor.checked_sub(1)?)
                .map(PathBuf::as_path),
            Direction::Forward => self.folders.get(self.cursor + 1).map(PathBuf::as_path),
            Direction::Up => self
                .current()
                .parent()
                .filter(|p| !p.as_os_str().is_empty()),
        }
    }

    /// Move only if the arrow has a destination. Up counts as a new visit.
    pub fn navigate(&mut self, direction: Direction) -> Option<&Path> {
        let target = self.destination(direction)?;
        match direction {
            Direction::Back => self.cursor -= 1,
            Direction::Forward => self.cursor += 1,
            Direction::Up => self.visit(target.to_owned()),
        }
        Some(self.current())
    }
}
