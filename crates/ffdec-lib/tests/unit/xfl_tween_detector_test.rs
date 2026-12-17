// SPDX-License-Identifier: LGPL-3.0-or-later
//! ClassicTweenDetector / FilterTweenDetector
//! tests (lane=xfl): model-sample fits and a
//! converted-SWF integration check. Motion-
//! object fitting is a deferred slice.

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::classic_tween_detector::{apply_classic_tweens, detect_ranges};
use ffdec_lib::flash::xfl::classic_tween_fit::native_sin;
use ffdec_lib::flash::xfl::export::convert_swf;
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings};
use flex_xfl::{
    BlurData, ElementKind, FilterEntry, FilterKind, Frame, Matrix2d, RawAttrs, TimelineElement,
};

fn f(i: usize) -> f64 {
    f64::from(u32::try_from(i).unwrap_or(0))
}

fn instance_frame(index: usize, matrix: Matrix2d, filters: Vec<FilterEntry>) -> Frame {
    Frame {
        index,
        duration: 1,
        tween_type: None,
        label: None,
        script: None,
        sound_envelope: Vec::new(),
        has_morph_hints: false,
        morph_hints: Vec::new(),
        stored_morph: None,
        motion_object: None,
        elements: vec![TimelineElement {
            kind: ElementKind::SymbolInstance,
            library_item_ref: Some("Symbol 1".to_string()),
            name: None,
            color: None,
            bitmap_item_ref: None,
            matrix: Some(matrix),
            child_names: Vec::new(),
            text_content: None,
            text: None,
            shape: None,
            filters,
            members: Vec::new(),
            raw_attrs: RawAttrs::new(),
        }],
        raw_attrs: RawAttrs::from([("keyMode".to_string(), "9728".to_string())]),
    }
}

fn translate_frame(index: usize, tx: f64) -> Frame {
    instance_frame(
        index,
        Matrix2d {
            tx,
            ..Matrix2d::default()
        },
        Vec::new(),
    )
}

#[test]
fn linear_translation_recovers_classic_tween() {
    let frames: Vec<Frame> = (0..4).map(|i| translate_frame(i, f(i) * 10.0)).collect();
    let ranges = detect_ranges(&frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    assert_eq!(ranges[0].start_position, 0);
    assert_eq!(ranges[0].end_position, 2);
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion"));
    assert_eq!(applied[0].duration, 3);
    assert_eq!(
        applied[0].raw_attrs.get("acceleration").map(String::as_str),
        Some("0")
    );
    assert_eq!(
        applied[0].raw_attrs.get("keyMode").map(String::as_str),
        Some("22017")
    );
    assert_eq!(applied[1].index, 3);
    assert_eq!(applied[1].tween_type, None);
}

#[test]
fn eased_translation_recovers_negative_acceleration() {
    // SWF progress ease +50: p(t) = t + 0.5*t*(1-t).
    let txs = [0.0, 34.375, 62.5, 84.375, 100.0];
    let frames: Vec<Frame> = txs
        .iter()
        .enumerate()
        .map(|(i, tx)| translate_frame(i, *tx))
        .collect();
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert_eq!(
        applied[0].raw_attrs.get("acceleration").map(String::as_str),
        Some("-50"),
        "Java returns -ease (ClassicTweenDetector.java:457): {applied:?}"
    );
}

#[test]
fn inconsistent_samples_stay_explicit() {
    let txs = [0.0, 10.0, 90.0, 100.0];
    let frames: Vec<Frame> = txs
        .iter()
        .enumerate()
        .map(|(i, tx)| translate_frame(i, *tx))
        .collect();
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert_eq!(applied.len(), 4, "{applied:?}");
    assert!(applied.iter().all(|f| f.tween_type.is_none()));
}

#[test]
fn instance_start_breaks_the_run() {
    let frames: Vec<Frame> = (0..4).map(|i| translate_frame(i, f(i) * 10.0)).collect();
    let starts: HashSet<i32> = HashSet::from([2]);
    let applied = apply_classic_tweens(frames, &starts, 100, 0.0, &HashMap::new());
    assert!(
        applied.iter().all(|f| f.tween_type.is_none()),
        "instance start at 2 splits runs below fit length: {applied:?}"
    );
}

#[test]
fn rotated_tween_recovers_with_auto_rotate() {
    let frames: Vec<Frame> = (0..4)
        .map(|i| {
            let degrees = f(i) * 10.0;
            let sin = native_sin(degrees);
            let cos = native_sin(90.0 - degrees);
            instance_frame(
                i,
                Matrix2d {
                    a: cos,
                    b: sin,
                    c: -sin,
                    d: cos,
                    tx: 0.0,
                    ty: 0.0,
                },
                Vec::new(),
            )
        })
        .collect();
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion"));
    assert_eq!(
        applied[0]
            .raw_attrs
            .get("motionTweenRotate")
            .map(String::as_str),
        Some("auto")
    );
}

#[test]
fn changing_filter_channels_reject_classic_fit() {
    let frames: Vec<Frame> = (0..4)
        .map(|i| {
            let filter = FilterEntry {
                kind: FilterKind::Blur(BlurData {
                    blur_x: Some(4.0 + f(i) * 2.0),
                    blur_y: Some(4.0),
                    quality: None,
                }),
                raw_attrs: RawAttrs::new(),
            };
            instance_frame(
                i,
                Matrix2d {
                    tx: f(i) * 10.0,
                    ..Matrix2d::default()
                },
                vec![filter],
            )
        })
        .collect();
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 0.0, &HashMap::new());
    assert!(
        applied.iter().all(|f| f.tween_type.is_none()),
        "changing filter channels stay explicit (fit rejects): {applied:?}"
    );
}

#[test]
fn quality_zero_disables_detection() {
    let frames: Vec<Frame> = (0..4).map(|i| translate_frame(i, f(i) * 10.0)).collect();
    let applied = apply_classic_tweens(frames, &HashSet::new(), 0, 0.0, &HashMap::new());
    assert_eq!(applied.len(), 4);
    assert!(applied.iter().all(|f| f.tween_type.is_none()));
}

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

#[test]
fn moving_sprite_instance_converts_to_classic_tween() {
    use ffdec_lib::flash::tags::define_sprite_tag::DefineSpriteTag;
    use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;
    use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
    use ffdec_lib::flash::types::matrix::Matrix;

    let mut sprite = DefineSpriteTag::new();
    sprite.sprite_id = 5;
    sprite.frame_count = 1;
    let sprite_payload = ResolvedTag::DefineSprite(sprite)
        .get_data_bytes(10)
        .expect("sprite payload serializes");

    let mut body: Vec<u8> = Vec::new();
    let push_tag = |body: &mut Vec<u8>, id: u16, payload: &[u8]| {
        body.extend(tag_header(id, payload.len()));
        body.extend_from_slice(payload);
    };
    push_tag(&mut body, 69, &[0, 0, 0, 0]);
    push_tag(&mut body, 39, &sprite_payload);
    for i in 0..4_i32 {
        let mut place = PlaceObject2Tag::new();
        place.place_flag_has_character = true;
        place.place_flag_has_matrix = true;
        place.place_flag_move = i > 0;
        place.depth = 1;
        place.character_id = 5;
        place.matrix = Some(Matrix {
            translate_x: i * 200,
            ..Matrix::default()
        });
        let payload = ResolvedTag::PlaceObject2(place)
            .get_data_bytes(10)
            .expect("placement payload serializes");
        push_tag(&mut body, 26, &payload);
        push_tag(&mut body, 1, &[]);
    }
    body.extend(tag_header(0, 0));

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(b"FWS");
    bytes.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    bytes.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    bytes.extend([0x08, 0x00]);
    bytes.extend(0x1800_u16.to_le_bytes());
    bytes.extend(4_u16.to_le_bytes());
    bytes.extend(body);

    let swf = Swf::from_bytes(&bytes).expect("tween probe SWF parses");
    let export = convert_swf(
        &swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "probe",
    )
    .expect("conversion succeeds");
    let tween_frames: Vec<&Frame> = export
        .document
        .timelines
        .iter()
        .flat_map(|t| &t.layers)
        .flat_map(|l| &l.frames)
        .filter(|f| f.tween_type.as_deref() == Some("motion"))
        .collect();
    assert_eq!(
        tween_frames.len(),
        1,
        "document: {:?}",
        export.document.timelines
    );
    assert_eq!(tween_frames[0].duration, 3);
    assert_eq!(
        tween_frames[0]
            .raw_attrs
            .get("acceleration")
            .map(String::as_str),
        Some("0")
    );
}

// ---- Slice E: motion-object fitting ----

use ffdec_lib::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};
use ffdec_lib::flash::xfl::preset_easing::{Family, progress as preset_progress};
use flex_xfl::InstanceColor;

#[test]
fn native_time_map_progress_pins() {
    let quad = NativeTimeMap::new(TimeMapType::Quadratic, 100);
    assert_eq!(quad.progress(0.5), 0.75);
    let dual = NativeTimeMap::new(TimeMapType::DualQuadratic, 100);
    assert_eq!(dual.progress(0.25), 0.375);
    assert_eq!(dual.progress(0.75), 0.625);
    let cubic = NativeTimeMap::new(TimeMapType::Cubic, 50);
    assert_eq!(cubic.progress(0.5), 0.6875);
    let spring = NativeTimeMap::new(TimeMapType::Spring, 1);
    assert_eq!(spring.progress(0.0), 0.0);
}

#[test]
fn preset_easing_pins() {
    assert_eq!(preset_progress(Family::Quad, 0, 0.5), 0.25);
    assert_eq!(preset_progress(Family::Quad, 1, 0.5), 0.75);
    assert_eq!(preset_progress(Family::Cubic, 0, 0.5), 0.125);
    assert_eq!(preset_progress(Family::Bounce, 2, 0.0), 0.0);
    assert_eq!(preset_progress(Family::Elastic, 1, 1.0), 1.0);
}

fn smoothstep_tx(t: f64) -> f64 {
    100.0 * (3.0 * t * t - 2.0 * t * t * t)
}

#[test]
fn smoothstep_translation_recovers_motion_object() {
    let frames: Vec<Frame> = (0..9)
        .map(|i| {
            translate_frame(
                i,
                smoothstep_tx(f64::from(u32::try_from(i).unwrap_or(0)) / 8.0),
            )
        })
        .collect();
    let registration = HashMap::from([("Symbol 1".to_string(), (0.5, 0.5))]);
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 24.0, &registration);
    assert_eq!(applied.len(), 1, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion object"));
    assert_eq!(applied[0].duration, 9);
    let mo = applied[0].motion_object.as_ref().expect("motion payload");
    // Smoothstep is an exact cubic Bezier [0,0,100,100]: the LS cubic
    // fit wins over DualQuadratic (Java fit order), so only the
    // mandatory first TimeMap is emitted.
    assert_eq!(mo.time_maps.len(), 1, "{mo:?}");
    let motion_x = mo
        .properties
        .iter()
        .find(|p| p.id == "Motion_X")
        .expect("Motion_X property");
    assert_eq!(motion_x.time_map_index, None);
    assert_eq!(motion_x.keyframes.len(), 2);
    assert_eq!(motion_x.keyframes[0].anchor, 0.0);
    assert_eq!(motion_x.keyframes[0].next, (8000.0 / 3.0, 0.0));
    assert_eq!(motion_x.keyframes[1].anchor, 100.0);
    assert_eq!(motion_x.keyframes[1].previous, (-(8000.0 / 3.0), 100.0));
    // Writer emission carries the AnimationCore payload.
    let document = flex_xfl::DomDocument {
        stage: flex_xfl::Stage {
            width: 100.0,
            height: 100.0,
            background_color: "#ffffff".to_string(),
            frame_rate: 24.0,
            raw_attrs: RawAttrs::new(),
        },
        raw_attrs: RawAttrs::new(),
        folders: Vec::new(),
        media: Vec::new(),
        fonts: Vec::new(),
        symbol_includes: Vec::new(),
        timelines: vec![flex_xfl::Timeline {
            name: Some("Scene 1".to_string()),
            layers: vec![flex_xfl::Layer {
                name: Some("Layer 1".to_string()),
                layer_type: flex_xfl::LayerType::Normal,
                parent_layer_index: None,
                frames: applied,
                children: Vec::new(),
                raw_attrs: RawAttrs::new(),
            }],
            raw_attrs: RawAttrs::new(),
        }],
    };
    let xml = flex_xfl::write::document_to_xml(&document);
    assert!(xml.contains("<motionObjectXML>"), "{xml}");
    assert!(xml.contains("<AnimationCore"), "{xml}");
    assert!(xml.contains("type=\"Quadratic\""), "{xml}");
    assert!(xml.contains("Motion_X"), "{xml}");
}

#[test]
fn alpha_fade_recovers_alpha_motion() {
    let frames: Vec<Frame> = (0..10)
        .map(|i| {
            let t = f64::from(u32::try_from(i).unwrap_or(0)) / 9.0;
            let basis = (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t);
            let progress = t + 0.6 * basis;
            let percent = (100.0 * (1.0 - progress)).round();
            let alpha = (percent * 256.0 / 100.0).round() / 256.0;
            let mut frame = translate_frame(i, 0.0);
            frame.elements[0].color = Some(InstanceColor {
                alpha_multiplier: Some(alpha),
                ..InstanceColor::default()
            });
            frame
        })
        .collect();
    let registration = HashMap::from([("Symbol 1".to_string(), (0.0, 0.0))]);
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 24.0, &registration);
    assert_eq!(applied.len(), 1, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion object"));
    let mo = applied[0].motion_object.as_ref().expect("motion payload");
    let alpha_prop = mo
        .properties
        .iter()
        .find(|p| p.id == "Alpha_Amount")
        .expect("Alpha_Amount property");
    assert_eq!(alpha_prop.time_map_index, Some(1));
    assert_eq!(mo.time_maps[1].type_name, "DualQuadratic");
    assert!(
        (55..=65).contains(&mo.time_maps[1].strength),
        "recovered strength near the constructed 60: {mo:?}"
    );
}

#[test]
fn compatible_layer_rule_drops_motion_when_classic_present() {
    let mut frames: Vec<Frame> = (0..4)
        .map(|i| translate_frame(i, f64::from(u32::try_from(i).unwrap_or(0)) * 10.0))
        .collect();
    for i in 0..9 {
        let t = f64::from(u32::try_from(i).unwrap_or(0)) / 8.0;
        frames.push(translate_frame(4 + i, smoothstep_tx(t)));
    }
    let starts: HashSet<i32> = HashSet::from([4]);
    let registration = HashMap::from([("Symbol 1".to_string(), (0.5, 0.5))]);
    let applied = apply_classic_tweens(frames, &starts, 100, 24.0, &registration);
    assert!(
        applied
            .iter()
            .any(|f| f.tween_type.as_deref() == Some("motion")),
        "classic span kept: {applied:?}"
    );
    assert!(
        applied
            .iter()
            .all(|f| f.tween_type.as_deref() != Some("motion object")),
        "motion span restored to samples: {applied:?}"
    );
}
