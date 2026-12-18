//! Movie layout order tests.
use flex_linker::link::minimal_abc_bytes;
use flex_linker::movie::{
    FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol, emit_movie, frame_abc_name,
    frame_label_for_class, frame_label_for_dotted, metadata_xml,
};

#[test]
fn metadata_template_places_date_in_dc_date_element() {
    // RDF/DC element membership, not template byte order: XML consumers
    // read by element name. The date is the only variable part.
    let date = "Mar 07, 2003";
    let xml = metadata_xml(date);
    for needle in [
        "<rdf:RDF",
        "xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'",
        "<rdf:Description",
        "xmlns:dc='http://purl.org/dc/elements/1.1'",
        "<dc:format>application/x-shockwave-flash</dc:format>",
        "<dc:title>",
        "<dc:description>",
        "<dc:publisher>",
        "<dc:creator>",
        "<dc:language>",
        "</rdf:Description></rdf:RDF>",
    ] {
        assert_eq!(
            xml.matches(needle).count(),
            1,
            "element {needle} in:\n{xml}"
        );
    }
    let date_element = format!("<dc:date>{date}</dc:date>");
    assert_eq!(xml.matches(&date_element).count(), 1, "{xml}");
    // Only the date varies: swapping it in another render maps exactly.
    let other_date = "Jan 5, 2027";
    let other = metadata_xml(other_date);
    assert_eq!(xml.replace(date, other_date), other);
    assert_ne!(xml, other);
}

#[test]
fn frame_abc_name_is_one_based_frame_index() {
    // Merged ABC name derives from the 0-based frame index
    // (`"frame" + (i + 1)`), never from label or case name.
    assert_eq!(frame_abc_name(0), "frame1");
    assert_eq!(frame_abc_name(1), "frame2");
    assert_eq!(frame_abc_name(2), "frame3");
    assert_eq!(frame_abc_name(9), "frame10");
}

#[test]
fn flex_movie_config_default_uses_sdk_defaults() {
    // Same shipped-default rule as `LinkConfig::default` (see
    // `link_basic::default_config_uses_sdk_defaults`).
    let config = FlexMovieConfig::default();
    assert_eq!(config.swf_version, 38);
    assert_eq!(config.width_px, 500);
    assert_eq!(config.height_px, 375);
    assert_eq!(config.frame_rate, 24.0);
    assert_eq!(config.background, (0xFF, 0xFF, 0xFF));
    assert!(config.use_network);
}

#[test]
fn frame_label_is_the_scrubbed_class_name() {
    assert_eq!(frame_label_for_class("basicLoader"), "basicLoader");
    // Java `FlexMovie.buildFrames` scrubs every non-alphanumeric
    // to `_` (`FlexMovie.java:135`); the dotted convenience folds
    // the colon separator first, then scrubs the same way.
    assert_eq!(
        frame_label_for_class("_Test:mx:managers:SystemManager"),
        "_Test_mx_managers_SystemManager"
    );
    assert_eq!(
        frame_label_for_dotted("mx.managers:SystemManager"),
        "mx_managers_SystemManager"
    );
    // Negative: distinct classes keep distinct labels, and the
    // dotted fold preserves length.
    assert_ne!(
        frame_label_for_class("com.example.One"),
        frame_label_for_class("com.example.Two")
    );
    assert_eq!(
        frame_label_for_dotted("mx.managers:SystemManager").len(),
        "mx.managers:SystemManager".len()
    );
    assert_eq!(frame_label_for_class(""), "");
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
fn single_frame_layout_is_structurally_sound() {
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
    // Header group before frame content; ShowFrame closes the frame.
    let pos = |want: &str| names.iter().position(|n| n == want).expect("present");
    for want in [
        "FileAttributes",
        "Metadata",
        "ScriptLimits",
        "SetBackgroundColor",
        "ProductInfo",
        "FrameLabel",
        "DoAbc2",
        "SymbolClass",
        "ShowFrame",
    ] {
        assert_eq!(
            names.iter().filter(|n| *n == want).count(),
            1,
            "tag {want}: {names:?}"
        );
    }
    for header_tag in [
        "FileAttributes",
        "Metadata",
        "ScriptLimits",
        "SetBackgroundColor",
        "ProductInfo",
    ] {
        assert!(pos(header_tag) < pos("DoAbc2"), "{names:?}");
    }
    assert!(pos("DoAbc2") < pos("SymbolClass"), "{names:?}");
    assert_eq!(
        names.last().map(String::as_str),
        Some("ShowFrame"),
        "{names:?}"
    );
    // And the bytes re-parse (loadable gate, like the link spike).
    flex_swf::roundtrip::roundtrip_bytes(&bytes, &flex_swf::roundtrip::RoundTripOptions::default())
        .expect("re-parse");
}

/// From-scratch two-frame preloader skeleton (ant-test-app shape).
#[test]
fn two_frame_layout_is_structurally_sound() {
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
    let shows: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| *n == "ShowFrame")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(shows.len(), 2, "{names:?}");
    assert_eq!(
        names.last().map(String::as_str),
        Some("ShowFrame"),
        "{names:?}"
    );
    let second_frame = &names[shows[0] + 1..];
    let pos2 = |want: &str| {
        second_frame
            .iter()
            .position(|n| n == want)
            .expect("present")
    };
    assert!(pos2("DefineBitsJpeg2") < pos2("ExportAssets"), "{names:?}");
    assert!(pos2("ExportAssets") < pos2("DoAbc2"), "{names:?}");
    assert!(pos2("DoAbc2") < pos2("SymbolClass"), "{names:?}");
}

/// Fixed volatile inputs → identical output. Retained byte equality
/// is our own reproducibility contract (same inputs, same bytes),
/// not equality with any external reference output.
#[test]
fn fixed_stamps_are_deterministic() {
    let build = |date: &str, product_date: u64| {
        emit_movie(FlexMovieSpec {
            config: FlexMovieConfig {
                metadata_date: Some(date.to_string()),
                product_date: Some(product_date),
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
    assert_eq!(build("Dec 10, 2026", 42), build("Dec 10, 2026", 42));
    // Negative: a changed stamp changes bytes but not the tag layout.
    let stamped = build("Dec 10, 2026", 42);
    let restamped = build("Jan 5, 2027", 43);
    assert_ne!(stamped, restamped);
    assert_eq!(tag_names_of(&stamped).2, tag_names_of(&restamped).2);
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
