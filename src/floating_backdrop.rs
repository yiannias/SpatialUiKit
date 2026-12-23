//! One shared request path for the blur behind floating surfaces.
//!
//! The GPU side of the blur (see `card_blur`, behind the `blur` feature) owns
//! the canvas texture, so this module cannot call it directly. The app
//! installs a callback here once per frame. Every surface that floats over the
//! drawing (dock cards, ribbon pods, the Command & Status Panel) then asks for
//! its backdrop through [`request`]. Because all of them use one path, a new
//! floating surface cannot silently miss the blur.
//!
//! This module has no wgpu, so it builds without the `blur` feature.

use std::sync::Arc;

/// A callback that paints the blurred canvas behind one surface rect.
pub type BackdropCallback =
    dyn Fn(&egui::Context, &egui::Painter, egui::Rect) + Send + Sync + 'static;

fn callback_id() -> egui::Id {
    egui::Id::unique("spatial_ui_kit.floating_backdrop.callback")
}

/// Installs the app's backdrop painter for this UI context.
pub fn install(ctx: &egui::Context, callback: Arc<BackdropCallback>) {
    ctx.data_mut(|data| data.insert_temp(callback_id(), callback));
}

/// Whether a backdrop painter has been installed. Detached windows and
/// headless tests that never install one skip their backdrop `Area` entirely.
pub fn is_installed(ctx: &egui::Context) -> bool {
    ctx.data(|data| {
        data.get_temp::<Arc<BackdropCallback>>(callback_id())
            .is_some()
    })
}

/// Whether the window being drawn has a blur behind its floating surfaces:
/// the app installed a backdrop painter AND this is the main window. The
/// installed callback lives in the `Context`, which every window of the app
/// shares. A secondary window's canvas is not covered by the callback, so
/// `is_installed` alone would wrongly say yes there. A surface drawn in a
/// secondary window stays solid instead of see-through with no blur.
pub fn backs_this_window(ctx: &egui::Context) -> bool {
    is_installed(ctx) && ctx.viewport_id() == egui::ViewportId::ROOT
}

/// Requests the shared backdrop for one surface rect.
pub fn request(ui: &egui::Ui, enabled: bool, rect: egui::Rect) {
    if !enabled || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let Some(callback) = ui
        .ctx()
        .data(|data| data.get_temp::<Arc<BackdropCallback>>(callback_id()))
    else {
        return;
    };
    callback(ui.ctx(), ui.painter(), rect);
}

/// Requests the shared backdrop for a surface that is an `egui::Window` (or
/// any `Area`) on `layer`. It paints into that layer's own shape list.
///
/// A window's content is drawn when its `show` runs, so a backdrop added to
/// the layer first always sits under the window's frame and content, whatever
/// order the layers were created in. A separate backdrop `Area` cannot promise
/// that: a new `Area` goes on top of every layer already on its order.
pub fn request_on_layer(
    ctx: &egui::Context,
    layer: egui::LayerId,
    enabled: bool,
    rect: egui::Rect,
) {
    if !enabled || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let Some(callback) = ctx.data(|data| data.get_temp::<Arc<BackdropCallback>>(callback_id()))
    else {
        return;
    };
    let painter = egui::Painter::new(ctx.clone(), layer, rect.expand(1.0));
    callback(ctx, &painter, rect);
}

/// Requests the shared backdrop for several surface rects.
pub fn request_all(ui: &egui::Ui, enabled: bool, rects: impl IntoIterator<Item = egui::Rect>) {
    for rect in rects {
        request(ui, enabled, rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The installed callback is shared by every window of the app, so only
    /// the main window counts as backed.
    #[test]
    fn only_the_main_window_counts_as_having_a_backdrop() {
        let ctx = egui::Context::default();
        let seen = |viewport: egui::ViewportId| {
            let mut backed = false;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    viewport_id: viewport,
                    viewports: std::iter::once((viewport, egui::ViewportInfo::default())).collect(),
                    ..Default::default()
                },
                |ui| backed = backs_this_window(ui.ctx()),
            );
            output.textures_delta.clear();
            backed
        };
        let other = egui::ViewportId::from_hash_of("a secondary window");
        assert!(!seen(egui::ViewportId::ROOT), "nothing installed yet");
        install(
            &ctx,
            Arc::new(|_: &egui::Context, _: &egui::Painter, _: egui::Rect| {}),
        );
        assert!(seen(egui::ViewportId::ROOT), "the main window is backed");
        assert!(
            !seen(other),
            "another window shares the Context but not the canvas"
        );
    }
}
