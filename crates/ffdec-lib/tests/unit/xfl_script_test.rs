// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script-seam tests (FLEX-157 lane=xfl):
//! AS1/2 DoAction frame scripts and sprite
//! `#initclip` DoInitAction scripts convert to
//! script-layer frame text in the XFL document
//! (Java `convertActionScript12` /
//! `convertActionScriptLayer`,
//! XFLConverter.java:1936-1945, 4208-4225).

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::export::convert_swf;
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn tag(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        out.extend(tag_header(id, payload.len()));
    } else {
        out.extend(tag_header(id, 63));
        out.extend(u32::try_from(payload.len()).unwrap_or(0).to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

fn swf_with_tags(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    for (id, payload) in tags {
        body.extend(tag(*id, payload));
    }
    body.extend(tag(1, &[]));
    body.extend(tag(0, &[]));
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

/// `trace("<msg>");` action bytes:
/// ActionPush (one string), ActionTrace,
/// ActionEnd.
fn trace_actions(message: &str) -> Vec<u8> {
    // ActionPush (0x96) is length-prefixed in the
    // FFDec reader: u16 payload length, count byte
    // (one string value), then the string.
    let push_len = u16::try_from(message.len() + 2).unwrap_or(0);
    let mut bytes = vec![
        0x96,
        push_len.to_le_bytes()[0],
        push_len.to_le_bytes()[1],
        0x00,
    ];
    bytes.extend_from_slice(message.as_bytes());
    bytes.push(0);
    bytes.extend([0x26, 0x00]);
    bytes
}

const AS2_ATTRIBUTES: &[u8] = &[0x00, 0x00, 0x00, 0x00];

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

fn script_texts(timeline: &flex_xfl::Timeline) -> Vec<String> {
    timeline
        .layers
        .iter()
        .filter(|layer| layer.name.as_deref() == Some("Script Layer"))
        .flat_map(|layer| &layer.frames)
        .filter_map(|frame| frame.script.clone())
        .collect()
}

#[test]
fn do_action_frame_script_lands_in_script_layer() {
    let actions = trace_actions("hello from frame");
    let bytes = swf_with_tags(&[(69, AS2_ATTRIBUTES), (12, &actions)]);
    let export = convert(&bytes);
    let scripts = script_texts(&export.document.timelines[0]);
    assert_eq!(scripts.len(), 1, "one script frame: {scripts:?}");
    assert!(scripts[0].contains("trace"), "trace call: {}", scripts[0]);
    assert!(
        scripts[0].contains("\"hello from frame\""),
        "pushed string rendered: {}",
        scripts[0]
    );
    // The shared writer carries the script text
    // into the document XML (CDATA Actionscript).
    let xml = flex_xfl::write::document_to_xml(&export.document);
    assert!(
        xml.contains("hello from frame"),
        "writer emits script: {xml}"
    );
}

#[test]
fn sprite_do_init_action_becomes_initclip_script() {
    // DefineSprite 2 (one ShowFrame), a top-level
    // DoInitAction for sprite 2, and a placement
    // on the main timeline.
    let mut sprite_payload = Vec::new();
    sprite_payload.extend(2_u16.to_le_bytes());
    sprite_payload.extend(1_u16.to_le_bytes());
    sprite_payload.extend(tag(1, &[]));
    sprite_payload.extend(tag(0, &[]));

    let mut init_payload = Vec::new();
    init_payload.extend(2_u16.to_le_bytes());
    init_payload.extend_from_slice(&trace_actions("clip init"));

    let mut placed = vec![0x02];
    placed.extend(1_u16.to_le_bytes());
    placed.extend(2_u16.to_le_bytes());

    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &sprite_payload),
        (59, &init_payload),
        (26, &placed),
    ]);
    let export = convert(&bytes);
    let symbol = export
        .symbols
        .iter()
        .find(|(_, s)| s.name.as_deref() == Some("Movie Clips/Symbol 2"))
        .map(|(_, s)| s)
        .expect("sprite symbol exported");
    let timeline = symbol.timeline.as_ref().expect("sprite timeline present");
    let scripts = script_texts(timeline);
    assert_eq!(scripts.len(), 1, "one initclip script frame: {scripts:?}");
    assert!(
        scripts[0].starts_with("#initclip"),
        "initclip opens the script: {}",
        scripts[0]
    );
    assert!(scripts[0].contains("trace"), "trace call: {}", scripts[0]);
    assert!(
        scripts[0].contains("\"clip init\""),
        "init string rendered: {}",
        scripts[0]
    );
    assert!(
        scripts[0].contains("#endinitclip"),
        "initclip closes the script: {}",
        scripts[0]
    );
}
