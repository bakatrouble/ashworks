//! Tag-stream decode + dump rendering (text/JSON, section flags).

use ash_inspect::dump::{AbcSection, DumpOptions, render};
use ash_inspect::model::parse_bytes;

use crate::fixture::{Variant, manual_swf, rich_swf};

fn find_tag<'a>(swf: &'a ash_inspect::ParsedSwf, name: &str) -> &'a ash_inspect::TagInfo {
    swf.tags
        .iter()
        .find(|t| t.name == name)
        .unwrap_or_else(|| panic!("tag {name} present"))
}

#[test]
fn manual_fixture_tag_decode() {
    let bytes = manual_swf();
    let swf = parse_bytes(&bytes).unwrap();
    assert_eq!(swf.version, 10);
    assert_eq!(swf.compression, "none");
    assert_eq!(swf.file_length, bytes.len());
    assert_eq!(swf.uncompressed_length as usize, bytes.len());
    assert_eq!(swf.num_frames, 1);
    assert_eq!(swf.frame_rate, 24.0);
    assert_eq!(swf.stage_size, (0, 0, 1, 1));
    let codes: Vec<u16> = swf.tags.iter().map(|t| t.code).collect();
    assert_eq!(
        codes,
        vec![69, 9, 1, 0],
        "FileAttributes, SetBackgroundColor, ShowFrame, End"
    );
    let lengths: Vec<usize> = swf.tags.iter().map(|t| t.length).collect();
    assert_eq!(lengths, vec![4, 3, 0, 0]);
    let offsets: Vec<usize> = swf.tags.iter().map(|t| t.offset).collect();
    assert_eq!(offsets, vec![0, 6, 11, 13]);
    assert_eq!(swf.tags[1].name, "SetBackgroundColor");
    assert_eq!(swf.tags[1].field("color"), Some("#FFFFFF"));
    assert_eq!(swf.tags[3].name, "End");
    assert!(swf.abc_units().is_empty());
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: the hand-built fixture bytes always parse"
)]
fn rich_parsed() -> ash_inspect::ParsedSwf {
    parse_bytes(&rich_swf(&Variant::default())).unwrap()
}

#[test]
fn rich_fixture_define_tag_fields() {
    let swf = rich_parsed();

    let shape = find_tag(&swf, "DefineShape3");
    assert_eq!(shape.code, 32, "version-3 shape is DefineShape3 (code 32)");
    assert_eq!(shape.field("id"), Some("7"));
    assert_eq!(shape.field("version"), Some("3"));
    assert_eq!(shape.field("fill_styles"), Some("1"));
    assert_eq!(shape.field("line_styles"), Some("0"));
    assert_eq!(shape.field("records"), Some("1"));

    let sprite = find_tag(&swf, "DefineSprite");
    assert_eq!(sprite.code, 39);
    assert_eq!(sprite.field("id"), Some("9"));
    assert_eq!(sprite.field("num_frames"), Some("2"));

    let bits = find_tag(&swf, "DefineBitsLossless2");
    assert_eq!(bits.code, 36, "DefineBitsLossless2 code");
    assert_eq!(bits.field("id"), Some("5"));
    assert_eq!(bits.field("version"), Some("2"));
    assert_eq!(bits.field("width"), Some("2"));
    assert_eq!(bits.field("height"), Some("1"));
}

#[test]
fn rich_fixture_place_export_symbol_abc_fields() {
    let swf = rich_parsed();

    let place = find_tag(&swf, "PlaceObject2");
    assert_eq!(place.code, 26);
    assert_eq!(place.field("version"), Some("2"));
    assert_eq!(place.field("action"), Some("place"));
    assert_eq!(place.field("character_id"), Some("7"));
    assert_eq!(place.field("depth"), Some("1"));

    let export = find_tag(&swf, "ExportAssets");
    assert_eq!(export.code, 56);
    assert_eq!(export.field("assets"), Some("5=Asset"));

    let symbol = find_tag(&swf, "SymbolClass");
    assert_eq!(symbol.code, 76);
    assert_eq!(symbol.field("symbols"), Some("1=Main"));

    let abc_tag = find_tag(&swf, "DoAbc2");
    assert_eq!(abc_tag.code, 82);
    assert_eq!(abc_tag.field("name"), Some("frame1"));
    assert_eq!(abc_tag.field("flags"), Some("0"));
    assert_eq!(abc_tag.field("lazy"), Some("false"));
    assert!(abc_tag.abc.is_some());
}

#[test]
fn dump_text_sections() {
    let swf = parse_bytes(&rich_swf(&Variant::default())).unwrap();
    let full = render(&swf, "rich.swf", DumpOptions::default());
    assert!(full.contains("swf: rich.swf"));
    assert!(full.contains("[0] code=69 FileAttributes"));
    assert!(full.contains("abc0 tag_name=frame1"));
    assert!(full.contains("abc0:body0:method1:doInit"));

    let tags_only = render(
        &swf,
        "rich.swf",
        DumpOptions {
            tags: true,
            abc: AbcSection::Off,
            disasm_stats: false,
            json: false,
        },
    );
    assert!(tags_only.contains("code=82 DoAbc2"));
    assert!(!tags_only.contains("abc_units:"));

    let abc_only = render(
        &swf,
        "rich.swf",
        DumpOptions {
            tags: false,
            abc: AbcSection::Summary,
            disasm_stats: false,
            json: false,
        },
    );
    assert!(abc_only.contains("abc_units: 1"));
    assert!(!abc_only.contains("code=69"));
}

#[test]
fn dump_json_shape_and_escaping() {
    let swf = parse_bytes(&rich_swf(&Variant::default())).unwrap();
    let json = render(
        &swf,
        "rich.swf",
        DumpOptions {
            tags: false,
            abc: AbcSection::Off,
            disasm_stats: false,
            json: true,
        },
    );
    for needle in [
        "\"tag_count\"",
        "\"code\": 82",
        "\"name\": \"DoAbc2\"",
        "\"name\": \"frame1\"",
        "\"key\": \"abc0:body0:method1:doInit\"",
        "\"key\": \"abc0:body1:method2:helper\"",
        "\"minor\": 16",
        "\"methods\": 3",
        // FrameLabel carries an embedded quote: must be escaped.
        "la\\\"bel",
    ] {
        assert!(json.contains(needle), "json contains {needle}");
    }
}

#[test]
fn synthetic_swf_abc_walk_ignores_volatile_fields() {
    // Java `TagValues` assigns fixed SWF tag codes (TagValues.java:130,
    // 142) and `flash.swf.tags.DoAbc2` carries the ABC payload. Vary the
    // volatile ProductInfo/DebugId/Metadata fields on a synthetic SWF
    // and assert the dump still finds the same codes and walks the ABC
    // body cleanly.
    let variant = Variant {
        build: 7,
        date: 1_234_567,
        debug_byte: 0xab,
        metadata: "<xmp/>".to_owned(),
        symbol_id: 9,
        ..Variant::default()
    };
    let swf = parse_bytes(&rich_swf(&variant)).unwrap();
    let codes: Vec<u16> = swf.tags.iter().map(|t| t.code).collect();
    assert!(codes.contains(&69), "FileAttributes code");
    assert!(codes.contains(&76), "SymbolClass code");
    assert!(codes.contains(&82), "DoAbc2 code");
    let units = swf.abc_units();
    assert_eq!(units.len(), 1);
    for (_, reference) in &units {
        assert_eq!(reference.summary.error, None, "ABC walks clean");
        assert!(!reference.summary.bodies.is_empty());
        assert!(reference.summary.method_count > 0);
    }
}
