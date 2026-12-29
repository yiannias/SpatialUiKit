//! Shared `egui` UI chrome mechanics for the host application and
//! the host application. See `docs/decisions/0001-generic-over-action-type.md`
//! for the founding design principle: every module here is generic over an
//! app-supplied action type and context type, and this crate never depends
//! on either app's domain crates.

#[cfg(feature = "blur")]
pub mod card_blur;
pub mod choice_toggle;
pub mod chooser;
pub mod color_picker;
pub mod columns;
pub mod command_search;
pub mod command_status_panel;
pub mod connected_tabs;
pub mod cursor_card;
pub mod default_frame;
pub mod dialogs;
pub mod dock_cards;
pub mod dock;
pub mod dropdown;
pub mod file_window;
pub mod floating_backdrop;
pub mod floating_surface;
pub mod folding_group;
pub mod fps_counter;
pub mod followed;
pub mod font_picker;
pub mod fonts;
pub mod form;
pub mod glyphs;
pub mod icon_button;
pub mod idle_input;
#[cfg(test)]
mod ink_probe;
#[cfg(test)]
mod centring {
    mod tests;
}
pub mod interface_tokens;
pub mod layers;
pub mod length_text;
pub mod link_lists;
pub mod list_nav;
pub mod list_rows;
pub mod manager_window;
pub mod menu;
pub mod menu_rows;
pub mod message_box;
pub mod mini_ribbon;
pub mod modal;
pub mod motion;
pub mod nav_tree;
pub mod navigation;
pub mod number_slider;
pub mod off_on_switch;
pub mod outline;
pub mod os_style;
#[cfg(test)]
mod pictures {
    mod tests;
    mod manager_lists {
        mod tests;
    }
    mod link_lists {
        mod tests;
    }
    mod sliding {
        mod tests;
    }
    mod main_ribbon {
        mod tests;
    }
    mod properties {
        mod tests;
    }
    mod command_status {
        mod tests;
    }
    mod setting_rows {
        mod tests;
    }
    mod loading {
        mod tests;
    }
}
pub mod path_strip;
mod pod_handle;
pub mod popup;
pub mod print_window;
pub mod property_rows;
pub mod regional_time;
pub mod reorder;
pub mod ribbon;
pub mod row_button;
pub mod runtime_fonts;
pub mod scale_picker;
pub mod search;
pub mod selection;
pub mod setting_rows;
pub mod settings;
pub mod shortcuts_editor;
pub mod sketch;
pub mod slide_choice;
pub mod slider;
pub mod sliding_pods;
pub mod spacing;
pub mod style_list;
pub mod surface_snap;
pub mod swatch;
pub mod tag;
pub mod text_centre;
pub mod theme;
pub mod theme_schemes;
pub mod title_bar;
pub mod tool_icons;
pub mod tooltips;
pub mod tree_branches;
pub mod type_find;
pub mod undo_history;
pub mod value_field;
pub mod virtual_list;
pub use theme::section_label;
pub mod tokens;
pub mod window_chrome;
pub mod window_edges;
pub mod window_zoom;

/// Keep shapes, interaction and viewport output from a headless layout pass.
/// Without a renderer there is no GPU texture cache to update.
pub fn layout_output(mut output: egui::FullOutput) -> egui::FullOutput {
    output.textures_delta.clear();
    output
}
