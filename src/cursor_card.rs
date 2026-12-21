//! The one card beside the cursor (SDB TASK-52.3; Chris 2026-12-05, look A).
//!
//! Everything that can appear next to the cursor as text (the snap name or
//! tracking angle, the command prompt, the distance and angle value, what the
//! user types) is a row in one stacked card. The app passes only the rows the
//! user has switched on; the card paints them in a fixed order and stays
//! inside the viewport.
//!
//! The card sits on the drawing, not on the window, so its fill and inks look
//! the same in every theme (the Coordinator, 2026-12-05): the card fill, the
//! prompt and value inks below, radius 6, body text 14. The aid rows are the
//! Dark mint, unless the app passes the user's own interface highlight
//! ([`CursorCardStyle::aid_ink`]): a light scheme's darker highlight is dim on
//! the dark card. The 1 px edge follows the theme: the published floating-menu
//! border ([`crate::interface_tokens::InterfaceColors::context_menu_border`]),
//! unless the app passes its own ([`CursorCardStyle::edge_ink`]), and the
//! fixed [`CURSOR_CARD_EDGE`] when no theme is published.

use egui::{Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

// The card's colours. The fill and inks are the same in every theme; the edge
// is the fallback when no theme is published. Change them here.
/// The card fill.
pub const CURSOR_CARD_FILL: Color32 = Color32::from_rgb(0x16, 0x16, 0x1A);
/// The 1 px edge when no theme is published.
pub const CURSOR_CARD_EDGE: Color32 = Color32::from_rgb(0x4A, 0x4B, 0x52);
/// A prompt row's text.
pub const CURSOR_CARD_PROMPT_INK: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xE0);
/// A value row's text.
pub const CURSOR_CARD_VALUE_INK: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF2);

/// Corner radius, in points at text scale 1.
const RADIUS: f32 = 6.0;
/// Text inset from the left and right edges, in points at text scale 1.
const PAD_X: f32 = 10.0;
/// Inset above the first row and below the last, in points at text scale 1.
const PAD_Y: f32 = 6.0;
/// One row's height, in points at text scale 1.
const ROW_H: f32 = 22.0;
/// Body text size, in points at text scale 1.
const TEXT: f32 = 14.0;

/// What a row is, which decides its colour and its place in the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CursorRowKind {
    /// A drafting aid: the snap name, a polar or tracking angle. First, in
    /// the theme's highlight.
    Aid,
    /// The command prompt. Second, in body text.
    Prompt,
    /// The distance and angle value, or what the user types. Last, in
    /// bright text.
    Value,
}

/// One row of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorRow<'a> {
    pub kind: CursorRowKind,
    pub text: &'a str,
}

/// How big the card is and where it sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorCardStyle {
    /// Scales the text, the padding, the row height and the radius together
    /// (the app's text size).
    pub text_scale: f32,
    /// From the cursor to the card's top-left corner when it sits at the
    /// lower right.
    pub offset: Vec2,
    /// The aid rows' colour: the user's own interface highlight when they
    /// set one; `None` is the Dark mint, whatever the theme.
    pub aid_ink: Option<Color32>,
    /// The 1 px edge's colour; `None` takes the published theme's floating-menu
    /// border, or [`CURSOR_CARD_EDGE`] when no theme is published.
    pub edge_ink: Option<Color32>,
}

impl Default for CursorCardStyle {
    fn default() -> Self {
        Self {
            text_scale: 1.0,
            offset: Vec2::new(16.0, 16.0),
            aid_ink: None,
            edge_ink: None,
        }
    }
}

/// The rows in card order (aids, prompt, value), keeping the given order
/// within a kind.
fn ordered<'r, 'a>(rows: &'r [CursorRow<'a>]) -> Vec<&'r CursorRow<'a>> {
    let mut out: Vec<&CursorRow<'a>> = rows.iter().collect();
    out.sort_by_key(|row| row.kind);
    out
}

fn font(style: CursorCardStyle) -> FontId {
    FontId::proportional(TEXT * style.text_scale)
}

/// The card's size for `rows` (zero when there are none).
pub fn cursor_card_size(
    ctx: &egui::Context,
    rows: &[CursorRow<'_>],
    style: CursorCardStyle,
) -> Vec2 {
    if rows.is_empty() {
        return Vec2::ZERO;
    }
    let s = style.text_scale;
    let widest = ctx.fonts_mut(|fonts| {
        rows.iter()
            .map(|row| {
                fonts
                    .layout_no_wrap(row.text.to_owned(), font(style), Color32::WHITE)
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max)
    });
    Vec2::new(
        widest + 2.0 * PAD_X * s,
        ROW_H * s * rows.len() as f32 + 2.0 * PAD_Y * s,
    )
}

/// Where the card goes: lower right of `cursor` by the offset, flipped to the
/// left or above when it would leave `bounds`.
fn place(cursor: Pos2, size: Vec2, bounds: Rect, offset: Vec2) -> Rect {
    let mut x = cursor.x + offset.x;
    if x + size.x > bounds.right() {
        x = cursor.x - offset.x - size.x;
    }
    let mut y = cursor.y + offset.y;
    if y + size.y > bounds.bottom() {
        y = cursor.y - offset.y - size.y;
    }
    let x = x.max(bounds.left());
    let y = y.max(bounds.top());
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// Paints the card for the rows that are on and returns its rect; paints
/// nothing and returns `None` when no row is on.
pub fn cursor_card(
    painter: &Painter,
    cursor: Pos2,
    bounds: Rect,
    rows: &[CursorRow<'_>],
    style: CursorCardStyle,
) -> Option<Rect> {
    if rows.is_empty() {
        return None;
    }
    let s = style.text_scale;
    let size = cursor_card_size(painter.ctx(), rows, style);
    let card = place(cursor, size, bounds, style.offset);
    let radius = CornerRadius::same((RADIUS * s).round().clamp(0.0, 255.0) as u8);
    let edge = style
        .edge_ink
        .or_else(|| {
            crate::interface_tokens::published_interface_colors(painter.ctx())
                .map(|colors| colors.context_menu_border)
        })
        .unwrap_or(CURSOR_CARD_EDGE);
    painter.rect(
        card,
        radius,
        CURSOR_CARD_FILL,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let aid_ink = style
        .aid_ink
        .unwrap_or(crate::interface_tokens::InterfaceColors::DARK.highlight);
    for (index, row) in ordered(rows).into_iter().enumerate() {
        let ink = match row.kind {
            CursorRowKind::Aid => aid_ink,
            CursorRowKind::Prompt => CURSOR_CARD_PROMPT_INK,
            CursorRowKind::Value => CURSOR_CARD_VALUE_INK,
        };
        let center_y = card.top() + PAD_Y * s + ROW_H * s * (index as f32 + 0.5);
        painter.text(
            Pos2::new(card.left() + PAD_X * s, center_y),
            egui::Align2::LEFT_CENTER,
            row.text,
            font(style),
            ink,
        );
    }
    Some(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [CursorRow<'static>; 3] = [
        CursorRow {
            kind: CursorRowKind::Value,
            text: "7005.005 mm < -45.0°",
        },
        CursorRow {
            kind: CursorRowKind::Aid,
            text: "Polar -45.0°",
        },
        CursorRow {
            kind: CursorRowKind::Prompt,
            text: "Line: click end point (Enter or Esc to finish)",
        },
    ];

    fn paint(
        rows: &[CursorRow<'_>],
        cursor: Pos2,
        style: CursorCardStyle,
    ) -> (Option<Rect>, Vec<egui::Shape>) {
        let ctx = egui::Context::default();
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let mut card = None;
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                card = cursor_card(ui.painter(), cursor, bounds, rows, style);
            },
        );
        let shapes = out.shapes.iter().map(|c| c.shape.clone()).collect();
        out.drop_without_applying_deltas();
        (card, shapes)
    }

    fn texts(shapes: &[egui::Shape]) -> Vec<(String, Color32, f32)> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_owned(), t.fallback_color, t.pos.y))
                }
                _ => None,
            })
            .collect()
    }

    /// Look A: one frame holds the rows in the fixed order aid, prompt,
    /// value, each in its colour, with the sheet's fill, edge and radius.
    #[test]
    fn one_card_holds_the_rows_in_order_and_colour() {
        let (card, shapes) = paint(&ROWS, Pos2::new(100.0, 100.0), CursorCardStyle::default());
        let card = card.expect("painted");
        assert_eq!(card.min, Pos2::new(116.0, 116.0));
        assert!((card.height() - (3.0 * ROW_H + 2.0 * PAD_Y)).abs() < 1e-3);
        let frames: Vec<_> = shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(frames.len(), 1, "one frame");
        assert_eq!(frames[0].fill, Color32::from_rgb(0x16, 0x16, 0x1A));
        assert_eq!(
            frames[0].stroke,
            Stroke::new(1.0, Color32::from_rgb(0x4A, 0x4B, 0x52))
        );
        assert_eq!(frames[0].corner_radius, CornerRadius::same(6));
        let rows = texts(&shapes);
        let highlight = crate::interface_tokens::InterfaceColors::DARK.highlight;
        assert_eq!(rows[0].0, "Polar -45.0°");
        assert_eq!(rows[0].1, highlight);
        assert_eq!(rows[1].1, Color32::from_rgb(0xDC, 0xDC, 0xE0));
        assert_eq!(rows[2].0, "7005.005 mm < -45.0°");
        assert_eq!(rows[2].1, Color32::from_rgb(0xF0, 0xF0, 0xF2));
        assert!(rows[0].2 < rows[1].2 && rows[1].2 < rows[2].2);
    }

    /// The aid rows are the Dark mint in every theme, or the user's own
    /// highlight when the app passes one.
    #[test]
    fn the_aid_row_is_the_dark_mint_unless_the_user_chose_one() {
        let own = Color32::from_rgb(0xE0, 0x80, 0x20);
        let (_, shapes) = paint(
            &ROWS,
            Pos2::new(100.0, 100.0),
            CursorCardStyle {
                aid_ink: Some(own),
                ..Default::default()
            },
        );
        assert_eq!(texts(&shapes)[0].1, own);
    }

    /// Rows that are off are simply not passed; none at all paints nothing.
    #[test]
    fn no_rows_paints_nothing() {
        let (card, shapes) = paint(&[], Pos2::new(100.0, 100.0), CursorCardStyle::default());
        assert_eq!(card, None);
        assert!(shapes.is_empty());
        let (card, shapes) = paint(
            &ROWS[..1],
            Pos2::new(100.0, 100.0),
            CursorCardStyle::default(),
        );
        assert!((card.unwrap().height() - (ROW_H + 2.0 * PAD_Y)).abs() < 1e-3);
        assert_eq!(texts(&shapes).len(), 1);
    }

    /// Near the right or bottom edge the card flips to the left of or above
    /// the cursor, and stays inside the viewport.
    #[test]
    fn the_card_flips_to_stay_inside_the_viewport() {
        let style = CursorCardStyle::default();
        let (card, _) = paint(&ROWS, Pos2::new(780.0, 590.0), style);
        let card = card.unwrap();
        assert!(card.right() <= 780.0 - 16.0 + 1e-3);
        assert!(card.bottom() <= 590.0 - 16.0 + 1e-3);
        assert!(card.left() >= 0.0 && card.top() >= 0.0);
    }

    /// The app's text size scales the whole card.
    #[test]
    fn text_scale_scales_the_card() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .drop_without_applying_deltas();
        let one = cursor_card_size(&ctx, &ROWS, CursorCardStyle::default());
        let big = cursor_card_size(
            &ctx,
            &ROWS,
            CursorCardStyle {
                text_scale: 1.25,
                ..Default::default()
            },
        );
        assert!((big.y - one.y * 1.25).abs() < 1e-3);
        assert!(big.x > one.x);
    }

    /// The edge stroke of the card painted in `ctx` with `style`.
    fn edge_in(ctx: &egui::Context, style: CursorCardStyle) -> Stroke {
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                cursor_card(ui.painter(), Pos2::new(100.0, 100.0), bounds, &ROWS, style);
            },
        );
        let stroke = out.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(r) => Some(r.stroke),
            _ => None,
        });
        out.drop_without_applying_deltas();
        stroke.expect("one frame")
    }

    /// An explicit `edge_ink` wins over the theme and the constant.
    #[test]
    fn edge_ink_paints_the_edge_it_is_given() {
        let ctx = egui::Context::default();
        let own = Color32::from_rgb(0x10, 0x20, 0x30);
        crate::interface_tokens::set_interface_colors(
            &ctx,
            Some(crate::interface_tokens::InterfaceColors {
                context_menu_border: Color32::from_rgb(0x55, 0x66, 0x77),
                ..crate::interface_tokens::InterfaceColors::DARK
            }),
        );
        let stroke = edge_in(
            &ctx,
            CursorCardStyle {
                edge_ink: Some(own),
                ..Default::default()
            },
        );
        assert_eq!(stroke, Stroke::new(1.0, own));
    }

    /// With published interface colours the edge is the theme's
    /// `context_menu_border`.
    #[test]
    fn the_edge_follows_the_published_theme() {
        let ctx = egui::Context::default();
        let border = Color32::from_rgb(0x55, 0x66, 0x77);
        crate::interface_tokens::set_interface_colors(
            &ctx,
            Some(crate::interface_tokens::InterfaceColors {
                context_menu_border: border,
                ..crate::interface_tokens::InterfaceColors::DARK
            }),
        );
        let stroke = edge_in(&ctx, CursorCardStyle::default());
        assert_eq!(stroke, Stroke::new(1.0, border));
    }

    /// With nothing published the edge is the fixed `CURSOR_CARD_EDGE`.
    #[test]
    fn the_edge_falls_back_to_the_constant_when_nothing_is_published() {
        let ctx = egui::Context::default();
        let stroke = edge_in(&ctx, CursorCardStyle::default());
        assert_eq!(stroke, Stroke::new(1.0, CURSOR_CARD_EDGE));
    }
}
