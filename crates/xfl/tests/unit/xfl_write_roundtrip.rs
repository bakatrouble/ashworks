// SPDX-License-Identifier: LGPL-3.0-or-later
//! Writer round-trips: a
//! document + symbol exercising shape
//! interiors, text, filters, linkage attrs,
//! folders and a component payload survive
//! `write_package_dir` -> `XflPackage` parse.

use std::collections::BTreeMap;

use ash_xfl::write::{document_to_xml, symbol_to_xml, write_package_dir};
use ash_xfl::{BlurData, FilterEntry, FilterKind};
use ash_xfl::{
    DomDocument, EdgeSegment, ElementKind, FillKind, FillStyleEntry, FontItem, GradientEntry,
    Layer, LayerType, LibraryFolder, Matrix2d, MediaItem, MediaKind, ShapeEdge, ShapeInterior,
    Stage, StrokeStyleEntry, SymbolItem, SymbolType, TextData, TextRun, Timeline, TimelineElement,
};

fn raw(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn shape_element() -> TimelineElement {
    TimelineElement {
        kind: ElementKind::Shape,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: Some(Matrix2d {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 10.0,
            ty: 20.0,
        }),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: Some(Box::new(ShapeInterior {
            matrix: None,
            fills: vec![
                FillStyleEntry {
                    index: 1,
                    fill: FillKind::Solid {
                        color: Some("#FF0000".to_string()),
                        alpha: Some(0.5),
                    },
                    raw_attrs: BTreeMap::new(),
                },
                FillStyleEntry {
                    index: 2,
                    fill: FillKind::LinearGradient {
                        spread_method: Some("reflect".to_string()),
                        interpolation_method: Some("linearRGB".to_string()),
                        matrix: None,
                        entries: vec![GradientEntry {
                            color: Some("#000000".to_string()),
                            ratio: Some(0.0),
                            alpha: None,
                            raw_attrs: BTreeMap::new(),
                        }],
                    },
                    raw_attrs: BTreeMap::new(),
                },
                FillStyleEntry {
                    index: 3,
                    fill: FillKind::Bitmap {
                        bitmap_path: Some("Bitmaps/Bitmap 2.jpg".to_string()),
                        bitmap_is_clipped: true,
                        matrix: None,
                    },
                    raw_attrs: BTreeMap::new(),
                },
            ],
            strokes: vec![StrokeStyleEntry {
                index: 1,
                weight: Some(2.0),
                paint: FillKind::Solid {
                    color: Some("#00FF00".to_string()),
                    alpha: None,
                },
                stroke_raw_attrs: raw(&[("scaleMode", "normal")]),
                raw_attrs: BTreeMap::new(),
            }],
            edges: vec![ShapeEdge {
                fill_style_0: 1,
                fill_style_1: 0,
                stroke_style: 1,
                segments: vec![
                    EdgeSegment::MoveTo(0.0, 0.0),
                    EdgeSegment::LineTo(10.0, 0.0),
                    EdgeSegment::CurveTo(10.0, 5.0, 5.0, 5.0),
                ],
                edges_raw: None,
                cubics_raw: None,
                decodable: true,
                alternate: false,
                raw_attrs: BTreeMap::new(),
            }],
        })),
        filters: vec![FilterEntry {
            kind: FilterKind::Blur(BlurData {
                blur_x: Some(4.0),
                blur_y: Some(6.0),
                quality: Some(2.0),
            }),
            raw_attrs: BTreeMap::new(),
        }],
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs: BTreeMap::new(),
    }
}

fn text_element() -> TimelineElement {
    TimelineElement {
        kind: ElementKind::Text,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: None,
        child_names: Vec::new(),
        text_content: None,
        text: Some(TextData {
            dynamic: false,
            input: false,
            width: 100.0,
            height: 20.0,
            runs: vec![TextRun {
                characters: "Hello".to_string(),
                face: Some("Arial".to_string()),
                size: Some(12.0),
                bitmap_size: None,
                fill_color: Some("#000000".to_string()),
                alignment: Some("left".to_string()),
                line_spacing: None,
                paragraph_start: false,
                raw_attrs: BTreeMap::new(),
            }],
            raw_attrs: BTreeMap::new(),
        }),
        shape: None,
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs: BTreeMap::new(),
    }
}

fn roundtrip_document() -> DomDocument {
    let frame = ash_xfl::Frame {
        index: 0,
        duration: 3,
        tween_type: Some("motion".to_string()),
        label: Some("start".to_string()),
        script: None,
        sound_envelope: Vec::new(),
        has_morph_hints: false,
        morph_hints: Vec::new(),
        stored_morph: None,
        motion_object: None,
        elements: vec![shape_element(), text_element()],
        raw_attrs: raw(&[("keyMode", "22017")]),
    };
    DomDocument {
        stage: Stage::default(),
        raw_attrs: BTreeMap::new(),
        folders: vec![LibraryFolder {
            name: Some("Graphics".to_string()),
            children: Vec::new(),
            raw_attrs: BTreeMap::new(),
        }],
        media: vec![MediaItem {
            kind: MediaKind::Bitmap,
            name: Some("Bitmap 2".to_string()),
            href: Some("Bitmaps/Bitmap 2.jpg".to_string()),
            compression_type: None,
            quality: None,
            raw_attrs: BTreeMap::new(),
        }],
        fonts: vec![FontItem {
            name: Some("Arial".to_string()),
            raw_attrs: BTreeMap::new(),
        }],
        symbol_includes: vec!["Graphics/Symbol 1".to_string()],
        timelines: vec![Timeline {
            name: None,
            layers: vec![Layer {
                name: Some("Layer 1".to_string()),
                layer_type: LayerType::Normal,
                parent_layer_index: None,
                frames: vec![frame],
                children: Vec::new(),
                raw_attrs: BTreeMap::new(),
            }],
            raw_attrs: BTreeMap::new(),
        }],
    }
}

fn roundtrip_symbol() -> SymbolItem {
    SymbolItem {
        name: Some("Symbol 1".to_string()),
        symbol_type: SymbolType::MovieClip,
        linkage_attrs: raw(&[
            ("linkageClassName", "com.example.Symbol1"),
            ("linkageExportForAS", "true"),
        ]),
        scale_grid_corners: Some((10.0, 90.0, 10.0, 90.0)),
        component_params: Vec::new(),
        parameters_xml: Some(
            "<property id=\"label\"><Inspectable name=\"label\" variable=\"label\" type=\"String\" defaultValue=\"Label\"/></property>"
                .to_string(),
        ),
        class_properties_xml: None,
        custom_icon: None,
        timeline: None,
        raw_attrs: BTreeMap::new(),
    }
}

fn assert_parsed_frame(parsed: &DomDocument) {
    let layer = &parsed.timelines[0].layers[0];
    let frame = &layer.frames[0];
    assert_eq!(frame.duration, 3);
    assert_eq!(frame.tween_type.as_deref(), Some("motion"));
    let shape_el = frame
        .elements
        .iter()
        .find(|e| e.kind == ElementKind::Shape)
        .expect("shape element");
    let shape = shape_el.shape.as_deref().expect("shape interior");
    assert_eq!(shape.fills.len(), 3);
    assert!(matches!(shape.fills[2].fill, FillKind::Bitmap { .. }));
    assert_eq!(shape.strokes.len(), 1);
    assert_eq!(shape.edges[0].segments.len(), 3);
    assert_eq!(shape_el.filters.len(), 1);
    let text_el = frame
        .elements
        .iter()
        .find(|e| e.kind == ElementKind::Text)
        .expect("text element");
    let text = text_el.text.as_ref().expect("text data");
    assert_eq!(text.runs[0].characters, "Hello");
    assert_eq!(text.runs[0].face.as_deref(), Some("Arial"));
}

#[test]
fn genco_xml_escaping_diffs_are_benign_and_parse_equal() {
    // Genco-xml migration: the only
    // byte diffs vs the hand-rolled escapers are
    // `'` raw in attributes (was `&#x27;`) and
    // `\r` as `&#xD;` in text (was a raw CR,
    // which XML normalization reads back as
    // `\n` — the entity form preserves the CR).
    // Invalid XML chars still drop. All parse
    // back to the same values.
    let mut document = roundtrip_document();
    let layer = &mut document.timelines[0].layers[0];
    layer.name = Some("a'b\"c\u{b}d".to_string());
    let frame = &mut layer.frames[0];
    frame.script = Some("x]]>y".to_string());
    frame.elements[1].text.as_mut().unwrap().runs[0].characters = "a\rb\u{b}c".to_string();
    let xml = document_to_xml(&document);
    assert!(xml.contains("name=\"a'b&quot;cd\""), "xml: {xml}");
    assert!(xml.contains("a&#xD;bc"), "xml: {xml}");
    assert!(xml.contains("<![CDATA[x]]]]><![CDATA[>y]]>"), "xml: {xml}");
    let parsed = ash_xfl::parse_document(&xml, "DOMDocument.xml").expect("document parses");
    assert_eq!(
        parsed.timelines[0].layers[0].name.as_deref(),
        Some("a'b\"cd")
    );
    let text_el = parsed.timelines[0].layers[0].frames[0]
        .elements
        .iter()
        .find(|e| e.kind == ElementKind::Text)
        .expect("text element");
    assert_eq!(text_el.text.as_ref().unwrap().runs[0].characters, "a\rbc");
}

#[test]
fn text_element_width_height_come_from_raw_attrs_when_present() {
    // Decompiler export carries width/height in the
    // element raw attrs (and the model TextData):
    // the writer must emit them (dropping them made
    // recompiled dynamic fields 80 twips wide).
    let mut document = roundtrip_document();
    let element = &mut document.timelines[0].layers[0].frames[0].elements[1];
    element.raw_attrs = raw(&[("width", "78"), ("height", "15")]);
    let xml = document_to_xml(&document);
    assert!(xml.contains("width=\"78\""), "xml: {xml}");
    assert!(xml.contains("height=\"15\""), "xml: {xml}");
    assert!(!xml.contains("width=\"100\""), "raw wins: {xml}");

    // A raw "0" (empty static text) stays 0 even
    // though the model width is nonzero.
    let mut document = roundtrip_document();
    let element = &mut document.timelines[0].layers[0].frames[0].elements[1];
    element.raw_attrs = raw(&[("width", "0"), ("height", "0")]);
    let xml = document_to_xml(&document);
    assert!(xml.contains("width=\"0\""), "xml: {xml}");
    assert!(xml.contains("height=\"0\""), "xml: {xml}");
}

#[test]
fn document_and_symbol_round_trip_through_writer() {
    let document = roundtrip_document();
    let xml = document_to_xml(&document);
    let parsed = ash_xfl::parse_document(&xml, "DOMDocument.xml").expect("document parses");
    assert_eq!(parsed.folders.len(), 1);
    assert_eq!(parsed.media.len(), 1);
    assert_eq!(parsed.fonts.len(), 1);
    assert_parsed_frame(&parsed);

    // Symbol with linkage + scale grid + component payload.
    let symbol = roundtrip_symbol();
    assert!(symbol_to_xml(&symbol).contains("linkageClassName"));
    let dir = std::env::temp_dir().join("xfl-write-roundtrip");
    let _ = std::fs::remove_dir_all(&dir);
    write_package_dir(
        &dir,
        &document,
        &[("Graphics/Symbol 1".to_string(), symbol)],
    )
    .expect("package writes");
    let package = ash_xfl::XflPackage::open(&dir).expect("package opens");
    let symbols = [package
        .parse_symbol("LIBRARY/Graphics/Symbol 1.xml")
        .expect("symbol parses")];
    assert_eq!(
        symbols[0]
            .linkage_attrs
            .get("linkageClassName")
            .map(String::as_str),
        Some("com.example.Symbol1")
    );
    assert_eq!(
        symbols[0].scale_grid_corners,
        Some((10.0, 90.0, 10.0, 90.0))
    );
    assert_eq!(
        symbols[0].parameters_xml.as_deref(),
        Some(
            "<property id=\"label\"><Inspectable name=\"label\" variable=\"label\" type=\"String\" defaultValue=\"Label\"/></property>"
        )
    );
}

#[test]
fn pretty_output_indents_elements_and_keeps_text_and_cdata_inline() {
    // Element-only bodies get one child per indented line;
    // whitespace-significant bodies (text runs, CDATA script
    // and component payloads) stay inline, and the pretty
    // text re-parses to the same model values.
    let mut document = roundtrip_document();
    document.timelines[0].layers[0].frames[0].script = Some("trace(1);".to_string());
    let xml = document_to_xml(&document);
    assert!(
        xml.contains("\n  <timelines>\n    <DOMTimeline"),
        "xml: {xml}"
    );
    assert!(xml.contains("<characters>Hello</characters>"), "xml: {xml}");
    assert!(
        xml.contains("<script><![CDATA[trace(1);]]></script>"),
        "xml: {xml}"
    );
    let parsed = ash_xfl::parse_document(&xml, "DOMDocument.xml").expect("document parses");
    assert_parsed_frame(&parsed);
    assert_eq!(
        parsed.timelines[0].layers[0].frames[0].script.as_deref(),
        Some("trace(1);")
    );

    let symbol_xml = symbol_to_xml(&roundtrip_symbol());
    assert!(
        symbol_xml.contains("<parametersAsXML><![CDATA[<property"),
        "xml: {symbol_xml}"
    );
}
