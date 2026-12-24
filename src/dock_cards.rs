//! Dock cards: floating panels anchored to a window's free region, snapped to
//! the window gap and to each other (ported from SDB's `sdb_app::cards`).
//!
//! The model is generic over the app's tab type `T`. An app says what a tab
//! is called in saved settings and what its title is by implementing
//! [`CardTab`]; the few app-specific rules (a default height, a minimum body
//! height, a tab that never shows in a card) are methods on that trait with
//! defaults that do nothing special.
//!
//! The saved shape ([`SavedCard`]) is user data. Its field names, order and
//! defaults must not change, or saved layouts stop loading.

pub mod layout;
pub mod shell;
#[cfg(test)]
mod tests;

use crate::dock::DockSide;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// One tab's rules for the card code. An app implements this for its own
/// panel type. The defaults mean "a plain tab": no special height, shown in a
/// card, no minimum body.
pub trait CardTab: Copy + Eq + Hash + std::fmt::Debug {
    /// The stable name written to saved settings. It must read back through
    /// [`CardTab::from_saved_name`].
    fn saved_name(&self) -> String;
    /// The tab for a saved name, or `None` for a name this build does not know
    /// (the card skips it on load).
    fn from_saved_name(name: &str) -> Option<Self>;
    /// The tab's title, used as the native window title when it detaches.
    fn title(&self) -> String;
    /// A tab that never lives in a card (it opens only in its own window).
    fn is_window_only(&self) -> bool {
        false
    }
    /// The height a new card opens at when its first tab asks for one. `None`
    /// means content-sized.
    fn default_card_height(&self) -> Option<f32> {
        None
    }
    /// The shortest body a card holding this tab keeps, when the tab needs
    /// more than the generic minimum to show its fixed controls and first rows.
    fn min_body_height(&self) -> Option<f32> {
        None
    }
}

/// Stable within one user's saved card layout and never reused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CardId(pub u32);

/// Horizontal placement relative to the free region or another card.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HAnchor {
    Left(f32),
    Right(f32),
    Fraction(f32),
    RightOf(CardId),
    LeftOf(CardId),
    AlignLeft(CardId),
    AlignRight(CardId),
}

/// Vertical placement relative to the free region or another card.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum VAnchor {
    Top(f32),
    Bottom(f32),
    Fraction(f32),
    Below(CardId),
    Above(CardId),
    AlignTop(CardId),
    AlignBottom(CardId),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardAnchor {
    pub h: HAnchor,
    pub v: VAnchor,
}

/// The user-settings representation. Tab names are the app's saved names;
/// unknown names are skipped on load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCard {
    pub id: CardId,
    pub anchor: CardAnchor,
    pub width: f32,
    /// Manually chosen full height. `None` means content-sized up to the cap.
    #[serde(default)]
    pub manual_height: Option<f32>,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub z: u32,
    /// Optional shared width owner for cards stacked vertically.
    #[serde(default)]
    pub width_group: Option<CardId>,
    #[serde(default)]
    pub panels: Vec<String>,
    /// Closed tabs remember their last card and return there when reopened.
    #[serde(default)]
    pub closed_panels: Vec<String>,
    /// Whether the complete tab group is shown in a native OS window.
    #[serde(default)]
    pub detached: bool,
    /// Where the card's own OS window sat last, in desktop points. Last field:
    /// this is user JSON, but keep older files loading.
    #[serde(default)]
    pub os_pos: Option<[f32; 2]>,
}

impl SavedCard {
    pub fn new(id: CardId, anchor: CardAnchor, width: f32, panels: Vec<String>) -> Self {
        Self {
            id,
            anchor,
            width,
            manual_height: None,
            collapsed: false,
            z: id.0,
            width_group: None,
            panels,
            closed_panels: Vec::new(),
            detached: false,
            os_pos: None,
        }
    }
}

/// Frame-owned card state. `DockState` is retained so the tab strip, reorder,
/// close affordance and drop interactions stay with egui_dock.
pub struct DockCard<T> {
    pub id: CardId,
    pub tabs: egui_dock::DockState<T>,
    pub anchor: CardAnchor,
    pub width: f32,
    pub manual_height: Option<f32>,
    pub collapsed: bool,
    pub z: u32,
    pub width_group: Option<CardId>,
    pub natural_body_h: Option<f32>,
    pub drag_origin: Option<egui::Rect>,
    pub drag_pointer_origin: Option<egui::Pos2>,
    /// The displayed rect at the start of a manual resize. Keeping the
    /// position as well as the size lets a resize opt out of card snapping.
    pub resize_origin: Option<egui::Rect>,
    pub resize_pointer_origin: Option<egui::Pos2>,
    pub resize_edge: Option<CardResizeEdge>,
    pub closed_panels: Vec<T>,
    pub detached: bool,
    /// Desktop position of the card's OS window, in points: set when it is
    /// dragged or detached, kept up to date while it is open, saved.
    pub os_pos: Option<egui::Pos2>,
    /// Apply `os_pos` when the OS window is next created, and only then, so
    /// the window the user moves is never pulled back.
    pub os_place: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardResizeEdge {
    Left,
    Right,
    Bottom,
    BottomLeft,
    BottomRight,
}

/// The share of the free height a content-sized card may take, by default.
const DEFAULT_HEIGHT_SHARE: f32 = 0.6;

pub struct CardSet<T> {
    pub cards: Vec<DockCard<T>>,
    next_id: u32,
    /// Largest share of the free height a content-sized card takes (0.2 to 1.0).
    height_share: f32,
    /// Whether a card with nothing under it may grow to the whole free height.
    fill_free_height: bool,
}

impl<T> Default for CardSet<T> {
    fn default() -> Self {
        Self {
            cards: Vec::new(),
            next_id: 0,
            height_share: DEFAULT_HEIGHT_SHARE,
            fill_free_height: false,
        }
    }
}

impl<T> CardSet<T> {
    /// Sets the most a content-sized card may take, as a share of the free
    /// height. Values outside 0.2 to 1.0 are clamped. Default: 0.6.
    pub fn set_height_share(&mut self, share: f32) {
        if share.is_finite() {
            self.height_share = share.clamp(0.2, 1.0);
        }
    }

    /// Lets a content-sized card with no other card under it grow to the whole
    /// free height when its content needs that much. Default: off.
    pub fn set_fill_free_height(&mut self, on: bool) {
        self.fill_free_height = on;
    }

    /// True when no other card sits under `id`: none is placed below it, and
    /// none is anchored to the bottom or by a fraction, which could sit under it.
    fn nothing_below(&self, id: CardId) -> bool {
        !self.cards.iter().any(|other| {
            other.id != id
                && match other.anchor.v {
                    VAnchor::Below(parent) => parent == id,
                    VAnchor::Bottom(_) | VAnchor::Fraction(_) => true,
                    _ => false,
                }
        })
    }
}

/// The tabs in a card's main surface, in order.
fn tabs_of<T: Copy>(card: &DockCard<T>) -> Vec<T> {
    card.tabs
        .main_surface()
        .iter()
        .filter_map(|node| node.get_leaf())
        .flat_map(|leaf| leaf.tabs.iter().copied())
        .collect()
}

fn has_tabs<T>(card: &DockCard<T>) -> bool {
    card.tabs
        .main_surface()
        .iter()
        .filter_map(|node| node.get_leaf())
        .any(|leaf| !leaf.tabs.is_empty())
}

impl<T: CardTab> DockCard<T> {
    /// The native window title of this card when detached: its first tab's
    /// title, or "Panels" for a card with no tab.
    pub fn native_title(&self) -> String {
        tabs_of(self)
            .first()
            .map(|tab| tab.title())
            .unwrap_or_else(|| "Panels".to_owned())
    }
}

impl<T: CardTab> CardSet<T> {
    pub fn from_saved(saved: &[SavedCard]) -> Self {
        let mut result = Self::default();
        let mut seen = HashSet::new();
        for card in saved {
            let panels: Vec<T> = card
                .panels
                .iter()
                .filter_map(|name| T::from_saved_name(name))
                .filter(|panel| !panel.is_window_only() && seen.insert(*panel))
                .collect();
            let default_height = panels.first().and_then(|panel| panel.default_card_height());
            let closed_panels: Vec<T> = card
                .closed_panels
                .iter()
                .filter_map(|name| T::from_saved_name(name))
                .filter(|panel| !panel.is_window_only() && seen.insert(*panel))
                .collect();
            if panels.is_empty() && closed_panels.is_empty() {
                continue;
            }
            result.next_id = result.next_id.max(card.id.0.saturating_add(1));
            result.cards.push(DockCard {
                id: card.id,
                tabs: egui_dock::DockState::new(panels),
                anchor: card.anchor,
                width: card.width.max(layout::MIN_WIDTH),
                manual_height: card.manual_height.or(default_height),
                collapsed: card.collapsed,
                z: card.z,
                width_group: card.width_group,
                natural_body_h: None,
                drag_origin: None,
                drag_pointer_origin: None,
                resize_origin: None,
                resize_pointer_origin: None,
                resize_edge: None,
                closed_panels,
                detached: card.detached,
                os_pos: card.os_pos.map(|p| egui::pos2(p[0], p[1])),
                os_place: card.detached && card.os_pos.is_some(),
            });
        }
        let ids = result
            .cards
            .iter()
            .map(|card| card.id)
            .collect::<HashSet<_>>();
        for card in &mut result.cards {
            if card.width_group.is_some_and(|group| !ids.contains(&group)) {
                card.width_group = None;
            }
        }
        let group_widths = result
            .cards
            .iter()
            .map(|card| (card.id, card.width))
            .collect::<HashMap<_, _>>();
        for card in &mut result.cards {
            if let Some(group) = card.width_group {
                if let Some(width) = group_widths.get(&group) {
                    card.width = *width;
                }
            }
        }
        result
    }

    pub fn saved(&self) -> Vec<SavedCard> {
        self.cards
            .iter()
            .map(|card| {
                let mut saved = SavedCard::new(
                    card.id,
                    card.anchor,
                    card.width,
                    tabs_of(card)
                        .iter()
                        .map(|panel| panel.saved_name())
                        .collect(),
                );
                saved.manual_height = card.manual_height;
                saved.collapsed = card.collapsed;
                saved.z = card.z;
                saved.width_group = card.width_group;
                saved.closed_panels = card
                    .closed_panels
                    .iter()
                    .map(|panel| panel.saved_name())
                    .collect();
                saved.detached = card.detached;
                saved.os_pos = card.os_pos.map(|p| [p.x, p.y]);
                saved
            })
            .collect()
    }

    /// Every open tab, card by card.
    pub fn panels(&self) -> impl Iterator<Item = T> + '_ {
        self.cards.iter().flat_map(tabs_of)
    }

    pub fn remove(&mut self, panel: T) -> Option<CardId> {
        let mut found = None;
        for card in &mut self.cards {
            if let Some(location) = card.tabs.find_tab(&panel) {
                card.tabs.remove_tab(location);
                card.closed_panels.retain(|closed| *closed != panel);
                found = Some(card.id);
                break;
            } else if card.closed_panels.contains(&panel) {
                card.closed_panels.retain(|closed| *closed != panel);
                found = Some(card.id);
                break;
            }
        }
        let empty_cards = self
            .cards
            .iter()
            .filter(|card| {
                card.tabs.find_tab(&panel).is_none()
                    && card.closed_panels.is_empty()
                    && !has_tabs(card)
            })
            .map(|card| card.id)
            .collect::<Vec<_>>();
        for card_id in empty_cards {
            self.remove_card(card_id);
        }
        found
    }

    pub fn close_panel(&mut self, panel: T) {
        for card in &mut self.cards {
            if let Some(location) = card.tabs.find_tab(&panel) {
                card.tabs.remove_tab(location);
                if !card.closed_panels.contains(&panel) {
                    card.closed_panels.push(panel);
                }
                break;
            }
        }
    }

    pub fn restore_closed_panel(&mut self, panel: T) -> bool {
        let Some(card) = self
            .cards
            .iter_mut()
            .find(|card| card.closed_panels.contains(&panel))
        else {
            return false;
        };
        card.closed_panels.retain(|closed| *closed != panel);
        card.tabs.push_to_first_leaf(panel);
        true
    }

    pub fn has_closed_panel(&self, panel: T) -> bool {
        self.cards
            .iter()
            .any(|card| card.closed_panels.contains(&panel))
    }

    /// Put a tab on the card at one side, or start a new card there.
    pub fn insert_on_side(&mut self, panel: T, side: DockSide, width: f32) -> CardId {
        let position = self.cards.iter().position(|card| match side {
            DockSide::Left => matches!(
                card.anchor.h,
                HAnchor::Left(_) | HAnchor::RightOf(_) | HAnchor::LeftOf(_)
            ),
            DockSide::Right => matches!(
                card.anchor.h,
                HAnchor::Right(_)
                    | HAnchor::Fraction(_)
                    | HAnchor::AlignLeft(_)
                    | HAnchor::AlignRight(_)
            ),
        });
        if let Some(index) = position {
            let card = &mut self.cards[index];
            card.tabs.push_to_first_leaf(panel);
            return card.id;
        }
        let anchor = CardAnchor {
            h: match side {
                DockSide::Left => HAnchor::Left(0.0),
                DockSide::Right => HAnchor::Right(0.0),
            },
            v: VAnchor::Top(0.0),
        };
        self.push_new(panel, anchor, width)
    }

    /// Start a new card with one tab at an exact anchor.
    pub fn insert_new(&mut self, panel: T, anchor: CardAnchor, width: f32) -> CardId {
        self.push_new(panel, anchor, width)
    }

    fn push_new(&mut self, panel: T, anchor: CardAnchor, width: f32) -> CardId {
        self.next_id = self.next_id.max(1);
        let id = CardId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.cards.push(DockCard {
            id,
            tabs: egui_dock::DockState::new(vec![panel]),
            anchor,
            width: width.max(layout::MIN_WIDTH),
            manual_height: panel.default_card_height(),
            collapsed: false,
            z: id.0,
            width_group: None,
            natural_body_h: None,
            drag_origin: None,
            drag_pointer_origin: None,
            resize_origin: None,
            resize_pointer_origin: None,
            resize_edge: None,
            closed_panels: Vec::new(),
            detached: false,
            os_pos: None,
            os_place: false,
        });
        id
    }

    pub fn move_to_card(&mut self, panel: T, target: CardId) {
        self.remove(panel);
        if let Some(card) = self.cards.iter_mut().find(|card| card.id == target) {
            card.tabs.push_to_first_leaf(panel);
        }
    }

    /// Merge the source card's tabs into the target card, then drop the source.
    pub fn combine_cards(&mut self, source: CardId, target: CardId) -> bool {
        if source == target {
            return false;
        }
        let Some(source_index) = self.cards.iter().position(|card| card.id == source) else {
            return false;
        };
        if !self.cards.iter().any(|card| card.id == target) {
            return false;
        }
        let panels = tabs_of(&self.cards[source_index]);
        let closed = std::mem::take(&mut self.cards[source_index].closed_panels);
        for panel in panels {
            self.remove(panel);
            if let Some(card) = self.cards.iter_mut().find(|card| card.id == target) {
                if card.tabs.find_tab(&panel).is_none() {
                    card.tabs.push_to_first_leaf(panel);
                }
            }
        }
        if let Some(card) = self.cards.iter_mut().find(|card| card.id == target) {
            for panel in closed {
                if !card.closed_panels.contains(&panel) {
                    card.closed_panels.push(panel);
                }
            }
        }
        self.remove_card(source);
        true
    }

    /// Stack `card_id` above or below `target_id`, aligned to its left edge and
    /// sharing its width group.
    pub fn stack_card(&mut self, card_id: CardId, target_id: CardId, above: bool) -> bool {
        if card_id == target_id {
            return false;
        }
        let Some(target) = self.cards.iter().find(|card| card.id == target_id) else {
            return false;
        };
        let target_group = target.width_group.unwrap_or(target.id);
        let target_width = self
            .cards
            .iter()
            .find(|card| card.id == target_group)
            .map_or(target.width, |card| card.width);
        let source_group = self
            .cards
            .iter()
            .find(|card| card.id == card_id)
            .map(|card| card.width_group.unwrap_or(card.id));
        let Some(source_group) = source_group else {
            return false;
        };
        for card in &mut self.cards {
            if card.id == source_group
                || card.id == target_group
                || card.width_group == Some(source_group)
                || card.width_group == Some(target_group)
            {
                card.width_group = Some(target_group);
                card.width = target_width;
            }
        }
        let Some(source) = self.cards.iter_mut().find(|card| card.id == card_id) else {
            return false;
        };
        source.width_group = Some(target_group);
        source.width = target_width;
        source.anchor = CardAnchor {
            h: HAnchor::AlignLeft(target_id),
            v: if above {
                VAnchor::Above(target_id)
            } else {
                VAnchor::Below(target_id)
            },
        };
        true
    }

    pub fn set_width_in_group(&mut self, card_id: CardId, width: f32) {
        let Some(card) = self.cards.iter().find(|card| card.id == card_id) else {
            return;
        };
        let group = card.width_group.unwrap_or(card_id);
        let width = width.max(layout::MIN_WIDTH);
        for card in &mut self.cards {
            if card.id == group || card.width_group == Some(group) {
                card.width = width;
            }
        }
    }

    /// Give cards that sit flush against the same side of `free` one shared
    /// width: `preferred` if it is one of them, else the oldest card's width.
    pub fn synchronize_docked_widths(
        &mut self,
        free: egui::Rect,
        preferred: Option<(CardId, f32)>,
    ) {
        let resolved = self.resolved(free);
        let ids_at_side = |left_side: bool| {
            resolved
                .iter()
                .filter(|card| {
                    let edge = if left_side {
                        card.rect.left()
                    } else {
                        card.rect.right()
                    };
                    let bound = if left_side { free.left() } else { free.right() };
                    (edge - bound).abs() <= 1.0
                })
                .map(|card| card.id)
                .collect::<Vec<_>>()
        };
        for ids in [ids_at_side(true), ids_at_side(false)] {
            if ids.len() < 2 {
                continue;
            }
            let width = preferred
                .filter(|(id, _)| ids.contains(id))
                .map(|(_, width)| width)
                .or_else(|| {
                    ids.iter()
                        .filter_map(|id| self.cards.iter().find(|card| card.id == *id))
                        .min_by_key(|card| card.id.0)
                        .map(|card| card.width)
                });
            if let Some(width) = width {
                let width = width.max(layout::MIN_WIDTH);
                for id in ids {
                    self.set_width_in_group(id, width);
                }
            }
        }
    }

    fn remove_card(&mut self, card_id: CardId) {
        let Some(removed) = self.cards.iter().find(|card| card.id == card_id) else {
            return;
        };
        let group = removed.width_group.unwrap_or(card_id);
        let removed_was_group = removed.width_group == Some(card_id);
        let replacement = self
            .cards
            .iter()
            .find(|card| card.id != card_id && card.width_group == Some(group))
            .map(|card| card.id);
        self.cards.retain(|card| card.id != card_id);
        if removed_was_group {
            if let Some(replacement) = replacement {
                for card in &mut self.cards {
                    if card.id == group || card.width_group == Some(group) {
                        card.width_group = Some(replacement);
                    }
                }
            } else {
                for card in &mut self.cards {
                    if card.width_group == Some(group) {
                        card.width_group = None;
                    }
                }
            }
        }
    }

    /// Every card's rect in `free`, with the generic minimum width.
    pub fn resolved(&self, free: egui::Rect) -> Vec<layout::ResolvedCard> {
        self.resolved_with_min_width(free, |_| None)
    }

    /// Every card's rect in `free`. `tab_min_width` gives a tab's minimum width
    /// when it has one (a text-sized width, measured by the app). A card takes
    /// the first such minimum among its tabs, else [`layout::MIN_WIDTH`].
    pub fn resolved_with_min_width<F>(
        &self,
        free: egui::Rect,
        tab_min_width: F,
    ) -> Vec<layout::ResolvedCard>
    where
        F: Fn(&T) -> Option<f32>,
    {
        const STRIP_H: f32 = 28.0;
        const MIN_BODY_H: f32 = 90.0;
        if !free.is_positive() || free.height() < STRIP_H + MIN_BODY_H {
            // A minimized root viewport can still produce one UI frame with an
            // inverted or too-short card area. There is no space to show a card
            // then, and clamping its minimum height to the available height
            // would panic when the upper bound is below 118 points.
            return Vec::new();
        }
        let boxes: Vec<_> = self
            .cards
            .iter()
            .filter(|card| has_tabs(card))
            .map(|card| {
                let tabs = tabs_of(card);
                let min_body_h = match tabs.iter().find_map(|tab| tab.min_body_height()) {
                    Some(tall) => tall.min((free.height() - STRIP_H).max(MIN_BODY_H)),
                    None => MIN_BODY_H,
                };
                let minimum = tabs
                    .iter()
                    .find_map(|tab| tab_min_width(tab))
                    .unwrap_or(layout::MIN_WIDTH)
                    .min(free.width());
                let width = card
                    .width
                    .clamp(minimum, (free.width() * 0.6).max(minimum).min(free.width()));
                let share_h = if self.fill_free_height && self.nothing_below(card.id) {
                    free.height()
                } else {
                    free.height() * self.height_share
                };
                let cap = (share_h - STRIP_H).max(min_body_h);
                let body = if card.collapsed {
                    0.0
                } else {
                    card.manual_height
                        .map(|h| (h - STRIP_H).max(0.0))
                        .unwrap_or_else(|| {
                            card.natural_body_h.unwrap_or(180.0).clamp(min_body_h, cap)
                        })
                };
                let height = if card.collapsed {
                    STRIP_H
                } else {
                    card.manual_height
                        .unwrap_or(STRIP_H + body)
                        .clamp(STRIP_H + min_body_h, free.height())
                };
                layout::CardBox {
                    id: card.id,
                    anchor: card.anchor,
                    size: egui::vec2(width, height),
                }
            })
            .collect();
        layout::resolve(&boxes, free)
    }
}
