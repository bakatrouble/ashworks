// SPDX-License-Identifier: LGPL-3.0-or-later
//! HTML edit-text export (`convertHTMLText`,
//! `XFLConverter.java:6935-6958`): the initial
//! markup becomes plain-text runs (never literal
//! markup characters), with `<p>` alignment and
//! `<font>` face/size/color applied per run.

use super::as3_script_exporter_test::{swf_with_tags, tag_bytes};
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::define_edit_text_tag::DefineEditTextTag;
use ffdec_swf::tags::define_font_name_tag::DefineFontNameTag;
use ffdec_swf::tags::define_sprite_tag::DefineSpriteTag;
use ffdec_swf::tags::place_object2_tag::PlaceObject2Tag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::tags::show_frame_tag::ShowFrameTag;
use ffdec_swf::types::matrix::Matrix;
use ffdec_swf::types::rect::Rect;
use ffdec_swf::types::rgba::Rgba;
use ffdec_xfl::xfl::converter::XflExport;
use ffdec_xfl::xfl::{FlaVersion, XflExportSettings, export::convert_swf};

fn payload(tag: &ResolvedTag) -> Vec<u8> {
    tag.get_data_bytes(10).expect("tag serializes")
}

fn edit_text_bytes(initial: &str) -> Vec<u8> {
    let tag = DefineEditTextTag {
        character_id: 12,
        bounds: Rect::new(-40, 2560, -40, 340),
        has_text: true,
        read_only: true,
        has_text_color: true,
        has_font: true,
        has_layout: true,
        no_select: true,
        html: true,
        use_outlines: true,
        font_id: 9,
        font_height: 280,
        text_color: Some(Rgba::new(0, 35, 70, 255)),
        align: DefineEditTextTag::ALIGN_CENTER,
        leading: 0,
        initial_text: Some(initial.to_string()),
        ..DefineEditTextTag::default()
    };
    let bytes = payload(&ResolvedTag::DefineEditText(tag));
    tag_bytes(37, &bytes)
}

fn font_name_bytes() -> Vec<u8> {
    let tag = DefineFontNameTag {
        font_id: 9,
        font_name: "TestFace".to_string(),
        ..DefineFontNameTag::default()
    };
    let bytes = payload(&ResolvedTag::DefineFontName(tag));
    tag_bytes(88, &bytes)
}

fn sprite_bytes() -> Vec<u8> {
    let mut place = PlaceObject2Tag::new();
    place.place_flag_has_character = true;
    place.place_flag_has_name = true;
    place.place_flag_has_matrix = true;
    place.depth = 1;
    place.character_id = 12;
    place.name = Some("itemLabel".to_string());
    place.matrix = Some(Matrix::default());
    let mut sprite = DefineSpriteTag::new();
    sprite.sprite_id = 20;
    sprite.frame_count = 1;
    sprite.sub_tags = vec![
        ResolvedTag::PlaceObject2(place),
        ResolvedTag::ShowFrame(ShowFrameTag::new()),
    ];
    let bytes = payload(&ResolvedTag::DefineSprite(sprite));
    tag_bytes(39, &bytes)
}

fn convert(initial: &str) -> XflExport {
    let swf: Swf = swf_with_tags(&[
        tag_bytes(69, &[0, 0, 0, 0]),
        font_name_bytes(),
        edit_text_bytes(initial),
        sprite_bytes(),
    ]);
    convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("Mx2004 conversion succeeds")
}

fn item_label_text(export: &XflExport) -> ash_xfl::TextData {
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
                    if element.name.as_deref() == Some("itemLabel") {
                        return element.text.clone().expect("itemLabel text data");
                    }
                }
            }
        }
    }
    panic!("itemLabel element exported");
}

#[test]
fn html_initial_text_exports_plain_runs_with_font_attrs() {
    let export = convert(
        "<p align=\"center\"><font face=\"TestFace\" size=\"14\" \
         color=\"#002346\">SD-Chan</font></p>",
    );
    let text = item_label_text(&export);
    // Bounds survive as width/height (2600x380 twips
    // minus the 4px export padding).
    assert_eq!(text.width, 126.0);
    assert_eq!(text.height, 15.0);
    assert_eq!(text.runs.len(), 1);
    let run = &text.runs[0];
    assert_eq!(run.characters, "SD-Chan");
    assert_eq!(run.face.as_deref(), Some("TestFace"));
    assert_eq!(run.size, Some(14.0));
    assert_eq!(run.fill_color.as_deref(), Some("#002346"));
    assert_eq!(run.alignment.as_deref(), Some("center"));
}

#[test]
fn html_paragraphs_export_break_runs_with_new_alignment() {
    let export = convert(
        "<p align=\"left\"><font face=\"TestFace\" size=\"14\">One</font></p>\
         <p align=\"right\"><font face=\"TestFace\" size=\"14\">Two</font></p>",
    );
    let text = item_label_text(&export);
    let chars: Vec<&str> = text.runs.iter().map(|r| r.characters.as_str()).collect();
    assert_eq!(chars, ["One", "\r\n", "Two"]);
    assert_eq!(text.runs[0].alignment.as_deref(), Some("left"));
    assert_eq!(text.runs[2].alignment.as_deref(), Some("right"));
}

#[test]
fn html_empty_paragraph_exports_one_empty_run() {
    let export = convert("<p align=\"right\"></p>");
    let text = item_label_text(&export);
    assert_eq!(text.runs.len(), 1);
    assert_eq!(text.runs[0].characters, "");
    assert_eq!(text.runs[0].alignment.as_deref(), Some("right"));
}
