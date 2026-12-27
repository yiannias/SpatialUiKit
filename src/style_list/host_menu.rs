//! The request and reply for a menu drawn by the widget's host.

use egui::{Context, Id, Pos2, ViewportId};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

/// The command a host menu sends back to its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuAction {
    /// Open the list's in-place name field.
    Rename,
    /// Report the list's Duplicate event.
    Duplicate,
    /// Report the list's Delete event.
    Delete,
    /// Report the list's Set Current event.
    SetCurrent,
    /// Run the host's extra item with this ID.
    Extra(u32),
}

/// A command or a grouping in the host's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuItem {
    /// One menu command, identified independently of the label.
    Action {
        /// The reply to send on activation.
        action: MenuAction,
        /// The displayed text.
        label: String,
        /// Whether this command can be chosen.
        enabled: bool,
    },
    /// A divider between related commands.
    Separator,
    /// A menu opened from this menu.
    Submenu {
        /// The displayed text.
        label: String,
        /// Whether the submenu can open.
        enabled: bool,
        /// The choices inside it.
        items: Vec<MenuItem>,
    },
}

impl MenuItem {
    /// An item with a stable action and a label for the host to display.
    pub fn action(action: MenuAction, label: impl Into<String>, enabled: bool) -> Self {
        Self::Action {
            action,
            label: label.into(),
            enabled,
        }
    }

    pub(super) fn allows(items: &[Self], wanted: MenuAction) -> bool {
        items.iter().any(|item| match item {
            Self::Action {
                action, enabled, ..
            } => *enabled && *action == wanted,
            Self::Submenu { enabled, items, .. } => *enabled && Self::allows(items, wanted),
            Self::Separator => false,
        })
    }
}

/// Identifies one menu so a late reply cannot act on a different menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRequestId {
    slot: Id,
    serial: u64,
    viewport: ViewportId,
}

/// A widget menu to show on the host's UI thread.
#[derive(Clone, Debug)]
pub struct MenuRequest {
    id: MenuRequestId,
    /// The row, heading, or other target whose menu was opened.
    pub row: String,
    /// The pointer location in the originating viewport's egui screen points.
    pub position: Pos2,
    /// The items in display order.
    pub items: Vec<MenuItem>,
}

impl MenuRequest {
    /// The token to include in the reply.
    pub fn id(&self) -> MenuRequestId {
        self.id
    }

    /// The window whose screen-point coordinates the host should use.
    pub fn viewport(&self) -> ViewportId {
        self.id.viewport
    }
}

#[derive(Clone)]
pub(super) struct Pending {
    request: MenuRequest,
    offered_frame: u64,
    reply: Option<Option<MenuAction>>,
}

fn slot(key: &str) -> Id {
    super::rename_menu_id(key).with("host")
}

/// Whether the host is handling this list's context menu. A later press in
/// the menu's window dismisses an unanswered request.
pub fn host_menu_is_open(ctx: &Context, key: &str) -> bool {
    let slot = slot(key);
    dismiss_on_press(ctx, slot);
    ctx.data(|data| data.get_temp::<Pending>(slot)).is_some()
}

fn dismiss_on_press(ctx: &Context, slot: Id) {
    if !ctx.input(|input| input.pointer.any_pressed()) {
        return;
    }
    let viewport = ctx.viewport_id();
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        // A request that already has its reply is closing on its own; a
        // later press must not discard the reply before the list takes it.
        let dismiss = data.get_temp::<Pending>(slot).is_some_and(|pending| {
            pending.request.viewport() == viewport
                && pending.offered_frame != frame
                && pending.reply.is_none()
        });
        if dismiss {
            data.remove::<Pending>(slot);
        }
    });
}

/// Offers a menu for a row or heading to the host. Use a key unique to this
/// widget and a row string that identifies the target when the reply arrives.
/// Returns false when the host declines so the caller can show its own menu.
pub fn offer_host_menu(
    ctx: &Context,
    key: &str,
    row: String,
    position: Pos2,
    items: Vec<MenuItem>,
    show: &mut dyn FnMut(&MenuRequest) -> bool,
) -> bool {
    let slot = slot(key);
    let viewport = ctx.viewport_id();
    let offered_frame = ctx.cumulative_frame_nr();
    let serial = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    let request = MenuRequest {
        id: MenuRequestId {
            slot,
            serial,
            viewport,
        },
        row,
        position,
        items,
    };
    ctx.data_mut(|data| {
        data.insert_temp(
            slot,
            Pending {
                request: request.clone(),
                offered_frame,
                reply: None,
            },
        );
    });
    if show(&request) {
        true
    } else {
        cancel_host_menu(ctx, key);
        false
    }
}

/// Takes the host's choice once, on a later frame. Returns the original row
/// string with the action. A dismissal leaves no choice to handle.
pub fn take_host_menu_reply(ctx: &Context, key: &str) -> Option<(String, MenuAction)> {
    let slot = slot(key);
    dismiss_on_press(ctx, slot);
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        let pending = data.get_temp::<Pending>(slot)?;
        if pending.offered_frame == frame {
            return None;
        }
        let reply = pending.reply?;
        data.remove::<Pending>(slot);
        reply.map(|action| (pending.request.row, action))
    })
}

/// Queues one reply for the next list frame. Use `None` for dismissal.
/// Returns false for a stale token, a duplicate reply, or an unavailable item.
pub fn reply_to_host_menu(ctx: &Context, id: MenuRequestId, choice: Option<MenuAction>) -> bool {
    let accepted = ctx.data_mut(|data| {
        let Some(mut pending) = data.get_temp::<Pending>(id.slot) else {
            return false;
        };
        if pending.request.id != id
            || pending.reply.is_some()
            || choice.is_some_and(|action| !MenuItem::allows(&pending.request.items, action))
        {
            return false;
        }
        pending.reply = Some(choice);
        data.insert_temp(id.slot, pending);
        true
    });
    if accepted {
        ctx.request_repaint_of(id.viewport);
    }
    accepted
}

/// Drops an outstanding request when its list is closed or retargeted.
pub fn cancel_host_menu(ctx: &Context, key: &str) {
    ctx.data_mut(|data| data.remove::<Pending>(slot(key)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::StyleListMode;
    use crate::style_list::{menu_is_open, rename_is_open, ListEvent, ListRow, StyleList};
    use egui::{Event, Modifiers, PointerButton, RawInput};
    use std::cell::RefCell;

    #[test]
    fn a_reply_during_the_offer_waits_for_a_later_frame() {
        let ctx = Context::default();
        let key = "same-frame-menu";
        ctx.run_ui(RawInput::default(), |_| {
            let items = vec![MenuItem::action(MenuAction::Rename, "Rename", true)];
            assert!(offer_host_menu(
                &ctx,
                key,
                "Brick".into(),
                Pos2::ZERO,
                items,
                &mut |request| {
                    assert!(reply_to_host_menu(
                        &ctx,
                        request.id(),
                        Some(MenuAction::Rename)
                    ));
                    true
                }
            ));
            assert_eq!(take_host_menu_reply(&ctx, key), None);
        })
        .drop_without_applying_deltas();
        ctx.run_ui(RawInput::default(), |_| {
            assert_eq!(
                take_host_menu_reply(&ctx, key),
                Some(("Brick".into(), MenuAction::Rename))
            );
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn a_non_row_menu_uses_the_public_bridge_and_keeps_its_own_key() {
        use crate::style_list::{offer_host_menu, take_host_menu_reply};
        let ctx = Context::default();
        let action = MenuAction::Extra(17);
        let position = egui::pos2(40.0, 25.0);
        ctx.run_ui(RawInput::default(), |_| {
            assert!(!offer_host_menu(
                &ctx,
                "declined",
                "Heading".into(),
                position,
                vec![MenuItem::action(action, "Open", true)],
                &mut |_| false
            ));
            assert!(!host_menu_is_open(&ctx, "declined"));
            assert!(offer_host_menu(
                &ctx,
                "headings",
                "Heading".into(),
                position,
                vec![MenuItem::action(action, "Open", true)],
                &mut |request| {
                    assert_eq!(request.row, "Heading");
                    assert_eq!(request.position, position);
                    assert_eq!(request.viewport(), ctx.viewport_id());
                    reply_to_host_menu(&ctx, request.id(), Some(action))
                }
            ));
        })
        .drop_without_applying_deltas();
        ctx.run_ui(RawInput::default(), |_| {
            assert_eq!(take_host_menu_reply(&ctx, "rows"), None);
            assert_eq!(
                take_host_menu_reply(&ctx, "headings"),
                Some(("Heading".into(), action))
            );
            assert_eq!(take_host_menu_reply(&ctx, "headings"), None);
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn an_unanswered_menu_expires_on_a_later_press_in_its_window() {
        let ctx = Context::default();
        let key = "abandoned-menu";
        let root = ViewportId::ROOT;
        let other = ViewportId::from_hash_of("other window");
        let buttons = |button, pressed| Event::PointerButton {
            pos: Pos2::new(20.0, 30.0),
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let run = |viewport_id, events, draw: &mut dyn FnMut()| {
            let mut input = RawInput {
                viewport_id,
                events,
                ..Default::default()
            };
            input.viewports.insert(other, Default::default());
            ctx.run_ui(input, |_| draw()).drop_without_applying_deltas();
        };
        let mut issued = None;
        run(
            root,
            vec![buttons(PointerButton::Secondary, true)],
            &mut || {
                assert!(offer_host_menu(
                    &ctx,
                    key,
                    "Brick".into(),
                    Pos2::new(20.0, 30.0),
                    vec![MenuItem::action(MenuAction::Rename, "Rename", true)],
                    &mut |request| {
                        issued = Some(request.id());
                        true
                    },
                ));
                assert!(
                    host_menu_is_open(&ctx, key),
                    "the opening press cannot dismiss it"
                );
            },
        );
        run(
            root,
            vec![buttons(PointerButton::Secondary, false)],
            &mut || {
                assert!(host_menu_is_open(&ctx, key), "a release keeps it open");
            },
        );
        run(
            other,
            vec![buttons(PointerButton::Primary, true)],
            &mut || {
                assert!(
                    host_menu_is_open(&ctx, key),
                    "another window cannot dismiss it"
                );
            },
        );
        run(
            root,
            vec![buttons(PointerButton::Primary, true)],
            &mut || {
                assert!(!host_menu_is_open(&ctx, key));
                assert!(!reply_to_host_menu(
                    &ctx,
                    issued.unwrap(),
                    Some(MenuAction::Rename)
                ));
                assert_eq!(take_host_menu_reply(&ctx, key), None);
            },
        );
    }

    #[test]
    fn a_reply_after_a_press_and_release_in_one_frame_is_kept() {
        let ctx = Context::default();
        let key = "one-frame-click-menu";
        let click = |pressed| Event::PointerButton {
            pos: Pos2::new(20.0, 30.0),
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut issued = None;
        ctx.run_ui(
            RawInput {
                events: vec![click(true), click(false)],
                ..Default::default()
            },
            |_| {
                assert!(offer_host_menu(
                    &ctx,
                    key,
                    "Brick".into(),
                    Pos2::new(20.0, 30.0),
                    vec![MenuItem::action(MenuAction::Rename, "Rename", true)],
                    &mut |request| {
                        issued = Some(request.id());
                        true
                    },
                ));
            },
        )
        .drop_without_applying_deltas();
        // The host replies between frames, after the opening click.
        assert!(reply_to_host_menu(
            &ctx,
            issued.unwrap(),
            Some(MenuAction::Rename)
        ));
        ctx.run_ui(RawInput::default(), |_| {
            assert_eq!(
                take_host_menu_reply(&ctx, key),
                Some(("Brick".into(), MenuAction::Rename))
            );
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn an_accepted_reply_survives_a_press_in_the_next_frame() {
        let ctx = Context::default();
        let key = "replied-then-pressed-menu";
        let mut issued = None;
        ctx.run_ui(RawInput::default(), |_| {
            assert!(offer_host_menu(
                &ctx,
                key,
                "Brick".into(),
                Pos2::ZERO,
                vec![MenuItem::action(MenuAction::Rename, "Rename", true)],
                &mut |request| {
                    issued = Some(request.id());
                    true
                },
            ));
        })
        .drop_without_applying_deltas();
        assert!(reply_to_host_menu(
            &ctx,
            issued.unwrap(),
            Some(MenuAction::Rename)
        ));
        let press = Event::PointerButton {
            pos: Pos2::new(20.0, 30.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        ctx.run_ui(
            RawInput {
                events: vec![press],
                ..Default::default()
            },
            |_| {
                assert_eq!(
                    take_host_menu_reply(&ctx, key),
                    Some(("Brick".into(), MenuAction::Rename))
                );
            },
        )
        .drop_without_applying_deltas();
    }

    #[test]
    fn native_menu_applies_one_enabled_reply_and_ignores_gone_rows() {
        let key = "native-menu-test";
        for (choice, present) in [
            (MenuAction::Rename, true),
            (MenuAction::Duplicate, true),
            (MenuAction::Delete, true),
            (MenuAction::Delete, false),
            (MenuAction::Extra(7), true),
        ] {
            let ctx = Context::default();
            let offered = RefCell::new(None);
            let extras = RefCell::new(Vec::new());
            let mut time = 0.0;
            let mut frame = |events, present| {
                time += 0.1;
                let mut at = Pos2::ZERO;
                let mut result = Vec::new();
                let out = ctx.run_ui(
                    RawInput {
                        events,
                        time: Some(time),
                        ..Default::default()
                    },
                    |ui| {
                        at = ui.next_widget_position() + egui::vec2(14.0, 10.0);
                        let mut offer = |request: &MenuRequest| {
                            offered.replace(Some(request.clone()));
                            true
                        };
                        let items = |_: &str| {
                            vec![
                                MenuItem::Separator,
                                MenuItem::Submenu {
                                    label: "Export".into(),
                                    enabled: true,
                                    items: vec![
                                        MenuItem::action(MenuAction::Extra(7), "Save", true),
                                        MenuItem::action(MenuAction::Extra(8), "Disabled", false),
                                    ],
                                },
                            ]
                        };
                        let mut choose =
                            |id, row: &str| extras.borrow_mut().push((id, row.to_owned()));
                        let rows = if present {
                            vec![ListRow::style("Brick")]
                        } else {
                            Vec::new()
                        };
                        result = StyleList::new(key, &|_, _| Ok(()))
                            .duplicate()
                            .delete_if(&|_| true)
                            .host_menu(&mut offer)
                            .host_menu_items(&items, &mut choose)
                            .show_inline(ui, 1.0, rows, None, &mut StyleListMode::List, None)
                            .events;
                    },
                );
                assert!(!out.shapes.iter().any(|shape| matches!(
                    &shape.shape, egui::Shape::Text(text) if text.galley.text() == "Duplicate"
                )));
                out.drop_without_applying_deltas();
                (at, result)
            };
            let (at, _) = frame(vec![], true);
            let mut click = || {
                frame(vec![Event::PointerMoved(at)], true);
                for pressed in [true, false] {
                    frame(
                        vec![Event::PointerButton {
                            pos: at,
                            button: PointerButton::Secondary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                        true,
                    );
                }
                offered.borrow_mut().take().expect("native request")
            };
            let request = click();
            assert_eq!(request.row, "Brick");
            assert_eq!(request.position, at);
            assert!(menu_is_open(&ctx, key));
            assert!(reply_to_host_menu(&ctx, request.id(), None));
            let current = click();
            assert!(!reply_to_host_menu(&ctx, request.id(), Some(choice)));
            assert!(!reply_to_host_menu(
                &ctx,
                current.id(),
                Some(MenuAction::Extra(8))
            ));
            assert!(reply_to_host_menu(&ctx, current.id(), Some(choice)));
            assert!(!reply_to_host_menu(&ctx, current.id(), Some(choice)));
            let (_, events) = frame(vec![], present);
            assert!(!menu_is_open(&ctx, key));
            match choice {
                MenuAction::Duplicate => assert_eq!(events, [ListEvent::Duplicate("Brick".into())]),
                MenuAction::Rename => {
                    assert!(rename_is_open(&ctx, key));
                    assert!(events.is_empty());
                }
                MenuAction::Extra(7) => assert_eq!(*extras.borrow(), [(7, "Brick".to_owned())]),
                MenuAction::Delete if present => {
                    assert_eq!(events, [ListEvent::Delete("Brick".into())])
                }
                MenuAction::Delete => assert!(events.is_empty()),
                _ => unreachable!(),
            }
            assert!(frame(vec![], present).1.is_empty());
        }
    }
}
