//! Java probe adaptations for the resid slice: SWF tag models
//! `DefineFont1`/`DefineFontInfo` (`DefineFont1.java:73-95,
//! 114-135`), `DefineFont4` (`DefineFont4.java:44-95,100-135`),
//! `DefineText`/`DefineText2` (`DefineText.java:43-60`), and
//! `PlaceObject` presence flags (`PlaceObject.java:38-65,
//! 139-280`).

use flex_swf::roundtrip::{encode, test_header};
use swf::{
    BlendMode, Color, Compression, Fixed8, Font4, FontInfo, FontInfoFlag, FontV1, GlyphEntry,
    Language, Matrix, PlaceObject, PlaceObjectAction, Rectangle, SwfStr, Tag, Text, TextRecord,
    Twips,
};

/// Encode `tags`, decompress and parse them back (the same public
/// pipeline `flex_swf::roundtrip` drives), handing the parsed tag
/// slice to `check` while the buffers stay alive.
fn with_parsed(tags: &[Tag<'_>], check: impl FnOnce(&[Tag<'_>])) {
    let bytes = encode(&test_header(Compression::None), tags).expect("encode");
    let buf = flex_swf::limits::decompress_swf_checked(&bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    check(&movie.tags);
}

/// Java `DefineFont1.getFontName/isBold/isItalic` delegate to the
/// linked `DefineFontInfo` (null info -> null/false/false)
/// (`DefineFont1.java:73-95`). In the tag-stream model the info is
/// its own `DefineFontInfo` tag keyed by character id, carrying
/// name + bold/italic/wide-code flags + the code table.
#[test]
fn font_info_carries_name_bold_italic_and_code_table() {
    let tags: Vec<Tag<'static>> = vec![
        Tag::DefineFont(FontV1 {
            id: 20,
            glyphs: vec![vec![]],
        }),
        Tag::DefineFontInfo(Box::new(FontInfo {
            id: 20,
            version: 1,
            name: SwfStr::from_bytes(b"Probe"),
            flags: FontInfoFlag::HAS_WIDE_CODES | FontInfoFlag::IS_BOLD | FontInfoFlag::IS_ITALIC,
            language: Language::Unknown,
            code_table: vec![65, 66],
        })),
        Tag::ShowFrame,
    ];
    with_parsed(&tags, |parsed| {
        let info = parsed.iter().find_map(|t| match t {
            Tag::DefineFontInfo(info) => Some(info.as_ref()),
            _ => None,
        });
        let info = info.expect("DefineFontInfo present");
        assert_eq!(info.id, 20);
        assert_eq!(info.name.to_string_lossy(swf::UTF_8), "Probe");
        assert!(info.flags.contains(FontInfoFlag::IS_BOLD));
        assert!(info.flags.contains(FontInfoFlag::IS_ITALIC));
        assert!(info.flags.contains(FontInfoFlag::HAS_WIDE_CODES));
        assert_eq!(info.code_table, vec![65, 66]);
    });
}

/// Java `DefineFont4` fields `hasFontData/smallText/italic/bold/
/// langCode/fontName/data` (:44-56) with flag getters (:58-79);
/// the wire form carries bold/italic/has-font-data bits plus the
/// name and raw CFF data (`TagDecoder.java:869-889` — the
/// smallText/langCode model fields are commented out of the
/// codec, so neither side serializes them).
#[test]
fn define_font4_flags_and_data_roundtrip() {
    let data: &[u8] = &[1, 2, 3];
    let tags: Vec<Tag<'static>> = vec![
        Tag::DefineFont4(Font4 {
            id: 22,
            is_italic: true,
            is_bold: true,
            name: SwfStr::from_bytes(b"Probe4"),
            data: Some(data),
        }),
        Tag::ShowFrame,
    ];
    with_parsed(&tags, |parsed| {
        let font = parsed.iter().find_map(|t| match t {
            Tag::DefineFont4(f) => Some(f),
            _ => None,
        });
        let font = font.expect("DefineFont4 present");
        assert_eq!(font.id, 22);
        assert!(font.is_bold && font.is_italic);
        assert_eq!(font.name.to_string_lossy(swf::UTF_8), "Probe4");
        assert_eq!(font.data, Some(&[1_u8, 2, 3][..]));
    });
}

fn text_tag(id: u16, version2: bool) -> Tag<'static> {
    let text = Box::new(Text {
        id,
        bounds: Rectangle {
            x_min: Twips::ZERO,
            x_max: Twips::from_pixels(100.0),
            y_min: Twips::ZERO,
            y_max: Twips::from_pixels(20.0),
        },
        matrix: Matrix::default(),
        records: vec![TextRecord {
            font_id: Some(10),
            color: Some(Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            }),
            x_offset: Some(Twips::from_pixels(1.0)),
            y_offset: None,
            height: Some(Twips::from_pixels(12.0)),
            glyphs: vec![GlyphEntry {
                index: 0,
                advance: 500,
            }],
        }],
    });
    if version2 {
        Tag::DefineText2(text)
    } else {
        Tag::DefineText(text)
    }
}

/// Java `DefineText(code)` dispatches `visit` on code 11 vs 33
/// (`DefineText.java:43-49`) over shared bounds/matrix/records
/// fields (:58-61); `getReferences` walks each record's font
/// reference (:51-58). The Rust model keeps the two codes as
/// distinct variants over one `Text` shape, records carrying
/// `font_id`.
#[test]
fn define_text_and_text2_carry_records_and_font_refs() {
    let tags: Vec<Tag<'static>> = vec![text_tag(11, false), text_tag(33, true), Tag::ShowFrame];
    with_parsed(&tags, |parsed| {
        let texts: Vec<&Text> = parsed
            .iter()
            .filter_map(|t| match t {
                Tag::DefineText(text) | Tag::DefineText2(text) => Some(text.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), 2);
        assert_eq!(texts[0].id, 11);
        assert_eq!(texts[1].id, 33);
        for text in &texts {
            assert_eq!(text.bounds.x_max, Twips::from_pixels(100.0));
            assert_eq!(text.records.len(), 1);
            assert_eq!(text.records[0].font_id, Some(10));
            assert_eq!(text.records[0].glyphs.len(), 1);
            assert_eq!(text.records[0].glyphs[0].advance, 500);
        }
    });
}

/// Java `PlaceObject` presence is flag-driven (`PlaceObject.java:
/// 38-65`): setters toggle HAS_* bits (`setRef` :168-173,
/// `setMatrix` :175-179, `setClipDepth` :186-190, `setRatio`
/// :196-200, `setFilterList` :215-219, `setBlendMode` :226-230
/// (0 clears), `setCacheAsBitmap` :237-240, `setName` :249-252,
/// `setClassName` :262-266, `setHasImage` :271-274), and
/// `getSimpleReference` returns the ref only with HAS_CHARACTER
/// (:139-142). The Rust model carries the same presence as
/// `Some`/`None` fields plus the place action.
#[test]
fn place_object3_presence_fields_roundtrip() {
    let place = PlaceObject {
        version: 3,
        action: PlaceObjectAction::Place(7),
        depth: 2,
        matrix: Some(Matrix::default()),
        color_transform: Some(swf::ColorTransform {
            a_multiply: Fixed8::from_f32(0.5),
            ..swf::ColorTransform::IDENTITY
        }),
        ratio: Some(4),
        name: Some(SwfStr::from_bytes(b"inst")),
        clip_depth: Some(3),
        class_name: Some(SwfStr::from_bytes(b"C")),
        filters: Some(vec![]),
        background_color: None,
        blend_mode: Some(BlendMode::Normal),
        clip_actions: None,
        has_image: true,
        is_bitmap_cached: Some(true),
        is_visible: None,
        amf_data: None,
    };
    let tags: Vec<Tag<'static>> = vec![Tag::PlaceObject(Box::new(place)), Tag::ShowFrame];
    with_parsed(&tags, |parsed| {
        let p = parsed.iter().find_map(|t| match t {
            Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        });
        let p = p.expect("PlaceObject present");
        assert_eq!(p.version, 3);
        assert_eq!(p.action, PlaceObjectAction::Place(7));
        assert_eq!(p.depth, 2);
        assert!(p.matrix.is_some());
        assert_eq!(
            p.color_transform.map(|c| c.a_multiply),
            Some(Fixed8::from_f32(0.5))
        );
        assert_eq!(p.ratio, Some(4));
        assert_eq!(
            p.name.map(|n| n.to_string_lossy(swf::UTF_8)),
            Some("inst".to_string())
        );
        assert_eq!(p.clip_depth, Some(3));
        assert_eq!(
            p.class_name.map(|n| n.to_string_lossy(swf::UTF_8)),
            Some("C".to_string())
        );
        assert_eq!(p.filters, Some(vec![]));
        assert_eq!(p.blend_mode, Some(BlendMode::Normal));
        assert_eq!(p.is_bitmap_cached, Some(true));
        assert!(p.has_image);
        assert!(p.clip_actions.is_none());
    });
}

/// Java `PlaceObject(DefineTag, depth)` ctor (:88-93) places a
/// character with only depth+ref set; a modify placement carries
/// no character (`hasCharID()` false, `getSimpleReference()` null,
/// :139-142,190-193).
#[test]
fn place_object_modify_carries_no_character() {
    let tags: Vec<Tag<'static>> = vec![
        Tag::PlaceObject(Box::new(PlaceObject {
            version: 2,
            action: PlaceObjectAction::Modify,
            depth: 5,
            matrix: Some(Matrix::default()),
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
        })),
        Tag::ShowFrame,
    ];
    with_parsed(&tags, |parsed| {
        let p = parsed.iter().find_map(|t| match t {
            Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        });
        let p = p.expect("PlaceObject present");
        assert_eq!(p.action, PlaceObjectAction::Modify);
        assert_eq!(p.depth, 5);
        assert!(p.matrix.is_some());
        assert!(p.name.is_none() && p.ratio.is_none() && p.clip_depth.is_none());
    });
}
