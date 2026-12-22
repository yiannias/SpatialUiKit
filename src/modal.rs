//! The dimmed, input-blocking cover drawn over a window while a child window
//! is open on top of it (walkthrough item 25).
//!
//! Each manager or editor is its own OS window, so a child that is "modal on its
//! parent" cannot rely on egui to stop the parent's clicks: the parent is a
//! different viewport. The simplest thing that is robust on every platform is to
//! have the parent window cover itself. [`modal_scrim`] fills the window with a
//! translucent layer that owns all pointer input, and registers that layer as
//! egui's modal layer for this viewport, which also stops keyboard focus and
//! hover on every widget beneath it. The window is still a normal OS window (it
//! can be moved, and on Windows it is the child's owner so the child stays above
//! it); only its contents are locked.
//!
//! [`modal_cover`] is the same cover with no text, for a window that needs the
//! dim and the input block but has its own way of saying what to do.

/// Covers the whole viewport with a dim, input-blocking layer saying which
/// window to finish first. Call it last in the window's frame, every frame the
/// child is open.
pub fn modal_scrim(ctx: &egui::Context, child_title: &str) {
    paint_cover(ctx, Some(&format!("Finish in the {child_title} window first")));
}

/// Covers the whole viewport with the same dim, input-blocking layer as
/// [`modal_scrim`], but draws no text. Call it last in the window's frame,
/// every frame the child is open.
pub fn modal_cover(ctx: &egui::Context) {
    paint_cover(ctx, None);
}

/// The one implementation behind [`modal_scrim`] and [`modal_cover`].
fn paint_cover(ctx: &egui::Context, text: Option<&str>) {
    let rect = ctx.content_rect();
    let colors = crate::interface_tokens::interface_colors(ctx);
    let area = egui::Area::new(egui::Id::unique("spatial_ui_kit_modal_scrim"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(true);
    let layer = area.layer();
    area.show(ctx, |ui| {
        let (rect, response) = ui.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, colors.scrim);
        if let Some(text) = text {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::TextStyle::Heading.resolve(ui.style()),
                colors.scrim_text,
            );
        }
        response.on_hover_cursor(egui::CursorIcon::NotAllowed);
    });
    ctx.memory_mut(|memory| memory.set_modal_layer(layer));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ctx: &egui::Context, events: Vec<egui::Event>, clicked: &mut u32) {
        ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 300.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if ui.button("Behind").clicked() {
                        *clicked += 1;
                    }
                });
                if ui.memory(|m| m.data.get_temp::<bool>(egui::Id::unique("locked"))) == Some(true)
                {
                    modal_scrim(ui.ctx(), "Pattern Editor");
                }
            },
        )
        .drop_without_applying_deltas();
    }

    fn click_at(ctx: &egui::Context, at: egui::Pos2, clicked: &mut u32) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run(ctx, vec![egui::Event::PointerMoved(at)], clicked);
        run(ctx, vec![button(true)], clicked);
        run(ctx, vec![button(false)], clicked);
        run(ctx, Vec::new(), clicked);
    }

    /// A button behind the scrim does not react to a click; once the scrim is
    /// gone it does.
    #[test]
    fn the_scrim_blocks_clicks_on_the_window_beneath_it() {
        let ctx = egui::Context::default();
        let mut clicked = 0;
        run(&ctx, Vec::new(), &mut clicked);
        run(&ctx, Vec::new(), &mut clicked);
        // The default button sits near the top-left of the central panel.
        let at = egui::pos2(30.0, 20.0);
        click_at(&ctx, at, &mut clicked);
        assert_eq!(clicked, 1, "the button works with no scrim");

        ctx.memory_mut(|m| m.data.insert_temp(egui::Id::unique("locked"), true));
        run(&ctx, Vec::new(), &mut clicked);
        run(&ctx, Vec::new(), &mut clicked);
        click_at(&ctx, at, &mut clicked);
        assert_eq!(clicked, 1, "the scrim must swallow the click");

        ctx.memory_mut(|m| m.data.insert_temp(egui::Id::unique("locked"), false));
        run(&ctx, Vec::new(), &mut clicked);
        run(&ctx, Vec::new(), &mut clicked);
        click_at(&ctx, at, &mut clicked);
        assert_eq!(clicked, 2, "and the window works again once it is gone");
    }

    /// One frame with a button behind an optional cover. Returns the shapes
    /// that frame painted.
    fn run_over(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        clicked: &mut u32,
        cover: Option<&dyn Fn(&egui::Context)>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 300.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if ui.button("Behind").clicked() {
                        *clicked += 1;
                    }
                });
                if let Some(cover) = cover {
                    cover(ui.ctx());
                }
            },
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        shapes
    }

    /// Flattens nested shape lists so every painted shape is visible.
    fn flatten(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<egui::Shape>) {
        fn push(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
            match shape {
                egui::Shape::Vec(inner) => inner.iter().for_each(|s| push(s, out)),
                other => out.push(other.clone()),
            }
        }
        shapes.iter().for_each(|clipped| push(&clipped.shape, out));
    }

    fn click_over(
        ctx: &egui::Context,
        at: egui::Pos2,
        clicked: &mut u32,
        cover: Option<&dyn Fn(&egui::Context)>,
    ) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run_over(ctx, vec![egui::Event::PointerMoved(at)], clicked, cover);
        run_over(ctx, vec![button(true)], clicked, cover);
        run_over(ctx, vec![button(false)], clicked, cover);
        run_over(ctx, Vec::new(), clicked, cover);
    }

    /// `modal_cover` blocks clicks like `modal_scrim` and paints the same scrim
    /// fill, but paints no text. `modal_scrim` still paints its text.
    #[test]
    fn the_cover_blocks_clicks_and_paints_no_text() {
        let ctx = egui::Context::default();
        let cover = |c: &egui::Context| modal_cover(c);
        let mut clicked = 0;
        run_over(&ctx, Vec::new(), &mut clicked, None);
        run_over(&ctx, Vec::new(), &mut clicked, None);
        // Two frames with the cover first, so its layer and hit areas exist.
        run_over(&ctx, Vec::new(), &mut clicked, Some(&cover));
        run_over(&ctx, Vec::new(), &mut clicked, Some(&cover));
        let at = egui::pos2(30.0, 20.0);
        click_over(&ctx, at, &mut clicked, Some(&cover));
        assert_eq!(clicked, 0, "the cover must swallow the click");

        let scrim = crate::interface_tokens::interface_colors(&ctx).scrim;
        let shapes = run_over(&ctx, Vec::new(), &mut clicked, Some(&cover));
        let mut painted = Vec::new();
        flatten(&shapes, &mut painted);
        // Egui fades a newly shown area in, which scales the alpha on the first
        // frames, so compare the colour channels and check the fill is there.
        let same_colour = |c: egui::Color32| {
            c.r() == scrim.r() && c.g() == scrim.g() && c.b() == scrim.b() && c.a() > 0
        };
        assert!(
            painted.iter().any(|s| matches!(
                s,
                egui::Shape::Rect(r) if same_colour(r.fill) && r.rect.size() == egui::vec2(400.0, 300.0)
            )),
            "the cover paints a full-window scrim fill"
        );
        // The button's own label is text too, so count against a frame with no cover.
        let texts = |shapes: &[egui::epaint::ClippedShape]| {
            let mut all = Vec::new();
            flatten(shapes, &mut all);
            all.iter().filter(|s| matches!(s, egui::Shape::Text(_))).count()
        };
        let bare = run_over(&ctx, Vec::new(), &mut clicked, None);
        assert_eq!(
            texts(&shapes),
            texts(&bare),
            "the cover paints no text of its own"
        );

        let scrim_shapes = run_over(&ctx, Vec::new(), &mut clicked, Some(&|c: &egui::Context| {
            modal_scrim(c, "Pattern Editor")
        }));
        assert_eq!(
            texts(&scrim_shapes),
            texts(&bare) + 1,
            "modal_scrim still paints its text"
        );
    }
}
