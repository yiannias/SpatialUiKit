//! One undo history for a window's own edits: finished steps in `past`, undone
//! steps in `future`, and at most one edit still being made (a typing run or a
//! drag) held `open` until it finishes, so the run is one undo step however
//! many frames it spans.
//!
//! This is the one shared shape behind the style windows' private histories
//! (SDB's Text, Leader, and Point `PendingHistory`, Units `History`, the Fill
//! and Dimension `UndoLog`s, and Table's snapshot fields). It is pure: it reads
//! no egui input and imports no app code. Each window works out for itself
//! whether the keyboard is taken by a field and whether the pointer is down,
//! and passes that one `active` answer to [`UndoHistory::record`], because a
//! field being typed in keeps Ctrl+Z for its own text undo in every window.
//!
//! Three adoption choices stay with the adopting window, deliberately:
//!
//! 1. Whether undo flushes an open edit first ([`UndoHistory::undo`] does, as
//!    Text does) or drops it ([`UndoHistory::discard_open`], as Fill does).
//! 2. The depth: [`UndoHistory::default`] keeps 100 steps (Fill, Dimension, and
//!    Units today); [`UndoHistory::unbounded`] keeps every step (Text and Table
//!    today, until a shared depth is decided).
//! 3. Whether Apply or Discard clears the history. [`UndoHistory::clear`] is
//!    there for the windows that do; nothing here clears on its own.
//!
//! The snapshot type is the caller's: a whole staged map, a whole draft map,
//! or one `(style name, fields)` entry for a per-style history.

/// How many finished steps [`UndoHistory::default`] keeps.
pub const DEFAULT_DEPTH: usize = 100;

/// The undo steps of one window's edits, generic over the snapshot type.
#[derive(Clone, Debug)]
pub struct UndoHistory<T> {
    past: Vec<T>,
    future: Vec<T>,
    open: Option<T>,
    depth: usize,
}

impl<T> Default for UndoHistory<T> {
    fn default() -> Self {
        Self::with_depth(DEFAULT_DEPTH)
    }
}

impl<T> UndoHistory<T> {
    /// An empty history keeping at most `depth` finished steps in each
    /// direction; the oldest step falls off first. A depth of 0 keeps no
    /// steps at all, which makes every undo a no-op.
    pub fn with_depth(depth: usize) -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            open: None,
            depth,
        }
    }

    /// An empty history with no depth cap, for a window whose steps were
    /// unbounded before this part existed.
    pub fn unbounded() -> Self {
        Self::with_depth(usize::MAX)
    }

    /// Pushes a finished before-state onto the past, dropping the oldest step
    /// past this history's depth. Does not touch the future stack: a caller
    /// recording a new step through [`UndoHistory::record`] gets the redo
    /// clear from there, and a caller pushing the current value onto the
    /// future while undoing must not lose the steps already there.
    pub fn push_past(&mut self, value: T) {
        self.past.push(value);
        self.trim_past();
    }

    /// Pushes a finished after-state onto the future (the redo stack), dropping
    /// the oldest entry past this history's depth.
    pub fn push_future(&mut self, value: T) {
        self.future.push(value);
        if self.future.len() > self.depth {
            let excess = self.future.len() - self.depth;
            self.future.drain(..excess);
        }
    }

    /// Closes the open edit, if any, as one finished step.
    pub fn flush_open(&mut self) {
        if let Some(open) = self.open.take() {
            self.past.push(open);
            self.trim_past();
        }
    }

    /// Drops the open edit without recording it; finished steps are untouched.
    /// For a window whose undo throws an unfinished edit away instead of
    /// undoing it.
    pub fn discard_open(&mut self) {
        self.open = None;
    }

    /// The newest finished step, flushing any open edit into the past first so
    /// an edit still being made can be undone straight away. For a history
    /// whose steps name something else (a style) while the caller swaps the
    /// matching current value itself.
    pub fn pop_undo(&mut self) -> Option<T> {
        self.flush_open();
        self.past.pop()
    }

    /// The newest undone step, flushing any open edit into the past first (as
    /// [`UndoHistory::pop_undo`]).
    pub fn pop_redo(&mut self) -> Option<T> {
        self.flush_open();
        self.future.pop()
    }

    /// Rewrites every held snapshot in place: past, future, and the open edit.
    /// For a rename, so undo after the rename restores snapshots that name the
    /// new style.
    pub fn retarget(&mut self, mut rewrite: impl FnMut(&mut T)) {
        for snapshot in self
            .past
            .iter_mut()
            .chain(&mut self.future)
            .chain(&mut self.open)
        {
            rewrite(snapshot);
        }
    }

    /// Forgets every step, open edit included, keeping this history's depth.
    /// For Apply or Discard ending the edits these steps belonged to.
    pub fn clear(&mut self) {
        *self = Self::with_depth(self.depth);
    }

    /// Whether an undo press would do something: a finished step exists, or an
    /// open edit exists that [`UndoHistory::undo`] would flush and undo.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty() || self.open.is_some()
    }

    /// Whether a redo press would do something.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    fn trim_past(&mut self) {
        if self.past.len() > self.depth {
            let excess = self.past.len() - self.depth;
            self.past.drain(..excess);
        }
    }
}

impl<T: PartialEq> UndoHistory<T> {
    /// Notes one frame's edit: `before` is the snapshot at the frame's start,
    /// `now` the snapshot at its end, and `active` whether the keyboard or the
    /// pointer is still busy with the edit. While active, the before-state
    /// stays open and the run remains one step; the first inactive frame
    /// closes it. An edit typed back to its starting snapshot drops the open
    /// edit instead of recording it, and a changed frame clears the redo
    /// stack, as every copied history here did.
    pub fn record(&mut self, before: T, now: &T, active: bool) {
        if *now != before {
            self.open.get_or_insert(before);
            self.future.clear();
        }
        if self.open.as_ref().is_some_and(|open| open == now) {
            self.open = None;
        }
        if !active {
            self.flush_open();
        }
    }

    /// One undo press, at the frame's start: flushes any open edit, then swaps
    /// `current` with the newest finished step, leaving the replaced value for
    /// redo. Returns whether anything was undone.
    pub fn undo(&mut self, current: &mut T) -> bool {
        self.flush_open();
        match self.past.pop() {
            Some(previous) => {
                self.future.push(std::mem::replace(current, previous));
                true
            }
            None => false,
        }
    }

    /// One redo press: the mirror of [`UndoHistory::undo`].
    pub fn redo(&mut self, current: &mut T) -> bool {
        self.flush_open();
        match self.future.pop() {
            Some(next) => {
                self.past.push(std::mem::replace(current, next));
                self.trim_past();
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UndoHistory;

    #[test]
    fn a_typing_run_is_one_step_and_undo_redo_swap_the_current_value() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        history.record(current.clone(), &"b".to_owned(), true);
        current = "b".to_owned();
        history.record(current.clone(), &"c".to_owned(), true);
        current = "c".to_owned();
        history.record(current.clone(), &current.clone(), false);

        assert!(history.can_undo());
        assert!(history.undo(&mut current));
        assert_eq!(current, "a", "the whole run undoes in one press");
        assert!(!history.can_undo());
        assert!(history.redo(&mut current));
        assert_eq!(current, "c");
        assert!(!history.can_redo());
    }

    #[test]
    fn typing_back_to_the_start_drops_the_open_edit() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"b".to_owned(), true);
        history.record("b".to_owned(), &"a".to_owned(), false);
        assert!(
            !history.can_undo(),
            "no step was finished, so nothing to undo"
        );
    }

    #[test]
    fn an_unchanged_frame_records_nothing() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"a".to_owned(), false);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn undo_and_redo_on_empty_history_leave_the_value_alone() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        assert!(!history.undo(&mut current));
        assert!(!history.redo(&mut current));
        assert_eq!(current, "a");
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        history.record(current.clone(), &"b".to_owned(), false);
        current = "b".to_owned();
        assert!(history.undo(&mut current));
        assert!(history.can_redo());
        history.record(current.clone(), &"z".to_owned(), false);
        assert!(
            !history.can_redo(),
            "editing after undo forgets the undone step"
        );
    }

    #[test]
    fn undo_flushes_an_open_edit_first() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        history.record(current.clone(), &"b".to_owned(), true);
        current = "b".to_owned();
        // Still busy (typing), but Ctrl+Z flushes the open edit, then undoes it.
        assert!(history.undo(&mut current));
        assert_eq!(current, "a");
        assert!(history.can_redo());
    }

    #[test]
    fn discard_open_drops_the_open_edit_without_touching_finished_steps() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        history.record(current.clone(), &"b".to_owned(), false);
        current = "b".to_owned();
        history.record(current.clone(), &"c".to_owned(), true);
        current = "c".to_owned();
        history.discard_open();
        assert!(history.undo(&mut current));
        assert_eq!(
            current, "a",
            "the discarded open edit is not what undo returns"
        );
        assert!(!history.can_undo());
    }

    #[test]
    fn the_depth_cap_drops_the_oldest_steps() {
        let mut history = UndoHistory::with_depth(2);
        history.push_past(1);
        history.push_past(2);
        history.push_past(3);
        assert_eq!(history.pop_undo(), Some(3));
        assert_eq!(history.pop_undo(), Some(2));
        assert_eq!(history.pop_undo(), None, "step 1 fell off the capped past");
    }

    #[test]
    fn the_default_depth_is_100() {
        let mut history = UndoHistory::default();
        for value in 0..105 {
            history.push_past(value);
        }
        let mut kept = 0;
        while history.pop_undo().is_some() {
            kept += 1;
        }
        assert_eq!(kept, 100);
        assert_eq!(history.pop_undo(), None);
    }

    #[test]
    fn unbounded_keeps_every_step() {
        let mut history = UndoHistory::unbounded();
        for value in 0..105 {
            history.push_past(value);
        }
        let mut kept = 0;
        while history.pop_undo().is_some() {
            kept += 1;
        }
        assert_eq!(kept, 105);
    }

    #[test]
    fn clear_forgets_everything_and_keeps_the_depth() {
        let mut history = UndoHistory::with_depth(1);
        history.push_past(1);
        history.push_future(9);
        history.clear();
        assert!(!history.can_undo());
        assert!(!history.can_redo());
        history.push_past(2);
        history.push_past(3);
        assert_eq!(history.pop_undo(), Some(3));
        assert_eq!(
            history.pop_undo(),
            None,
            "the depth of 1 survived the clear"
        );
    }

    #[test]
    fn pop_undo_and_pop_redo_flush_the_open_edit() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"b".to_owned(), true);
        assert_eq!(history.pop_undo(), Some("a".to_owned()));
        history.push_future("z".to_owned());
        assert_eq!(history.pop_redo(), Some("z".to_owned()));
    }

    #[test]
    fn pop_operations_serve_a_per_style_entry() {
        // Fill's shape: each step names the style it belongs to.
        let mut history: UndoHistory<(String, i32)> = UndoHistory::default();
        history.push_past(("Fill A".to_owned(), 1));
        history.push_past(("Fill B".to_owned(), 2));
        let (name, before) = history.pop_undo().expect("a step");
        assert_eq!((name.as_str(), before), ("Fill B", 2));
        history.push_future(("Fill B".to_owned(), 7));
        assert_eq!(history.pop_redo(), Some(("Fill B".to_owned(), 7)));
    }

    #[test]
    fn retarget_rewrites_past_future_and_open() {
        let rename = |snapshot: &mut Vec<String>| {
            for entry in snapshot.iter_mut() {
                *entry = entry.replace("old", "renamed");
            }
        };
        // Past and future.
        let mut history: UndoHistory<Vec<String>> = UndoHistory::default();
        history.push_past(vec!["old".to_owned()]);
        history.push_future(vec!["old then".to_owned()]);
        history.retarget(rename);
        assert_eq!(history.pop_undo(), Some(vec!["renamed".to_owned()]));
        assert_eq!(history.pop_redo(), Some(vec!["renamed then".to_owned()]));
        // The open edit.
        let mut history: UndoHistory<Vec<String>> = UndoHistory::default();
        history.record(vec!["old".to_owned()], &vec!["other".to_owned()], true);
        history.retarget(rename);
        assert_eq!(
            history.pop_undo(),
            Some(vec!["renamed".to_owned()]),
            "flushing the open edit pushes its retargeted before-state"
        );
    }
}
