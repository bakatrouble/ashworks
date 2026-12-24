//! `BitmapFill` lowering flags: the library item's
//! `allowSmoothing` chooses the SWF fill's smoothed bit
//! (0x40/0x41 vs 0x42/0x43) and the per-fill
//! `bitmapIsClipped` chooses clipped vs repeating.

use super::xfl::{frame_with, layer_with, shape_element, symbol_with, timeline_with};
use super::xfl_bitmap::PNG_2X2;
use ash_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, MediaItem, MediaKind, ShapeEdge, ShapeInterior,
    StrokeStyleEntry,
};

fn bitmap_fill(clipped: bool) -> FillKind {
    FillKind::Bitmap {
        bitmap_path: Some("img.png".to_string()),
        bitmap_is_clipped: clipped,
        matrix: None,
    }
}

fn square_interior(clipped: bool, stroke: bool) -> ShapeInterior {
    let segments = vec![
        EdgeSegment::MoveTo(0.0, 0.0),
        EdgeSegment::LineTo(200.0, 0.0),
        EdgeSegment::LineTo(200.0, 200.0),
        EdgeSegment::LineTo(0.0, 200.0),
        EdgeSegment::LineTo(0.0, 0.0),
    ];
    if stroke {
        ShapeInterior {
            matrix: None,
            fills: vec![],
            strokes: vec![StrokeStyleEntry {
                index: 1,
                weight: Some(1.0),
                paint: bitmap_fill(clipped),
                stroke_raw_attrs: std::collections::BTreeMap::new(),
                raw_attrs: std::collections::BTreeMap::new(),
            }],
            edges: vec![ShapeEdge {
                fill_style_0: 0,
                fill_style_1: 0,
                stroke_style: 1,
                segments,
                edges_raw: None,
                cubics_raw: None,
                decodable: true,
                alternate: false,
                raw_attrs: std::collections::BTreeMap::new(),
            }],
        }
    } else {
        ShapeInterior {
            matrix: None,
            fills: vec![FillStyleEntry {
                index: 1,
                fill: bitmap_fill(clipped),
                raw_attrs: std::collections::BTreeMap::new(),
            }],
            strokes: vec![],
            edges: vec![ShapeEdge {
                fill_style_0: 0,
                fill_style_1: 1,
                stroke_style: 0,
                segments,
                edges_raw: None,
                cubics_raw: None,
                decodable: true,
                alternate: false,
                raw_attrs: std::collections::BTreeMap::new(),
            }],
        }
    }
}

fn media_item(allow_smoothing: Option<&str>) -> MediaItem {
    let mut raw_attrs = std::collections::BTreeMap::new();
    if let Some(value) = allow_smoothing {
        raw_attrs.insert("allowSmoothing".to_string(), value.to_string());
    }
    MediaItem {
        kind: MediaKind::Bitmap,
        name: Some("img.png".to_string()),
        href: Some("img.png".to_string()),
        compression_type: None,
        quality: None,
        raw_attrs,
    }
}

/// Lowers one bitmap-paint shape and returns the emitted
/// fill's `(is_smoothed, is_repeating)` flags.
fn lowered_flags(clipped: bool, stroke: bool, media: &[MediaItem]) -> (bool, bool) {
    let symbol = symbol_with(
        "Pic",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(square_interior(clipped, stroke))],
                0,
                None,
            )],
        )]),
    );
    let symbols = vec![symbol];
    let resolver: ash_xfl_compile::FileResolver<'static> =
        Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
    let mut lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(resolver))
        .with_bitmap_media(media);
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let shape = lowerer
        .defs()
        .iter()
        .find_map(|tag| match tag {
            swf::Tag::DefineShape(s) => Some(s.as_ref()),
            _ => None,
        })
        .expect("DefineShape char");
    let fill = if stroke {
        let line = shape.styles.line_styles.first().expect("line style");
        line.fill_style().clone()
    } else {
        shape
            .styles
            .fill_styles
            .first()
            .expect("fill style")
            .clone()
    };
    match fill {
        swf::FillStyle::Bitmap {
            is_smoothed,
            is_repeating,
            ..
        } => (is_smoothed, is_repeating),
        other => panic!("expected bitmap fill, got {other:?}"),
    }
}

#[test]
fn smoothed_clipped_bitmap_fill() {
    assert_eq!(
        lowered_flags(true, false, &[media_item(Some("true"))]),
        (true, false)
    );
}

#[test]
fn smoothed_repeating_bitmap_fill() {
    assert_eq!(
        lowered_flags(false, false, &[media_item(Some("true"))]),
        (true, true)
    );
}

#[test]
fn non_smoothed_clipped_bitmap_fill_without_attr() {
    assert_eq!(
        lowered_flags(true, false, &[media_item(None)]),
        (false, false)
    );
}

#[test]
fn non_smoothed_repeating_bitmap_fill_with_false_attr() {
    assert_eq!(
        lowered_flags(false, false, &[media_item(Some("false"))]),
        (false, true)
    );
}

#[test]
fn bitmap_fill_without_media_item_is_non_smoothed() {
    assert_eq!(lowered_flags(true, false, &[]), (false, false));
}

#[test]
fn smoothed_repeating_bitmap_stroke_paint() {
    assert_eq!(
        lowered_flags(false, true, &[media_item(Some("true"))]),
        (true, true)
    );
}
