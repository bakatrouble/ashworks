//! Movie layout order tests.
use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{
    FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol, emit_movie,
    frame_label_for_class, frame_label_for_dotted, metadata_xml,
};

#[test]
fn metadata_template_places_date_in_dc_date_element() {
    // Java `MetadataConfiguration.toString()` emits the RDF template in a
    // fixed element order and closes with `<dc:date>` plus the two closing
    // tags (MetadataConfiguration.java:51, 59-61, 124-125). Assert that
    // shape with a synthetic date instead of a pinned reference body.
    let date = "Mar 07, 2003";
    let xml = metadata_xml(date);
    assert!(xml.starts_with(
        "<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
         <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1'>\
         <dc:format>application/x-shockwave-flash</dc:format>"
    ));
    assert!(xml.ends_with("</rdf:Description></rdf:RDF>"));
    let date_element = format!("<dc:date>{date}</dc:date>");
    let mut at = 0;
    for element in [
        "<dc:title>",
        "<dc:description>",
        "<dc:publisher>",
        "<dc:creator>",
        "<dc:language>",
        date_element.as_str(),
    ] {
        let found = xml[at..]
            .find(element)
            .unwrap_or_else(|| panic!("template element {element} missing after offset {at}"));
        at += found + element.len();
    }
}

#[test]
fn frame_label_sanitizes_like_flex_movie() {
    assert_eq!(frame_label_for_class("basicLoader"), "basicLoader");
    assert_eq!(
        frame_label_for_class("_Test:mx:managers:SystemManager"),
        "_Test_mx_managers_SystemManager"
    );
    assert_eq!(
        frame_label_for_dotted("mx.managers:SystemManager"),
        "mx_managers_SystemManager"
    );
}

fn tag_names_of(bytes: &[u8]) -> (u8, u16, Vec<String>) {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let h = movie.header.swf_header();
    let names = movie
        .tags
        .iter()
        .map(flex_swf::roundtrip::tag_name)
        .collect();
    (h.version, h.num_frames, names)
}

/// From-scratch single-frame app (basicLoader shape): label, no assets,
/// stub ABC — no blessed input involved.
#[test]
fn single_frame_layout_matches_basic_loader_order() {
    let spec = FlexMovieSpec {
        config: FlexMovieConfig {
            swf_version: 38,
            width_px: 176,
            height_px: 81,
            background: (0, 0, 255),
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(1_796_915_222_786),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("basicLoader".to_string()),
        frames: vec![FlexFrame::app_frame(
            "basicLoader",
            "frame1",
            minimal_abc_bytes(),
            vec![],
        )],
    };
    let bytes = emit_movie(spec).expect("emit");
    let (version, frames, names) = tag_names_of(&bytes);
    assert_eq!(version, 38);
    assert_eq!(frames, 1);
    assert_eq!(
        names,
        vec![
            "FileAttributes",
            "Metadata",
            "ScriptLimits",
            "SetBackgroundColor",
            "ProductInfo",
            "FrameLabel",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
        ]
    );
    // And the bytes re-parse (loadable gate, like the link spike).
    flex_swf::roundtrip::roundtrip_bytes(&bytes, &flex_swf::roundtrip::RoundTripOptions::default())
        .expect("re-parse");
}

/// From-scratch two-frame preloader skeleton (ant-test-app shape).
#[test]
fn two_frame_layout_matches_preloader_order() {
    let spec = FlexMovieSpec {
        config: FlexMovieConfig {
            metadata_date: Some("Dec 10, 2026".to_string()),
            product_date: Some(0),
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("_Test_mx_managers_SystemManager".to_string()),
        frames: vec![
            FlexFrame::app_frame(
                "_Test_mx_managers_SystemManager",
                "frame1",
                minimal_abc_bytes(),
                vec![],
            ),
            FlexFrame {
                label: Some("Test".to_string()),
                label_is_anchor: false,
                defines: vec![swf::Tag::DefineBitsJpeg2 {
                    id: 1,
                    jpeg_data: &[],
                }],
                exports: vec![FlexExport {
                    id: 1,
                    name: "_class_embed.Test".to_string(),
                }],
                fonts: vec![],
                abc_name: "frame2".to_string(),
                abc_data: minimal_abc_bytes(),
                extra_abcs: Vec::new(),
                abc_lazy: true,
                symbols: vec![FlexSymbol {
                    id: 1,
                    class_name: "_class_embed.Test".to_string(),
                }],
                control_tags: vec![],
            },
        ],
    };
    let bytes = emit_movie(spec).expect("emit");
    let (_, frames, names) = tag_names_of(&bytes);
    assert_eq!(frames, 2);
    assert_eq!(
        names,
        vec![
            "FileAttributes",
            "Metadata",
            "ScriptLimits",
            "SetBackgroundColor",
            "ProductInfo",
            "FrameLabel",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
            "FrameLabel",
            "DefineBitsJpeg2",
            "ExportAssets",
            "DoAbc2",
            "SymbolClass",
            "ShowFrame",
        ]
    );
}

/// Fixed volatile inputs → byte-identical output (maskability gate).
#[test]
fn fixed_stamps_are_deterministic() {
    let build = || {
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
                vec![],
            )],
        })
        .expect("emit")
    };
    assert_eq!(build(), build());
}

// --- blessed echo validation (blockers 3 + 10) ---
//
// Per compiling blessed case (`output.swf` present): destructure the
// parsed tag stream into a `FlexMovieSpec` (frames split at `ShowFrame`,
// asset `Define*`/exports/symbols echoed, ABC payloads replaced by
// stubs — payload bytes are out of scope), re-emit, and compare the
// tag-name sequence. Frontend linkage (which units/assets land on which
// frame) is blockers 1/2/5; this validates the layout engine owns the
// FlexMovie order, frame split, and volatile masking.
