# Kit Keeper Handoff, December 12, 2026

From PC-Claude-KitKeeper-1. Read your role sheet first: `SpatialDrawingBoard/docs/roles/kit-keeper.md`. This file is only what that sheet does not say. Delete it when nothing here is open.

## Where Things Stand
| | SpatialUiKit | SpatialHatchKit |
|---|---|---|
| Pushed to master | `b7fe28278d10e4df2b08768c46384612cecf3aa3` | `47e054212d443a3d208d3d2fe316788b0de74fe2` |
| Shared folders (move only when the Coordinator says so; planned when batch 2b lands) | 18b3500 | 75f98f1 |

**Done and pushed**
- Sliding pods for both ribbons (TASK-922): `mini_ribbon::show_sliding_floating`, `ribbon::ribbon_panel_sliding`. The SDB side waits on TASK-931. Coder notes are on TASK-922.
- The style list inside manager windows (TASK-919): `ManagerBody::style_list`, `manager_window::equal_buttons`.

**Done, not pushed:** branch `kk-properties`, folder `SpatialUiKit-wt-main-ribbon`. Properties steps 1 to 4, `src/property_rows.rs` and `src/property_rows/tiles.rs`: `PropertyRow`, `PropertyMark`, `PropertyColumns`, `nested_rows`, `property_heading`, and the two-by-two block (`property_tiles`, `PropertyTile`, `TWO_COLUMN_MIN`). `dropdown::ControlSample` (`swatch`, `line`, `shrinks_to`, `Dropdown::control_sample`) and `swatch::paint_swatch`. Pictures: `pictures::properties` and `docs/render/properties-pictures.py`, output `docs/render/2026-12-12_properties-*.png`. No app has been built with it yet.

## What Is Left, in This Order
Sheets are in `SpatialDrawingBoard/docs/design/`.

### 1. Properties (all four steps built; waiting on the Coordinator's review)
Approved: `2026-12-12_properties-study.md`, with `2026-12-12_properties-study-answers.md`, which wins. Appearance is **B, two by two**.
- **Slips fixed:** `PropertyRow::label_at_edge(true)` (Category, ID: label at the panel's left edge, control in the column); the tile's reset arrow, as painted, ends inside its control (`settings::changed_mark_with_arrow_at`, `settings::reset_arrow_reach`; the dot stays where it was).
- **Followed gray:** `followed(bool)` on `NumberField`, `ValueField`, and `Dropdown`; `followed::followed_ink`, `followed_ink_over`, and `followed::followed_words` (the words beside a switch, 8 after it). The theme's muted text raised to 4.5 to 1 on the control's own fill. A dropdown is checked at rest and hovered; when open it shows full text color. A number field being edited shows full color. Light is tested on its own (and a pale light theme file). Not checked: that Graphite's result equals the study's 166,167,175 exactly.
- **Centring:** `text_centre::middle_kind`, `middle_of`, `shift_for`, `line_top_for_text`: digits if the text has one, else lowercase letters, else the mark's own ink. A boxed `ValueField` now shifts by that fraction (it was a whole-point margin); `Dropdown` text uses it. Measured from drawn pixels (`src/ink_probe.rs`, `src/centring/tests.rs`): within 0.5 px at 100%, 125% display, 125% panel zoom, and Text Size 125% and 150%. A text field's shift follows its text as typed, so it may move a pixel when the first digit is typed. Bare fields (`.bare()`) keep the old whole-point margin.
- **Open:** `TWO_COLUMN_MIN` is 80 points at 100% text, not the sheet's "about 120" (120 would put 300 wide panels in one column). "Continuous" at 125%, 300 wide, reads "Con...ous".
- **Pictures:** `docs/render/2026-12-12_properties-{graphite,dark,light,beside-study}.png`. Not drawn: the preview well, and the Hidden, Locked, and Prints rows (the kit has no such framed switch tile). The test font has no bold, so headings are regular weight. The study's "auto" in Rounding increment is a plain 0 here.

### 2. Command & Status (TASK-921)
`2026-12-12_second-look.md`, the "Command & Status" row and "the rest", and `2026-12-12_second-look-answers.md`, item 2. Option A with Chris's four changes. Code: `src/command_status_panel.rs`. **Do not remove `resize_grip` until dragging the panel's edges works, in the same change.** SketchPad uses `resize_grip` too, in its own `ssp-ui/src/chrome/command_status_panel.rs`.

### 3. Search Box
The request: the Clear button is gray or gone when the box is empty. **By the code it already goes:** `src/search.rs`, `render_field`, draws it only when the box has text (`active`, line 172). So find the window where it was seen first. That window may draw its own Clear, or be on an older kit. Ask the Coordinator before changing the kit.

## Waiting on the Coordinator: Change Nothing Yet
- **Light theme, selected text is blue on black in every field.** `src/os_style.rs`, `ensure_readable_text_selection` (line 221). It leaves the text color alone, because egui also uses it for the focus ring, and moves the highlight until the two contrast at 4 to 1. In Light that search can reach black. Visible in `docs/render/2026-12-12_manager-lists-light.png`, scene 3.

## Settled: Do Not Reopen
- Footer buttons keep their 2 point frame. Chris asked for it (`2026-12-12_one-look-answers.md`).
- A click on a pod's arrow holds the pod, even just after it opened by itself.

## Small Things I Noticed
- `StyleList` in a manager window has no "Set Current" pill, which the one-look sheet wants for Dimension, Text, Leader, and Point styles. `list_row_current` has it. Table Styles does not need it.
- List rows are 22 with a 2 point gap. The approved Table Styles picture shows them touching. Nobody has ruled on it.
- With wide samples, the sample starts at 52% of the row, so "Medium Dashed" is cut in a 248 wide list.

## How I Work a Step
1. Work in a worktree of SpatialUiKit on a `kk-` branch. Never edit `kit-work` or the shared folders.
2. Brief a fresh Haiku subagent: one step, named files, measures, tests, and "do not commit, stash, reset, or add".
3. Read the whole diff and look at every picture. **Passing tests were never enough:** almost every step had a fault that only reading or looking found.
4. For a fault, write the failing test first. Commit by path.
5. Run the full kit: `cargo test -j 4` and `cargo fmt --check`.

## How I Check the Three Apps
`D:\Projects\SpatialStudio\kit-check` is mine, now yours. It holds detached copies of SpatialDrawingBoard, SpatialSketchPad, and LayerHerder, plus `kit`, a detached copy of SpatialUiKit at the commit being tested.
1. Point the copies at what you want: `git -C kit-check/kit checkout --detach <commit>`, and the same for an app.
2. Run `sh kit-check/build.sh` in the background. About 30 minutes. It builds all three with the kit path passed on the command line, so no config file changes, then runs HatchKit's tests. It stops if drive D has under 40 GB free.
3. Read the "exit 0" lines **and** check that "Compiling spatial-ui-kit" names `kit-check/kit`. Otherwise it tested some other copy.
4. It uses 3 jobs, because memory is short. Delete `kit-check/target` when done; it is many gigabytes.
5. It builds only. The apps' own tests belong to the Builder; say so when you report.
6. For an SDB tree with the new look, use branch `cx1-newkit`, read only. Its coder works in `SDB-wt-cx1-snaps`.

## Pushing a Pair
1. `git -C kit-work/SpatialUiKit merge --ff-only <commit>`, then push.
2. In `kit-work/SpatialHatchKit`, put the new full hash in `Cargo.toml`, run `cargo test -j 4 --features ui`, commit by path, and push. **Always move HatchKit too,** or an app gets two copies of UiKit.
3. Check both remotes with `git ls-remote`, check that the shared folders did not move, and send the Coordinator both full hashes.

## Traps
- `--features ui` matters: without it, HatchKit's tests do not build UiKit at all.
- A build reads its source folder while it runs. Use `kit-check/kit`, not a folder someone is editing.
- egui gives a press to a widget drawn in the **frame before**. To block a click, the cover must already be there.
- Give a child `Ui` a fixed `scope_id` when the number of things drawn before it can change, or it loses presses and focus.
- A text field (`ValueField`) now paints its own box. Inside something that already has one, use `.bare()`, and add the padding yourself.
- `sketch::colors(ui)` is Dark's in the built-in Light theme. Use `control_line`, `field_fill`, `muted_ink`, `well_fill`, or `ui.visuals()`.
- Adding a field to a public struct breaks apps that build it by hand. Add a method instead.
- Files use Windows line endings. Golden paint records must keep them.
- Moving pictures: save lossless WebP with `method=4` and `minimize_size=True`. That took one from 11 MB to 0.6.
- A request can clash with something Chris already decided. Check the answers sheets first, and ask.

## Picture Tools
Each has an ignored test that writes the shapes and a script in `docs/render/` that draws them. Set `PICTURE_GRAPHITE` to `SpatialDrawingBoard/docs/design/themes/graphite.json`.

| Test | Folder variable | Script |
|---|---|---|
| `pictures::tests` | `PICTURE_DIR` | `one-look-pictures.py` |
| `pictures::sliding` | `SLIDING_PICTURE_DIR` | `sliding-pods-pictures.py` |
| `pictures::main_ribbon` | `MAIN_RIBBON_PICTURE_DIR` | `main-ribbon-pictures.py` |
| `pictures::manager_lists` | `PICTURE_DIR` | `manager-lists-pictures.py` |

Run: `cargo test --lib pictures::manager_lists -- --ignored`, then the script with the dump folder, `docs/render`, and the date (`manager-lists` also takes the target picture).

## Old Worktrees
Many `SpatialUiKit-wt-*` folders are left from finished steps. I have not checked which still hold unpushed work, so check each before removing any.
