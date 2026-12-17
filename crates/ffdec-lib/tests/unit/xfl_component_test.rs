// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice G tests (FLEX-157 lane=xfl): AS3/AS2
//! component matching, component-instance
//! markers, collection serialization, and
//! Smart Clip runtime signatures.
//!
//! Deferred seams asserted by absence later:
//! initializer analysis (definition defaults
//! always render) and compiled/legacy AS2
//! registration matching.

use std::collections::BTreeMap;

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::flash::xfl::as2_component_converter::As2State;
use ffdec_lib::flash::xfl::component_collection::CollectionResult;
use ffdec_lib::flash::xfl::component_converter::ComponentState;
use ffdec_lib::flash::xfl::component_definition::ComponentParameter;
use ffdec_lib::flash::xfl::export::convert_swf;
use ffdec_lib::flash::xfl::smart_clip_runtime::SmartClipRuntime;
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
        // Long-form header: length field 0x3F + u32 length.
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

fn define_sprite(id: u16, inner: &[(u16, &[u8])]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend(id.to_le_bytes());
    payload.extend(1_u16.to_le_bytes());
    for (tid, data) in inner {
        payload.extend(tag(*tid, data));
    }
    payload.extend(tag(0, &[]));
    payload
}

fn symbol_class(entries: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend(u16::try_from(entries.len()).unwrap_or(0).to_le_bytes());
    for (id, class) in entries {
        payload.extend(id.to_le_bytes());
        payload.extend_from_slice(class.as_bytes());
        payload.push(0);
    }
    payload
}

fn export_assets(entries: &[(u16, &str)]) -> Vec<u8> {
    symbol_class(entries)
}

fn place_object2(character_id: u16, depth: u16) -> Vec<u8> {
    let mut payload = vec![0x02];
    payload.extend(depth.to_le_bytes());
    payload.extend(character_id.to_le_bytes());
    payload
}

const AS3_ATTRIBUTES: &[u8] = &[0x08, 0x00, 0x00, 0x00];
const AS2_ATTRIBUTES: &[u8] = &[0x00, 0x00, 0x00, 0x00];

fn as3_button_swf() -> Vec<u8> {
    // Button sprite (id 2) plus its required
    // skin classes (ids 3, 4) so the embedded
    // definition matches (Java ComponentConverter
    // required-classes gate).
    let button = define_sprite(2, &[(1, &[])]);
    let skin_a = define_sprite(3, &[(1, &[])]);
    let skin_b = define_sprite(4, &[(1, &[])]);
    let classes = symbol_class(&[
        (2, "fl.controls.Button"),
        (3, "BackButtonNormal"),
        (4, "BackButtonOver"),
    ]);
    let placed = place_object2(2, 1);
    swf_with_tags(&[
        (69, AS3_ATTRIBUTES),
        (39, &button),
        (39, &skin_a),
        (39, &skin_b),
        (76, &classes),
        (26, &placed),
    ])
}

#[test]
fn as3_component_matches_and_renders_payload() {
    let swf = Swf::from_bytes(&as3_button_swf()).expect("probe SWF parses");
    let state = ComponentState::collect(&swf);
    assert!(state.is_component(2), "Button sprite must match: {state:?}");
    assert!(!state.is_component(3), "skin sprite is not a component");

    let export = convert_swf(&swf, XflExportSettings::default(), FlaVersion::Cs6, "probe")
        .expect("CS6 AS3 conversion succeeds");
    let symbol = &export
        .symbols
        .iter()
        .find(|(_, s)| s.symbol_type == flex_xfl::SymbolType::Component)
        .expect("a component symbol is emitted")
        .1;
    assert_eq!(
        symbol
            .raw_attrs
            .get("actionscriptClass")
            .map(String::as_str),
        Some("fl.controls.Button")
    );
    let params = symbol
        .parameters_xml
        .as_deref()
        .expect("component parameters XML present");
    assert!(
        params.contains("<property id=\"label\">"),
        "label parameter rendered: {params}"
    );
    assert!(
        params.contains("defaultValue=\"Label\""),
        "definition default rendered: {params}"
    );

    // The placed instance renders as a component
    // instance with a uniqueID and parameter XML.
    let element = export
        .document
        .timelines
        .iter()
        .flat_map(|t| &t.layers)
        .flat_map(|l| &l.frames)
        .flat_map(|f| &f.elements)
        .find(|e| e.raw_attrs.contains_key("componentInstance"))
        .expect("component instance element present");
    assert_eq!(
        element
            .raw_attrs
            .get("componentInstance")
            .map(String::as_str),
        Some("true")
    );
    assert!(
        element
            .raw_attrs
            .get("uniqueID")
            .is_some_and(|v| !v.is_empty()),
        "uniqueID assigned: {:?}",
        element.raw_attrs
    );
    let xml = element
        .raw_attrs
        .get("parametersAsXML")
        .expect("parametersAsXML present");
    assert!(xml.contains("property id=\"enabled\""), "{xml}");
}

#[test]
fn as2_noncompiled_component_matches_by_export_name() {
    // BackButton (compiled=false) matched by
    // export name when its required skin export
    // names are present (Java As2ComponentConverter
    // non-compiled branch).
    let placed_inner = place_object2(3, 1);
    let back = define_sprite(2, &[(26, &placed_inner), (1, &[])]);
    let skin = define_sprite(3, &[(1, &[])]);
    let exports = export_assets(&[
        (2, "BackButton"),
        (3, "BackButtonNormal"),
        (4, "BackButtonOver"),
        (5, "BackButtonDown"),
        (6, "BackButtonDisabled"),
    ]);
    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &back),
        (39, &skin),
        (56, &exports),
    ]);
    let swf = Swf::from_bytes(&bytes).expect("probe SWF parses");
    let state = As2State::collect(&swf);
    assert!(
        state.is_component(2),
        "BackButton must match by export name: {state:?}"
    );
    let definition = state.definition(2).expect("matched definition present");
    assert_eq!(definition.name, "BackButton");

    // MX2004 accepts the AS2 SWF; the symbol is
    // emitted as a component with payload.
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("MX2004 conversion succeeds");
    assert!(
        export
            .symbols
            .iter()
            .any(|(_, s)| s.symbol_type == flex_xfl::SymbolType::Component),
        "AS2 component symbol emitted: {:?}",
        export.symbols
    );
}

#[test]
fn smart_clip_signatures_stable_for_identical_sprites() {
    let action_a: &[u8] = &[0x01, 0x02, 0x03];
    let action_b: &[u8] = &[0x01, 0x02, 0x04];
    let sprite_a = define_sprite(2, &[(12, action_a), (1, &[])]);
    let sprite_b = define_sprite(3, &[(12, action_a), (1, &[])]);
    let sprite_c = define_sprite(4, &[(12, action_b), (1, &[])]);
    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &sprite_a),
        (39, &sprite_b),
        (39, &sprite_c),
    ]);
    let swf = Swf::from_bytes(&bytes).expect("probe SWF parses");
    let runtime = SmartClipRuntime::new(&swf);
    let signature = |id: i32| {
        let ResolvedTag::DefineSprite(sprite) =
            swf.get_character(id).expect("sprite character present")
        else {
            panic!("character {id} is not a sprite");
        };
        runtime.signature(sprite)
    };
    assert_eq!(signature(2), signature(3), "identical scripts match");
    assert_ne!(signature(2), signature(4), "different scripts differ");
    assert!(!signature(2).is_empty(), "scripted sprite has a signature");
}

/// PlaceObject2 payload carrying one
/// `onClipEvent(load)` record with the given
/// action bytes (v6+ tail layout the port
/// reader expects: records_data keeps the
/// 2-byte all-flags tail, then flags+tail,
/// size, bytes, clear-flag terminator).
fn place_with_clip_action(action_bytes: &[u8]) -> Vec<u8> {
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;
    use ffdec_lib::flash::types::clip_actions::ClipActions;
    use ffdec_lib::flash::types::clip_event_flags::ClipEventFlags;

    let mut records_data: Vec<u8> = vec![0, 0]; // all-flags tail
    records_data.extend([0x00, 0x01]); // load flag (0x0100 LE)
    records_data.extend([0, 0]); // record tail
    records_data.extend(u32::try_from(action_bytes.len()).unwrap_or(0).to_le_bytes());
    records_data.extend_from_slice(action_bytes);
    records_data.extend([0, 0, 0, 0]); // clear-flag terminator
    let mut place = PlaceObject2Tag::new();
    place.place_flag_has_character = true;
    place.place_flag_has_clip_actions = true;
    place.depth = 1;
    place.character_id = 1;
    place.clip_actions = Some(ClipActions {
        reserved: 0,
        all_event_flags: ClipEventFlags {
            clip_event_load: true,
            ..ClipEventFlags::default()
        },
        records_data: ByteArrayRange::new(records_data.into()),
    });
    ResolvedTag::PlaceObject2(place)
        .get_data_bytes(10)
        .unwrap_or_else(|e| panic!("clip placement serializes: {e:?}"))
}

#[test]
fn smart_clip_signatures_include_clip_actions() {
    let sprite_a = define_sprite(2, &[(26, &place_with_clip_action(&[1, 2, 3])), (1, &[])]);
    let sprite_b = define_sprite(3, &[(26, &place_with_clip_action(&[1, 2, 4])), (1, &[])]);
    let sprite_c = define_sprite(4, &[(26, &place_with_clip_action(&[1, 2, 3])), (1, &[])]);
    let bytes = swf_with_tags(&[
        (69, AS2_ATTRIBUTES),
        (39, &sprite_a),
        (39, &sprite_b),
        (39, &sprite_c),
    ]);
    let swf = Swf::from_bytes(&bytes).expect("probe SWF parses");
    let runtime = SmartClipRuntime::new(&swf);
    let signature = |id: i32| {
        let ResolvedTag::DefineSprite(sprite) =
            swf.get_character(id).expect("sprite character present")
        else {
            panic!("character {id} is not a sprite");
        };
        runtime.signature(sprite)
    };
    assert_eq!(signature(2), signature(4), "identical clip actions match");
    assert_ne!(
        signature(2),
        signature(3),
        "differing clip-action bytes differ"
    );
    assert!(
        !signature(2).is_empty(),
        "clip-action sprite has a signature"
    );
}

#[test]
fn needed_ids_include_sprite_sound_and_video_refs() {
    use ffdec_lib::flash::xfl::component_library::needed_ids;

    // StartSound (id 15): soundId 9 + zero
    // SOUNDINFO; VideoFrame (id 61): streamId
    // 11, frameNum 1, one data byte.
    let start_sound: &[u8] = &[9, 0, 0, 0, 0];
    let video_frame: &[u8] = &[11, 0, 1, 0, 0xFF];
    let sprite = define_sprite(2, &[(15, start_sound), (61, video_frame), (1, &[])]);
    let bytes = swf_with_tags(&[(69, AS2_ATTRIBUTES), (39, &sprite)]);
    let swf = Swf::from_bytes(&bytes).expect("probe SWF parses");
    let ResolvedTag::DefineSprite(tag) = swf.get_character(2).expect("sprite character present")
    else {
        panic!("character 2 is not a sprite");
    };
    let needed = needed_ids(&swf, &ResolvedTag::DefineSprite(tag.clone()));
    assert!(needed.contains(&9), "StartSound dep collected: {needed:?}");
    assert!(needed.contains(&11), "VideoFrame dep collected: {needed:?}");
}

#[test]
fn collection_serialize_pins_cs6_format() {
    let schema = ComponentParameter {
        id: "dataProvider".to_string(),
        parameter_type: "Collection".to_string(),
        default_value: "fl.data.DataProvider, fl.controls.listClasses.CellRenderer, 5, 0, 0"
            .to_string(),
        attributes: BTreeMap::new(),
    };
    let mut row = BTreeMap::new();
    row.insert("label".to_string(), "One".to_string());
    row.insert("data".to_string(), "a,b".to_string());
    let result = CollectionResult {
        provider_class: "fl.data.DataProvider".to_string(),
        item_class: "fl.controls.listClasses.CellRenderer".to_string(),
        rows: vec![row],
    };
    let serialized = result.serialize(&schema).expect("collection serializes");
    assert!(
        serialized
            .starts_with("fl.data.DataProvider, fl.controls.listClasses.CellRenderer, 5, 2, "),
        "{serialized}"
    );
    assert!(
        serialized.contains("data, 5, , , label, 5, , , 1, "),
        "columns then row count: {serialized}"
    );
    assert!(
        serialized.contains("a&amp;#2C"),
        "comma escaped CS6-style: {serialized}"
    );

    // Empty rows keep the schema default verbatim.
    let empty = CollectionResult {
        rows: Vec::new(),
        ..result.clone()
    };
    assert_eq!(
        empty.serialize(&schema).as_deref(),
        Some(schema.default_value.as_str())
    );

    // Provider mismatch refuses serialization.
    let wrong = CollectionResult {
        provider_class: "other.Provider".to_string(),
        ..result
    };
    assert_eq!(wrong.serialize(&schema), None);
}
