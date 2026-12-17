// SPDX-License-Identifier: LGPL-3.0-or-later
//! FORMATTED text mode (FLEX-220 tags2 slice 12;
//! Java `StaticTextTag.getFormattedText`
//! StaticTextTag.java:275-465).

use ffdec_lib::flash::exporters::text_exporter::{StaticText, export_texts_formatted};
use ffdec_lib::flash::exporters::text_formatted::{FormattedFont, get_formatted_text};
use ffdec_lib::flash::tags::define_text_tag::DefineTextTag;
use ffdec_lib::flash::types::glyph_entry::GlyphEntry;
use ffdec_lib::flash::types::rect::Rect;
use ffdec_lib::flash::types::rgb::Rgb;
use ffdec_lib::flash::types::text_record::TextRecord;

fn font() -> FormattedFont {
    FormattedFont {
        code_table: vec![72, 105],
        advances: vec![512, 512],
        kerning: Vec::new(),
        has_layout: true,
        divider: 1,
    }
}

fn glyph(index: i32, advance: i32) -> GlyphEntry {
    GlyphEntry {
        glyph_index: index,
        glyph_advance: advance,
    }
}

fn tag_with(records: Vec<TextRecord>) -> DefineTextTag {
    let mut tag = DefineTextTag::new();
    tag.character_id = 12;
    tag.text_bounds = Rect::new(10, 110, 20, 120);
    tag.text_records = records;
    tag
}

#[test]
fn formatted_text_header_styles_and_spacing() {
    let first = TextRecord {
        style_flags_has_font: true,
        font_id: 5,
        style_flags_has_color: true,
        text_color: Some(Rgb::new(255, 0, 0)),
        text_height: 1024,
        glyph_entries: vec![glyph(0, 512), glyph(1, 512)],
        ..TextRecord::default()
    };

    // Second record: no style flags, H advance
    // widened by 10 -> one spacingpair entry.
    let second = TextRecord {
        font_id: 5,
        glyph_entries: vec![glyph(0, 522), glyph(1, 512)],
        ..TextRecord::default()
    };

    let tag = tag_with(vec![first, second]);
    let text = get_formatted_text(StaticText::DefineText(&tag), false, |id| {
        if id == 5 { Some(font()) } else { None }
    });
    assert_eq!(
        text,
        "[\nxmin 10\nymin 20\nxmax 110\nymax 120\n]\
         [\nfont 5\nheight 1024\ncolor #ff0000\n]Hi\
         [\nresetspacing\nspacingpair \"H\" \"i\" 10\n]Hi"
    );
}

#[test]
fn formatted_text_font_not_found() {
    let record = TextRecord {
        style_flags_has_font: true,
        font_id: 99,
        text_height: 100,
        glyph_entries: vec![glyph(0, 10)],
        ..TextRecord::default()
    };
    let tag = tag_with(vec![record]);
    let text = get_formatted_text(StaticText::DefineText(&tag), false, |_| None);
    assert!(text.ends_with("[\nfont 99\nheight 100\nFont with id=99 was not found."));
}

#[test]
fn export_texts_formatted_single_and_per_tag() {
    let record = TextRecord {
        style_flags_has_font: true,
        font_id: 5,
        text_height: 1024,
        glyph_entries: vec![glyph(0, 512)],
        ..TextRecord::default()
    };
    let tag = tag_with(vec![record]);
    let tags = vec![("12".to_string(), StaticText::DefineText(&tag))];
    let resolve = |id: i32| {
        if id == 5 { Some(font()) } else { None }
    };

    let files = export_texts_formatted(&tags, true, "---", resolve);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].file_name, "textsformatted.txt");
    let body = String::from_utf8_lossy(&files[0].data);
    assert!(
        body.starts_with("ID: 12\n[\n"),
        "single-file ID header: {body}"
    );
    assert!(body.ends_with("\n---\n"), "single-file separator: {body}");

    let files = export_texts_formatted(&tags, false, "---", resolve);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].file_name, "12.txt");
    let body = String::from_utf8_lossy(&files[0].data);
    assert!(
        body.contains("font 5\nheight 1024\n"),
        "per-tag body: {body}"
    );
    assert!(body.ends_with('H'));
}
