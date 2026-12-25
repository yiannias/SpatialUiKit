//! Generic held values and staged actions for Settings drafts.

/// One value held until the user applies the draft.
#[derive(Clone, Debug)]
pub struct Held<T: Clone + PartialEq> { baseline: T, working: T }
impl<T: Clone + PartialEq> Held<T> {
    /// Starts a draft from the currently applied value.
    pub fn new(applied: T) -> Self { Self { baseline: applied.clone(), working: applied } }
    /// Returns the current draft value.
    pub fn get(&self) -> &T { &self.working }
    /// Replaces the current draft value.
    pub fn set(&mut self, value: T) { self.working = value; }
    /// Whether the draft differs from its baseline.
    pub fn is_changed(&self) -> bool { self.working != self.baseline }
    /// Returns the value only when Apply should write it.
    pub fn changed(&self) -> Option<&T> { self.is_changed().then_some(&self.working) }
    /// Moves the baseline and working value to a new default.
    pub fn reset_to(&mut self, default: T) { self.baseline = default.clone(); self.working = default; }
}

/// Ordered app actions waiting for Apply, plus an optional reset-all request.
#[derive(Clone, Debug, Default)]
pub struct StagedChanges<A> { actions: Vec<A>, reset_all: bool }
impl<A> StagedChanges<A> {
    /// Starts with no staged changes.
    pub fn new() -> Self { Self { actions: Vec::new(), reset_all: false } }
    /// Adds an action in production order.
    pub fn stage(&mut self, action: A) { self.actions.push(action); }
    /// Borrows actions in apply order.
    pub fn actions(&self) -> &[A] { &self.actions }
    /// Removes and returns staged actions.
    pub fn take(&mut self) -> Vec<A> { std::mem::take(&mut self.actions) }
    /// Clears actions and marks reset-all as requested.
    pub fn reset_all(&mut self) { self.actions.clear(); self.reset_all = true; }
    /// Whether reset-all was requested.
    pub fn resets_all(&self) -> bool { self.reset_all }
    /// Whether an action or reset is waiting for Apply.
    pub fn is_dirty(&self) -> bool { self.reset_all || !self.actions.is_empty() }
}

/// Settings status shown while changes wait for Apply.
pub const UNSAVED_CHANGES: &str = "Unsaved changes";
/// Settings status shown after changes are applied.
pub const SAVED: &str = "Saved";
/// Apply hint when there is nothing to apply.
pub const NO_CHANGES_TO_APPLY: &str = "No changes to apply";
/// Confirmation text when closing a dirty Settings draft.
pub const DISCARD_CONFIRMATION: &str = "Discard unapplied Settings changes?";
/// Confirmation choice that drops held changes.
pub const DISCARD: &str = "Discard";
/// Default confirmation choice.
pub const KEEP_EDITING: &str = "Keep Editing";

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn change_then_change_back_is_clean() { let mut h = Held::new(2); h.set(3); h.set(2); assert!(h.changed().is_none()); }
    #[test] fn reset_then_old_value_still_applies() { let mut h = Held::new(2); h.reset_to(0); h.set(2); assert_eq!(h.changed(), Some(&2)); }
    #[test] fn reset_alone_is_dirty() { let mut s = StagedChanges::<u8>::new(); s.reset_all(); assert!(s.is_dirty()); assert!(s.resets_all()); }
    #[test] fn staged_order_is_kept() { let mut s = StagedChanges::new(); s.stage(2); s.stage(1); assert_eq!(s.actions(), &[2, 1]); }
    #[test] fn untouched_held_has_no_changed_value() { assert!(Held::new("x").changed().is_none()); }
}
