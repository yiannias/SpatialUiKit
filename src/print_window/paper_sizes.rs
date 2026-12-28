//! Paper dimensions and picker labels in the order used by the print window.
use super::PrintDialog;

/// Physical sheet dimensions before the orientation choice is applied.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PaperSize {
    pub width_mm: f64,
    pub height_mm: f64,
    /// Display label for a named standard size (e.g. "ANSI D", "ISO A1"),
    /// `None` for a custom width/height with no standard name.
    pub name: Option<String>,
}

impl PaperSize {
    /// Common named sizes for the Layout paper-size picker and the Print
    /// dialog -- ANSI (inches, converted to mm here since `width_mm`/
    /// `height_mm` are always mm regardless of the document's own display
    /// units, matching how `LineWeight` stores a raw real-world mm value),
    /// ARCH, and ISO A/B-series. Landscape base dimensions, like the existing
    /// entries: the Orientation control flips them.
    pub fn standard_sizes() -> Vec<PaperSize> {
        const IN_TO_MM: f64 = 25.4;
        vec![
            PaperSize {
                width_mm: 11.0 * IN_TO_MM,
                height_mm: 8.5 * IN_TO_MM,
                name: Some("ANSI A (Letter)".to_string()),
            },
            PaperSize {
                width_mm: 17.0 * IN_TO_MM,
                height_mm: 11.0 * IN_TO_MM,
                name: Some("ANSI B".to_string()),
            },
            PaperSize {
                width_mm: 22.0 * IN_TO_MM,
                height_mm: 17.0 * IN_TO_MM,
                name: Some("ANSI C".to_string()),
            },
            PaperSize {
                width_mm: 34.0 * IN_TO_MM,
                height_mm: 22.0 * IN_TO_MM,
                name: Some("ANSI D".to_string()),
            },
            PaperSize {
                width_mm: 44.0 * IN_TO_MM,
                height_mm: 34.0 * IN_TO_MM,
                name: Some("ANSI E".to_string()),
            },
            PaperSize {
                width_mm: 12.0 * IN_TO_MM,
                height_mm: 9.0 * IN_TO_MM,
                name: Some("ARCH A".to_string()),
            },
            PaperSize {
                width_mm: 18.0 * IN_TO_MM,
                height_mm: 12.0 * IN_TO_MM,
                name: Some("ARCH B".to_string()),
            },
            PaperSize {
                width_mm: 24.0 * IN_TO_MM,
                height_mm: 18.0 * IN_TO_MM,
                name: Some("ARCH C".to_string()),
            },
            PaperSize {
                width_mm: 36.0 * IN_TO_MM,
                height_mm: 24.0 * IN_TO_MM,
                name: Some("ARCH D".to_string()),
            },
            PaperSize {
                width_mm: 48.0 * IN_TO_MM,
                height_mm: 36.0 * IN_TO_MM,
                name: Some("ARCH E".to_string()),
            },
            PaperSize {
                width_mm: 297.0,
                height_mm: 210.0,
                name: Some("ISO A4".to_string()),
            },
            // The ISO entries used to be one size out of step (A3 held A4's
            // dimensions, A0 held A1's and true A0 was missing). Corrected
            // while TASK-19.2 added A4, with a test pinning every size.
            PaperSize {
                width_mm: 420.0,
                height_mm: 297.0,
                name: Some("ISO A3".to_string()),
            },
            PaperSize {
                width_mm: 594.0,
                height_mm: 420.0,
                name: Some("ISO A2".to_string()),
            },
            PaperSize {
                width_mm: 841.0,
                height_mm: 594.0,
                name: Some("ISO A1".to_string()),
            },
            PaperSize {
                width_mm: 1189.0,
                height_mm: 841.0,
                name: Some("ISO A0".to_string()),
            },
            PaperSize {
                width_mm: 353.0,
                height_mm: 250.0,
                name: Some("ISO B4".to_string()),
            },
            PaperSize {
                width_mm: 500.0,
                height_mm: 353.0,
                name: Some("ISO B3".to_string()),
            },
            PaperSize {
                width_mm: 707.0,
                height_mm: 500.0,
                name: Some("ISO B2".to_string()),
            },
            PaperSize {
                width_mm: 1000.0,
                height_mm: 707.0,
                name: Some("ISO B1".to_string()),
            },
            PaperSize {
                width_mm: 1414.0,
                height_mm: 1000.0,
                name: Some("ISO B0".to_string()),
            },
        ]
    }
}

/// One selectable paper size: a standard entry from the document's list, or
/// a user-defined custom size loaded from settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSizeChoice {
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    /// True for the standard sizes the size editor lists with checkboxes;
    /// false for the user's own sizes.
    pub standard: bool,
}

impl PrintSizeChoice {
    /// Use the standard name when present and label unnamed sheets Custom.
    pub fn from_paper(paper: &PaperSize) -> Self {
        Self {
            name: paper.name.clone().unwrap_or_else(|| "Custom".to_string()),
            width_mm: paper.width_mm,
            height_mm: paper.height_mm,
            standard: paper.name.is_some(),
        }
    }

    pub(super) fn paper(&self) -> PaperSize {
        PaperSize {
            width_mm: self.width_mm,
            height_mm: self.height_mm,
            name: Some(self.name.clone()),
        }
    }
}

/// Standard sizes visible before the user configures the picker.
pub fn default_enabled_names() -> Vec<String> {
    [
        "ANSI A (Letter)",
        "ANSI B",
        "ARCH B",
        "ARCH C",
        "ARCH D",
        "ARCH E",
        "ISO A4",
        "ISO A3",
        "ISO A2",
        "ISO A1",
        "ISO A0",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect()
}

/// Show standard dimensions in the chosen orientation and leave custom names intact.
pub fn paper_size_label(size: &PrintSizeChoice, landscape: bool) -> String {
    if !size.standard {
        return size.name.clone();
    }
    let (width_mm, height_mm) = if landscape {
        (
            size.width_mm.max(size.height_mm),
            size.width_mm.min(size.height_mm),
        )
    } else {
        (
            size.width_mm.min(size.height_mm),
            size.width_mm.max(size.height_mm),
        )
    };
    let (width, height, unit) = if size.name.starts_with("ANSI") || size.name.starts_with("ARCH") {
        (width_mm / 25.4, height_mm / 25.4, "in")
    } else {
        (width_mm, height_mm, "mm")
    };
    format!(
        "{} \u{b7} {} × {} {}",
        size.name,
        format_paper_dimension(width),
        format_paper_dimension(height),
        unit
    )
}

/// Paper labels show whole numbers without a decimal but must keep a real
/// half-inch (ANSI A is 8.5 in) instead of rounding it away like `{:.0}` did.
fn format_paper_dimension(value: f64) -> String {
    if (value - value.round()).abs() < 1e-8 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// The family a standard size belongs to, for the Paper Sizes groups:
/// `ANSI`, `ARCH`, `ISO A`, `ISO B`, ...
pub fn size_group(name: &str) -> String {
    match name.strip_prefix("ISO ") {
        Some(rest) => format!("ISO {}", rest.chars().next().unwrap_or(' ')),
        None => name
            .split_whitespace()
            .next()
            .unwrap_or("Other")
            .to_string(),
    }
}

impl PrintDialog {
    /// Apply the custom size draft after the host parses both dimensions into millimeters.
    /// Keep the draft for correction if the dimensions or name are invalid.
    pub fn save_custom_size(&mut self, width: Option<f64>, height: Option<f64>) {
        let name = self.custom_name.trim().to_string();
        if name.is_empty() {
            self.notice = Some("A custom size needs a name.".into());
            return;
        }
        let Some((width_mm, height_mm)) = width
            .zip(height)
            .filter(|&(w, h)| w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0)
        else {
            self.notice = Some("A custom size needs a positive width and height.".into());
            return;
        };
        if self.sizes.iter().enumerate().any(|(i, size)| {
            Some(i) != self.editing_custom_index && size.name.eq_ignore_ascii_case(&name)
        }) {
            self.notice = Some(format!("'{name}' already exists."));
            return;
        }
        let size = PrintSizeChoice {
            name,
            width_mm,
            height_mm,
            standard: false,
        };
        if let Some(index) = self.editing_custom_index.take() {
            let Some(old) = self.sizes.get_mut(index).filter(|s| !s.standard) else {
                return;
            };
            if self.enabled_custom.contains(&old.name) {
                self.enabled_custom.retain(|n| n != &old.name);
                self.enabled_custom.push(size.name.clone());
            }
            *old = size;
        } else {
            self.enabled_custom.push(size.name.clone());
            self.sizes.push(size);
        }
        self.custom_name.clear();
        self.custom_width_mm.clear();
        self.custom_height_mm.clear();
        self.notice = None;
    }
}
