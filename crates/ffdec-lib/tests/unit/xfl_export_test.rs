// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-53 tests: SWF -> XFL export via
//! flex-xfl model/writer, parsed back with
//! the flex-xfl reader.

use std::path::PathBuf;

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::export::{ConvertError, convert_swf};
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings, export_package};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    // SWF wire order (Java `Tag.getHeader`):
    // word = (id << 6) | length, little-endian.
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn minimal_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.extend(tag_header(9, 3));
    body.extend([0xFF, 0x00, 0x00]);
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    body.extend(tag_header(1, 0));
    let mut label = b"start\0".to_vec();
    label.push(0);
    body.extend(tag_header(43, label.len()));
    body.extend(label);
    let mut po2: Vec<u8> = vec![0x01];
    po2.extend(5_u16.to_le_bytes());
    body.extend(tag_header(26, po2.len()));
    body.extend(po2);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn swf_exports_to_parseable_xfl() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let dir = PathBuf::from("/tmp/opencode/xfl-probe-6e53");
    let _ = std::fs::remove_dir_all(&dir);
    export_package(&swf, &dir).expect("XFL export succeeds");
    let package = flex_xfl::XflPackage::open(&dir).expect("package opens");
    let document = package.parse_document().expect("document parses");
    assert_eq!(document.timelines.len(), 1, "{document:?}");
    let timeline = &document.timelines[0];
    // Java writes the labels layer first
    // (convertLabelsLayers before depth layers).
    let labels_layer = &timeline.layers[0];
    assert_eq!(
        labels_layer.name.as_deref(),
        Some("Labels Layer"),
        "{timeline:?}"
    );
    assert_eq!(
        labels_layer.frames[1].label.as_deref(),
        Some("start"),
        "{labels_layer:?}"
    );
    let placed = timeline
        .layers
        .iter()
        .flat_map(|layer| &layer.frames)
        .any(|frame| !frame.elements.is_empty());
    assert!(
        placed,
        "placed character becomes an instance element: {timeline:?}"
    );
}

// ---- Slice C converter tests (FLEX-157 lane=xfl) ----
//
// Scope: inline shapes, static text
// elements, lossless bitmap media + bin payload,
// button timeline symbols, FLA-version guard and
// settings validation. Frame scripts, tween
// detection and morph symbols are deferred
// residuals (see docs/workflow/ffdec-lib-port.md
// XFL rows) and are not asserted here.

fn swf_with_tags(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    for (id, payload) in tags {
        body.extend(tag_header(*id, payload.len()));
        body.extend_from_slice(payload);
    }
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

const FILE_ATTRIBUTES: &[u8] = &[0x00, 0x00, 0x00, 0x00];

fn place_object2(character_id: u16) -> Vec<u8> {
    // Flags 0x02 (has character), then depth, then id
    // (PlaceObject2 wire order, cf. timeline tests).
    let mut payload = vec![0x02];
    payload.extend(1_u16.to_le_bytes());
    payload.extend(character_id.to_le_bytes());
    payload
}

fn convert(bytes: &[u8]) -> ffdec_lib::flash::xfl::converter::XflExport {
    let swf = Swf::from_bytes(bytes).unwrap_or_else(|e| panic!("probe SWF parses: {e:?}"));
    convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .unwrap_or_else(|e| panic!("Mx2004 conversion succeeds: {e:?}"))
}

#[test]
fn fla_version_guard_rejects_as12_swf_on_cs6() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let err = convert_swf(&swf, XflExportSettings::default(), FlaVersion::Cs6, "probe")
        .expect_err("CS6 requires AS3 (XFLConverter.java:6075)");
    assert!(
        matches!(err, ConvertError::FlaVersionNoAs12 { .. }),
        "expected FlaVersionNoAs12, got {err:?}"
    );
    // The same SWF converts under MX2004 (min AS 2).
    let _export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("MX2004 accepts the AS1/2 SWF");
}

#[test]
fn settings_tween_quality_out_of_range_rejected() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let settings = XflExportSettings {
        tween_detection_quality: 101,
        ..XflExportSettings::default()
    };
    let err = convert_swf(&swf, settings, FlaVersion::Mx2004, "probe")
        .expect_err("quality 101 is outside 0..=100");
    assert_eq!(err, ConvertError::TweenQuality(101));
}

/// Writer-built DefineShape payload (shape id
/// 10, one solid fill, filled triangle edges).
fn define_shape_payload(shape_id: i32) -> Vec<u8> {
    use ffdec_lib::flash::tags::define_shape_tag::DefineShapeTag;
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
    use ffdec_lib::flash::types::line_style_array::LineStyleArray;
    use ffdec_lib::flash::types::rect::Rect;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
    use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
    use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

    let mut shape = DefineShapeTag::new();
    shape.shape_id = shape_id;
    shape.shape_bounds = Rect::new(0, 200, 0, 200);
    shape.shapes = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle {
                fill_style_type: FillStyle::SOLID,
                color: Some(Rgba::new(255, 0, 0, 255)),
                ..FillStyle::default()
            }],
        },
        line_styles: LineStyleArray::V1(Vec::new()),
        num_fill_bits: 1,
        num_line_bits: 0,
        shape_records: vec![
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
        ],
    };
    ffdec_lib::flash::tags::resolved_tag::ResolvedTag::DefineShape(shape)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("shape payload serializes: {e:?}"))
}

#[test]
fn placed_shape_becomes_inline_shape_with_edges() {
    let placed = place_object2(10);
    let shape_payload = define_shape_payload(10);
    let bytes = swf_with_tags(&[(69, FILE_ATTRIBUTES), (2, &shape_payload), (26, &placed)]);
    let export = convert(&bytes);
    // A shape placed directly on the main timeline
    // is non-library: it converts inline as shape
    // elements (not a graphic library symbol).
    let shape = export
        .document
        .timelines
        .iter()
        .flat_map(|timeline| &timeline.layers)
        .flat_map(|layer| &layer.frames)
        .flat_map(|frame| &frame.elements)
        .find_map(|element| element.shape.as_deref())
        .expect("main timeline holds an inline shape element");
    assert!(!shape.edges.is_empty(), "shape edges: {shape:?}");
    assert!(!shape.fills.is_empty(), "shape fills: {shape:?}");
}

#[test]
fn unplaced_shape_becomes_graphic_symbol_with_edges() {
    let shape_payload = define_shape_payload(11);
    let bytes = swf_with_tags(&[(69, FILE_ATTRIBUTES), (2, &shape_payload)]);
    let export = convert(&bytes);
    let graphic = export
        .symbols
        .iter()
        .find(|(_, symbol)| symbol.symbol_type == flex_xfl::SymbolType::Graphic)
        .expect("unplaced shape converts to a graphic symbol");
    let timeline = graphic.1.timeline.as_ref().expect("graphic timeline");
    let shape = timeline
        .layers
        .iter()
        .flat_map(|layer| &layer.frames)
        .flat_map(|frame| &frame.elements)
        .find_map(|element| element.shape.as_deref())
        .expect("graphic timeline holds a shape element");
    assert!(!shape.edges.is_empty(), "shape edges: {shape:?}");
    assert!(!shape.fills.is_empty(), "shape fills: {shape:?}");
}

#[test]
fn placed_define_text_becomes_text_element() {
    // DefineText payload from the reader tests (id 12).
    const DEFINE_TEXT: &[u8] = &[
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    let placed = place_object2(12);
    let bytes = swf_with_tags(&[(69, FILE_ATTRIBUTES), (11, DEFINE_TEXT), (26, &placed)]);
    let export = convert(&bytes);
    let has_text = export
        .document
        .timelines
        .iter()
        .flat_map(|timeline| &timeline.layers)
        .flat_map(|layer| &layer.frames)
        .flat_map(|frame| &frame.elements)
        .any(|element| element.kind == flex_xfl::ElementKind::Text);
    assert!(has_text, "placed DefineText becomes a DOMText element");
}

#[test]
fn lossless_bitmap_becomes_png_media_payload() {
    use std::io::Write as _;

    // Format 5 (32-bit ARGB): four pixels, no row filters.
    let mut raw = Vec::new();
    for _ in 0..4 {
        raw.extend_from_slice(&[255, 255, 0, 0]);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&raw).expect("zlib rows written");
    let zlib = encoder.finish().expect("zlib stream finishes");
    let mut payload: Vec<u8> = vec![20, 0, 5, 2, 0, 2, 0];
    payload.extend(zlib);
    let placed = place_object2(20);
    let bytes = swf_with_tags(&[(69, FILE_ATTRIBUTES), (20, &payload), (26, &placed)]);
    let export = convert(&bytes);
    let media = export
        .document
        .media
        .iter()
        .find(|item| {
            item.href.as_deref().is_some_and(|href| {
                std::path::Path::new(href)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            })
        })
        .expect("lossless bitmap converts to PNG media");
    let _ = media;
    let png_file = export
        .extra_files
        .iter()
        .find(|(path, bytes)| {
            path.starts_with("LIBRARY/")
                && std::path::Path::new(path)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                && !bytes.is_empty()
        })
        .expect("PNG payload is packaged under LIBRARY/");
    assert_eq!(&png_file.1[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn define_button2_becomes_button_symbol() {
    // DefineButton2 payload from the serialize tests
    // (button id 11, one record at depth 1).
    const DEFINE_BUTTON2: &[u8] = &[
        0x0b, 0x00, 0x01, 0x09, 0x00, 0x01, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80, 0xcf, 0xa0,
        0x4e, 0x60, 0x00, 0x06, 0x00, 0x81, 0x83, 0x96, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let bytes = swf_with_tags(&[(69, FILE_ATTRIBUTES), (34, DEFINE_BUTTON2)]);
    let export = convert(&bytes);
    let button = export
        .symbols
        .iter()
        .find(|(_, symbol)| symbol.symbol_type == flex_xfl::SymbolType::Button)
        .expect("DefineButton2 converts to a button symbol");
    let timeline = button.1.timeline.as_ref().expect("button timeline");
    assert!(!timeline.layers.is_empty(), "button layers: {timeline:?}");
}

/// Embedded component definitions parse
/// (ComponentDefinition.java:140-166; moved
/// from the src module test block).
#[test]
fn embedded_definitions_parse() {
    use ffdec_lib::flash::xfl::component_definition::{
        AS2_SWC_DEFINITIONS_XML, ComponentDefinition, load_as1_definitions, load_as2_definitions,
        load_as3_definitions, load_f5_definitions, parse_swc_declarations,
    };
    let as3 = load_as3_definitions().expect("AS3 definitions parse");
    assert!(as3.contains_key("fl.controls.Button"), "{as3:?}");
    let button = &as3["fl.controls.Button"];
    assert_eq!(button.minimum_player_version, "9");
    assert!(
        button
            .parameters
            .iter()
            .any(|p| p.id == "label" && p.default_value == "Label")
    );
    let as2 = load_as2_definitions().expect("AS2 definitions parse");
    assert!(!as2.is_empty());
    let as1 = load_as1_definitions().expect("AS1 definitions parse");
    assert!(as1.values().any(|d: &ComponentDefinition| d.legacy));
    let f5 = load_f5_definitions().expect("F5 definitions parse");
    assert!(f5.values().any(|d| d.smart_clip));
    let swc = parse_swc_declarations(AS2_SWC_DEFINITIONS_XML).expect("SWC parses");
    assert!(swc.contains_key("Accordion"), "{swc:?}");
}
