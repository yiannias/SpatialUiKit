//! A responsive box of 96 named crayons, ported from the supplied
//! SpatialDrawingBoard reference. Hue runs across the box, with lighter
//! shades in back. The box shows more families and shades as it grows.

use crate::tooltips::ResponseTooltipExt;

/// The first eight families, in six shades from light to dark.
/// [`EXTENDED`] holds the other eight.
const CURATED: [(&str, [(&str, u32); 6]); 8] = [
    (
        "Neutrals",
        [
            ("Chalk", 0xF4F2EC),
            ("Fog", 0xC9C9C6),
            ("Pewter", 0x8E8F8F),
            ("Slate", 0x5E6266),
            ("Graphite", 0x393B3E),
            ("Ink", 0x17181A),
        ],
    ),
    (
        "Reds",
        [
            ("Blush", 0xF2B8B5),
            ("Coral", 0xE8776F),
            ("Vermilion", 0xD6402F),
            ("Brick", 0xA8392C),
            ("Oxblood", 0x6E2421),
            ("Maroon", 0x4A1A1A),
        ],
    ),
    (
        "Earths",
        [
            ("Peach", 0xF6C79A),
            ("Apricot", 0xF0A050),
            ("Tangerine", 0xE57A1E),
            ("Terracotta", 0xB85C38),
            ("Umber", 0x7A4A2A),
            ("Walnut", 0x4E3220),
        ],
    ),
    (
        "Yellows",
        [
            ("Cream", 0xF7EDB8),
            ("Butter", 0xF3DB6A),
            ("Sunflower", 0xEDBE1F),
            ("Ochre", 0xC99A2E),
            ("Mustard", 0x9A7A1E),
            ("Olive", 0x6B6420),
        ],
    ),
    (
        "Greens",
        [
            ("Mint", 0xC3E6C0),
            ("Sage", 0x8FB68A),
            ("Leaf", 0x4FA350),
            ("Fern", 0x2E7D3A),
            ("Forest", 0x1F5A2C),
            ("Moss", 0x3D4A22),
        ],
    ),
    (
        "Teals",
        [
            ("Seafoam", 0xB6E5DD),
            ("Aqua", 0x5CC8C2),
            ("Teal", 0x1E9A93),
            ("Lagoon", 0x157A85),
            ("Petrol", 0x0E5560),
            ("Deep Sea", 0x0A3A42),
        ],
    ),
    (
        "Blues",
        [
            ("Sky", 0xB9D6F2),
            ("Cornflower", 0x6E9BE0),
            ("Azure", 0x2F78D0),
            ("Cobalt", 0x1F4FA8),
            ("Navy", 0x1B2F6B),
            ("Midnight", 0x121D3F),
        ],
    ),
    (
        "Violets",
        [
            ("Lilac", 0xD3C3EA),
            ("Lavender", 0xA98BD6),
            ("Violet", 0x7A4FC0),
            ("Plum", 0x6A2C70),
            ("Magenta", 0xC2307E),
            ("Rose", 0xE86FA6),
        ],
    ),
];

/// The eight additional families revealed as the box grows wider.
const EXTENDED: [(&str, [(&str, u32); 6]); 8] = [
    (
        "Pinks",
        [
            ("Petal", 0xF7D1DC),
            ("Peony", 0xEFA3BC),
            ("Flamingo", 0xE56A93),
            ("Raspberry", 0xC43A6B),
            ("Wine", 0x8A2648),
            ("Mulberry", 0x5A1A33),
        ],
    ),
    (
        "Browns",
        [
            ("Sand", 0xE6D3B3),
            ("Tan", 0xCDAA7D),
            ("Caramel", 0xB07A45),
            ("Chestnut", 0x8A5630),
            ("Cocoa", 0x5E3A22),
            ("Espresso", 0x3A2416),
        ],
    ),
    (
        "Limes",
        [
            ("Pear", 0xE3EDB0),
            ("Lime", 0xBFD957),
            ("Chartreuse", 0x9BC21F),
            ("Avocado", 0x74952A),
            ("Juniper", 0x4F6B22),
            ("Bottle", 0x33471C),
        ],
    ),
    (
        "Indigos",
        [
            ("Periwinkle", 0xC5CBF0),
            ("Iris", 0x8F98E0),
            ("Indigo", 0x5560C8),
            ("Ultramarine", 0x3A3FA0),
            ("Twilight", 0x2A2C6E),
            ("Night", 0x1B1C45),
        ],
    ),
    (
        "Warm greys",
        [
            ("Linen", 0xEDE6DA),
            ("Putty", 0xCFC4B2),
            ("Stone", 0xA89C8A),
            ("Taupe", 0x7D7263),
            ("Mocha", 0x564E43),
            ("Soot", 0x2E2A25),
        ],
    ),
    (
        "Cool greys",
        [
            ("Frost", 0xE4EAF0),
            ("Mist", 0xBCC7D2),
            ("Steel", 0x8A99A8),
            ("Gunmetal", 0x5C6975),
            ("Storm", 0x3B4550),
            ("Carbon", 0x20262D),
        ],
    ),
    (
        "Cyans",
        [
            ("Ice", 0xCDEFF7),
            ("Pool", 0x86D7EE),
            ("Cyan", 0x2FB6E0),
            ("Cerulean", 0x1E8FBF),
            ("Marine", 0x146A93),
            ("Abyss", 0x0D4562),
        ],
    ),
    (
        "Ambers",
        [
            ("Honey", 0xF8DFA0),
            ("Amber", 0xF2B93B),
            ("Pumpkin", 0xEC8B1A),
            ("Rust", 0xC25A1B),
            ("Sienna", 0x8E3F17),
            ("Ember", 0x5C2A12),
        ],
    ),
];

/// The sixteen families round the wheel, greys first: each entry is (is it
/// one of the [`EXTENDED`] families, its index there). Neighbours here are
/// neighbors in the box.
const WHEEL: [(bool, usize); 16] = [
    (true, 5),  // Cool greys
    (false, 0), // Neutrals
    (true, 4),  // Warm greys
    (true, 1),  // Browns
    (false, 1), // Reds
    (false, 2), // Earths
    (true, 7),  // Ambers
    (false, 3), // Yellows
    (true, 2),  // Limes
    (false, 4), // Greens
    (false, 5), // Teals
    (true, 6),  // Cyans
    (false, 6), // Blues
    (true, 3),  // Indigos
    (false, 7), // Violets
    (true, 0),  // Pinks
];

/// One family's six shades, light to dark.
fn shades_of((extended, family): (bool, usize)) -> &'static [(&'static str, u32); 6] {
    if extended {
        &EXTENDED[family].1
    } else {
        &CURATED[family].1
    }
}

/// Which families a box with room for `n` columns shows: the original eight
/// first, then the added families in the order they were added (Pinks,
/// Browns, Limes, Indigos, Warm greys, Cool greys, Cyans, Ambers). Returned
/// in wheel order, so whatever is shown is still one run of hues.
fn families_for(n: usize) -> Vec<(bool, usize)> {
    let priority: Vec<(bool, usize)> = (0..8)
        .map(|i| (false, i))
        .chain((0..8).map(|i| (true, i)))
        .collect();
    let chosen = &priority[..n.min(16)];
    WHEEL
        .iter()
        .copied()
        .filter(|f| chosen.contains(f))
        .collect()
}

/// Which of a family's six shades a box of `rows` rows shows, back to front
/// (light to dark). Six rows show every shade. Five leave out the darkest, as
/// the approved picture drew it, which is why the default window is one row
/// taller (360 x 705), so that every shade shows. Fewer than five (a window
/// shrunk towards its minimum, which the pictures do not cover) spread over
/// the whole run instead, so a small box still reaches a dark for linework
/// and is not all pastels.
fn shades_for(rows: usize) -> Vec<usize> {
    match rows {
        0 => Vec::new(),
        1 => vec![2],
        2..=4 => (0..rows)
            .map(|i| (i as f32 * 5.0 / (rows - 1) as f32).round() as usize)
            .collect(),
        _ => (0..rows.min(6)).collect(),
    }
}

/// A `0xRRGGBB` value from [`CURATED`] as a color.
fn rgb_of(v: u32) -> egui::Color32 {
    egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The crayon whose RGB matches `color`, if any. The name identifies the
/// shade regardless of the color's opacity.
pub fn name_of(color: egui::Color32) -> Option<&'static str> {
    let color = color.to_opaque();
    CURATED
        .iter()
        .chain(EXTENDED.iter())
        .flat_map(|(_, shades)| shades.iter())
        .find(|(_, rgb)| rgb_of(*rgb) == color)
        .map(|(name, _)| *name)
}

/// Tip proportions measured from the source crayon outline.
const TIP_H: f32 = 31.22 / 28.06;
const TIP_BASE: f32 = 21.73 / 28.06;
const TIP_TOP: f32 = 3.55 / 28.06;

/// The crayon's outline inside `rect` (its width sets the tip; the barrel
/// runs to the rect's bottom). The tip's base is narrower than the body, so a
/// small ledge is left at each shoulder: a real feature of the drawing.
fn crayon_outline(rect: egui::Rect) -> Vec<egui::Pos2> {
    let w = rect.width();
    let cx = rect.center().x;
    let sh = rect.top() + w * TIP_H;
    let (bh, th) = (w * TIP_BASE * 0.5, w * TIP_TOP * 0.5);
    vec![
        egui::pos2(cx - th, rect.top()),
        egui::pos2(cx + th, rect.top()),
        egui::pos2(cx + bh, sh),
        egui::pos2(rect.right(), sh),
        egui::pos2(rect.right(), rect.bottom()),
        egui::pos2(rect.left(), rect.bottom()),
        egui::pos2(rect.left(), sh),
        egui::pos2(cx - bh, sh),
    ]
}

fn shade(c: egui::Color32, f: f32) -> egui::Color32 {
    let ch = |x: u8| ((x as f32 * f).clamp(0.0, 255.0)) as u8;
    egui::Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

/// Shading across a crayon's width: (position, brightness). Calm on purpose.
/// The earlier .62-1.16 ramp darkened every edge so far that the crayon no
/// longer matched the color it picks.
const CALM: [(f32, f32); 4] = [(0.0, 0.88), (0.35, 1.04), (0.7, 0.97), (1.0, 0.9)];

/// A vertical band whose span may differ at top and bottom (the barrel, or
/// the tapering tip), shaded across its width by [`CALM`]. `spans` is
/// `[(top_left, top_right), (bottom_left, bottom_right)]`, `ys` is
/// `[top, bottom]`.
fn shaded_band(p: &egui::Painter, spans: [(f32, f32); 2], ys: [f32; 2], c: egui::Color32) {
    let mut mesh = egui::Mesh::default();
    let [(tl, tr), (bl, br)] = spans;
    for (i, (t, f)) in CALM.iter().enumerate() {
        let col = shade(c, *f);
        mesh.colored_vertex(egui::pos2(tl + (tr - tl) * t, ys[0]), col);
        mesh.colored_vertex(egui::pos2(bl + (br - bl) * t, ys[1]), col);
        if i > 0 {
            let v = (i as u32 - 1) * 2;
            mesh.add_triangle(v, v + 1, v + 2);
            mesh.add_triangle(v + 1, v + 2, v + 3);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// How a crayon is drawn: by form, never by color alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CrayonState {
    /// A neutral theme outline, so Ink and Midnight still show on a dark page.
    Plain,
    /// Under the pointer: a brighter outline (the hover hint names it).
    Hovered,
    /// The picked crayon: lifted, a heavier outline, a caret above the tip.
    Selected,
}

/// One upright crayon in `rect`, at interface scale `scale`.
fn upright_crayon(
    p: &egui::Painter,
    v: &egui::Visuals,
    rect: egui::Rect,
    c: egui::Color32,
    state: CrayonState,
    scale: f32,
) {
    let selected = state == CrayonState::Selected;
    let rect = if selected {
        rect.translate(egui::vec2(0.0, -10.0 * scale))
    } else {
        rect
    };
    let w = rect.width();
    let cx = rect.center().x;
    let sh = rect.top() + w * TIP_H;
    shaded_band(
        p,
        [(rect.left(), rect.right()), (rect.left(), rect.right())],
        [sh, rect.bottom()],
        c,
    );
    let (bh, th) = (w * TIP_BASE * 0.5, w * TIP_TOP * 0.5);
    shaded_band(
        p,
        [(cx - th, cx + th), (cx - bh, cx + bh)],
        [rect.top(), sh],
        c,
    );
    let stroke = match state {
        CrayonState::Selected => egui::Stroke::new(2.0, v.strong_text_color()),
        CrayonState::Hovered => egui::Stroke::new(1.0, v.strong_text_color()),
        CrayonState::Plain => egui::Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color),
    };
    p.add(egui::Shape::closed_line(crayon_outline(rect), stroke));
    if selected {
        let tip = egui::pos2(cx, rect.top() - 4.0 * scale);
        p.add(egui::Shape::convex_polygon(
            vec![
                tip,
                tip + egui::vec2(-5.0, -7.0) * scale,
                tip + egui::vec2(5.0, -7.0) * scale,
            ],
            v.strong_text_color(),
            egui::Stroke::NONE,
        ));
    }
}

/// One crayon's place in the box.
#[derive(Clone, Copy)]
struct Cell {
    /// Tip at the top, running down to the lip's bottom edge.
    rect: egui::Rect,
    name: &'static str,
    color: egui::Color32,
    /// 0 is the back row.
    row: usize,
}

/// Where everything in the box goes, for one available rectangle.
struct BoxLayout {
    /// Back to front: a later cell is nearer the viewer, paints over its
    /// neighbors and wins the hit test.
    cells: Vec<Cell>,
    /// The box's front lip, which the front row stands behind.
    lip: egui::Rect,
    #[cfg(test)]
    rows: usize,
    /// The box's inside: its sides clip the part-crayons at the row ends, and
    /// nothing is drawn or hit outside it.
    inside: egui::Rect,
    /// The interface scale the layout was made at.
    scale: f32,
}

/// Crayon width at 100%. The box never draws bigger crayons in a bigger
/// window; it only ever holds more of them, up to the 96.
const BOX_CW: f32 = 30.0;
/// Column pitch in widths. Narrow, because crayons seen through the gaps
/// count as clickable area too: a wider gap gives the row just behind the
/// front row noticeably more area than the others.
const BOX_COL_PITCH: f32 = 1.15;
/// Row pitch in crayon widths. It leaves the next row tucked under the tips.
const BOX_ROW_PITCH: f32 = 1.5;
/// How much of the front row shows above the lip, in widths. Less than a row
/// pitch plus a tip because the rows behind lose a little to the tips in
/// front of them; tuned with `visible_area_is_even_across_rows` so the rows
/// match.
const BOX_FRONT_SHOW: f32 = BOX_ROW_PITCH + TIP_H - 0.135;
/// The lip's height at 100%.
const BOX_LIP: f32 = 16.0;
/// Room kept above the back row's tips at 100%, for the picked crayon's lift
/// and caret.
const BOX_HEADROOM: f32 = 12.0;
/// The smallest scale the box lays out at. The scale comes from the saved
/// window zoom, which a bad snapshot can leave at zero, negative or NaN; the
/// column and row math divides by it, so it is pinned to this instead.
const MIN_LAYOUT_SCALE: f32 = 0.01;

/// The largest scale, at most `scale`, at which the smallest box (two rows and
/// two columns) fits `avail`. A box that already fits keeps `scale` exactly, so
/// only an area too small for two rows shrinks the box: it never clips.
fn fit_scale(avail: egui::Rect, scale: f32) -> f32 {
    // Both sizes are linear in the scale, so each limit is a plain division.
    let min_w = BOX_CW * (BOX_COL_PITCH * 1.5 + 1.0);
    let min_h = BOX_CW * (BOX_ROW_PITCH + BOX_FRONT_SHOW) + BOX_LIP + BOX_HEADROOM;
    let limit_w = avail.width().max(0.0) / min_w;
    let limit_h = avail.height().max(0.0) / min_h;
    scale.min(limit_w).min(limit_h)
}

/// Lays the box out in `avail`, centered, as one gradient: hue runs left to
/// right (one family per column, in wheel order), each row is one shade,
/// lightest at the back and darkest at the front. The width sets how many
/// families show (up to sixteen) and the height how many shades (up to six);
/// it is worked out afresh for every size, and crayons never get bigger.
/// `scale` is the UI's text scale, including window zoom.
fn layout(avail: egui::Rect, scale: f32) -> BoxLayout {
    let scale = if scale.is_finite() {
        scale.max(MIN_LAYOUT_SCALE)
    } else {
        MIN_LAYOUT_SCALE
    };
    let scale = fit_scale(avail, scale).max(MIN_LAYOUT_SCALE);
    let cw = BOX_CW * scale;
    let px = cw * BOX_COL_PITCH;
    let pitch = cw * BOX_ROW_PITCH;
    let front = cw * BOX_FRONT_SHOW;
    let lip_h = BOX_LIP * scale;
    let headroom = BOX_HEADROOM * scale;
    // Include the part-crayon on the open side of the half-column offset.
    // The full columns and the part-crayon together show up to 16 families.
    let cols = ((((avail.width() - cw - px * 0.5) / px).floor().max(0.0) as usize) + 1)
        .clamp(2, WHEEL.len() - 1);
    let rows = ((((avail.height() - front - lip_h - headroom) / pitch)
        .floor()
        .max(0.0) as usize)
        + 1)
    .clamp(2, 6);
    let families = families_for(cols + 1);
    let shades = shades_for(rows);
    let grid_w = (cols - 1) as f32 * px + cw + px * 0.5;
    let grid_h = (rows - 1) as f32 * pitch + front + lip_h + headroom;
    let origin = egui::pos2(
        avail.center().x - grid_w / 2.0,
        avail.center().y - grid_h / 2.0 + headroom,
    );
    // Every crayon runs down to the lip, filling the gaps in the next row.
    let lip_top = origin.y + (rows - 1) as f32 * pitch + front;
    let mut cells = Vec::new();
    for row in 0..rows {
        let y = origin.y + row as f32 * pitch;
        // An offset row starts with its part-crayon half outside the left
        // side; a straight row ends with one half outside the right side.
        let x_first = origin.x + if row % 2 == 1 { -px * 0.5 } else { 0.0 };
        // The back row leaves its open end empty so the tips there are
        // whole. Even at maximum size this hides the last family's lightest shade.
        let count = if row == 0 { cols } else { cols + 1 };
        for (k, family) in families.iter().take(count).enumerate() {
            let (name, rgb) = shades_of(*family)[shades[row]];
            cells.push(Cell {
                rect: egui::Rect::from_min_size(
                    egui::pos2(x_first + k as f32 * px, y),
                    egui::vec2(cw, lip_top + lip_h - y),
                ),
                name,
                color: rgb_of(rgb),
                row,
            });
        }
    }
    let inside = egui::Rect::from_min_max(
        origin - egui::vec2(0.0, 40.0 * scale),
        egui::pos2(origin.x + grid_w, lip_top),
    );
    let lip = egui::Rect::from_min_max(
        egui::pos2(origin.x, lip_top),
        egui::pos2(origin.x + grid_w, lip_top + lip_h),
    );
    BoxLayout {
        cells,
        lip,
        #[cfg(test)]
        rows,
        inside,
        scale,
    }
}

fn point_in(poly: &[egui::Pos2], p: egui::Pos2) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The crayon a point is on: the front-most outline containing it, above the
/// lip and between the box's sides. Hover and click both use it, so what
/// lights up is what gets picked, the crayon's outline, never its bounding
/// box.
fn hit(layout: &BoxLayout, p: egui::Pos2) -> Option<usize> {
    if p.y >= layout.lip.top() || p.x < layout.inside.left() || p.x >= layout.inside.right() {
        return None;
    }
    layout
        .cells
        .iter()
        .rposition(|cell| point_in(&crayon_outline(cell.rect), p))
}

/// Paints the box laid out by [`layout`] inside `area`. `selected` and
/// `hovered` index `layout.cells`.
fn paint(
    ui: &egui::Ui,
    area: egui::Rect,
    layout: &BoxLayout,
    selected: Option<usize>,
    hovered: Option<usize>,
) {
    let v = ui.visuals().clone();
    let p = ui.painter().with_clip_rect(
        egui::Rect::from_min_max(
            egui::pos2(layout.inside.left(), area.top()),
            layout.inside.right_bottom(),
        )
        .intersect(area)
        .intersect(ui.clip_rect()),
    );
    // The inside of the box, behind every row from the back row's shoulders
    // down: all it shows now is the back row's own narrow gaps. Page grey
    // stays only above it, around the back row's tips.
    if let Some(back) = layout.cells.first() {
        // Stops at the back row's last crayon, so the corner beside it (above
        // the box, where the back row has no part-crayon) stays page grey;
        // below that corner the next row's end crayon covers the strip.
        let back_right = layout
            .cells
            .iter()
            .filter(|cell| cell.row == 0)
            .map(|cell| cell.rect.right())
            .fold(f32::MIN, f32::max);
        let wall = egui::Rect::from_min_max(
            egui::pos2(
                layout.lip.left(),
                back.rect.top() + back.rect.width() * TIP_H,
            ),
            egui::pos2(back_right, layout.lip.top()),
        );
        p.rect_filled(wall, 0.0, v.widgets.inactive.bg_fill);
    }
    for (i, cell) in layout.cells.iter().enumerate() {
        if selected == Some(i) {
            continue;
        }
        let state = if hovered == Some(i) {
            CrayonState::Hovered
        } else {
            CrayonState::Plain
        };
        upright_crayon(&p, &v, cell.rect, cell.color, state, layout.scale);
    }
    // The picked crayon paints last, on top, lifted out of the box.
    if let Some(cell) = selected.and_then(|i| layout.cells.get(i)) {
        upright_crayon(
            &p,
            &v,
            cell.rect,
            cell.color,
            CrayonState::Selected,
            layout.scale,
        );
    }
    // The box's front lip: a plain theme band the front row tucks behind, so
    // the front crayons read as standing in the box, not sliced off.
    let full = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let corner = 3.0 * layout.scale;
    full.rect_filled(layout.lip, corner, v.widgets.inactive.bg_fill);
    full.rect_stroke(
        layout.lip,
        corner,
        v.window_stroke(),
        egui::StrokeKind::Inside,
    );
    full.text(
        layout.lip.center(),
        egui::Align2::CENTER_CENTER,
        format!("{} crayons", layout.cells.len()),
        egui::FontId::proportional(10.0 * layout.scale),
        v.weak_text_color(),
    );
}

/// The interactive box, `size` large: paints it with `current` shown picked
/// (when it is a crayon in the box), names the crayon under the pointer in a
/// hover hint, and returns the crayon clicked this frame.
pub fn show(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    scale: f32,
    current: egui::Color32,
) -> Option<egui::Color32> {
    let (area, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if !ui.is_rect_visible(area) {
        return None;
    }
    let layout = layout(area, scale);
    let hovered = resp.hover_pos().and_then(|p| hit(&layout, p));
    let current = current.to_opaque();
    let selected = layout.cells.iter().position(|cell| cell.color == current);
    paint(ui, area, &layout, selected, hovered);
    let picked = if resp.clicked() {
        resp.interact_pointer_pos()
            .and_then(|p| hit(&layout, p))
            .map(|i| layout.cells[i].color)
    } else {
        None
    };
    if let Some(i) = hovered {
        resp.hover_hint(layout.cells[i].name);
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Crayon page's box area in the study's windows (360 and 520 wide):
    /// 12 window margin and 9 frame margin a side; a 360 page less its 16
    /// margin, the 50 Previous/New row and a 6 gap.
    fn study_box_area(width: f32) -> egui::Rect {
        egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width - 2.0 * 12.0 - 2.0 * 9.0, 360.0 - 16.0 - 50.0 - 6.0),
        )
    }

    /// Visible (clickable) area per crayon, per row, by sampling the same hit
    /// test hover and click use. The rows must stay within 15% of each other
    /// and every row must be full, so a later tweak cannot quietly bring back
    /// a tall or short front row.
    #[test]
    fn visible_area_is_even_across_rows() {
        for width in [360.0, 520.0] {
            let layout = layout(study_box_area(width), 1.0);
            let mut area = vec![0usize; layout.cells.len()];
            let bounds = layout
                .cells
                .iter()
                .fold(egui::Rect::NOTHING, |b, cell| b.union(cell.rect));
            let mut y = bounds.top() + 0.25;
            while y < layout.lip.top() {
                let mut x = bounds.left() + 0.25;
                while x < bounds.right() {
                    if let Some(i) = hit(&layout, egui::pos2(x, y)) {
                        area[i] += 1;
                    }
                    x += 0.5;
                }
                y += 0.5;
            }
            let per_row: Vec<f32> = (0..layout.rows)
                .map(|row| {
                    let a: Vec<usize> = layout
                        .cells
                        .iter()
                        .zip(&area)
                        .filter(|(cell, _)| cell.row == row)
                        .map(|(_, a)| *a)
                        .collect();
                    a.iter().sum::<usize>() as f32 / a.len() as f32 / 4.0
                })
                .collect();
            eprintln!(
                "window {width}: {} crayons, {} rows; mean visible px^2 per crayon, back to front: {per_row:?}",
                layout.cells.len(),
                layout.rows
            );
            let (lo, hi) = per_row
                .iter()
                .fold((f32::MAX, 0.0f32), |(lo, hi), a| (lo.min(*a), hi.max(*a)));
            assert!(hi / lo < 1.15, "rows differ too much: {per_row:?}");
            // Every row but the back one holds a part-crayon at its open end;
            // the back row is whole crayons only, one fewer.
            let count = |row: usize| layout.cells.iter().filter(|cell| cell.row == row).count();
            assert!(
                (1..layout.rows).all(|row| count(row) == count(1)) && count(0) + 1 == count(1),
                "rows must be full: every row the same length, the back row one fewer"
            );
            // Nine families at 360 and fourteen at 520, five shades each, less
            // the back row's missing part-crayon (the approved picture).
            let expected = if width == 360.0 { 44 } else { 69 };
            assert_eq!(layout.cells.len(), expected, "window {width}");
        }
    }

    /// No window size can make the layout index past the 48 or divide by
    /// nothing: the picker's window is freely resizable.
    #[test]
    fn layout_survives_any_size() {
        for w in [0.0, 10.0, 60.0, 200.0, 318.0, 900.0, 3000.0] {
            for h in [0.0, 10.0, 100.0, 288.0, 600.0, 3000.0] {
                for scale in [0.5, 1.0, 1.25, 3.0] {
                    let layout = layout(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)),
                        scale,
                    );
                    assert!(!layout.cells.is_empty() && layout.cells.len() <= 95);
                }
            }
        }
    }

    /// The scale guard only bites below `MIN_LAYOUT_SCALE`: at every normal
    /// zoom the column and row counts are exactly what the unguarded
    /// expression gave.
    #[test]
    fn normal_scales_keep_their_column_and_row_counts() {
        let before = |avail: egui::Rect, scale: f32| {
            let cw = BOX_CW * scale;
            let px = cw * BOX_COL_PITCH;
            let pitch = cw * BOX_ROW_PITCH;
            let front = cw * BOX_FRONT_SHOW;
            let lip_h = BOX_LIP * scale;
            let headroom = BOX_HEADROOM * scale;
            let cols = ((((avail.width() - cw - px * 0.5) / px).floor().max(0.0) as usize) + 1)
                .clamp(2, WHEEL.len() - 1);
            let rows = ((((avail.height() - front - lip_h - headroom) / pitch)
                .floor()
                .max(0.0) as usize)
                + 1)
            .clamp(2, 6);
            (cols, rows)
        };
        for (w, h) in [(318.0, 288.0), (678.0, 333.0), (2000.0, 3000.0)] {
            for scale in [0.25, 0.5, 1.0, 1.25, 2.0, 3.0] {
                // A box too big for its area now shrinks to fit: the counts
                // are pinned only where the box fits at its own scale.
                if fit_scale(area(w, h), scale) < scale {
                    continue;
                }
                let layout = layout(area(w, h), scale);
                let (cols, rows) = before(area(w, h), scale);
                assert_eq!(layout.rows, rows, "{w} x {h} at {scale}");
                assert_eq!(
                    layout.cells.iter().filter(|c| c.row == 0).count(),
                    cols,
                    "{w} x {h} at {scale}"
                );
            }
        }
    }

    /// Zero, negative, NaN and infinite scales all degrade to the minimum
    /// box: finite geometry, a sane crayon count, never an overflow.
    #[test]
    fn bad_scales_degrade_to_the_minimum_box() {
        for scale in [0.0, -0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let layout = layout(area(318.0, 288.0), scale);
            assert_eq!(layout.scale, MIN_LAYOUT_SCALE, "{scale}");
            assert!(
                !layout.cells.is_empty() && layout.cells.len() <= 95,
                "{scale}: {} crayons",
                layout.cells.len()
            );
            assert!(
                layout.cells.iter().all(|c| c.rect.min.x.is_finite()
                    && c.rect.min.y.is_finite()
                    && c.rect.max.x.is_finite()
                    && c.rect.max.y.is_finite()),
                "{scale} gives non-finite geometry"
            );
            assert!(
                layout.lip.min.x.is_finite()
                    && layout.lip.max.y.is_finite()
                    && layout.inside.min.y.is_finite()
                    && layout.inside.max.x.is_finite(),
                "{scale} gives a non-finite box"
            );
        }
    }

    /// Ninety-six crayons, no name and no color used twice, and each one
    /// findable by its color (the readout names the pick from it).
    #[test]
    fn every_crayon_has_a_distinct_name_and_color() {
        let all: Vec<(&str, u32)> = CURATED
            .iter()
            .chain(EXTENDED.iter())
            .flat_map(|(_, shades)| shades.iter().copied())
            .collect();
        assert_eq!(all.len(), 96);
        for (i, (name, rgb)) in all.iter().enumerate() {
            assert_eq!(name_of(rgb_of(*rgb)), Some(*name));
            assert!(
                all[..i].iter().all(|(n, c)| n != name && c != rgb),
                "{name} repeats a name or a color"
            );
        }
        // Sixteen families on the wheel, each once.
        let mut wheel = WHEEL.to_vec();
        wheel.sort();
        wheel.dedup();
        assert_eq!(wheel.len(), 16);
    }

    fn wheel_position(name: &str) -> usize {
        WHEEL
            .iter()
            .position(|family| shades_of(*family).iter().any(|(n, _)| *n == name))
            .unwrap()
    }

    fn shade_position(name: &str) -> usize {
        WHEEL
            .iter()
            .find_map(|family| shades_of(*family).iter().position(|(n, _)| *n == name))
            .unwrap()
    }

    fn area(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))
    }

    /// One gradient at every size: across a row the families run in wheel
    /// order, every crayon in a row is the same shade, and the rows run light
    /// at the back to dark at the front.
    #[test]
    fn the_box_is_one_run_of_hues_at_every_size() {
        for width in [60.0, 200.0, 318.0, 478.0, 678.0, 900.0] {
            for height in [100.0, 150.0, 200.0, 245.0, 288.0, 333.0, 600.0] {
                let layout = layout(area(width, height), 1.0);
                let mut last_shade = None;
                for row in 0..layout.rows {
                    let names: Vec<&str> = layout
                        .cells
                        .iter()
                        .filter(|c| c.row == row)
                        .map(|c| c.name)
                        .collect();
                    let wheel: Vec<usize> = names.iter().map(|n| wheel_position(n)).collect();
                    assert!(
                        wheel.windows(2).all(|w| w[0] < w[1]),
                        "row {row} at {width} x {height} is not in wheel order"
                    );
                    let shade = shade_position(names[0]);
                    assert!(
                        names.iter().all(|n| shade_position(n) == shade),
                        "row {row} at {width} x {height} mixes shades"
                    );
                    assert!(
                        last_shade.is_none_or(|last| last < shade),
                        "row {row} at {width} x {height} is not darker than the row behind"
                    );
                    last_shade = Some(shade);
                }
            }
        }
    }

    /// Width sets the families and height the shades, as approved: the counts
    /// in `2026-11-27_crayon-gradient-widths.md`, and the default window (one
    /// row taller) shows all six shades.
    #[test]
    fn width_sets_families_and_height_sets_shades() {
        let families = |l: &BoxLayout| l.cells.iter().filter(|c| c.row == 1).count();
        // The box areas of 360, 520 and 720 wide windows; 288 is five rows
        // (the old 660-tall window), 333 is six (705 tall).
        for (width, expected_families) in [(318.0, 9), (478.0, 14), (678.0, 16), (2000.0, 16)] {
            let five = layout(area(width, 288.0), 1.0);
            let six = layout(area(width, 333.0), 1.0);
            assert_eq!((five.rows, six.rows), (5, 6));
            assert_eq!(families(&five), expected_families, "{width}");
            assert_eq!(families(&six), expected_families, "{width}");
            assert_eq!(five.cells.len(), expected_families * 5 - 1);
            assert_eq!(six.cells.len(), expected_families * 6 - 1);
            // Five rows leave out the darkest; six reach it.
            assert_eq!(shade_position(five.cells.last().unwrap().name), 4);
            assert_eq!(shade_position(six.cells.last().unwrap().name), 5);
        }
        // A very tall window does not invent a seventh shade.
        assert_eq!(layout(area(318.0, 3000.0), 1.0).rows, 6);
    }

    /// A narrow window shows the original eight families, then Pinks, then
    /// the rest in the order they were added; Magenta and Rose stay in
    /// Violets.
    #[test]
    fn narrow_windows_show_the_original_families_first() {
        let names = |n: usize| -> Vec<&str> {
            families_for(n)
                .into_iter()
                .map(|(extended, i)| {
                    if extended {
                        EXTENDED[i].0
                    } else {
                        CURATED[i].0
                    }
                })
                .collect()
        };
        assert_eq!(
            names(8),
            ["Neutrals", "Reds", "Earths", "Yellows", "Greens", "Teals", "Blues", "Violets"]
        );
        assert_eq!(names(9).last(), Some(&"Pinks"));
        assert!(names(9)[..8] == names(8)[..]);
        for (n, arrives) in [
            (10, "Browns"),
            (11, "Limes"),
            (12, "Indigos"),
            (13, "Warm greys"),
            (14, "Cool greys"),
            (15, "Cyans"),
            (16, "Ambers"),
        ] {
            assert!(names(n).contains(&arrives) && !names(n - 1).contains(&arrives));
        }
        assert_eq!(
            names(16),
            [
                "Cool greys",
                "Neutrals",
                "Warm greys",
                "Browns",
                "Reds",
                "Earths",
                "Ambers",
                "Yellows",
                "Limes",
                "Greens",
                "Teals",
                "Cyans",
                "Blues",
                "Indigos",
                "Violets",
                "Pinks"
            ]
        );
        let violets: Vec<&str> = CURATED[7].1.iter().map(|(n, _)| *n).collect();
        assert_eq!(&violets[4..], ["Magenta", "Rose"]);
    }

    /// A box too short for five rows still runs from the lightest shade to
    /// the darkest.
    #[test]
    fn a_short_box_still_reaches_the_darks() {
        assert_eq!(shades_for(2), [0, 5]);
        assert_eq!(shades_for(3), [0, 3, 5]);
        assert_eq!(shades_for(4), [0, 2, 3, 5]);
        assert_eq!(shades_for(5), [0, 1, 2, 3, 4]);
        assert_eq!(shades_for(6), [0, 1, 2, 3, 4, 5]);
    }

    /// The crayon's outline is pinned to the proportions measured from the
    /// source drawing (docs/design/crayon.svg at body width 28.06): tip 31.22
    /// tall, tip base 21.73, flat top 3.55.
    #[test]
    fn crayon_outline_follows_the_measured_proportions() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(28.06, 100.0));
        let points = crayon_outline(rect);
        assert_eq!(points.len(), 8);
        let cx = 14.03;
        let expected = [
            egui::pos2(cx - 3.55 / 2.0, 0.0),
            egui::pos2(cx + 3.55 / 2.0, 0.0),
            egui::pos2(cx + 21.73 / 2.0, 31.22),
            egui::pos2(28.06, 31.22),
            egui::pos2(28.06, 100.0),
            egui::pos2(0.0, 100.0),
            egui::pos2(0.0, 31.22),
            egui::pos2(cx - 21.73 / 2.0, 31.22),
        ];
        for (got, want) in points.iter().zip(expected) {
            assert!(
                (got.x - want.x).abs() < 1e-3 && (got.y - want.y).abs() < 1e-3,
                "outline point {got:?} should be {want:?}"
            );
        }
    }

    /// A zero-size or reversed rect must give finite points, never NaN.
    #[test]
    fn crayon_outline_stays_finite_for_zero_and_reversed_rects() {
        let zero = crayon_outline(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::ZERO,
        ));
        assert_eq!(zero, vec![egui::Pos2::ZERO; 8]);
        let reversed = crayon_outline(egui::Rect::from_min_max(
            egui::pos2(10.0, 10.0),
            egui::pos2(0.0, 0.0),
        ));
        assert_eq!(reversed.len(), 8);
        assert!(
            reversed.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
            "{reversed:?}"
        );
    }

    /// Clicks on the lip, the sides, or above the box miss. A point in a
    /// front-row crayon's body hits that crayon, not the one behind it.
    #[test]
    fn crayon_hit_ignores_the_lip_and_the_sides_and_finds_the_front_crayon() {
        let layout = layout(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(318.0, 288.0)),
            1.0,
        );
        let front = layout.cells.len() - 1;
        let index = (0..=front)
            .rev()
            .find(|&i| {
                let c = layout.cells[i].rect.center();
                layout.cells[i].row + 1 == layout.rows
                    && c.x > layout.inside.left()
                    && c.x < layout.inside.right()
            })
            .expect("a front-row crayon inside the box");
        let centre = layout.cells[index].rect.center();
        assert_eq!(hit(&layout, centre), Some(index));
        assert_eq!(hit(&layout, egui::pos2(centre.x, layout.lip.top())), None);
        assert_eq!(
            hit(&layout, egui::pos2(layout.inside.right(), centre.y)),
            None
        );
        assert_eq!(
            hit(&layout, egui::pos2(layout.inside.left() - 0.5, centre.y)),
            None
        );
        assert_eq!(
            hit(&layout, egui::pos2(centre.x, layout.inside.top() - 1.0)),
            None
        );
    }
}
