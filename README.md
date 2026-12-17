# spatial-ui-kit

A small, themeable UI toolkit for building spatial, canvas-style desktop applications in Rust on top of egui: node graphs, docks, ribbons, menus and status panels, with a shared theme system.

Used by SpatialDrawingBoard (SDB), SpatialSketchPad, and [Layer Herder](https://github.com/yiannias/LayerHerder).

## Parts Catalog

Look here before building a control, a list behavior, or a window part. If what you need is listed, use it. If it is close but not quite right, ask: the Kit Keeper extends a kit part; an app never copies one.

"SDB rule" names the row of SDB's `AGENTS.md` shared-parts table that sends coders to the part, where there is one. Each of those rows has a guard test in SDB that fails if a window builds its own copy.

### Controls

| Module | Main parts | What it's for | SDB rule |
|---|---|---|---|
| `off_on_switch` | `switch`, `setting_switch`, `knob_switch`, `paint_knob_switch`, `position_switch` | The one on/off control for a setting: `switch` for a `bool` (the row names it), `setting_switch` with its name on the left, `knob_switch` for a mixed state. Off, on, mixed, hover, focus, and disabled. `position_switch`: a pill with one stop per setting (SDB's title-bar Menu and Help switches). | "An on/off setting" |
| `icon_button` | `IconButton` (`glyph`, `letter`, `.on`, `.enabled`, `.hint`, `.disabled_hint`), `group`, `paint_state`, `IconButtonState`, `content_color`, `on_color`, `plus_button`, `PLUS_BOX`, `PLUS_RADIUS`, `PLUS_ARM`, `PLUS_CLICK` | The one icon button: no chrome at rest, a hover wash, and when on the content in the highlight over a 16% tint inside a 1 px frame (SDB's TEXT pod look); a highlight too pale to read on its tint is mixed toward the strong text colour just far enough for 4.5:1 (`on_color`). `paint_state` for a host that paints its own content (SDB's ribbon). `group`: a 1 px outline in the theme's `frame` colour around related icon buttons (alignment; bold, italic, underline), corners nesting at 8. `plus_button`: the small framed + (16 box, radius 4, the + 8 across, 22 click area) for a list's add. | None yet (kit guard rule "icon button"; SDB `every_window_guard`) |
| `cursor_card` | `cursor_card`, `cursor_card_size`, `CursorRow`, `CursorRowKind`, `CursorCardStyle` | The one card beside the cursor: snap or angle, prompt, value, in one frame (SDB TASK-52.3, look A). | None yet |
| `choice_toggle` | `choice_toggle`, `ChoiceToggle` (`.fit_labels()`: each segment sized to its own label, for narrow columns; `.one_row_width(ui)`: the width it needs on one row; `.hints(..)`: a hover hint per option), `icon_choice_toggle` (icon segments with hover hints, 56 x 24 for two) | A small set of mutually exclusive options as one track, the chosen option raised. | None yet (SDB guard: `choice_toggle_guard`) |
| `columns` | `Columns` (`new`, `gap`, `widths`, `header`, `row`), `Column` (`Units` in text heights, `Fill`), `Row::cell` | Fixed columns shared by a header and every item row, lining up at every zoom and text size; a cell never widens its column (long text is cut with an ellipsis). For a table of several values per row (SDB TASK-819, Clean Unused). | None |
| `dropdown` | `Dropdown`, `DropdownOption`, `DropdownResponse`, `Dropdown::custom_body` + `DropdownBody`, `Dropdown::face` | The one dropdown for picking a value: headings, lazy options, thumbnails, type-ahead. `custom_body`: the same box at the field's width holding the caller's own contents (swatches, a slider, a footer), for menus that are not option lists. `face`: the caller paints the control row's contents, closed and open. | None yet (SDB guard: no stock `ComboBox`) |
| `font_picker` | `FontPicker`, `FontChoice` | A dropdown of typefaces, each drawn in its own face, recent ones first. | None |
| `search` | `render_field`, `match_ranges`, `marked_job`, `paint_row_band` | The search field, and the highlight on matched text in long lists. | None |
| `value_field` | `ValueField` (`singleline`, `multiline`, `.with(..)` for egui TextEdit options), `select_all_on_focus`, `NumberField` (a typed number that commits once on Enter, Tab, or a click away, clamped and snapped; opt-in `.drag(speed)` scrubbing, `.formatter`/`.parser`/`.hint`, `.align`, `.prefix`, `.trim_decimals`; `show_edit` reports `NumberEdit::{Live, Done, Cancelled}` so a drag is one Undo step), `NumberOutput`, `draft_text` (the held-text draft both use: `DraftEdit::{None, Commit, Cancel}`) | The one typed value box: a click or Tab into an unfocused field selects its whole value so typing replaces it (a click that wobbles up to egui's click distance still counts as a click); a click in a focused field places the caret where it lands, by how far across at any height in the box, also in right-aligned text; a double-click selects a word. Leaving a box without typing changes nothing. Give a `NumberField` a stable `.id(..)`: the automatic id moves when a widget before it comes or goes, and egui then drops its focus. | None yet (kit guard rules "value field" and "number box"; SDB TASK-800 and TASK-846 move the app's fields) |
| `number_slider` | `NumberSlider` (`new`, `step`, `suffix`, `decimals`, `slider_width`, `box_width`, `id`, `box_id`, `field(..)`, `show`, `show_edit`) | egui's slider track with a `NumberField` beside it instead of egui's `DragValue` box. A drag on the track is `Live` and finishes as one `Done`; a click, a key, or a typed number is one `Done`; Escape in a drag puts the old number back. Settings' slider rows use it. | None yet (kit guard rule "slider") |
| `glyphs` | `close_x`, `chevron`, `check`, `dot`, `magnifier` | The one close X, chevron, tick, and magnifier, at one stroke width. | None |
| `tooltips` | `ResponseTooltipExt` (`.hover_hint`, `.disabled_hover_hint`, `.hover_hint_with_diagram`), `set_enabled`, the help bubble: `set_help_bubbles`, `help_bubbles_enabled`, `set_help_bubble_fill`, `request_help_bubble`, `show_help_bubble`, `show_help_bubble_animated` (a diagram that animates: `Clock` for seconds since it opened and reduced motion, `Motion::Still` or `Animated`), `close_help_bubble`, `bubble_ink`, `place` | The one way to attach a hover hint; honors the app-wide tooltip switch. A help bubble (`hover_hint_with_diagram` with bubbles on, or `request_help_bubble` for a "Please explain" row) holds one sentence and a diagram beside its row, on see-through onionskin (86%), on the side of the row with room; the plain sentence shows when bubbles are off. Going from one row with help to the next, the bubble's body stays put (same top-left corner) and only its point stretches and glides to the new row (`GLIDE_SECONDS`, instant when motion is reduced); the body moves only when it would cover the row, the row is out of the point's reach (`MIN_REACH_UNITS`, `MAX_REACH_UNITS`, `MIN_APEX_DEGREES`), or the window or text size changed. | "A hover hint" |

### Rows, Lists, and Trees

| Module | Main parts | What it's for | SDB rule |
|---|---|---|---|
| `form` | `row`, `row_with`, `row_with_accent`, `FormMetrics` | One label column and one value column for flow-layout panels. | "A label + value row in a flow-layout panel" |
| `setting_rows` | `SettingRow` (`new`, `.mark`, `.suffix`, `.note`, `.hint`, `.disabled`, `.grow`, `show`, and the field methods `switch`, `number`, `formatted_number`, `choice`, `choice_with`, `text`), `SettingColumns` (`for_ui`, `with_control_at`, `number_width`, `control_width`), `SettingRowOutput` (`.after`) | One label, changed dot, and control row for a manager window's settings side, at one control column for the whole side. The field methods draw the plain switch, number field (shared width; the caller passes the field id and the followed choice, neither defaulted), formatted number field (the caller's format and parser), dropdown, styled dropdown (followed, truncated, per-item thumbnails, and a caller-configured face), or one-line text field filling the column (the caller passes the field id; its text is reported as it changes, with no commit step, as the Units window's inline fields write their strings live), and report the committed value, the control's own response (for a caller's hover hint), the reset flag, and the row and control rects. `.grow()` lets a wrapping control set the row's height; `SettingRowOutput::after` runs a caller hook once the row is drawn (reset side effects, row help over the inner responses). The caller chooses what a reset does (stage it, assign the standard value, or ignore it): the kit never writes the caller's value. | None yet (SDB TASK-943 adoption per window) |
| `style_list` | `ListRow`, `ListEvent`, `UNSAVED_HINT`, `view_mode_switch`, `view_mode_switch_at`, `view_choice_switch_at` (List, Thumbnails, Details), `paint_view_glyph`, rename helpers | A manager's style list: rename in place, right-click menu, the one List / Thumbnails switch (the icon choice toggle), footer. A row built with `.unsaved(true)` wears the shared changed dot after its name, hinted `UNSAVED_HINT`. | Kit guard rule "view switch"; SDB `every_window_guard` |
| `virtual_list` | `show`, `show_inline` | Draws only the visible rows of a long list, rows of any height. | None |
| `list_nav` | `NavKeys`, `consume_keys`, `apply` | Arrow, Page, Home, and End keys moving a highlight through a list. | None |
| `selection` | `click`, `PlainClick` | How a click, Ctrl+click, or Shift+click changes a set of selected rows. | None |
| `reorder` | `drag`, `key_move`, `Move` | Moving a list's rows by dragging or from the keyboard. | None |
| `type_find` | `TypeFind` | Typing letters to jump in a list or tree that has no search box. | None |
| `navigation` | `render_tree`, `NavigationNode`, `NavigationEvent` | Tree rows for navigators built from app data (the Symbol Editor look). | None |
| `tree_branches` | `paint_elbow`, `elbow_points`, `root_row`, `root_row_capsule`, `paint_root_row_capsule`, `ROOT_ROW_HEIGHT`, `ROOT_ROW_CORNER`, `ROOT_ROW_INSET`, `ROOT_ROW_PAD` | The one rounded branch from a parent's trunk to a child row, and the one capsule around a tree's root row (20 tall, corner 4, 4 in from the list, content inside its line). | "A tree's branch from parent to child" |
| `settings` | `SettingsNode`, `Field`, `render_content`, `render_nav`, `render_nav_with_changes`; the changed mark: `with_changed_row` / `with_changed_row_default`, `changed_mark`, `changed_mark_center`, `paint_changed_dot`, `changed_mark_color`, `section_has_changes`; `.commit_on_enter()` on a text row; `SettingsHost::page_as_tree` (off by default) draws the page as a tree, with headings, a trunk to each child, and one control column | A declarative Settings tree: navigation, search, and rows. A setting changed from its default gets a small highlight-coloured dot before its label; pointing at the row (or focusing the dot) turns it into the reset arrow, hint "Changed from default (100%). Click to reset." The page list can carry the same dot. A text row is live per keystroke as before, or with `.commit_on_enter()` holds its text as a draft and sends it once on Enter, Tab, or a click away (Escape cancels). | None (kit guard rule "changed mark" keeps the old frame and far-right arrow out) |

### Window State

| Module | Main parts | What it's for | SDB rule |
|---|---|---|---|
| `undo_history` | `UndoHistory<T>` (`record`, `undo`, `redo`, `pop_undo`, `pop_redo`, each taking an `OpenEdit` (`Flush`, `Keep`, `Drop`): what a press does with an edit still being made, with no default, `push_past`, `push_future`, `flush_open`, `discard_open`, `retarget`, `drop_matching`, `clear`, `clear_redo`, `can_undo`, `can_redo`; `with_depth`, `unbounded`, default depth 100) | The one undo history for a window's own edits: finished steps, undone steps, and one open typing or drag run that closes as a single step. Pure state with no egui input reads: the window says whether the keyboard or pointer is still busy (`active`), and a field being typed in keeps Ctrl+Z for its own text. The snapshot type is the caller's (a staged map, a draft map, or one named style's fields). | None yet (SDB TASK-943 adoption per window) |

### Windows, Menus, and Chrome

| Module | Main parts | What it's for | SDB rule |
|---|---|---|---|
| `manager_window` | `ManagerWindow`, `ManagerBody` (`full_width`, `list`, `list_frame`, `list_buttons`, `style_list`, `side`, `side_list`, `side_with_row`, `side_with_search`, `between_preview_and_side`, `preview`, `previews`, `aside`, `aside_with_preview`, `name`, `name_with_subtitle`, `column_heading`, `list_heading_trailing`), `ListColumn`, `SideRow`, `ListChip`, `list_row`, `list_row_with`, `list_row_with_chips`, `list_row_current`, `list_heading`, `Footer`, `FooterHints`, `BodyState`, `ManagerOutput`, `ManagerLayout`, `layout`, `layout_with_list_width`, `scroll_style`, `equal_buttons`, `natural_buttons`, `request_close`, `MARGIN`, `GAP`, `HEADING_Y`, `FRAME_TOP`, `FRAME_RADIUS`, `LIST_WIDTH`, `LIST_ROW`, `LIST_TEXT`, `NAME_TEXT`, `SUBHEADING_SIZE`, `SUBHEADING_SHIFT`, `FOOTER_HEIGHT`, `FOOTER_BUTTON`, `SCROLL_BAR`, `SIDE_ROW_INSET` | The one manager window (One Look, 2026-12-12): a framed list at the left, a framed side at the right with the edited item's name above it, and a 56-tall footer across the window. Windows share the frame, the rows, the preview wells, the scroll bar and the footer instead of drawing their own. A window with no list or side draws in `full_width`; a side can hold a search row with a control and a view switch (`side_with_row`), a list (`side_list`), or a preview over its frame (`aside_with_preview`); controls that belong under a preview but outside the side's frame go in `between_preview_and_side`. `.footer_hints(FooterHints)` gives the footer's buttons hover hints and can disable Close with a reason; `.list_width(..)` widens the list column (`layout_with_list_width`) for lists whose rows show a name and a sample. | None yet (the SDB guard counts private footers) |
| `window_chrome` | `ThemedWindow` | An in-app window drawn from the theme's window tokens, with keyboard resize. | None (SDB's "An in-app dialog" row points to its own `window_confirm` until inventory step 12) |
| `layers` | `Layer`, `Layer::order`, `default_window_order` | Which egui order a floating surface draws in, by its role (backdrop, floating, drag feedback, modal, cursor overlay, guide highlight). | "Which layer a floating surface draws in" |
| `modal` | `modal_scrim` | The dimmed, input-blocking cover over a window while its child window is open. | None |
| `popup` | `dismissal`, `restore_focus`, `finish`, `CloseReason` | When a popup closes (click outside, Escape) and where focus goes after. | None |
| `menu` | `MenuNode`, `render_menu_bar`, `title_menu`, `MenuHost` | Declarative menu tree and the title-bar menus. | None yet (SDB's menu rows move here in inventory step 15) |
| `ribbon` | `RibbonModule`, `RibbonGroup`, `RibbonButton`, `RibbonFlyout`, `RibbonHost` | The main ribbon: groups, pods, and hold flyouts. | None |
| `mini_ribbon` | `show`, `show_floating`, `MiniRibbonGroup`, `MiniRibbonItem` | A small floating ribbon for one pane's tools (Pattern Editor, Symbol Editor). | None |
| `dock` | `DockRegion`, `detect_tab_drag`, `classify_drag_release`, `draw_detach_ghost` | Docking, tabbing, and floating panels. | None |
| `command_status_panel` | `fit_to_viewport`, `FeedEntry`, `feed_color_with` | The floating command and status panel over the viewport, with its notification feed. | None |
| `idle_input` | `IdleInputState`, `AliasResolver`, `capsule` | Typing a command alias with no input box, and the capsule that shows it. | None |
| `sketch` | `framed_region`, `truncate_middle`, `style_list`, `sketch_checkbox` | Older sketch-style widgets: framed regions, text truncation, a thumbnail style list, a check box. | None (see Possible Duplicates) |

### Theme, Type, Motion, and Time

| Module | Main parts | What it's for | SDB rule |
|---|---|---|---|
| `theme` | `Theme`, `TextScale`, `InterfaceScale`, `current_text_scale`, token groups | Light and dark themes, text and interface scale, and the theme's token groups. | "Colours in a panel: the theme palette or a token" |
| `interface_tokens` | `InterfaceColors`, `interface_colors`, `theme_colors` | The colors a theme file controls for menus, popups, control states, text tiers, and the switch's off track. | Same row |
| `tokens` | `ColorToken`, `DimensionToken` | The value types theme files are read into. | None |
| `os_style` | `platform_visuals`, `windows11_visuals`, `contrast_ratio` | The Windows 11 widget look on top of the theme, and contrast checks. | None |
| `fonts` | `Typeface`, `apply_typeface` | The app-wide interface typeface. | None |
| `runtime_fonts` | `face`, `family`, `prefetch` | Fonts loaded while the app runs, so a font list can draw each name in its face. | None |
| `motion` | `Tween`, `Spring`, `SpringPresence`, `ease_out_back`, `reduce_motion` | Open, close, expand, and collapse animation, with a reduce-motion switch. | None |
| `regional_time` | `format_date_time`, `format_date`, `format_time` | Dates and times written the way the operating system writes them. | None |

### Possible Duplicates (Listed, Not Changed)

1. **`sketch::style_list` vs `style_list`.** Two style lists. The two List / Thumbnails switches are one since SDB TASK-488 step 6: `style_list::view_mode_switch` (the old `sketch::view_mode_dropdown` is removed).
2. **`sketch::sketch_checkbox`.** A kit-drawn check box. Fine for picking items from a list, never for a setting (use `off_on_switch`); SDB's on/off guard counts each use.
3. **`navigation`'s tree guides vs `tree_branches`.** `navigation` draws its parent-to-child guides as square corners (`paint_guides`), the look Chris replaced with the rounded `tree_branches` bend (TASK-490).
4. **`navigation::render_tree` vs `settings::render_nav`.** Two tree navigators in the kit; SDB adds a third (`settings_nav`). Inventory step 14 makes one.
5. **`modal::modal_scrim` vs SDB's dialog card.** The kit has the scrim; the dialog card itself is still SDB's `window_confirm` (inventory step 12).

## License

MIT. Bundled Inter font: SIL Open Font License 1.1 (assets/Inter-OFL.txt).
