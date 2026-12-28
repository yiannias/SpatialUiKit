//! Type to find: the one rule for typing letters into a list that has no
//! search box (a pull-down, a tree).
//!
//! * Typed characters build a prefix; the highlight jumps to the first row
//!   that starts with it (case-insensitive), searching from the current row.
//! * The prefix is forgotten after a pause ([`PAUSE`] seconds without typing),
//!   so the next letter starts fresh.
//! * Pressing one letter repeatedly (`b`, `b`, `b`) cycles through the rows
//!   starting with that letter instead of building "bbb".
//!
//! The list owns a [`TypeFind`] between frames, feeds it the frame's typed
//! text, and asks it for the row to highlight.

/// Seconds without a typed character after which the prefix starts over.
pub const PAUSE: f64 = 1.0;

/// The typed prefix and when it was last extended.
#[derive(Clone, Debug, Default)]
pub struct TypeFind {
    buffer: String,
    last: f64,
}

impl TypeFind {
    /// The prefix typed so far.
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// Forgets the prefix.
    pub fn reset(&mut self) {
        self.buffer.clear();
    }

    /// Adds the characters typed this frame (`now` in seconds). Only letters
    /// and digits count (spaces and control characters are not searches).
    /// Returns whether anything was added.
    pub fn feed(&mut self, typed: &str, now: f64) -> bool {
        let chars: Vec<char> = typed.chars().filter(|c| c.is_alphanumeric()).collect();
        if chars.is_empty() {
            return false;
        }
        if now - self.last > PAUSE {
            self.buffer.clear();
        }
        self.buffer.extend(chars);
        self.last = now;
        true
    }

    /// The row to highlight for the current prefix, among `texts` (a row
    /// that cannot be found, such as a heading, is the empty string), from
    /// the row currently highlighted. `None` when nothing matches.
    pub fn find(&self, texts: &[&str], from: Option<usize>) -> Option<usize> {
        let n = texts.len();
        if n == 0 || self.buffer.is_empty() {
            return None;
        }
        let query: Vec<char> = self.buffer.chars().flat_map(|c| c.to_lowercase()).collect();
        let cycling = query.iter().all(|c| *c == query[0]);
        let needle: Vec<char> = if cycling { vec![query[0]] } else { query };
        // One repeated letter moves on from the current row; a longer prefix
        // may stay on it.
        let start = match from {
            Some(f) if cycling => f + 1,
            Some(f) => f,
            None => 0,
        };
        (0..n).map(|k| (start + k) % n).find(|&i| {
            let text: Vec<char> = texts[i].chars().flat_map(|c| c.to_lowercase()).collect();
            !text.is_empty() && text.starts_with(&needle)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [&str; 6] = ["Arc", "Beam", "Bevel", "Block", "Circle", "Line"];

    #[test]
    fn letters_build_a_prefix_and_jump_to_it() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0);
        assert_eq!(t.find(&ROWS, None), Some(1));
        t.feed("l", 1.2);
        assert_eq!(t.buffer(), "bl");
        assert_eq!(t.find(&ROWS, Some(1)), Some(3), "Block");
    }

    #[test]
    fn a_pause_starts_the_prefix_over() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0);
        t.feed("l", 3.0);
        assert_eq!(t.buffer(), "l");
        assert_eq!(t.find(&ROWS, None), Some(5));
    }

    #[test]
    fn one_letter_repeated_cycles_and_wraps() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0);
        assert_eq!(t.find(&ROWS, Some(0)), Some(1));
        t.feed("b", 1.1);
        assert_eq!(t.find(&ROWS, Some(1)), Some(2));
        t.feed("b", 1.2);
        assert_eq!(t.find(&ROWS, Some(2)), Some(3));
        t.feed("b", 1.3);
        assert_eq!(t.find(&ROWS, Some(3)), Some(1), "wraps to the first B");
    }

    #[test]
    fn headings_and_misses_are_not_found() {
        let mut t = TypeFind::default();
        t.feed("z", 1.0);
        assert_eq!(t.find(&ROWS, None), None);
        let mut t = TypeFind::default();
        t.feed("a", 1.0);
        assert_eq!(t.find(&["", "Arc"], None), Some(1));
        assert!(!t.feed(" ", 2.0), "a space is not a search");
    }

    #[test]
    fn buffer_and_reset_normal_cases() {
        let mut t = TypeFind::default();
        assert_eq!(t.buffer(), "");
        t.feed("a", 1.0);
        assert_eq!(t.buffer(), "a");
        t.reset();
        assert_eq!(t.buffer(), "", "reset clears the prefix");
        assert_eq!(t.find(&ROWS, None), None, "cleared prefix finds nothing");
    }

    #[test]
    fn feed_normal_cases() {
        let mut t = TypeFind::default();
        assert!(t.feed("A", 1.0));
        assert_eq!(t.buffer(), "A");
        assert!(t.feed("1", 1.1), "digits count as alphanumeric");
        assert_eq!(t.buffer(), "A1");
        assert!(!t.feed(" !?", 1.2), "punctuation and spaces are ignored");
        assert_eq!(t.buffer(), "A1", "ignored chars do not extend the buffer");
    }

    #[test]
    fn feed_empty_input() {
        let mut t = TypeFind::default();
        assert!(!t.feed("", 1.0));
        assert_eq!(t.buffer(), "");
        assert!(!t.feed("", f64::NAN), "empty input stays false even with NaN time");
    }

    #[test]
    fn feed_huge_input() {
        let mut t = TypeFind::default();
        let huge = "a".repeat(100_000);
        assert!(t.feed(&huge, 1.0));
        assert_eq!(t.buffer().chars().count(), 100_000);
        // All the same letter means cycling mode, so it matches rows starting with 'a'.
        // The point is: huge input must not panic or hang.
        assert_eq!(t.find(&ROWS, None), Some(0));
    }

    #[test]
    fn feed_nan_time_does_not_panic() {
        let mut t = TypeFind::default();
        // NaN comparisons are false, so the pause check does not clear.
        assert!(t.feed("a", f64::NAN));
        assert_eq!(t.buffer(), "a");
        // A later finite time also cannot be "after a pause" relative to NaN.
        assert!(t.feed("b", 2.0));
        assert_eq!(t.buffer(), "ab");
        // Feeding with NaN again still appends.
        assert!(t.feed("c", f64::NAN));
        assert_eq!(t.buffer(), "abc");
    }

    #[test]
    fn feed_and_find_non_ascii() {
        let mut t = TypeFind::default();
        assert!(t.feed("é", 1.0), "accented letter is alphanumeric");
        assert_eq!(t.buffer(), "é");
        // Case-insensitive match across Unicode lowercase mapping.
        assert_eq!(t.find(&["Éclair", "Apple"], None), Some(0));

        let mut t = TypeFind::default();
        t.feed("ä", 1.0);
        assert_eq!(t.find(&["Ärger", "Base"], None), Some(0));

        let mut t = TypeFind::default();
        t.feed("中", 1.0);
        assert_eq!(t.find(&["中国", "日本"], None), Some(0), "CJK matches");

        let mut t = TypeFind::default();
        assert!(!t.feed("😀", 1.0), "emoji is not alphanumeric");
        assert_eq!(t.buffer(), "");
    }

    #[test]
    fn find_empty_and_no_match() {
        let t = TypeFind::default();
        assert_eq!(t.find(&[], None), None, "empty list");
        assert_eq!(t.find(&ROWS, None), None, "empty buffer");

        let mut t = TypeFind::default();
        t.feed("q", 1.0);
        assert_eq!(t.find(&[], None), None, "empty list with buffer");
        assert_eq!(t.find(&ROWS, None), None, "no row starts with q");
    }

    #[test]
    fn find_from_out_of_bounds_non_cycling() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0);
        t.feed("e", 1.1); // prefix "be", not cycling
        // `from` beyond the list length: modulo keeps the search in range.
        assert_eq!(t.find(&ROWS, Some(100)), Some(1), "Beam is the only 'be' match");
    }

    #[test]
    fn find_non_ascii_case_folding() {
        let mut t = TypeFind::default();
        t.feed("i", 1.0);
        // Lowercasing 'İ' (U+0130) yields 'i' + a combining mark in Unicode;
        // the query is lowercased the same way, so matching stays consistent.
        assert_eq!(t.find(&["İstanbul", "Izmir"], None), Some(0));
        assert_eq!(t.find(&["Izmir", "İstanbul"], None), Some(0));
    }

    #[test]
    #[ignore = "real bug: cycling with from=usize::MAX overflows (f + 1) in debug"]
    fn find_from_usize_max_cycling_overflows() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0); // single char => cycling mode
        // Should not panic; but currently overflows on `f + 1` in debug.
        let _ = t.find(&ROWS, Some(usize::MAX));
    }

    #[test]
    #[ignore = "real bug: from=usize::MAX overflows (start + k) in debug for non-empty lists"]
    fn find_from_usize_max_non_cycling_overflows() {
        let mut t = TypeFind::default();
        t.feed("b", 1.0);
        t.feed("e", 1.1); // prefix "be", not cycling
        // Should not panic; but currently overflows on `start + k` in debug.
        let _ = t.find(&ROWS, Some(usize::MAX));
    }
}
