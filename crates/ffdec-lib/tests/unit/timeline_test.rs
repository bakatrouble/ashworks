// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-52 tests: Timeline.initialize
//! walk over a hand-built minimal SWF.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::timeline::{Timeline, build_timeline};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    // SWF wire order (Java `Tag.getHeader`):
    // word = (id << 6) | length, little-endian.
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn wrap_swf(body: &[u8], frame_count: u16) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(frame_count.to_le_bytes());
    out.extend(body);
    out
}

fn minimal_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    // SetBackgroundColor (9): RGB ff0000.
    body.extend(tag_header(9, 3));
    body.extend([0xFF, 0x00, 0x00]);
    // PlaceObject2 (26): flags char+matrix,
    // depth 5, character 1, identity matrix.
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    // ShowFrame (1).
    body.extend(tag_header(1, 0));
    // FrameLabel (43): "start", anchor 0.
    let mut label = b"start\0".to_vec();
    label.push(0);
    body.extend(tag_header(43, label.len()));
    body.extend(label);
    // PlaceObject2 with move flag, depth 5.
    let mut po2: Vec<u8> = vec![0x01];
    po2.extend(5_u16.to_le_bytes());
    body.extend(tag_header(26, po2.len()));
    body.extend(po2);
    // ShowFrame (1), End (0).
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    wrap_swf(&body, 2)
}

#[test]
fn timeline_builds_frames_labels_and_layers() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    assert_eq!(timeline.get_frame_count(), 2, "{timeline:?}");
    assert_eq!(timeline.get_real_frame_count(), 2, "{timeline:?}");
    let frame0 = timeline.get_frame(0).expect("frame 0");
    let state = frame0.layer(5).expect("depth 5 layer");
    assert_eq!(state.character_id, 1, "{state:?}");
    assert!(state.key, "{state:?}");
    let frame1 = timeline.get_frame(1).expect("frame 1");
    assert_eq!(frame1.labels, vec!["start".to_string()], "{frame1:?}");
    assert_eq!(timeline.get_frame_with_label("start"), 1, "{timeline:?}");
    assert_eq!(timeline.get_frame_with_label("missing"), -1, "{timeline:?}");
    assert!(timeline.get_max_depth() >= 5, "{timeline:?}");
    // Depth 5 stays full through frame 1, so
    // the last-full-frame record is 1.
    assert_eq!(timeline.depth_max_frame.get(&5), Some(&1), "{timeline:?}");
}

#[test]
fn timeline_place_object4_amf_data_bytes_extracted() {
    // PlaceObject4 (94): character flag, depth 5,
    // character 1, AMF3 string "x" tail (the typed
    // value re-encodes into DepthState byte[]).
    let mut body: Vec<u8> = Vec::new();
    let mut po4: Vec<u8> = vec![0x02, 0x00];
    po4.extend(5_u16.to_le_bytes());
    po4.extend(1_u16.to_le_bytes());
    po4.extend([0x06, 0x03, b'x']);
    body.extend(tag_header(94, po4.len()));
    body.extend(po4);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let out = wrap_swf(&body, 1);
    let swf = Swf::from_bytes(&out).expect("PlaceObject4 SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    let frame0 = timeline.get_frame(0).expect("frame 0");
    let state = frame0.layer(5).expect("depth 5 layer");
    assert_eq!(state.amf_data, Some(vec![0x06, 0x03, b'x']), "{state:?}");
}

#[test]
fn sound_stream_head_ranges_and_mp3_bitrate_probe() {
    use ffdec_lib::flash::tags::base::sound_stream_head_type_tag::SoundStreamHeadTypeTag;
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

    // SoundStreamHead (18): rate 44100, 16-bit,
    // stereo, MP3; sample count 1024; latency 0.
    // Blocks carry an MPEG1 LayerIII 320 kbps
    // frame header (FF FB E0 00).
    let mut body: Vec<u8> = Vec::new();
    let mut head: Vec<u8> = vec![0x3C, 0x80];
    head.extend(1024_u16.to_le_bytes());
    head.extend(0_u16.to_le_bytes());
    body.extend(tag_header(18, head.len()));
    body.extend(head);
    let mut block: Vec<u8> = vec![0xFF, 0xFB, 0xE0, 0x00];
    block.extend([0_u8; 12]);
    for _ in 0..2 {
        body.extend(tag_header(19, block.len()));
        body.extend(&block);
        body.extend(tag_header(1, 0));
    }
    body.extend(tag_header(0, 0));

    let out = wrap_swf(&body, 2);
    let swf = Swf::from_bytes(&out).expect("sound stream SWF parses");
    let head_tag = swf
        .tags
        .iter()
        .find_map(|tag| match tag {
            ResolvedTag::SoundStreamHead(head) => Some(head),
            _ => None,
        })
        .expect("stream head present");
    let ranges = head_tag.get_ranges(&swf);
    assert_eq!(ranges.len(), 1, "one assembled range: {ranges:?}");
    assert_eq!(ranges[0].start_frame, 0, "{ranges:?}");
    assert_eq!(ranges[0].end_frame, 1, "{ranges:?}");
    assert_eq!(ranges[0].blocks.len(), 2, "{ranges:?}");
    assert!(
        head_tag.is_mp3_higher_than_160_kbps(&swf),
        "320 kbps first frame exceeds the 160 kbps gate"
    );
}

#[test]
#[allow(
    clippy::cognitive_complexity,
    reason = "four variant branches pinned in one fixture"
)]
fn depth_state_to_place_object_tag_variants() {
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
    use ffdec_lib::flash::timeline::depth_state::DepthState;
    use ffdec_lib::flash::types::rgba::Rgba;

    // PO2-sourced state synthesizes PO2.
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    let state = timeline
        .get_frame(0)
        .expect("frame 0")
        .layer(5)
        .expect("depth 5");
    match state.to_place_object_tag(5) {
        ResolvedTag::PlaceObject2(place) => {
            assert_eq!(place.depth, 5);
            assert_eq!(place.character_id, 1);
            assert!(place.place_flag_has_character);
            assert!(place.place_flag_has_matrix);
            assert!(!place.place_flag_move);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }

    // PO3 synthesis derives flags from presence
    // (Java parts ctor) and always-present
    // cache/visible.
    let state3 = DepthState {
        min_place_object_num: 3,
        character_id: -1,
        class_name: Some("Foo".to_string()),
        ratio: 100,
        instance_name: Some("inst".to_string()),
        clip_depth: 9,
        blend_mode: 2,
        cache_as_bitmap_flag: true,
        is_visible: false,
        back_ground_color: Some(Rgba::new(1, 2, 3, 255)),
        has_image: true,
        ..DepthState::default()
    };
    match state3.to_place_object_tag(7) {
        ResolvedTag::PlaceObject3(place) => {
            assert_eq!(place.depth, 7);
            assert!(place.place_flag_has_class_name);
            assert!(!place.place_flag_has_character);
            assert_eq!(place.name.as_deref(), Some("inst"));
            assert!(place.place_flag_has_ratio);
            assert!(place.place_flag_has_clip_depth);
            assert_eq!(place.blend_mode, 2);
            assert!(place.place_flag_has_cache_as_bitmap);
            assert_eq!(place.bitmap_cache, 1);
            assert!(place.place_flag_has_visible);
            assert_eq!(place.visible, 0);
            assert!(place.place_flag_opaque_background);
            assert!(place.place_flag_has_image);
            assert!(!place.place_flag_move);
        }
        other => panic!("expected PlaceObject3, got {other:?}"),
    }

    // PO4 synthesis drops amfData (Java null
    // literal, DepthState.java:286).
    let state4 = DepthState {
        min_place_object_num: 4,
        character_id: 3,
        amf_data: Some(vec![1, 2, 3]),
        ..DepthState::default()
    };
    match state4.to_place_object_tag(2) {
        ResolvedTag::PlaceObject4(place) => {
            assert_eq!(place.depth, 2);
            assert!(place.amf_data.is_none(), "PO4 synthesis drops amfData");
        }
        other => panic!("expected PlaceObject4, got {other:?}"),
    }

    // PO1 synthesis falls back to identity matrix.
    let state1 = DepthState {
        min_place_object_num: 1,
        character_id: 4,
        ..DepthState::default()
    };
    match state1.to_place_object_tag(1) {
        ResolvedTag::PlaceObject(place) => {
            assert_eq!(place.character_id, 4);
            assert_eq!(place.depth, 1);
            assert_eq!((place.matrix.translate_x, place.matrix.translate_y), (0, 0));
        }
        other => panic!("expected PlaceObject, got {other:?}"),
    }
}

#[test]
fn scene_frame_generation_offsets_and_bounds() {
    use ffdec_lib::flash::timeline::Scene;

    let scene = Scene::new(2, 4, "Scene 2".to_string());
    assert_eq!(scene.get_scene_frame_count(), 3);
    let first = scene.get_scene_frame(0).expect("first scene frame");
    assert_eq!(first.real_frame_index, 2);
    assert_eq!(first.get_scene_frame_index(), 0);
    assert_eq!(first.to_string(), "scene frame 1");
    let last = scene.get_scene_frame(2).expect("last scene frame");
    assert_eq!(last.real_frame_index, 4);
    assert_eq!(last.get_scene_frame_index(), 2);
    assert!(scene.get_scene_frame(3).is_none(), "past end is None");
    assert!(scene.get_scene_frame(-1).is_none(), "negative is None");

    // Frame lookup resolves through the timeline.
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    let main_scene = Scene::new(0, 1, "Scene 1".to_string());
    let sf = main_scene.get_scene_frame(0).expect("frame 0 scene frame");
    assert!(sf.frame(&timeline).is_some(), "frame 0 resolves");
}

fn button_swf(record_byte: u8) -> Vec<u8> {
    // DefineButton (7): id 20, one record
    // (character 1, depth 5, identity matrix)
    // when record_byte != 0, end record.
    let mut body: Vec<u8> = Vec::new();
    let mut button: Vec<u8> = 20_u16.to_le_bytes().to_vec();
    if record_byte != 0 {
        button.push(record_byte);
        button.extend(1_u16.to_le_bytes());
        button.extend(5_u16.to_le_bytes());
        button.push(0x00); // MATRIX: no scale/rotate/translate
    }
    button.push(0x00); // end record
    body.extend(tag_header(7, button.len()));
    body.extend(button);
    // PlaceObject2 depth 5 char 1 + matrix, frames 0..1.
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));
    wrap_swf(&body, 2)
}

#[test]
fn button_empty_frames_and_depth_max_frame_buttons() {
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

    // Up-state-only record (flags byte 0x01):
    // over/down/hit are empty.
    let swf = Swf::from_bytes(&button_swf(0x01)).expect("button SWF parses");
    let ResolvedTag::DefineButton(button) =
        swf.get_character(20).expect("button character present")
    else {
        panic!("character 20 is not a button");
    };
    let empty = button.get_empty_frames();
    assert_eq!(
        empty,
        std::collections::HashSet::from([1, 2, 3]),
        "{empty:?}"
    );
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 20);
    assert_eq!(timeline.depth_max_frame.get(&5), Some(&1), "{timeline:?}");
    assert_eq!(
        timeline.depth_max_frame_buttons.get(&5),
        Some(&0),
        "button map skips empty frames 1..3: {timeline:?}"
    );

    // No records: every state empty, no entries.
    let swf2 = Swf::from_bytes(&button_swf(0x00)).expect("empty button parses");
    let ResolvedTag::DefineButton(button2) =
        swf2.get_character(20).expect("button character present")
    else {
        panic!("character 20 is not a button");
    };
    assert_eq!(button2.get_empty_frames().len(), 4);
    let timeline2: Timeline = build_timeline(&swf2, &swf2.tags, 20);
    assert!(
        !timeline2.depth_max_frame_buttons.contains_key(&5),
        "all frames empty: {timeline2:?}"
    );
}

#[test]
fn as2_packages_flatten_named_and_default() {
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

    let mut body: Vec<u8> = Vec::new();
    let push = |body: &mut Vec<u8>, id: u16, payload: &[u8]| {
        body.extend(tag_header(id, payload.len()));
        body.extend_from_slice(payload);
    };
    for sprite_id in [20_u16, 21] {
        let mut sprite: Vec<u8> = sprite_id.to_le_bytes().to_vec();
        sprite.extend(1_u16.to_le_bytes());
        sprite.extend(tag_header(1, 0));
        sprite.extend(tag_header(0, 0));
        push(&mut body, 39, &sprite);
    }
    // SymbolClass (56): two exports.
    let mut symbols: Vec<u8> = 2_u16.to_le_bytes().to_vec();
    for (id, name) in [(20_u16, "__Packages.a.b.MyClass"), (21, "Solo")] {
        symbols.extend(id.to_le_bytes());
        symbols.extend_from_slice(name.as_bytes());
        symbols.push(0);
    }
    push(&mut body, 56, &symbols);
    // DoInitAction (59): spriteId + End action.
    for sprite_id in [20_u16, 21] {
        let mut init: Vec<u8> = sprite_id.to_le_bytes().to_vec();
        init.push(0x00);
        push(&mut body, 59, &init);
    }
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));
    let out = wrap_swf(&body, 1);
    let swf = Swf::from_bytes(&out).expect("AS2 packages SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    let root = &timeline.as2_root_package;
    let named = root.sub_packages.get("__Packages").expect("__Packages pkg");
    let flat = named.sub_packages.get("a.b").expect("flat a.b pkg");
    assert!(flat.flat, "flattened package flagged flat: {flat:?}");
    let script = flat.scripts.get("MyClass").expect("MyClass script");
    match script {
        ResolvedTag::DoInitAction(init) => assert_eq!(init.sprite_id, 20),
        other => panic!("expected DoInitAction, got {other:?}"),
    }
    let default_pkg = root
        .sub_packages
        .get("<default package>")
        .expect("default package");
    assert!(default_pkg.is_default_package());
    let solo = default_pkg.scripts.get("Solo").expect("Solo script");
    match solo {
        ResolvedTag::DoInitAction(init) => assert_eq!(init.sprite_id, 21),
        other => panic!("expected DoInitAction, got {other:?}"),
    }
}

#[test]
fn cyclic_characters_mutual_self_and_acyclic_sprites() {
    // Sprite 1 places 2, sprite 2 places 1 (mutual
    // cycle), sprite 3 places itself, sprite 4
    // places 3 (into a cycle it is not part of),
    // sprite 5 places nothing. FLEX-271: the
    // adjacency scan must keep the original
    // `cyclic_characters` reachability result.
    fn place(char_id: u16) -> Vec<u8> {
        // PlaceObject2 (26): flags char+matrix,
        // depth 1, character `char_id`, identity.
        let mut po: Vec<u8> = vec![0x06];
        po.extend(1_u16.to_le_bytes());
        po.extend(char_id.to_le_bytes());
        po.extend([0x00, 0x01, 0x00]);
        let mut out = tag_header(26, po.len());
        out.extend(po);
        out
    }
    fn sprite(id: u16, placed: &[u16]) -> Vec<u8> {
        let mut payload: Vec<u8> = Vec::new();
        payload.extend(id.to_le_bytes());
        payload.extend(1_u16.to_le_bytes());
        for char_id in placed {
            payload.extend(place(*char_id));
        }
        payload.extend(tag_header(1, 0));
        payload.extend(tag_header(0, 0));
        let mut out = tag_header(39, payload.len());
        out.extend(payload);
        out
    }
    let mut body: Vec<u8> = Vec::new();
    body.extend(sprite(1, &[2]));
    body.extend(sprite(2, &[1]));
    body.extend(sprite(3, &[3]));
    body.extend(sprite(4, &[3]));
    body.extend(sprite(5, &[]));
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let out = wrap_swf(&body, 1);
    let swf = Swf::from_bytes(&out).expect("cyclic SWF parses");
    let cyclic = ffdec_lib::flash::timeline::builder::cyclic_characters(&swf);
    assert_eq!(
        cyclic,
        [1, 2, 3]
            .into_iter()
            .collect::<std::collections::HashSet<_>>(),
        "mutual + self cycles only: {cyclic:?}"
    );
    // Repeated timeline builds use the cached set
    // and keep building (FLEX-271 once-per-Swf scan).
    let timeline = build_timeline(&swf, &swf.tags, 0);
    assert_eq!(timeline.get_frame_count(), 1);
    let again = ffdec_lib::flash::timeline::builder::cyclic_characters(&swf);
    assert_eq!(again, cyclic);
}
