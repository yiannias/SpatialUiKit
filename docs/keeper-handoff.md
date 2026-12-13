# Kit Keeper Handoff, December 12, 2026

From PC-Claude-KitKeeper-1. Read your role sheet first: `SpatialDrawingBoard/docs/roles/kit-keeper.md`. This file is only what that sheet does not say. Delete it when nothing here is open.

## Where Things Stand
Everything built so far is pushed to SpatialUiKit `master` and pinned in SpatialHatchKit (see `git log` for the hashes; the Coordinator got them in the report of 2026-12-12). The shared folders move only when the Coordinator says so (planned when batch 2b lands).

**Done and pushed**
- Sliding pods for both ribbons (TASK-922): `mini_ribbon::show_sliding_floating`, `ribbon::ribbon_panel_sliding`. The SDB side waits on TASK-931. Coder notes are on TASK-922.
- The style list inside manager windows (TASK-919): `ManagerBody::style_list`, `manager_window::equal_buttons`.
- Properties steps 1 to 4 (reviewed by the Coordinator): `src/property_rows.rs` and `src/property_rows/tiles.rs` (`PropertyRow`, `PropertyMark`, `PropertyColumns`, `nested_rows`, `property_heading`, the two-by-two block `property_tiles`, `PropertyTile`, `TWO_COLUMN_MIN`), `dropdown::ControlSample`, `swatch::paint_swatch`, followed gray, centring by real pixels. A text field keeps its shift while it has the keyboard and settles when it leaves. Pictures: `pictures::properties`, `docs/render/properties-pictures.py`, output `docs/render/2026-12-12_properties-*.png`.
- The three apps were built against it in `kit-check` (build only; the Builder runs their tests).

## What Is Left, in This Order
Sheets are in `SpatialDrawingBoard/docs/design/`.

### 1. Properties (done; two open notes)
- `TWO_COLUMN_MIN` is 80 points at 100% text, not the sheet's "about 120" (120 would put 300 wide panels in one column). "Continuous" at 125%, 300 wide, reads "Con...ous".
- Not drawn in the pictures: the preview well, and the Hidden, Locked, and Prints rows (the kit has no such framed switch tile). The test font has no bold, so headings are regular weight. The study's "auto" in Rounding increment is a plain 0 here.
- Not checked: that Graphite's followed gray equals the study's 166,167,175 exactly.
- Bare fields (`.bare()`) keep the old whole-point margin.

### 2. Command & Status (TASK-921): built in `kk-status`, awaiting the Coordinator's review
Kit parts, all in `src/command_status_panel/`: `resize_edges` (right edge, free top or bottom edge, and corner, 6 deep, corner 12; takes `anchor_bottom`; call it where `resize_grip` was called, same `dragged()` and `drag_stopped()`), `bottom_line` (prompt, coordinates, scale, fold; coordinates are `Option<&str>`, `None` is the User Setting off), `fold_button`, `scale_dropdown`, `command_prompt`. `resize_grip` stays public (SketchPad uses it); SDB removes its call and its corner glyph in the same change that calls `resize_edges`. Pictures: `pictures::command_status`, `docs/render/command-status-pictures.py`, output `docs/render/2026-12-12_command-status-*.png`. Open: at narrow widths the readout drops out (the prompt keeps 120 points); Chris has not ruled on that.

### 2b. Setting rows and list keys (built in `kk-status`, awaiting the Coordinator's look before the push)
- `src/setting_rows.rs`: `SettingColumns::for_ui(ui)` once at the top of a settings side (control column 130 points in, never under 100 for the control; `with_control_at(x)` to line two sides up; `number_width()` is 90, `control_width()` fills). `SettingRow::new(label)` with `.mark(PropertyMark)`, `.suffix("x text")`, `.note(..)`, `.hint(..)`, `.disabled("why")`, then `.show(ui, &cols, |ui| control)`. Use it flat, or inside `rows.row(ui, |ui| ...)` of a `FoldingGroup`; the control x is the same at any depth. Share with `property_rows`: `draw_mark`, `ellipsize` (now `pub(crate)`). Labels are the muted ink; a disabled row fades it (`gray_out` goes near-white in Light).
- `GroupRows::group_with(ui, FoldingGroup, add)`: a nested group built with `.trailing(..)` or a title style. `trailing` draws at the right edge, not after the title, so the pictures put the count in the title text ("More options (3)") like the sheet.
- `StyleList` keys: Up, Down, Home, End (Left, Right in Thumbnails) move the pick and scroll to it, only while the user last pressed in that list and no text box or menu has the keyboard; the rename box now keeps Up and Down too (egui moved the focus out). Placeholder rows are skipped. Enter does nothing new.
- Pictures: `pictures::setting_rows`, `docs/render/setting-rows-pictures.py` (`SETTING_ROWS_PICTURE_DIR`), output `docs/render/2026-12-12_setting-rows-*.png`.
- Open: the changed dot sits in the gutter just before the control column (the label's left is the group's branch); the sheet does not place it. Rows with no dot let the label use that gutter. The disabled hint covers the whole 30 point line. Row pitch also depends on the host's `item_spacing.y` (set 0 on the settings side). Up and Down in Thumbnails move one tile, not one grid row.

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
- **Never leave `kit-work` between two states.** UiKit and HatchKit must match at every moment, because coders build from both. Merge UiKit and repin HatchKit in one sitting, with nothing else running against them, and check both before walking away.
- A request can clash with something Chris already decided. Check the answers sheets first, and ask.

## Picture Tools
Each has an ignored test that writes the shapes and a script in `docs/render/` that draws them. Set `PICTURE_GRAPHITE` to `SpatialDrawingBoard/docs/design/themes/graphite.json`.

| Test | Folder variable | Script |
|---|---|---|
| `pictures::tests` | `PICTURE_DIR` | `one-look-pictures.py` |
| `pictures::sliding` | `SLIDING_PICTURE_DIR` | `sliding-pods-pictures.py` |
| `pictures::main_ribbon` | `MAIN_RIBBON_PICTURE_DIR` | `main-ribbon-pictures.py` |
| `pictures::manager_lists` | `PICTURE_DIR` | `manager-lists-pictures.py` |
| `pictures::command_status` | `CSP_PICTURE_DIR` | `command-status-pictures.py` (also takes the proposal picture) |
| `pictures::setting_rows` | `SETTING_ROWS_PICTURE_DIR` | `setting-rows-pictures.py` (also takes the sheet's Dimension and Text pictures) |

Run: `cargo test --lib pictures::manager_lists -- --ignored`, then the script with the dump folder, `docs/render`, and the date (`manager-lists` also takes the target picture).

## Old Worktrees
Many `SpatialUiKit-wt-*` folders are left from finished steps. I have not checked which still hold unpushed work, so check each before removing any.
