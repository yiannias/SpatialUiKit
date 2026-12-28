use super::*;
#[test]
fn named_scale_values_are_denominators_and_labels_round_trip() {
    assert!(METRIC_SCALES.contains(&("1:50", 50.0)));
    assert!(METRIC_SCALES.contains(&("1:100", 100.0)));
    assert!(IMPERIAL_SCALES.contains(&("1/8\" = 1'-0\"", 96.0)));
    assert_eq!(scale_label(PrintScale::Ratio(50.0)), "1:50");
    assert_eq!(scale_label(PrintScale::Ratio(96.0)), "1/8\" = 1'-0\"");
}

#[test]
fn all_scale_labels_round_trip() {
    // Test that every (label, n) in METRIC_SCALES and IMPERIAL_SCALES
    // has a finite positive denominator and round-trips correctly
    for &(label, n) in METRIC_SCALES.iter() {
        assert!(
            n.is_finite() && n > 0.0,
            "Metric scale {} has invalid denominator: {}",
            label,
            n
        );
        assert_eq!(
            scale_label(PrintScale::Ratio(n)),
            label,
            "Metric scale {} round-trip failed",
            label
        );
    }

    for &(label, n) in IMPERIAL_SCALES.iter() {
        assert!(
            n.is_finite() && n > 0.0,
            "Imperial scale {} has invalid denominator: {}",
            label,
            n
        );
        assert_eq!(
            scale_label(PrintScale::Ratio(n)),
            label,
            "Imperial scale {} round-trip failed",
            label
        );
    }
}

#[test]
fn typed_custom_scale_is_applied_and_remembered_most_recent_first() {
    let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], false, None);
    assert!(commit_custom_scale(&mut dialog, Some(40.0)));
    assert_eq!(dialog.scale, PrintScale::Ratio(40.0));
    assert_eq!(dialog.recent_custom_scales, [40.0]);
    assert!(commit_custom_scale(&mut dialog, Some(48.0)));
    assert_eq!(dialog.scale, PrintScale::Ratio(48.0));
    assert_eq!(dialog.recent_custom_scales, [48.0, 40.0]);
    assert!(!commit_custom_scale(&mut dialog, None));
    assert_eq!(dialog.scale, PrintScale::Ratio(48.0));
    assert_eq!(dialog.recent_custom_scales, [48.0, 40.0]);
}

#[test]
fn recent_custom_scales_keep_only_the_five_newest_without_duplicates() {
    let mut recent = Vec::new();
    for denominator in [10.0, 20.0, 30.0, 40.0, 50.0] {
        remember_custom_scale(&mut recent, denominator);
    }
    assert_eq!(recent, [50.0, 40.0, 30.0, 20.0, 10.0]);
    remember_custom_scale(&mut recent, 30.0);
    assert_eq!(recent, [30.0, 50.0, 40.0, 20.0, 10.0]);
    remember_custom_scale(&mut recent, 60.0);
    assert_eq!(recent, [60.0, 30.0, 50.0, 40.0, 20.0]);
    assert_eq!(MAX_RECENT_CUSTOM_SCALES, 5);
}

#[test]
fn recent_custom_scales_are_labelled_custom_not_as_a_named_scale() {
    assert_eq!(custom_scale_label(40.0), "Custom: 1:40");
    assert_eq!(custom_scale_label(12.5), "Custom: 1:12.5");
    let huge = u64::MAX as f64 * 10.0;
    assert_eq!(custom_scale_label(huge), format!("Custom: 1:{huge}"));
}

#[test]
fn scale_list_offers_recent_customs_and_a_type_in_custom_row() {
    let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], false, None);
    dialog.recent_custom_scales = vec![40.0, 12.5];
    let choices = scale_choices(&dialog, false);
    let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels.first(), Some(&"Fit"));
    assert!(labels.contains(&"Custom: Recent"));
    assert!(labels.contains(&"Custom: 1:40"));
    assert!(labels.contains(&"Custom: 1:12.5"));
    assert_eq!(labels.last(), Some(&"Custom…"));
    assert_eq!(choices.last().unwrap().value, None);
    assert_eq!(
        choices
            .iter()
            .find(|choice| choice.label == "Custom: 1:40")
            .unwrap()
            .value,
        Some(PrintScale::Ratio(40.0))
    );
}

fn standard() -> Vec<PaperSize> {
    PaperSize::standard_sizes()
}
#[test]
fn paper_size_choices_show_dimensions_in_the_selected_orientation() {
    let size = PrintSizeChoice {
        name: "ANSI D".into(),
        width_mm: 863.6,
        height_mm: 558.8,
        standard: true,
    };
    assert_eq!(paper_size_label(&size, true), "ANSI D \u{b7} 34 × 22 in");
    assert_eq!(paper_size_label(&size, false), "ANSI D \u{b7} 22 × 34 in");
}

#[test]
fn paper_size_labels_keep_fractional_inches_for_every_standard_size() {
    // Every entry in the drop-down, in both orientations. ANSI A is the
    // one fractional-inch size, but pinning them all catches a name or a
    // dimension drifting as well as the rounding bug.
    let expected = [
        ("ANSI A (Letter)", "11 × 8.5 in", "8.5 × 11 in"),
        ("ANSI B", "17 × 11 in", "11 × 17 in"),
        ("ANSI C", "22 × 17 in", "17 × 22 in"),
        ("ANSI D", "34 × 22 in", "22 × 34 in"),
        ("ANSI E", "44 × 34 in", "34 × 44 in"),
        ("ARCH A", "12 × 9 in", "9 × 12 in"),
        ("ARCH B", "18 × 12 in", "12 × 18 in"),
        ("ARCH C", "24 × 18 in", "18 × 24 in"),
        ("ARCH D", "36 × 24 in", "24 × 36 in"),
        ("ARCH E", "48 × 36 in", "36 × 48 in"),
        ("ISO A4", "297 × 210 mm", "210 × 297 mm"),
        ("ISO A3", "420 × 297 mm", "297 × 420 mm"),
        ("ISO A2", "594 × 420 mm", "420 × 594 mm"),
        ("ISO A1", "841 × 594 mm", "594 × 841 mm"),
        ("ISO A0", "1189 × 841 mm", "841 × 1189 mm"),
        ("ISO B4", "353 × 250 mm", "250 × 353 mm"),
        ("ISO B3", "500 × 353 mm", "353 × 500 mm"),
        ("ISO B2", "707 × 500 mm", "500 × 707 mm"),
        ("ISO B1", "1000 × 707 mm", "707 × 1000 mm"),
        ("ISO B0", "1414 × 1000 mm", "1000 × 1414 mm"),
    ];
    let standard = PaperSize::standard_sizes();
    assert_eq!(standard.len(), expected.len());
    for (paper, (name, landscape, portrait)) in standard.iter().zip(expected) {
        assert_eq!(paper.name.as_deref(), Some(name));
        let size = PrintSizeChoice::from_paper(paper);
        assert_eq!(
            paper_size_label(&size, true),
            format!("{name} \u{b7} {landscape}"),
            "landscape label for {name}"
        );
        assert_eq!(
            paper_size_label(&size, false),
            format!("{name} \u{b7} {portrait}"),
            "portrait label for {name}"
        );
    }
}

#[test]
fn seeding_uses_the_sticky_landscape_and_the_given_size() {
    let paper = PaperSize {
        width_mm: 420.0,
        height_mm: 297.0,
        name: Some("ISO A3".to_string()),
    };
    let dialog = PrintDialog::seed(&standard(), &[], &[], true, Some(&paper));
    assert!(dialog.landscape);
    assert_eq!(dialog.sizes[dialog.chosen].name, "ISO A3");
    assert_eq!(dialog.output, PrintOutput::Pdf);
}

#[test]
fn orientation_is_landscape_by_dimension_after_the_flip() {
    let mut dialog = PrintDialog::seed(&standard(), &[], &[], false, None);
    // A4 starts landscape by name; make it portrait and confirm the
    // dimensions follow the orientation choice.
    let a4 = dialog
        .sizes
        .iter()
        .position(|size| size.name == "ISO A4")
        .unwrap();
    dialog.chosen = a4;
    dialog.landscape = false;
    let paper = dialog.paper().unwrap();
    assert!(paper.height_mm >= paper.width_mm);
    dialog.landscape = true;
    let paper = dialog.paper().unwrap();
    assert!(paper.width_mm >= paper.height_mm);
}

#[test]
fn disabling_the_chosen_size_falls_back_to_the_first_enabled_with_a_note() {
    let mut dialog = PrintDialog::seed(&standard(), &[], &[], false, None);
    let a4 = dialog
        .sizes
        .iter()
        .position(|size| size.name == "ISO A4")
        .unwrap();
    dialog.chosen = a4;
    dialog.enabled_standard.retain(|name| name != "ISO A4");
    let index = dialog.resolved().unwrap();
    assert_eq!(dialog.sizes[index].name, "ANSI A (Letter)");
    assert!(dialog.notice.is_some());
}

#[test]
fn custom_sizes_appear_after_the_standard_ones() {
    let custom = vec![("Workshop".to_string(), 500.0, 300.0)];
    let dialog = PrintDialog::seed(&standard(), &custom, &[], false, None);
    let last = dialog.sizes.last().unwrap();
    assert_eq!(last.name, "Workshop");
    assert!(!last.standard);
}

#[test]
fn default_names_all_exist_in_the_standard_list() {
    let names: Vec<String> = standard().into_iter().filter_map(|p| p.name).collect();
    for name in default_enabled_names() {
        assert!(names.contains(&name), "{name} is not a standard size");
    }
}

#[test]
fn size_groups_follow_the_family_names() {
    assert_eq!(size_group("ANSI A (Letter)"), "ANSI");
    assert_eq!(size_group("ARCH D"), "ARCH");
    assert_eq!(size_group("ISO A3"), "ISO A");
    assert_eq!(size_group("ISO B4"), "ISO B");
}

#[test]
fn custom_size_visibility_defaults_on_and_restores_saved_unchecked_state() {
    let standard = PaperSize::standard_sizes();
    let custom = vec![("Workshop".to_string(), 500.0, 300.0)];
    let legacy = PrintDialog::seed_with_custom_visibility(
        &standard,
        &custom,
        &default_enabled_names(),
        None,
        false,
        None,
    );
    assert_eq!(legacy.enabled_custom, ["Workshop"]);

    let saved = PrintDialog::seed_with_custom_visibility(
        &standard,
        &custom,
        &default_enabled_names(),
        Some(&[]),
        false,
        None,
    );
    assert!(saved.enabled_custom.is_empty());
    assert!(saved
        .enabled_indices()
        .iter()
        .all(|&index| saved.sizes[index].standard));
}
fn dialog() -> PrintDialog {
    PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], false, None)
}

/// TASK-186: Same as last print copies paper, orientation, scale and
/// offsets, and nothing else.
#[test]
fn applying_the_last_print_copies_setup() {
    let mut first = dialog();
    first.chosen = first.sizes.len() - 1;
    first.landscape = true;
    first.scale = PrintScale::Ratio(50.0);
    first.centered = false;
    first.offset_x_mm = 12.0;
    let record = first.last_print_record().unwrap();

    let mut second = dialog();
    assert!(second.apply_last_print(&record));
    assert_eq!(second.chosen, first.chosen);
    assert!(second.landscape);
    assert_eq!(second.scale, PrintScale::Ratio(50.0));
    assert_eq!(second.offset_x_mm, 12.0);
    assert!(record.summary().contains("Landscape"));
}

/// TASK-186: Ctrl+Z restores the setup Same as last print replaced.
#[test]
fn undo_restores_what_same_as_last_print_replaced() {
    let mut first = dialog();
    first.chosen = first.sizes.len() - 1;
    first.landscape = true;
    let record = first.last_print_record().unwrap();

    let mut second = dialog();
    second.scale = PrintScale::Ratio(100.0);
    let before = second.last_print_record().unwrap();
    assert!(second.apply_last_print_undoably(&record));
    assert!(second.landscape);
    assert!(second.undo_last_print_apply());
    assert_eq!(second.last_print_record().unwrap(), before);
    assert!(!second.undo_last_print_apply(), "nothing left to undo");
}

#[test]
fn a_missing_paper_size_changes_nothing() {
    let mut d = dialog();
    let before = d.chosen;
    let record = LastPrint {
        size_name: "No Such Size".into(),
        landscape: true,
        scale: PrintScale::Fit,
        color_mode: PrintColorMode::Grayscale,
        paper_color: true,
        line_weights: true,
        lineweight_mode: PrintLineweightMode::Scaled,
        lineweight_override_mm: 0.18,
        centered: true,
        offset_x_mm: 0.0,
        offset_y_mm: 0.0,
    };
    assert!(!d.apply_last_print(&record));
    assert_eq!(d.chosen, before);
    assert!(!d.landscape);
}

#[test]
fn the_last_print_record_keeps_the_output_choices() {
    let mut source = dialog();
    source.color_mode = PrintColorMode::Black;
    source.line_weights = false;
    let record = source.last_print_record().unwrap();
    let mut restored = dialog();
    restored.color_mode = PrintColorMode::AsDrawn;
    restored.line_weights = true;
    assert!(restored.apply_last_print(&record));
    assert_eq!(restored.color_mode, PrintColorMode::Black);
    assert!(!restored.line_weights);
}

#[test]
fn output_defaults_use_american_terms_and_the_existing_hairline_floor() {
    let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], false, None);
    assert!(dialog.paper_color);
    assert!(dialog.line_weights);
    assert_eq!(dialog.lineweight_mode, PrintLineweightMode::Scaled);
    assert!((dialog.lineweight_override_mm - 0.18).abs() < 1e-9);

    assert_eq!(HAIRLINE_MM, 0.05);

    dialog.color_mode = PrintColorMode::AsDrawn;
    assert_eq!(dialog.effective_color_mode(), PrintColorMode::AsDrawn);
    dialog.paper_color = false;
    assert_eq!(dialog.effective_color_mode(), PrintColorMode::Black);
}

#[test]
fn the_last_print_record_keeps_the_color_switch_and_lineweight_mode() {
    let mut source = dialog();
    source.paper_color = false;
    source.lineweight_mode = PrintLineweightMode::Hairline;
    source.lineweight_override_mm = 0.42;
    let record = source.last_print_record().unwrap();
    assert!(!record.paper_color);
    assert_eq!(record.lineweight_mode, PrintLineweightMode::Hairline);
    assert!((record.lineweight_override_mm - 0.42).abs() < 1e-9);

    let mut restored = dialog();
    restored.paper_color = true;
    restored.lineweight_mode = PrintLineweightMode::Override;
    restored.lineweight_override_mm = 0.18;
    assert!(restored.apply_last_print(&record));
    assert!(!restored.paper_color);
    assert_eq!(restored.lineweight_mode, PrintLineweightMode::Hairline);
    assert!((restored.lineweight_override_mm - 0.42).abs() < 1e-9);
}
fn full_record() -> LastPrint {
    LastPrint {
        size_name: "ARCH D".into(),
        landscape: true,
        scale: PrintScale::Ratio(20.0),
        color_mode: PrintColorMode::Black,
        paper_color: false,
        line_weights: false,
        lineweight_mode: PrintLineweightMode::Override,
        lineweight_override_mm: 0.35,
        centered: false,
        offset_x_mm: 12.5,
        offset_y_mm: -4.0,
    }
}

#[test]
fn last_print_saves_under_fixed_field_names_and_values() {
    let saved = serde_json::to_value(full_record()).unwrap();
    assert_eq!(
        saved,
        serde_json::json!({
            "size_name": "ARCH D",
            "landscape": true,
            "scale": { "Ratio": 20.0 },
            "color_mode": "Black",
            "paper_color": false,
            "line_weights": false,
            "lineweight_mode": "Override",
            "lineweight_override_mm": 0.35,
            "centered": false,
            "offset_x_mm": 12.5,
            "offset_y_mm": -4.0
        })
    );
}

#[test]
fn last_print_fit_scale_saves_as_a_bare_word() {
    let mut record = full_record();
    record.scale = PrintScale::Fit;
    let saved = serde_json::to_value(&record).unwrap();
    assert_eq!(saved["scale"], serde_json::json!("Fit"));
}

#[test]
fn last_print_full_round_trip_keeps_every_field() {
    let record = full_record();
    let text = serde_json::to_string(&record).unwrap();
    let back: LastPrint = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);

    let mut fit = full_record();
    fit.scale = PrintScale::Fit;
    fit.lineweight_mode = PrintLineweightMode::Hairline;
    fit.color_mode = PrintColorMode::AsDrawn;
    let text = serde_json::to_string(&fit).unwrap();
    let back: LastPrint = serde_json::from_str(&text).unwrap();
    assert_eq!(back, fit);
}

#[test]
fn last_print_older_shape_loads_with_defaults_for_new_fields() {
    // The shape before color_mode, paper_color, line_weights,
    // lineweight_mode and lineweight_override_mm existed.
    let older = serde_json::json!({
        "size_name": "ARCH D",
        "landscape": false,
        "scale": "Fit",
        "centered": true,
        "offset_x_mm": 0.0,
        "offset_y_mm": 0.0
    });
    let loaded: LastPrint = serde_json::from_value(older).unwrap();
    assert_eq!(
        loaded,
        LastPrint {
            size_name: "ARCH D".into(),
            landscape: false,
            scale: PrintScale::Fit,
            color_mode: PrintColorMode::Grayscale,
            paper_color: true,
            line_weights: true,
            lineweight_mode: PrintLineweightMode::Scaled,
            lineweight_override_mm: 0.18,
            centered: true,
            offset_x_mm: 0.0,
            offset_y_mm: 0.0,
        }
    );
}

#[test]
fn last_print_shape_with_only_some_new_fields_loads() {
    let partly = serde_json::json!({
        "size_name": "A3",
        "landscape": true,
        "scale": { "Ratio": 50.0 },
        "color_mode": "AsDrawn",
        "paper_color": true,
        "line_weights": true,
        "lineweight_mode": "Hairline",
        "centered": false,
        "offset_x_mm": 3.0,
        "offset_y_mm": 7.5
    });
    let loaded: LastPrint = serde_json::from_value(partly).unwrap();
    assert_eq!(loaded.color_mode, PrintColorMode::AsDrawn);
    assert_eq!(loaded.lineweight_mode, PrintLineweightMode::Hairline);
    assert_eq!(loaded.lineweight_override_mm, 0.18);
    assert_eq!(loaded.scale, PrintScale::Ratio(50.0));
}

#[test]
fn custom_paper_validation_and_visibility_survive_a_rename() {
    let mut d = dialog();
    d.custom_name = " ansi b ".into();
    d.save_custom_size(Some(200.0), Some(100.0));
    assert_eq!(d.notice.as_deref(), Some("'ansi b' already exists."));
    d.custom_name = "  Wide  ".into();
    d.save_custom_size(Some(f64::INFINITY), Some(100.0));
    assert_eq!(
        d.notice.as_deref(),
        Some("A custom size needs a positive width and height.")
    );
    let index = d.sizes.len();
    d.save_custom_size(Some(200.0), Some(100.0));
    assert!(d.notice.is_none());
    assert_eq!(d.enabled_custom, ["Wide"]);
    d.enabled_custom.clear();
    d.editing_custom_index = Some(index);
    d.custom_name = "Small".into();
    d.save_custom_size(Some(150.0), Some(100.0));
    assert_eq!(d.sizes[index].name, "Small");
    assert!(!d.enabled_indices().contains(&index));
    assert!(d.editing_custom_index.is_none());
}

#[test]
fn invalid_and_near_duplicate_scales_do_not_fill_the_recent_list() {
    assert_eq!(
        normalize_recent_custom_scales(vec![f64::NAN, 0.0, -1.0, 40.0, 40.0 + 1e-10, 20.0]),
        [40.0, 20.0]
    );
}
