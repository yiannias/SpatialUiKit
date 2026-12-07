use super::*;
use egui::{Pos2, RawInput};

fn cols() -> Columns {
    Columns::new(&[
        Column::Units(1.5),
        Column::Units(14.0),
        Column::Units(9.0),
        Column::Fill,
    ])
}

/// Each row's cell left edges, header first, at `zoom`; plus each row's
/// whole rectangle.
fn lay_out(zoom: f32, names: &[&str]) -> (Vec<Vec<f32>>, Vec<Rect>) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    ctx.set_zoom_factor(zoom);
    let mut lefts = Vec::new();
    let mut rows = Vec::new();
    for _ in 0..2 {
        lefts.clear();
        rows.clear();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                let c = cols();
                let mut header = Vec::new();
                let r = c.row(ui, |row| {
                    for t in ["", "Name", "Source", "Use"] {
                        header.push(row.cell(|ui| ui.label(t)).response.rect.left());
                    }
                });
                lefts.push(header);
                rows.push(r.rect);
                for name in names {
                    let mut cells = Vec::new();
                    let r = c.row(ui, |row| {
                        let mut on = false;
                        cells.push(row.cell(|ui| ui.checkbox(&mut on, "")).response.rect.left());
                        cells.push(row.cell(|ui| ui.label(*name)).response.rect.left());
                        cells.push(row.cell(|ui| ui.label("Library")).response.rect.left());
                        cells.push(
                            row.cell(|ui| {
                                ui.label("Used by 3");
                                ui.button("Replace with…")
                            })
                            .response
                            .rect
                            .left(),
                        );
                    });
                    lefts.push(cells);
                    rows.push(r.rect);
                }
            },
        );
        out.textures_delta.clear();
    }
    (lefts, rows)
}

#[test]
fn the_header_and_every_row_share_column_edges_at_every_zoom() {
    let names = [
        "A",
        "Wall – Interior Partition, Gypsum on Metal Studs, Fire Rated 1 Hour",
        "Door",
    ];
    for zoom in [1.0, 1.5, 0.8] {
        let (lefts, _) = lay_out(zoom, &names);
        let header = &lefts[0];
        assert_eq!(header.len(), 4);
        for row in &lefts[1..] {
            assert_eq!(row, header, "zoom {zoom}: a row's columns match the header");
        }
        assert!(header.windows(2).all(|w| w[1] > w[0]), "{header:?}");
    }
}

#[test]
fn a_long_name_does_not_push_the_next_column() {
    let (short, _) = lay_out(1.0, &["A"]);
    let (long, _) = lay_out(
        1.0,
        &["Wall – Interior Partition, Gypsum on Metal Studs, Fire Rated 1 Hour"],
    );
    assert_eq!(short[1], long[1]);
}

#[test]
fn rows_stack_without_overlapping() {
    let (_, rows) = lay_out(1.0, &["A", "B", "C"]);
    for w in rows.windows(2) {
        assert!(w[1].top() >= w[0].bottom() - 0.01, "{rows:?}");
    }
}

#[test]
fn fixed_widths_follow_the_text_height_and_fill_takes_the_rest() {
    let ctx = egui::Context::default();
    let mut got = (Vec::new(), 0.0, 0.0);
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(600.0);
        let unit = ui.text_style_height(&egui::TextStyle::Body);
        got = (cols().gap(1.0).widths(ui), unit, ui.available_width());
    });
    out.textures_delta.clear();
    let (w, unit, avail) = got;
    assert_eq!(w[0], 1.5 * unit);
    assert_eq!(w[1], 14.0 * unit);
    assert_eq!(w[2], 9.0 * unit);
    let total: f32 = w.iter().sum::<f32>() + 3.0 * unit;
    assert!(
        (total - avail).abs() < 0.01,
        "fill takes the rest: {w:?} {avail}"
    );
}
