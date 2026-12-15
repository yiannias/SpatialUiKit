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
//! 1. What an undo or redo press does with an open edit, as one choice
//!    ([`OpenEdit`]) that every press takes explicitly, with no default:
//!    flush it and then step (Text, Leader, and Point), leave it held (Units
//!    and Table), or throw it away (Fill). Each of the four presses, `undo`,
//!    `redo`, `pop_undo`, and `pop_redo`, takes the choice, so no press can
//!    flush an open edit silently by picking the wrong overload.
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

/// What an undo or redo press does with an edit still being made (one held
/// open by [`UndoHistory::record`] while its typing run or drag continues).
/// The copied window histories disagreed on exactly this, so each adopting
/// window passes the choice that preserves its own behaviour. Every press
/// (`undo`, `redo`, `pop_undo`, and `pop_redo`) takes the choice explicitly:
/// there is no default, so a window cannot flush an open edit by accident.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenEdit {
    /// Text, Leader, and Point: close the open edit as one finished step,
    /// then step (so undoing while an edit is still being made undoes that
    /// very edit).
    Flush,
    /// Units and Table: leave the open edit held, untouched, and step among
    /// the finished steps only. An open edit that is the only thing held
    /// makes the press do nothing, and stays held for the frame's own
    /// recording.
    Keep,
    /// Fill: throw the open edit away without recording it, then step. The
    /// throw happens even when there is no finished step to step to.
    Drop,
}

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

    /// The newest finished step, settling any open edit as `open_edit` says
    /// first. For a history whose steps name something else (a style) while
    /// the caller swaps the matching current value itself: Fill passes
    /// [`OpenEdit::Drop`], so the pop throws its open edit away as its own
    /// step press does today.
    pub fn pop_undo(&mut self, open_edit: OpenEdit) -> Option<T> {
        self.settle_open(open_edit);
        self.past.pop()
    }

    /// The newest undone step, settling any open edit as `open_edit` says
    /// first (as [`UndoHistory::pop_undo`]).
    pub fn pop_redo(&mut self, open_edit: OpenEdit) -> Option<T> {
        self.settle_open(open_edit);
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

    /// Drops every held snapshot matching `drop_it`: from the past and the
    /// future, and from the open edit, which a matching snapshot drops
    /// outright instead of flushing into the past later. A non-matching open
    /// edit is left held, untouched. Survivors keep their order.
    ///
    /// For a deleted style in a per-style history (Fill's
    /// `(style name, fields)` steps), whose steps would otherwise bring its
    /// edits back under a name that no longer exists:
    /// [`UndoHistory::retarget`] can rewrite an entry but never remove one,
    /// and a whole-map history (Units, Table) needs no removal at all, as
    /// `retarget` can purge the style inside each snapshot there.
    pub fn drop_matching(&mut self, mut drop_it: impl FnMut(&T) -> bool) {
        self.past.retain(|snapshot| !drop_it(snapshot));
        self.future.retain(|snapshot| !drop_it(snapshot));
        if self.open.as_ref().is_some_and(|open| drop_it(open)) {
            self.open = None;
        }
    }

    /// Forgets every step, open edit included, keeping this history's depth.
    /// For Apply or Discard ending the edits these steps belonged to.
    pub fn clear(&mut self) {
        *self = Self::with_depth(self.depth);
    }

    /// Whether an undo press would do something: a finished step exists, or an
    /// open edit exists that a [`OpenEdit::Flush`] undo would flush and undo.
    /// (A [`OpenEdit::Keep`] undo needs a finished step of its own.)
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty() || self.open.is_some()
    }

    /// Whether a redo press would do something.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Forgets every undone step, leaving the finished steps and any open
    /// edit untouched. For a caller that pushes a finished before-state
    /// itself ([`UndoHistory::push_past`]) and must invalidate redo on each
    /// such step, as [`UndoHistory::record`] does on a changed frame and as
    /// Dimension's recorder does today.
    pub fn clear_redo(&mut self) {
        self.future.clear();
    }

    /// Settles any open edit the way an undo or redo press was told to:
    /// closed as a step, left held, or thrown away.
    fn settle_open(&mut self, open_edit: OpenEdit) {
        match open_edit {
            OpenEdit::Flush => self.flush_open(),
            OpenEdit::Keep => {}
            OpenEdit::Drop => self.discard_open(),
        }
    }

    /// One undo press, at the frame's start, settling any open edit as
    /// `open_edit` says first: swaps `current` with the newest finished
    /// step, leaving the replaced value for redo. Returns whether anything
    /// was undone.
    pub fn undo(&mut self, current: &mut T, open_edit: OpenEdit) -> bool {
        self.settle_open(open_edit);
        match self.past.pop() {
            Some(previous) => {
                self.future.push(std::mem::replace(current, previous));
                true
            }
            None => false,
        }
    }

    /// One redo press: the mirror of [`UndoHistory::undo`], settling any
    /// open edit the same way.
    pub fn redo(&mut self, current: &mut T, open_edit: OpenEdit) -> bool {
        self.settle_open(open_edit);
        match self.future.pop() {
            Some(next) => {
                self.past.push(std::mem::replace(current, next));
                self.trim_past();
                true
            }
            None => false,
        }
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
}

#[cfg(test)]
mod tests {
    use super::{OpenEdit, UndoHistory};

    /// A finished step (`a` to `b`) plus one edit still open (`b` to `c`),
    /// with `c` current.
    fn finished_then_open() -> (UndoHistory<String>, String) {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"b".to_owned(), false);
        history.record("b".to_owned(), &"c".to_owned(), true);
        (history, "c".to_owned())
    }

    #[test]
    fn keep_leaves_the_open_edit_alone_on_undo_and_redo() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Keep));
        assert_eq!(
            current, "a",
            "the finished step undoes, the open edit does not"
        );
        assert!(history.can_undo(), "the open edit is still held");
        assert!(history.redo(&mut current, OpenEdit::Keep));
        assert_eq!(current, "c");
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some("b".to_owned()),
            "the open edit survived both presses and flushes now"
        );
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("a".to_owned()));
    }

    #[test]
    fn keep_leaves_the_open_edit_alone_when_there_is_nothing_to_undo() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "b".to_owned();
        history.record("a".to_owned(), &current, true);
        assert!(
            !history.undo(&mut current, OpenEdit::Keep),
            "no finished step exists beyond the open edit's own before-state"
        );
        assert_eq!(current, "b");
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some("a".to_owned()),
            "the failed press left the open edit held"
        );
    }

    #[test]
    fn drop_throws_the_open_edit_away_on_undo() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Drop));
        assert_eq!(current, "a");
        assert!(!history.can_undo(), "the open edit went with the press");
    }

    #[test]
    fn drop_throws_the_open_edit_away_even_when_nothing_is_undone() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "b".to_owned();
        history.record("a".to_owned(), &current, true);
        assert!(!history.undo(&mut current, OpenEdit::Drop));
        assert_eq!(current, "b");
        assert!(!history.can_undo(), "the open edit is dropped either way");
    }

    #[test]
    fn drop_throws_the_open_edit_away_on_redo() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Keep));
        assert!(history.redo(&mut current, OpenEdit::Drop));
        assert_eq!(current, "c");
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some("a".to_owned()),
            "only the finished step remains; the open edit never flushed"
        );
        assert_eq!(history.pop_undo(OpenEdit::Flush), None);
    }

    #[test]
    fn flush_undoes_the_open_edit_itself() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Flush));
        assert_eq!(current, "b", "flushing makes the open edit the newest step");
        assert!(history.can_redo());
    }

    #[test]
    fn clear_redo_forgets_only_the_redo_side() {
        let (mut history, _current) = finished_then_open();
        history.push_future("z".to_owned());
        history.clear_redo();
        assert!(!history.can_redo());
        assert!(history.can_undo(), "past and the open edit are untouched");
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("b".to_owned()));
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("a".to_owned()));
        let mut empty: UndoHistory<String> = UndoHistory::default();
        empty.clear_redo();
        assert!(!empty.can_undo() && !empty.can_redo());
    }

    #[test]
    fn drop_matching_forgets_matching_steps_in_both_directions_and_keeps_the_open_edit() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.push_past("a".to_owned());
        history.push_past("b".to_owned());
        history.record("o".to_owned(), &"p".to_owned(), true);
        history.push_future("z".to_owned());
        history.drop_matching(|snapshot| snapshot == "a" || snapshot == "z");
        assert_eq!(history.pop_redo(OpenEdit::Keep), None, "z was dropped");
        assert_eq!(history.pop_undo(OpenEdit::Keep), Some("b".to_owned()));
        assert_eq!(history.pop_undo(OpenEdit::Keep), None, "a was dropped");
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some("o".to_owned()),
            "a non-matching open edit is untouched"
        );
    }

    #[test]
    fn drop_matching_drops_a_matching_open_edit_and_keeps_survivor_order() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.push_past("gone".to_owned());
        history.push_past("keep1".to_owned());
        history.push_past("gone".to_owned());
        history.push_past("keep2".to_owned());
        history.record("gone".to_owned(), &"other".to_owned(), true);
        history.push_future("keep3".to_owned());
        history.push_future("gone".to_owned());
        history.push_future("keep4".to_owned());
        history.drop_matching(|snapshot| snapshot == "gone");
        assert_eq!(
            history.pop_redo(OpenEdit::Keep),
            Some("keep4".to_owned()),
            "redo survivors keep their order"
        );
        assert_eq!(history.pop_redo(OpenEdit::Keep), Some("keep3".to_owned()));
        assert_eq!(
            history.pop_redo(OpenEdit::Keep),
            None,
            "gone redo is dropped"
        );
        assert_eq!(
            history.pop_undo(OpenEdit::Keep),
            Some("keep2".to_owned()),
            "undo survivors keep their order"
        );
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("keep1".to_owned()));
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            None,
            "the matching open edit was dropped, not flushed"
        );
    }

    #[test]
    fn pop_undo_keep_leaves_the_open_edit_held() {
        let (mut history, _current) = finished_then_open();
        assert_eq!(history.pop_undo(OpenEdit::Keep), Some("a".to_owned()));
        assert_eq!(
            history.pop_undo(OpenEdit::Keep),
            None,
            "with no finished step left, Keep still does not touch the open edit"
        );
        assert!(history.can_undo(), "the open edit is still held");
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("b".to_owned()));
    }

    #[test]
    fn pop_undo_drop_throws_the_open_edit_away() {
        let (mut history, _current) = finished_then_open();
        assert_eq!(history.pop_undo(OpenEdit::Drop), Some("a".to_owned()));
        assert!(
            !history.can_undo(),
            "the open edit went with the press, so a later flush finds nothing"
        );
        assert_eq!(history.pop_undo(OpenEdit::Flush), None);

        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"b".to_owned(), true);
        assert_eq!(history.pop_undo(OpenEdit::Drop), None);
        assert!(!history.can_undo(), "dropped even when nothing popped");
    }

    #[test]
    fn pop_redo_keep_leaves_the_open_edit_held() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Keep));
        assert_eq!(history.pop_redo(OpenEdit::Keep), Some("c".to_owned()));
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some("b".to_owned()),
            "the open edit survived the redo pop and flushes now"
        );
        assert_eq!(history.pop_undo(OpenEdit::Flush), None);
    }

    #[test]
    fn pop_redo_drop_throws_the_open_edit_away() {
        let (mut history, mut current) = finished_then_open();
        assert!(history.undo(&mut current, OpenEdit::Keep));
        assert_eq!(history.pop_redo(OpenEdit::Drop), Some("c".to_owned()));
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            None,
            "the open edit was dropped, so flushing finds nothing"
        );
    }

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
        assert!(history.undo(&mut current, OpenEdit::Flush));
        assert_eq!(current, "a", "the whole run undoes in one press");
        assert!(!history.can_undo());
        assert!(history.redo(&mut current, OpenEdit::Flush));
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
        assert!(!history.undo(&mut current, OpenEdit::Flush));
        assert!(!history.redo(&mut current, OpenEdit::Flush));
        assert_eq!(current, "a");
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        let mut current = "a".to_owned();
        history.record(current.clone(), &"b".to_owned(), false);
        current = "b".to_owned();
        assert!(history.undo(&mut current, OpenEdit::Flush));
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
        assert!(history.undo(&mut current, OpenEdit::Flush));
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
        assert!(history.undo(&mut current, OpenEdit::Flush));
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
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some(3));
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some(2));
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            None,
            "step 1 fell off the capped past"
        );
    }

    #[test]
    fn the_default_depth_is_100() {
        let mut history = UndoHistory::default();
        for value in 0..105 {
            history.push_past(value);
        }
        let mut kept = 0;
        while history.pop_undo(OpenEdit::Flush).is_some() {
            kept += 1;
        }
        assert_eq!(kept, 100);
        assert_eq!(history.pop_undo(OpenEdit::Flush), None);
    }

    #[test]
    fn unbounded_keeps_every_step() {
        let mut history = UndoHistory::unbounded();
        for value in 0..105 {
            history.push_past(value);
        }
        let mut kept = 0;
        while history.pop_undo(OpenEdit::Flush).is_some() {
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
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some(3));
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            None,
            "the depth of 1 survived the clear"
        );
    }

    #[test]
    fn pop_undo_and_pop_redo_flush_the_open_edit() {
        let mut history: UndoHistory<String> = UndoHistory::default();
        history.record("a".to_owned(), &"b".to_owned(), true);
        assert_eq!(history.pop_undo(OpenEdit::Flush), Some("a".to_owned()));
        history.push_future("z".to_owned());
        assert_eq!(history.pop_redo(OpenEdit::Flush), Some("z".to_owned()));
    }

    #[test]
    fn pop_operations_serve_a_per_style_entry() {
        // Fill's shape: each step names the style it belongs to.
        let mut history: UndoHistory<(String, i32)> = UndoHistory::default();
        history.push_past(("Fill A".to_owned(), 1));
        history.push_past(("Fill B".to_owned(), 2));
        let (name, before) = history.pop_undo(OpenEdit::Flush).expect("a step");
        assert_eq!((name.as_str(), before), ("Fill B", 2));
        history.push_future(("Fill B".to_owned(), 7));
        assert_eq!(
            history.pop_redo(OpenEdit::Flush),
            Some(("Fill B".to_owned(), 7))
        );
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
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some(vec!["renamed".to_owned()])
        );
        assert_eq!(
            history.pop_redo(OpenEdit::Flush),
            Some(vec!["renamed then".to_owned()])
        );
        // The open edit.
        let mut history: UndoHistory<Vec<String>> = UndoHistory::default();
        history.record(vec!["old".to_owned()], &vec!["other".to_owned()], true);
        history.retarget(rename);
        assert_eq!(
            history.pop_undo(OpenEdit::Flush),
            Some(vec!["renamed".to_owned()]),
            "flushing the open edit pushes its retargeted before-state"
        );
    }
}
