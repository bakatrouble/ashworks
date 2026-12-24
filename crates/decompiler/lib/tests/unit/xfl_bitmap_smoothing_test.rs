//! Bitmap-fill smoothing (`DOMBitmapItem allowSmoothing`,
//! FFDec `XFLConverter.java:2505-2555`) and clipping
//! (`BitmapFill bitmapIsClipped`, `:598-603`): the library
//! item carries the first fill's smoothed mode for every
//! fill container (top-level, sprite, morph, line style),
//! and the compiler restores the SWF fill type from it.

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags, tag_bytes};
use ash_driver::adapters::xfl::{lower_document, open_package};
use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use ffdec_swf::tags::define_morph_shape_tag::DefineMorphShapeTag;
use ffdec_swf::tags::define_shape_tag::DefineShapeTag;
use ffdec_swf::tags::define_shape4_tag::DefineShape4Tag;
use ffdec_swf::tags::define_sprite_tag::DefineSpriteTag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::fill_style::FillStyle;
use ffdec_swf::types::fill_style_array::FillStyleArray;
use ffdec_swf::types::line_style_array::LineStyleArray;
use ffdec_swf::types::line_style2::LineStyle2;
use ffdec_swf::types::matrix::Matrix;
use ffdec_swf::types::morph_fill_style::MorphFillStyle;
use ffdec_swf::types::morph_fill_style_array::MorphFillStyleArray;
use ffdec_swf::types::rect::Rect;
use ffdec_swf::types::shape::Shape;
use ffdec_swf::types::shape_with_style::ShapeWithStyle;
use ffdec_swf::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
use ffdec_swf::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_swf::types::shaperecords::style_change_record::StyleChangeRecord;
use ffdec_xfl::xfl::converter::XflExport;
use ffdec_xfl::xfl::converter::media::bitmap_allow_smoothing;
use ffdec_xfl::xfl::export::convert_swf;
use ffdec_xfl::xfl::{FlaVersion, XflExportSettings, export_package_with};

fn payload(tag: &ResolvedTag) -> Vec<u8> {
    tag.get_data_bytes(10).expect("tag serializes")
}

fn zlib_bytes(data: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(data).expect("write");
    enc.finish().expect("finish")
}

/// One-pixel ARGB `DefineBitsLossless2` (tag 36).
fn bitmap_tag(id: i32, pixel: [u8; 4]) -> Vec<u8> {
    let mut tag = DefineBitsLossless2Tag::new();
    tag.character_id = id;
    tag.bitmap_format = DefineBitsLossless2Tag::FORMAT_32BIT_ARGB;
    tag.bitmap_width = 1;
    tag.bitmap_height = 1;
    tag.zlib_bitmap_data = ByteArrayRange::new(zlib_bytes(&pixel).into());
    let bytes = payload(&ResolvedTag::DefineBitsLossless2(tag));
    tag_bytes(36, &bytes)
}

fn bitmap_fill(fill_type: i32, bitmap_id: i32) -> FillStyle {
    FillStyle {
        fill_style_type: fill_type,
        bitmap_id,
        bitmap_matrix: Some(Matrix {
            has_scale: true,
            scale_x: 1.0,
            scale_y: 1.0,
            ..Matrix::default()
        }),
        ..FillStyle::default()
    }
}

fn square_records() -> Vec<ShapeRecord> {
    vec![
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_move_to: true,
            move_bits: 8,
            move_delta_x: 0,
            move_delta_y: 0,
            state_fill_style0: true,
            fill_style0: 1,
            ..StyleChangeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 6,
            general_line_flag: true,
            delta_x: 200,
            delta_y: 0,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 6,
            general_line_flag: true,
            delta_x: -200,
            delta_y: 200,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 6,
            general_line_flag: true,
            delta_x: 0,
            delta_y: -200,
            ..StraightEdgeRecord::default()
        }),
        ShapeRecord::End(EndShapeRecord::default()),
    ]
}

fn shape_tag(id: i32, fill: FillStyle) -> DefineShapeTag {
    let mut tag = DefineShapeTag::new();
    tag.shape_id = id;
    tag.shape_bounds = Rect::new(0, 200, 0, 200);
    tag.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![fill],
        },
        line_styles: LineStyleArray::V1(Vec::new()),
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: square_records(),
    };
    tag
}

fn shape_tag_bytes(id: i32, fill: FillStyle) -> Vec<u8> {
    let bytes = payload(&ResolvedTag::DefineShape(shape_tag(id, fill)));
    tag_bytes(2, &bytes)
}

fn place_object2(character_id: u16, depth: u16) -> Vec<u8> {
    let mut bytes = vec![0x02];
    bytes.extend_from_slice(&depth.to_le_bytes());
    bytes.extend_from_slice(&character_id.to_le_bytes());
    tag_bytes(26, &bytes)
}

/// MX2004 conversion (zero FileAttributes), mirroring
/// `xfl_export_test::convert`.
fn convert_mx2004(swf: &Swf) -> XflExport {
    convert_swf(
        swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("Mx2004 conversion succeeds")
}

fn exported_bitmap_fill(export: &XflExport) -> ash_xfl::FillKind {
    let timelines: Vec<&ash_xfl::Timeline> = export
        .document
        .timelines
        .iter()
        .chain(
            export
                .symbols
                .iter()
                .filter_map(|(_, symbol)| symbol.timeline.as_ref()),
        )
        .collect();
    for timeline in timelines {
        for layer in &timeline.layers {
            for frame in &layer.frames {
                for element in &frame.elements {
                    if let Some(shape) = &element.shape {
                        for entry in &shape.fills {
                            if matches!(entry.fill, ash_xfl::FillKind::Bitmap { .. }) {
                                return entry.fill.clone();
                            }
                        }
                    }
                }
            }
        }
    }
    panic!("exported shape carries a bitmap fill");
}

#[test]
fn top_level_bitmap_fill_types_export_allow_smoothing_and_clipping() {
    // (fill type, smoothed, clipped)
    let cases = [
        (FillStyle::REPEATING_BITMAP, true, false),
        (FillStyle::CLIPPED_BITMAP, true, true),
        (FillStyle::NON_SMOOTHED_REPEATING_BITMAP, false, false),
        (FillStyle::NON_SMOOTHED_CLIPPED_BITMAP, false, true),
    ];
    for (fill_type, smoothed, clipped) in cases {
        let swf = swf_with_tags(&[
            tag_bytes(69, &[0, 0, 0, 0]),
            bitmap_tag(5, [255, 255, 0, 0]),
            shape_tag_bytes(10, bitmap_fill(fill_type, 5)),
        ]);
        assert_eq!(
            bitmap_allow_smoothing(&swf, 5),
            smoothed,
            "fill type {fill_type:#x}"
        );
        let export = convert_mx2004(&swf);
        let item = export
            .document
            .media
            .iter()
            .find(|m| m.kind == ash_xfl::MediaKind::Bitmap)
            .expect("bitmap media item");
        assert_eq!(
            item.raw_attrs.get("allowSmoothing").map(String::as_str),
            smoothed.then_some("true"),
            "fill type {fill_type:#x}"
        );
        match exported_bitmap_fill(&export) {
            ash_xfl::FillKind::Bitmap {
                bitmap_is_clipped, ..
            } => assert_eq!(bitmap_is_clipped, clipped, "fill type {fill_type:#x}"),
            other => panic!("expected bitmap fill, got {other:?}"),
        }
    }
}

#[test]
fn sprite_nested_bitmap_fill_sets_allow_smoothing() {
    let mut sprite = DefineSpriteTag::new();
    sprite.sprite_id = 20;
    sprite.frame_count = 1;
    sprite.sub_tags = vec![ResolvedTag::DefineShape(shape_tag(
        10,
        bitmap_fill(FillStyle::CLIPPED_BITMAP, 5),
    ))];
    sprite.has_end_tag = true;
    let sprite_bytes = payload(&ResolvedTag::DefineSprite(sprite));
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        bitmap_tag(5, [255, 0, 255, 0]),
        tag_bytes(39, &sprite_bytes),
    ]);
    assert!(bitmap_allow_smoothing(&swf, 5));
}

#[test]
fn morph_bitmap_fill_sets_allow_smoothing() {
    let mut morph = DefineMorphShapeTag::new();
    morph.character_id = 30;
    morph.morph_fill_styles = MorphFillStyleArray {
        fill_styles: vec![MorphFillStyle {
            fill_style_type: MorphFillStyle::CLIPPED_BITMAP,
            bitmap_id: 5,
            ..MorphFillStyle::default()
        }],
    };
    morph.start_edges = Shape {
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: square_records(),
    };
    morph.end_edges = morph.start_edges.clone();
    let morph_bytes = payload(&ResolvedTag::DefineMorphShape(morph));
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        bitmap_tag(5, [255, 0, 0, 255]),
        tag_bytes(46, &morph_bytes),
    ]);
    assert!(bitmap_allow_smoothing(&swf, 5));
}

#[test]
fn line_style_bitmap_fill_sets_allow_smoothing() {
    let mut shape = DefineShape4Tag::new();
    shape.shape_id = 12;
    shape.shape_bounds = Rect::new(0, 200, 0, 200);
    shape.edge_bounds = shape.shape_bounds;
    shape.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray::default(),
        line_styles: LineStyleArray::V2(vec![LineStyle2 {
            width: 20,
            has_fill_flag: true,
            fill_type: Some(Box::new(bitmap_fill(FillStyle::REPEATING_BITMAP, 5))),
            ..LineStyle2::default()
        }]),
        num_fill_bits: 0,
        num_line_bits: 1,
        shape_records: square_records(),
    };
    let shape_bytes = payload(&ResolvedTag::DefineShape4(shape));
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        bitmap_tag(5, [255, 255, 255, 0]),
        tag_bytes(83, &shape_bytes),
    ]);
    assert!(bitmap_allow_smoothing(&swf, 5));
}

fn collect_bitmap_modes(styles: &swf::ShapeStyles, modes: &mut Vec<(bool, bool)>) {
    for fill in &styles.fill_styles {
        if let swf::FillStyle::Bitmap {
            is_smoothed,
            is_repeating,
            ..
        } = fill
        {
            modes.push((*is_smoothed, *is_repeating));
        }
    }
}

/// SWF -> XFL package -> repo compiler -> SWF tags: the
/// smoothed-clipped and non-smoothed-repeating fills keep
/// their modes through the round trip.
#[test]
fn bitmap_fill_smoothing_survives_xfl_round_trip() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        bitmap_tag(5, [255, 255, 0, 0]),
        bitmap_tag(6, [255, 0, 0, 255]),
        shape_tag_bytes(10, bitmap_fill(FillStyle::CLIPPED_BITMAP, 5)),
        shape_tag_bytes(11, bitmap_fill(FillStyle::NON_SMOOTHED_REPEATING_BITMAP, 6)),
        place_object2(10, 1),
        place_object2(11, 2),
    ]);

    let dir = std::env::temp_dir().join(format!("ffdec-xfl-smooth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _export = export_package_with(
        &swf,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "SmoothFixture",
    )
    .expect("XFL export succeeds");

    let (package, document, symbols) = open_package(&dir).expect("package opens");
    let (tags, _classes) = lower_document(
        &document,
        &symbols,
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    )
    .expect("package lowers");

    let mut modes: Vec<(bool, bool)> = Vec::new();
    for tag in &tags {
        if let swf::Tag::DefineShape(shape) = tag {
            collect_bitmap_modes(&shape.styles, &mut modes);
            // Merged frame shapes carry later parts' style
            // tables in style-change `new_styles` records.
            for record in &shape.shape {
                if let swf::ShapeRecord::StyleChange(change) = record
                    && let Some(new_styles) = &change.new_styles
                {
                    collect_bitmap_modes(new_styles, &mut modes);
                }
            }
        }
    }
    modes.sort_unstable();
    assert_eq!(modes, vec![(false, true), (true, false)]);
    let _ = std::fs::remove_dir_all(&dir);
}
