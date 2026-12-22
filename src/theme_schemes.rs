//! The nine built-in color schemes: each has a slug, a label, and the base
//! theme it sits on. The seven file-based schemes ship as JSON in `themes/`.

use crate::theme::{Theme, ThemePalette};

/// One built-in color scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltInScheme {
    /// Stable identifier, also the name of the scheme's file in `themes/`.
    pub slug: &'static str,
    /// Name shown to the user.
    pub label: &'static str,
    /// The base theme the scheme is built on.
    pub base: Theme,
}

/// Every built-in scheme, in the order the Themes panel lists them.
pub const BUILT_IN_SCHEMES: [BuiltInScheme; 9] = [
    BuiltInScheme {
        slug: "dark",
        label: "Dark",
        base: Theme::Dark,
    },
    BuiltInScheme {
        slug: "light",
        label: "Light",
        base: Theme::Light,
    },
    BuiltInScheme {
        slug: "graphite",
        label: "Graphite",
        base: Theme::Dark,
    },
    BuiltInScheme {
        slug: "slate",
        label: "Slate (cool)",
        base: Theme::Dark,
    },
    BuiltInScheme {
        slug: "sandstone",
        label: "Sandstone (warm)",
        base: Theme::Dark,
    },
    BuiltInScheme {
        slug: "contrast",
        label: "High Contrast",
        base: Theme::Dark,
    },
    BuiltInScheme {
        slug: "white",
        label: "Neutral White",
        base: Theme::Light,
    },
    BuiltInScheme {
        slug: "parchment",
        label: "Parchment (warm paper)",
        base: Theme::Light,
    },
    BuiltInScheme {
        slug: "light-grey",
        label: "Light Grey",
        base: Theme::Light,
    },
];

/// The built-in scheme with this slug, or `None` if there is no such scheme.
pub fn built_in_scheme(slug: &str) -> Option<&'static BuiltInScheme> {
    BUILT_IN_SCHEMES.iter().find(|scheme| scheme.slug == slug)
}

/// The full palette for a built-in scheme, or `None` if the slug is unknown.
/// `dark` and `light` come from code; the other seven are parsed from
/// `themes/<slug>.json`. A file that fails to parse also gives `None`.
pub fn built_in_scheme_palette(slug: &str) -> Option<ThemePalette> {
    let json = match slug {
        "dark" => return Some(ThemePalette::dark()),
        "light" => return Some(ThemePalette::light()),
        "graphite" => include_str!("../themes/graphite.json"),
        "slate" => include_str!("../themes/slate.json"),
        "sandstone" => include_str!("../themes/sandstone.json"),
        "contrast" => include_str!("../themes/contrast.json"),
        "white" => include_str!("../themes/white.json"),
        "parchment" => include_str!("../themes/parchment.json"),
        "light-grey" => include_str!("../themes/light-grey.json"),
        _ => return None,
    };
    serde_json::from_str(json).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn every_scheme_has_a_palette() {
        for scheme in BUILT_IN_SCHEMES {
            assert!(
                built_in_scheme_palette(scheme.slug).is_some(),
                "no palette for {}",
                scheme.slug
            );
        }
    }

    #[test]
    fn each_palette_base_matches_its_scheme_base() {
        for scheme in BUILT_IN_SCHEMES {
            let palette = built_in_scheme_palette(scheme.slug).expect(scheme.slug);
            assert_eq!(palette.base, scheme.base, "base mismatch for {}", scheme.slug);
        }
    }

    #[test]
    fn file_schemes_differ_from_their_base_palette() {
        let dark = ThemePalette::dark();
        let light = ThemePalette::light();
        for scheme in BUILT_IN_SCHEMES {
            if matches!(scheme.slug, "dark" | "light") {
                continue;
            }
            let palette = built_in_scheme_palette(scheme.slug).expect(scheme.slug);
            let base = match scheme.base {
                Theme::Dark => &dark,
                Theme::Light => &light,
            };
            assert_ne!(&palette, base, "{} equals its base palette", scheme.slug);
        }
    }

    #[test]
    fn graphite_window_background_is_313135() {
        let palette = built_in_scheme_palette("graphite").expect("graphite");
        assert_eq!(
            palette.window.background.color32().expect("colour"),
            Color32::from_rgb(0x31, 0x31, 0x35)
        );
    }

    #[test]
    fn unknown_slug_is_none() {
        assert!(built_in_scheme("no-such-scheme").is_none());
        assert!(built_in_scheme_palette("no-such-scheme").is_none());
    }
}
