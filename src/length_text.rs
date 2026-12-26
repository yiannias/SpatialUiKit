//! Parsing for lengths typed into fields, independent of any display settings.

/// What unit to use when typed text has no unit mark or suffix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BareUnit {
    /// Interpret unmarked values as inches.
    Inches,
    /// Interpret unmarked values as centimeters.
    Centimeters,
    /// Interpret unmarked values as millimeters.
    Millimeters,
}

/// Reads a typed length and returns millimeters, or `None` when it is not one.
///
/// Architectural feet and inch marks always specify inches, regardless of
/// `bare`; suffixes `mm`, `cm`, `m`, `in`, and `ft` specify their own units.
pub fn parse_length_mm(text: &str, bare: BareUnit) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() || has_doubled_hyphen(text) {
        return None;
    }
    let lower = text.to_ascii_lowercase();

    if let Some((feet, inches, negative)) = split_feet_inches_words(&lower) {
        let feet = parse_mixed_or_decimal(feet)?;
        let inches = parse_mixed_or_decimal(inches)?;
        let sign = if negative { -1.0 } else { 1.0 };
        return finite((feet.abs() * 12.0 + inches) * sign * 25.4);
    }

    if text.contains('\'') || text.ends_with('"') {
        return finite(parse_architectural_inches(text)? * 25.4);
    }

    for (suffix, scale) in [
        ("mm", 1.0),
        ("cm", 10.0),
        ("in", 25.4),
        ("ft", 304.8),
        ("m", 1000.0),
    ] {
        if lower.ends_with(suffix) {
            let number = text[..text.len() - suffix.len()].trim();
            return finite(parse_mixed_or_decimal(number)? * scale);
        }
    }
    let scale = match bare {
        BareUnit::Inches => 25.4,
        BareUnit::Centimeters => 10.0,
        BareUnit::Millimeters => 1.0,
    };
    finite(parse_mixed_or_decimal(text)? * scale)
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

fn has_doubled_hyphen(s: &str) -> bool {
    let mut previous_was_hyphen = false;
    for ch in s.chars().filter(|ch| !ch.is_whitespace()) {
        if ch == '-' && previous_was_hyphen {
            return true;
        }
        previous_was_hyphen = ch == '-';
    }
    false
}

fn strip_valid_thousands_commas(s: &str) -> Option<String> {
    let s = s.trim();
    if !s.contains(',') {
        return Some(s.to_string());
    }
    let groups: Vec<&str> = s.split(',').collect();
    if groups.len() < 2
        || groups[0].is_empty()
        || groups[0].len() > 3
        || !groups[0].bytes().all(|b| b.is_ascii_digit())
        || groups[1..]
            .iter()
            .any(|g| g.len() != 3 || !g.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(s.replace(',', ""))
}

fn parse_unsigned_mixed(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (whole, fraction) = if let Some((whole, fraction)) = s.split_once('-') {
        (Some(whole.trim()), fraction.trim())
    } else if let Some((whole, fraction)) = s.split_once(' ') {
        (Some(whole.trim()), fraction.trim())
    } else {
        (None, s)
    };
    let value = if fraction.contains('/') {
        let (numerator, denominator) = fraction.split_once('/')?;
        if denominator.contains('/') {
            return None;
        }
        let n = strip_valid_thousands_commas(numerator)?
            .parse::<f64>()
            .ok()?;
        let d = strip_valid_thousands_commas(denominator)?
            .parse::<f64>()
            .ok()?;
        if d == 0.0 {
            return None;
        }
        let frac = n / d;
        match whole {
            Some(w) => strip_valid_thousands_commas(w)?.parse::<f64>().ok()? + frac,
            None => frac,
        }
    } else {
        if whole.is_some() {
            return None;
        }
        strip_valid_thousands_commas(fraction)?
            .parse::<f64>()
            .ok()?
    };
    finite(value)
}

fn parse_mixed_or_decimal(s: &str) -> Option<f64> {
    let s = s.trim();
    let (negative, rest) = match s.strip_prefix('-') {
        Some(rest) => (true, rest.trim()),
        None => (false, s),
    };
    let value = parse_unsigned_mixed(rest)?;
    finite(if negative { -value } else { value })
}

fn parse_architectural_inches(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some((feet_part, rest)) = s.split_once('\'') {
        let (negative, feet_part) = match feet_part.trim().strip_prefix('-') {
            Some(rest) => (true, rest.trim()),
            None => (false, feet_part.trim()),
        };
        let feet = strip_valid_thousands_commas(feet_part)?
            .parse::<f64>()
            .ok()
            .and_then(finite)?;
        let rest = rest.trim().strip_suffix('"').unwrap_or(rest.trim()).trim();
        let rest = rest.strip_prefix('-').unwrap_or(rest).trim();
        let inches = if rest.is_empty() {
            0.0
        } else {
            parse_mixed_or_decimal(rest)?
        };
        let total = feet * 12.0 + inches;
        finite(if negative { -total } else { total })
    } else {
        let rest = s.strip_suffix('"')?.trim();
        parse_mixed_or_decimal(rest)
    }
}

fn split_feet_inches_words(lower: &str) -> Option<(&str, &str, bool)> {
    let ft = lower.find("ft")?;
    let feet_raw = lower[..ft].trim();
    let rest = lower[ft + 2..].trim().strip_suffix("in")?.trim();
    let (negative, feet) = if let Some(rest) = feet_raw.strip_prefix('-') {
        (true, rest.trim())
    } else {
        (false, feet_raw)
    };
    let inches = rest.strip_prefix('-').unwrap_or(rest).trim();
    (!feet.is_empty()).then_some((feet, inches, negative))
}

#[cfg(test)]
mod tests {
    use super::{BareUnit, parse_length_mm};

    fn mm(s: &str, bare: BareUnit) -> f64 {
        parse_length_mm(s, bare).unwrap()
    }

    #[test]
    fn accepts_forms_and_units() {
        let b = BareUnit::Millimeters;
        assert!((mm("12.5", b) - 12.5).abs() < 1e-9);
        assert!((mm("1/2", b) - 0.5).abs() < 1e-9);
        assert!((mm("1-1/2", b) - 1.5).abs() < 1e-9);
        assert!((mm("1 1/2", b) - 1.5).abs() < 1e-9);
        assert!((mm("3\"", b) - 76.2).abs() < 1e-9);
        assert!((mm("1/2\"", b) - 12.7).abs() < 1e-9);
        assert!((mm("1'", b) - 304.8).abs() < 1e-9);
        assert!((mm("1'-6\"", b) - 457.2).abs() < 1e-9);
        assert!((mm("1'6", b) - 457.2).abs() < 1e-9);
        assert!((mm("1' 6 1/2\"", b) - 469.9).abs() < 1e-9);
        assert!((mm("1,234 mm", b) - 1234.0).abs() < 1e-9);
        assert!((mm("25.4mm", b) - 25.4).abs() < 1e-9);
        assert!((mm("2.54cm", b) - 25.4).abs() < 1e-9);
        assert!((mm("0.0254m", b) - 25.4).abs() < 1e-9);
        assert!((mm("1in", b) - 25.4).abs() < 1e-9);
        assert!((mm("1ft", b) - 304.8).abs() < 1e-9);
        assert!((mm("1 ft 6 in", b) - 457.2).abs() < 1e-9);
        assert!((mm("1ft-6in", b) - 457.2).abs() < 1e-9);
        assert!((mm("1 ft - 6 in", b) - 457.2).abs() < 1e-9);
        assert!((mm("1ft-6 1/2in", b) - 469.9).abs() < 1e-9);
    }

    #[test]
    fn bare_units_and_signs() {
        assert!((mm("1", BareUnit::Inches) - 25.4).abs() < 1e-9);
        assert!((mm("1", BareUnit::Centimeters) - 10.0).abs() < 1e-9);
        assert_eq!(mm("0", BareUnit::Millimeters), 0.0);
        assert_eq!(mm("-2", BareUnit::Millimeters), -2.0);
        assert!((mm("-1'6\"", BareUnit::Millimeters) + 457.2).abs() < 1e-9);
        assert!((mm("-1ft-6in", BareUnit::Millimeters) + 457.2).abs() < 1e-9);
        assert!((mm("-1 ft - 6 in", BareUnit::Millimeters) + 457.2).abs() < 1e-9);
    }

    #[test]
    fn rejects_invalid_text_and_non_finite_results() {
        for s in [
            "",
            "abc",
            "1/",
            "/2",
            "1/0",
            "1,5",
            "1''",
            "--1",
            "1--1/2",
            "1--1/2\"",
            "1 - -1/2",
            "1ft--6in",
            "1e999",
        ] {
            assert!(parse_length_mm(s, BareUnit::Millimeters).is_none(), "{s:?}");
        }
    }
}
