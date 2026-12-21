// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script-seam tests:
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

fn script_texts(timeline: &ash_xfl::Timeline) -> Vec<String> {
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
    let xml = ash_xfl::write::document_to_xml(&export.document);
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

// ---- S2: button/clip instance <Actionscript> ----

fn bytes_range(bytes: Vec<u8>) -> ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange {
    ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(bytes))
}

fn placed_instance(
    export: &ffdec_lib::flash::xfl::converter::XflExport,
) -> &ash_xfl::TimelineElement {
    export.document.timelines[0]
        .layers
        .iter()
        .flat_map(|l| &l.frames)
        .flat_map(|f| &f.elements)
        .find(|e| e.kind == ash_xfl::ElementKind::SymbolInstance)
        .unwrap_or_else(|| panic!("placed symbol instance present"))
}

#[test]
fn define_button2_cond_action_becomes_instance_actionscript() {
    use ffdec_lib::flash::tags::define_button2_tag::DefineButton2Tag;
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
    use ffdec_lib::flash::types::button_cond_action::ButtonCondAction;

    let mut action = ButtonCondAction::new();
    action.is_last = true;
    action.cond_over_up_to_over_down = true;
    action.action_bytes = bytes_range(trace_actions("btn2 press"));
    let mut button = DefineButton2Tag::new();
    button.button_id = 5;
    button.actions = vec![action];
    let payload = ResolvedTag::DefineButton2(button)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("button2 payload serializes: {e:?}"));

    let mut placed = vec![0x02];
    placed.extend(1_u16.to_le_bytes());
    placed.extend(5_u16.to_le_bytes());
    let bytes = swf_with_tags(&[(69, AS2_ATTRIBUTES), (34, &payload), (26, &placed)]);
    let export = convert(&bytes);
    let element = placed_instance(&export);
    let script = element
        .button_actionscript
        .as_deref()
        .unwrap_or_else(|| panic!("button actionscript present: {element:?}"));
    assert!(script.contains("on(press)"), "cond header: {script}");
    assert!(script.contains("trace"), "trace call: {script}");
    assert!(
        script.contains("\"btn2 press\""),
        "string rendered: {script}"
    );
}

#[test]
fn define_button1_actions_wrap_on_press() {
    use ffdec_lib::flash::tags::define_button_tag::DefineButtonTag;
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

    let mut button = DefineButtonTag::new();
    button.button_id = 6;
    button.action_bytes = bytes_range(trace_actions("btn1"));
    let payload = ResolvedTag::DefineButton(button)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("button1 payload serializes: {e:?}"));

    let mut placed = vec![0x02];
    placed.extend(1_u16.to_le_bytes());
    placed.extend(6_u16.to_le_bytes());
    let bytes = swf_with_tags(&[(69, AS2_ATTRIBUTES), (7, &payload), (26, &placed)]);
    let export = convert(&bytes);
    let element = placed_instance(&export);
    let script = element
        .button_actionscript
        .as_deref()
        .unwrap_or_else(|| panic!("button1 actionscript present: {element:?}"));
    // The AST printer's canonical newline is `\n` (the old
    // genco AS2 layout used `\r\n`): formatting-only change.
    assert!(
        script.starts_with("on(press){\n"),
        "v1 wrap opens on(press): {script:?}"
    );
    assert!(script.contains("\"btn1\""), "string rendered: {script}");
    assert!(script.ends_with('}'), "v1 wrap closes: {script:?}");
}

#[test]
fn placement_clip_actions_become_clip_actionscript() {
    use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
    use ffdec_lib::flash::types::clip_actions::ClipActions;
    use ffdec_lib::flash::types::clip_event_flags::ClipEventFlags;

    // Sprite 2 with one ShowFrame.
    let mut sprite_payload = Vec::new();
    sprite_payload.extend(2_u16.to_le_bytes());
    sprite_payload.extend(1_u16.to_le_bytes());
    sprite_payload.extend(tag(1, &[]));
    sprite_payload.extend(tag(0, &[]));

    // One load-event record + clear terminator, in
    // the port reader's 16-bit flags layout. The
    // fixture SWF is v10, so records_data carries
    // the 2-byte v6+ all-flags tail that
    // `ClipActions::records` skips (the tag reader
    // does not consume it from the stream) plus the
    // per-record v6+ flags tail after each record's
    // 16-bit flags (`read_record_flags`).
    let actions = trace_actions("clip load");
    let mut records = vec![0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
    records.extend(u32::try_from(actions.len()).unwrap_or(0).to_le_bytes());
    records.extend_from_slice(&actions);
    records.extend([0x00, 0x00, 0x00, 0x00]);
    let flags = ClipEventFlags {
        clip_event_load: true,
        ..Default::default()
    };
    let clip_actions = ClipActions {
        reserved: 0,
        all_event_flags: flags,
        records_data: bytes_range(records),
    };
    let mut place = PlaceObject2Tag::new();
    place.place_flag_has_character = true;
    place.place_flag_has_clip_actions = true;
    place.depth = 1;
    place.character_id = 2;
    place.clip_actions = Some(clip_actions);
    let place_payload = ResolvedTag::PlaceObject2(place)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("placement serializes: {e:?}"));

    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &sprite_payload),
        (26, &place_payload),
    ]);
    let export = convert(&bytes);
    let element = placed_instance(&export);
    let script = element
        .clip_actionscript
        .as_deref()
        .unwrap_or_else(|| panic!("clip actionscript present: {element:?}"));
    assert!(
        script.contains("onClipEvent(load)"),
        "clip header: {script}"
    );
    assert!(script.contains("trace"), "trace call: {script}");
    assert!(
        script.contains("\"clip load\""),
        "string rendered: {script}"
    );
}

#[test]
fn empty_sprite_initclip_becomes_class_script_file() {
    // Empty sprite 2 (no sub-tags) with a
    // DoInitAction and a __Packages. export name:
    // Java writes scripts/com/example/Foo.as
    // (XFLConverter.java:6325-6360).
    let mut sprite_payload = Vec::new();
    sprite_payload.extend(2_u16.to_le_bytes());
    sprite_payload.extend(1_u16.to_le_bytes());
    sprite_payload.extend(tag(0, &[]));

    let mut init_payload = Vec::new();
    init_payload.extend(2_u16.to_le_bytes());
    init_payload.extend_from_slice(&trace_actions("class init"));

    let mut exports = Vec::new();
    exports.extend(1_u16.to_le_bytes());
    exports.extend(2_u16.to_le_bytes());
    exports.extend_from_slice(b"__Packages.com.example.Foo\0");

    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &sprite_payload),
        (59, &init_payload),
        (56, &exports),
    ]);
    let export = convert(&bytes);
    let (_, content) = export
        .extra_files
        .iter()
        .find(|(path, _)| path == "scripts/com/example/Foo.as")
        .unwrap_or_else(|| {
            panic!(
                "class script file written: {:?}",
                export
                    .extra_files
                    .iter()
                    .map(|(p, _)| p)
                    .collect::<Vec<_>>()
            )
        });
    let text = String::from_utf8_lossy(content);
    assert!(text.contains("trace"), "trace call: {text}");
    assert!(text.contains("\"class init\""), "string rendered: {text}");
}
