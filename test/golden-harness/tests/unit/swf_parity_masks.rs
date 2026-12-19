//! SWF parity mask tests (A5 define-run reorder, A6 embed-hash).
#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]
use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol, emit_movie};
use golden_harness::swf_parity::{SwfParity, compare_swf};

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
fn symbol_class_embed_hash_segments_are_allow_listed() {
    // A6: AtEmbed carrier hashes embed the bless-machine resolved
    // path; whole digit segments mask, ids/stems stay exact.
    let blessed = swf_with_symbols(vec![sym(
        1,
        "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_BusyCursor_827079503",
    )]);
    let ours = swf_with_symbols(vec![sym(
        1,
        "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_BusyCursor_2413959879",
    )]);
    match compare_swf(&ours, &blessed) {
        SwfParity::AllowListed { applied } => {
            assert!(
                applied.contains(&"A6"),
                "hash segments masked as A6: {applied:?}"
            );
        }
        other => panic!("expected AllowListed[A6], got {other:?}"),
    }
    // A different non-digit stem is a real difference: still divergent.
    let other_stem = swf_with_symbols(vec![sym(
        1,
        "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_OtherCursor_2413959879",
    )]);
    match compare_swf(&other_stem, &blessed) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "SymbolClass"),
        other => panic!("expected SymbolClass Divergent, got {other:?}"),
    }
    // Non-carrier names never mask digit segments.
    let blessed_plain = swf_with_symbols(vec![sym(1, "assets_1234567_Logo")]);
    let ours_plain = swf_with_symbols(vec![sym(1, "assets_7654321_Logo")]);
    match compare_swf(&ours_plain, &blessed_plain) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "SymbolClass"),
        other => panic!("expected SymbolClass Divergent, got {other:?}"),
    }
}

fn solid_shape(id: u16, r: u8) -> swf::Tag<'static> {
    let rect = swf::Rectangle {
        x_min: swf::Twips::ZERO,
        x_max: swf::Twips::new(20),
        y_min: swf::Twips::ZERO,
        y_max: swf::Twips::new(20),
    };
    swf::Tag::DefineShape(Box::new(swf::Shape {
        version: 4,
        id,
        shape_bounds: rect,
        edge_bounds: rect,
        flags: swf::ShapeFlag::empty(),
        styles: swf::ShapeStyles {
            fill_styles: vec![swf::FillStyle::Color(swf::Color {
                r,
                g: 0,
                b: 0,
                a: 255,
            })],
            line_styles: vec![],
        },
        shape: vec![swf::ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(20), swf::Twips::ZERO),
        }],
    }))
}

fn placing_sprite(id: u16, target: u16) -> swf::Tag<'static> {
    swf::Tag::DefineSprite(swf::Sprite {
        id,
        num_frames: 1,
        tags: vec![swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 2,
            action: swf::PlaceObjectAction::Place(target),
            depth: 1,
            matrix: Some(swf::Matrix::default()),
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        }))],
    })
}

fn swf_with_defines(defines: Vec<swf::Tag<'static>>, symbols: Vec<FlexSymbol>) -> Vec<u8> {
    emit_movie(FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(42),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame {
            label: Some("Main".to_string()),
            label_is_anchor: false,
            defines,
            exports: vec![],
            fonts: vec![],
            abc_name: "frame1".to_string(),
            abc_data: minimal_abc_bytes(),
            extra_abcs: Vec::new(),
            abc_lazy: true,
            symbols,
            control_tags: vec![],
        }],
    })
    .expect("emit")
}

#[test]
fn define_run_reorder_is_allow_listed() {
    // A5: same definitions, permuted inside one Define* run with
    // renumbered ids — payload multisets equal, order masked.
    let ours = swf_with_defines(
        vec![solid_shape(1, 255), placing_sprite(2, 1)],
        vec![sym(1, "assets.Shape"), sym(2, "assets.Sprite")],
    );
    let blessed = swf_with_defines(
        vec![placing_sprite(1, 2), solid_shape(2, 255)],
        vec![sym(2, "assets.Shape"), sym(1, "assets.Sprite")],
    );
    match compare_swf(&ours, &blessed) {
        SwfParity::AllowListed { applied } => {
            assert!(applied.contains(&"A5"), "reorder masked as A5: {applied:?}");
        }
        other => panic!("expected AllowListed[A5], got {other:?}"),
    }
    // Changed payload (different fill color): still divergent.
    let recolored = swf_with_defines(
        vec![placing_sprite(1, 2), solid_shape(2, 128)],
        vec![sym(2, "assets.Shape"), sym(1, "assets.Sprite")],
    );
    match compare_swf(&ours, &recolored) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "tag-names"),
        other => panic!("expected tag-names Divergent, got {other:?}"),
    }
    // Missing definition: still divergent.
    let missing = swf_with_defines(vec![solid_shape(1, 255)], vec![sym(1, "assets.Shape")]);
    match compare_swf(&ours, &missing) {
        SwfParity::Divergent { kind, .. } => assert_eq!(kind, "tag-names"),
        other => panic!("expected tag-names Divergent, got {other:?}"),
    }
}
