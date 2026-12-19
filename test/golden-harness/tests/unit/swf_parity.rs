//! SWF parity comparison tests.
#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]
use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{
    FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol, emit_movie, metadata_xml,
};
use golden_harness::swf_parity::{SWF_PARITY_ALLOW_LIST, SwfParity, compare_swf};

fn tiny_swf(app: &str, date: &str, product_date: u64, abc: Vec<u8>) -> Vec<u8> {
    emit_movie(FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some(date.to_string()),
            product_date: Some(product_date),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some(app.to_string()),
        frames: vec![FlexFrame::app_frame(
            app,
            "frame1",
            abc,
            vec![FlexSymbol {
                id: 1,
                class_name: "assets.Logo".to_string(),
            }],
        )],
    })
    .expect("emit")
}

#[test]
fn allow_list_has_exactly_the_documented_entries() {
    let ids: Vec<&str> = SWF_PARITY_ALLOW_LIST.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec!["A1", "A2", "A3", "A4", "A5", "A6"]);
}

fn swf_with_symbols(symbols: Vec<FlexSymbol>) -> Vec<u8> {
    emit_movie(FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(42),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame::app_frame(
            "Main",
            "frame1",
            minimal_abc_bytes(),
            symbols,
        )],
    })
    .expect("emit")
}

fn sym(id: u16, class_name: &str) -> FlexSymbol {
    FlexSymbol {
        id,
        class_name: class_name.to_string(),
    }
}

#[test]
fn symbol_class_entry_order_is_allow_listed() {
    // A4: entries bind by (id, name); the reference emits its
    // `class2tag` HashMap in bucket order, so a permuted-but-equal
    // entry set masks clean and names A4.
    let blessed = swf_with_symbols(vec![sym(1, "assets.Logo"), sym(2, "assets.Icon")]);
    let ours = swf_with_symbols(vec![sym(2, "assets.Icon"), sym(1, "assets.Logo")]);
    match compare_swf(&ours, &blessed) {
        SwfParity::AllowListed { applied } => {
            assert!(applied.contains(&"A4"), "order masked as A4: {applied:?}");
        }
        other => panic!("expected AllowListed[A4], got {other:?}"),
    }
}

#[test]
fn symbol_class_missing_entry_is_divergent() {
    let blessed = swf_with_symbols(vec![sym(1, "assets.Logo"), sym(2, "assets.Icon")]);
    let ours = swf_with_symbols(vec![sym(1, "assets.Logo")]);
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, detail } => {
            assert_eq!(kind, "SymbolClass");
            assert!(detail.contains("entry sets differ"), "{detail}");
        }
        other => panic!("expected SymbolClass Divergent, got {other:?}"),
    }
}

#[test]
fn symbol_class_duplicate_entry_is_divergent() {
    // Same length, same ids — but one side duplicates an entry where
    // the other binds a distinct class: the multiset differs.
    let blessed = swf_with_symbols(vec![sym(1, "assets.Logo"), sym(2, "assets.Icon")]);
    let ours = swf_with_symbols(vec![sym(1, "assets.Logo"), sym(1, "assets.Logo")]);
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "SymbolClass"),
        other => panic!("expected SymbolClass Divergent, got {other:?}"),
    }
}

#[test]
fn symbol_class_rebound_id_is_divergent() {
    // Same ids, one name rebound to a different class: divergent.
    let blessed = swf_with_symbols(vec![sym(1, "assets.Logo"), sym(2, "assets.Icon")]);
    let ours = swf_with_symbols(vec![sym(1, "assets.Other"), sym(2, "assets.Icon")]);
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "SymbolClass"),
        other => panic!("expected SymbolClass Divergent, got {other:?}"),
    }
}

#[test]
fn identical_bytes_compare_identical() {
    // Comparator self-test (retained): same bytes must classify as
    // identical — this pins `compare_swf`, not any external output.
    let a = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    assert_eq!(compare_swf(&a, &a), SwfParity::ByteIdentical);
    // A recompiled identical spec also classifies identical
    // (deterministic emission with fixed stamps).
    let b = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    assert_eq!(compare_swf(&a, &b), SwfParity::ByteIdentical);
}

#[test]
fn volatile_stamps_and_abc_payloads_are_allow_listed() {
    let blessed = tiny_swf("Main", "Dec 10, 2026", 1_796_915_222_786, vec![1, 2, 3, 4]);
    let ours = tiny_swf("Main", "Jan 5, 2027", 9_999_999, minimal_abc_bytes());
    match compare_swf(&ours, &blessed) {
        SwfParity::AllowListed { applied } => {
            assert!(applied.contains(&"A1"), "date masked: {applied:?}");
            assert!(applied.contains(&"A2"), "stamps masked: {applied:?}");
            assert!(applied.contains(&"A3"), "abc masked: {applied:?}");
        }
        other => panic!("expected AllowListed, got {other:?}"),
    }
}

#[test]
fn metadata_template_change_is_divergent() {
    let blessed = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    let ours_spec_config = FlexMovieConfig {
        metadata_date: Some("Dec 10, 2026".to_string()),
        product_date: Some(42),
        metadata_xml: Some("<other/>".to_string()),
        ..FlexMovieConfig::default()
    };
    let ours = emit_movie(FlexMovieSpec {
        config: ours_spec_config,
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame::app_frame(
            "Main",
            "frame1",
            minimal_abc_bytes(),
            vec![],
        )],
    })
    .expect("emit");
    // Frame differs too (symbols), but Metadata must be the first
    // payload divergence… just assert it is not allow-listed.
    assert!(matches!(
        compare_swf(&ours, &blessed),
        SwfParity::Divergent { .. }
    ));
}

#[test]
fn background_color_change_is_divergent() {
    let blessed = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    let config = FlexMovieConfig {
        metadata_date: Some("Dec 10, 2026".to_string()),
        product_date: Some(42),
        background: (0, 0, 0),
        ..FlexMovieConfig::default()
    };
    let ours = emit_movie(FlexMovieSpec {
        config,
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame::app_frame(
            "Main",
            "frame1",
            minimal_abc_bytes(),
            vec![],
        )],
    })
    .expect("emit");
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "SetBackgroundColor"),
        other => panic!("expected Divergent, got {other:?}"),
    }
}

#[test]
fn extra_tag_is_a_tag_name_divergence() {
    let blessed = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    // Same movie but single frame vs… build a two-frame variant.
    let two = emit_movie(FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(42),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("Main".to_string()),
        frames: vec![
            FlexFrame::app_frame("Main", "frame1", minimal_abc_bytes(), vec![]),
            FlexFrame::app_frame("Main2", "frame2", minimal_abc_bytes(), vec![]),
        ],
    })
    .expect("emit");
    match compare_swf(&two, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "header"),
        other => panic!("expected header Divergent (frame count), got {other:?}"),
    }
}

#[test]
fn doabc_name_change_is_divergent() {
    let blessed = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    let config = FlexMovieConfig {
        metadata_date: Some("Dec 10, 2026".to_string()),
        product_date: Some(42),
        ..FlexMovieConfig::default()
    };
    let ours = emit_movie(FlexMovieSpec {
        config,
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame {
            label: Some("Main".to_string()),
            label_is_anchor: false,
            defines: vec![],
            exports: vec![],
            fonts: vec![],
            abc_name: "other".to_string(),
            abc_data: minimal_abc_bytes(),
            extra_abcs: Vec::new(),
            abc_lazy: true,
            symbols: vec![FlexSymbol {
                id: 1,
                class_name: "assets.Logo".to_string(),
            }],
            control_tags: vec![],
        }],
    })
    .expect("emit");
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "DoAbc2"),
        other => panic!("expected DoAbc2 Divergent, got {other:?}"),
    }
}

/// One solid-fill rectangle `DefineShape` (version 4) for define-run
/// permutation tests.
fn rect_shape(id: u16, w: i32, h: i32, color: swf::Color) -> swf::Tag<'static> {
    use swf::{FillStyle, Point, PointDelta, ShapeFlag, ShapeRecord, StyleChangeData};
    let rect = swf::Rectangle {
        x_min: swf::Twips::ZERO,
        x_max: swf::Twips::new(w),
        y_min: swf::Twips::ZERO,
        y_max: swf::Twips::new(h),
    };
    swf::Tag::DefineShape(Box::new(swf::Shape {
        version: 4,
        id,
        shape_bounds: rect,
        edge_bounds: rect,
        flags: ShapeFlag::empty(),
        styles: swf::ShapeStyles {
            fill_styles: vec![FillStyle::Color(color)],
            line_styles: vec![],
        },
        shape: vec![
            ShapeRecord::StyleChange(Box::new(StyleChangeData {
                move_to: Some(Point::new(swf::Twips::ZERO, swf::Twips::ZERO)),
                fill_style_0: Some(1),
                fill_style_1: None,
                line_style: None,
                new_styles: None,
            })),
            ShapeRecord::StraightEdge {
                delta: PointDelta::new(swf::Twips::new(w), swf::Twips::ZERO),
            },
            ShapeRecord::StraightEdge {
                delta: PointDelta::new(swf::Twips::ZERO, swf::Twips::new(h)),
            },
            ShapeRecord::StraightEdge {
                delta: PointDelta::new(swf::Twips::new(-w), swf::Twips::ZERO),
            },
            ShapeRecord::StraightEdge {
                delta: PointDelta::new(swf::Twips::ZERO, swf::Twips::new(-h)),
            },
        ],
    }))
}

fn swf_with_defines(defines: Vec<swf::Tag<'static>>) -> Vec<u8> {
    let mut frame = FlexFrame::app_frame("Main", "frame1", minimal_abc_bytes(), vec![]);
    frame.defines = defines;
    emit_movie(FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(42),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("Main".to_string()),
        frames: vec![frame],
    })
    .expect("emit")
}

#[test]
fn equal_name_sequence_define_permutation_is_allow_listed() {
    // A5 hidden inside an equal tag-name sequence: both streams read
    // [DefineShape, DefineShape], but the two shapes trade places
    // (and ids) — the SWF-embed skin pattern (FLEX-278). Value-equal
    // multisets mask; the tag names alone never showed the swap.
    let red = swf::Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let blue = swf::Color {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    let ours = swf_with_defines(vec![
        rect_shape(1, 100, 100, red),
        rect_shape(2, 200, 50, blue),
    ]);
    let blessed = swf_with_defines(vec![
        rect_shape(1, 200, 50, blue),
        rect_shape(2, 100, 100, red),
    ]);
    match compare_swf(&ours, &blessed) {
        SwfParity::AllowListed { applied } => {
            assert!(
                applied.contains(&"A5"),
                "permutation masked as A5: {applied:?}"
            );
        }
        other => panic!("expected AllowListed[A5], got {other:?}"),
    }
}

#[test]
fn equal_name_sequence_changed_shape_still_divergent() {
    // Same permutation shape as above, but one shape's bounds differ:
    // the content multisets disagree, so no mask applies.
    let red = swf::Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let blue = swf::Color {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    let ours = swf_with_defines(vec![
        rect_shape(1, 100, 100, red),
        rect_shape(2, 200, 50, blue),
    ]);
    let blessed = swf_with_defines(vec![
        rect_shape(1, 200, 60, blue),
        rect_shape(2, 100, 100, red),
    ]);
    match compare_swf(&ours, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "DefineShape"),
        other => panic!("expected DefineShape Divergent, got {other:?}"),
    }
}

#[test]
fn metadata_helper_masks_only_the_date() {
    let a = metadata_xml("Dec 10, 2026");
    let b = metadata_xml("Jan 5, 2027");
    assert_ne!(a, b);
    // Same movie apart from the volatile date: the pair must mask
    // clean (A1) instead of diverging.
    let one = tiny_swf("Main", "Dec 10, 2026", 42, minimal_abc_bytes());
    let two = tiny_swf("Main", "Jan 5, 2027", 42, minimal_abc_bytes());
    match compare_swf(&one, &two) {
        SwfParity::AllowListed { applied } => assert!(applied.contains(&"A1"), "{applied:?}"),
        other => panic!("expected AllowListed, got {other:?}"),
    }
}
