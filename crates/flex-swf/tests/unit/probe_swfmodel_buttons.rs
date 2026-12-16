//! Java-derived button/morph/style tag semantics (swfmodel probe
//! adaptation, tagmodel-probe slice). See `probe_swfmodel` for the
//! shared helpers and the action-probe slice.
//!
//! Java references: `DefineButton.java:35-112` (codes 7/34,
//! records/sounds/cxform/trackAsMenu/cond-actions equals),
//! `ButtonRecord.java:34-79` (state/blend/filter/matrix/cxform
//! equals), `DefineButtonSound.java:38-94` (non-null sound slots),
//! `DefineMorphShape.java:36-118` + `MorphFillStyle.java:32-46`
//! (paired start/end fills, single bitmap), and
//! `StyleChangeRecord.java:52-187` (per-field presence flags).

use flex_swf::roundtrip::{RoundTripOptions, roundtrip_bytes};
use swf::{
    BlendMode, BlurFilter, BlurFilterFlags, Button, ButtonAction, ButtonActionCondition,
    ButtonRecord, ButtonState, ColorTransform, DefineMorphShape, DefineMorphShapeFlag, FillStyle,
    Filter, Fixed8, Fixed16, LineStyle, Matrix, MorphShape, Point, PointDelta, Shape, ShapeFlag,
    ShapeRecord, ShapeStyles, SoundEvent, StyleChangeData, Tag, Twips,
};

use super::probe_swfmodel::{bytes_of, color, rect, sound_info, with_parsed};

fn button_record(states: swf::ButtonState) -> ButtonRecord {
    ButtonRecord {
        states,
        id: 2,
        depth: 1,
        matrix: Matrix::translate(Twips::from_pixels(2.0), Twips::from_pixels(3.0)),
        color_transform: ColorTransform::IDENTITY,
        filters: vec![],
        blend_mode: BlendMode::Normal,
    }
}

/// `DefineButton` (code 7) and `DefineButton2` (code 34) are
/// distinct tags over one record shape (`DefineButton.java:
/// 37-44`); the v2 record additionally carries color transform,
/// filters, and blend mode (`ButtonRecord.java:34-79`, the
/// `colorTransform` field is "only valid if this record is in a
/// DefineButton2"), and the button carries `trackAsMenu` plus
/// condition actions (`DefineButton.java:64-80`).
#[test]
fn define_button_v1_and_v2_roundtrip_records_and_actions() {
    fn all_states() -> ButtonState {
        ButtonState::UP | ButtonState::OVER | ButtonState::DOWN | ButtonState::HIT_TEST
    }
    let all = all_states();
    let make_v1 = || {
        Tag::DefineButton(Box::new(Button {
            id: 3,
            is_track_as_menu: false,
            records: vec![button_record(all_states())],
            actions: vec![ButtonAction {
                conditions: ButtonActionCondition::OVER_DOWN_TO_OVER_UP,
                action_data: &[0x26, 0x00],
            }],
        }))
    };
    let make_v2 = || {
        Tag::DefineButton2(Box::new(Button {
            id: 3,
            is_track_as_menu: true,
            records: vec![ButtonRecord {
                color_transform: ColorTransform {
                    r_multiply: Fixed8::from_f32(0.5),
                    ..ColorTransform::IDENTITY
                },
                filters: vec![Filter::BlurFilter(Box::new(BlurFilter {
                    blur_x: Fixed16::from_f32(2.0),
                    blur_y: Fixed16::from_f32(3.0),
                    flags: BlurFilterFlags::from_passes(1),
                }))],
                blend_mode: BlendMode::Multiply,
                ..button_record(all_states())
            }],
            actions: vec![ButtonAction {
                conditions: ButtonActionCondition::IDLE_TO_OVER_UP,
                action_data: &[0x26, 0x00],
            }],
        }))
    };
    with_parsed(&[make_v1(), Tag::ShowFrame], |parsed| {
        assert_eq!(&parsed[0], &make_v1());
    });
    with_parsed(&[make_v2(), Tag::ShowFrame], |parsed| {
        let Tag::DefineButton2(button) = &parsed[0] else {
            panic!("expected DefineButton2, got {:?}", parsed[0]);
        };
        assert!(button.is_track_as_menu);
        assert_eq!(button.records[0].states, all);
        assert_eq!(button.records[0].blend_mode, BlendMode::Multiply);
        assert_eq!(button.records[0].filters.len(), 1);
        assert_eq!(&parsed[0], &make_v2());
    });
    // The two codes (and a narrowed state set) encode differently:
    // the fields `ButtonRecord.equals` compares are on the wire.
    let up_only = Tag::DefineButton2(Box::new(Button {
        id: 3,
        is_track_as_menu: true,
        records: vec![button_record(ButtonState::UP)],
        actions: vec![],
    }));
    assert_ne!(
        bytes_of(&[make_v1(), Tag::ShowFrame]),
        bytes_of(&[make_v2(), Tag::ShowFrame])
    );
    assert_ne!(
        bytes_of(&[make_v2(), Tag::ShowFrame]),
        bytes_of(&[up_only, Tag::ShowFrame])
    );
    for make in [make_v1 as fn() -> Tag<'static>, make_v2] {
        let bytes = bytes_of(&[make(), Tag::ShowFrame]);
        let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
        assert_eq!(mem.reencoded, bytes, "button tag is byte-identical");
    }
}

/// `DefineButtonSound.java:38-58,69-93`: the reference list is the
/// button plus each non-null sound slot, and `equals` covers the
/// four sound/info pairs (not the button). Sparse slots stay
/// absent on the wire; a present slot carries its info (event,
/// samples, loops, envelope) verbatim.
#[test]
fn define_button_sound_sparse_and_full_roundtrip() {
    let make_full = || {
        Tag::DefineButtonSound(Box::new(swf::ButtonSounds {
            id: 7,
            over_to_up_sound: Some((11, sound_info(SoundEvent::Start, 2))),
            up_to_over_sound: Some((12, sound_info(SoundEvent::Event, 1))),
            over_to_down_sound: Some((13, sound_info(SoundEvent::Stop, 3))),
            down_to_over_sound: Some((14, sound_info(SoundEvent::Event, 4))),
        }))
    };
    let make_sparse = || {
        Tag::DefineButtonSound(Box::new(swf::ButtonSounds {
            id: 7,
            over_to_up_sound: Some((11, sound_info(SoundEvent::Start, 2))),
            up_to_over_sound: None,
            over_to_down_sound: Some((12, sound_info(SoundEvent::Start, 2))),
            down_to_over_sound: None,
        }))
    };
    for make in [make_full as fn() -> Tag<'static>, make_sparse] {
        with_parsed(&[make(), Tag::ShowFrame], |parsed| {
            assert_eq!(&parsed[0], &make());
        });
        let bytes = bytes_of(&[make(), Tag::ShowFrame]);
        let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
        assert_eq!(mem.reencoded, bytes);
    }
    // A slot going absent changes the tag (the Java null arms).
    assert_ne!(
        bytes_of(&[make_full(), Tag::ShowFrame]),
        bytes_of(&[make_sparse(), Tag::ShowFrame])
    );
}

fn morph_shape(version: u8, flags: DefineMorphShapeFlag) -> Tag<'static> {
    let start_fills = vec![
        FillStyle::Bitmap {
            id: 4,
            matrix: Matrix::default(),
            is_smoothed: true,
            is_repeating: false,
        },
        FillStyle::Color(color(0xFF, 0, 0)),
    ];
    // One paired bitmap (start/end matrices differ,
    // `MorphFillStyle.java:41-42`) and one paired color
    // (`startColor`/`endColor`, :36-37).
    let end_fills = vec![
        FillStyle::Bitmap {
            id: 4,
            matrix: Matrix::translate(Twips::from_pixels(1.0), Twips::ZERO),
            is_smoothed: true,
            is_repeating: false,
        },
        FillStyle::Color(color(0, 0xFF, 0)),
    ];
    Tag::DefineMorphShape(Box::new(DefineMorphShape {
        version,
        id: 9,
        flags,
        start: MorphShape {
            shape_bounds: rect(10.0, 5.0),
            edge_bounds: rect(10.0, 5.0),
            fill_styles: start_fills,
            line_styles: vec![
                LineStyle::new()
                    .with_width(Twips::from_pixels(1.0))
                    .with_color(color(0x11, 0x22, 0x33)),
            ],
            shape: vec![ShapeRecord::StyleChange(Box::new(StyleChangeData {
                move_to: Some(Point {
                    x: Twips::from_pixels(1.0),
                    y: Twips::from_pixels(2.0),
                }),
                fill_style_0: Some(1),
                fill_style_1: Some(2),
                line_style: Some(1),
                new_styles: None,
            }))],
        },
        end: MorphShape {
            shape_bounds: rect(20.0, 6.0),
            edge_bounds: rect(20.0, 6.0),
            fill_styles: end_fills,
            line_styles: vec![
                LineStyle::new()
                    .with_width(Twips::from_pixels(3.0))
                    .with_color(color(0x44, 0x55, 0x66)),
            ],
            shape: vec![],
        },
    }))
}

/// Codes 46/84 dispatch `defineMorphShape`/`defineMorphShape2`
/// (`DefineMorphShape.java:38-44`); the v2 form adds the stroke
/// scaling flags and edge bounds (`:102-118`). Below v2 no flags
/// byte is written and the reader reports the non-scaling default,
/// so the v1 input carries exactly that flag set.
#[test]
fn define_morph_shape_v1_and_v2_roundtrip() {
    let v1_flags = DefineMorphShapeFlag::HAS_NON_SCALING_STROKES;
    let v2_flags =
        DefineMorphShapeFlag::HAS_NON_SCALING_STROKES | DefineMorphShapeFlag::HAS_SCALING_STROKES;
    for (version, flags) in [(1u8, v1_flags), (2u8, v2_flags)] {
        with_parsed(&[morph_shape(version, flags), Tag::ShowFrame], |parsed| {
            assert_eq!(&parsed[0], &morph_shape(version, flags));
            let Tag::DefineMorphShape(morph) = &parsed[0] else {
                panic!("expected DefineMorphShape, got {:?}", parsed[0]);
            };
            assert_eq!(morph.version, version);
            assert_eq!(morph.flags, flags);
            // The bitmap reference the Java `getReferences` walk
            // collects (`:52-71`) is the paired fill's bitmap id.
            assert!(matches!(
                morph.start.fill_styles[0],
                FillStyle::Bitmap { id: 4, .. }
            ));
            assert_eq!(morph.end.shape_bounds, rect(20.0, 6.0));
        });
        let bytes = bytes_of(&[morph_shape(version, flags), Tag::ShowFrame]);
        let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
        assert_eq!(mem.reencoded, bytes, "morph v{version} byte-identical");
    }
    assert_ne!(
        bytes_of(&[morph_shape(1, v1_flags), Tag::ShowFrame]),
        bytes_of(&[morph_shape(2, v2_flags), Tag::ShowFrame]),
        "codes 46 and 84 stay distinct"
    );
}

/// `StyleChangeRecord` setters toggle one state flag each
/// (`setMove`/`setFillStyle0`/`setFillStyle1`/`setLinestyle`,
/// `StyleChangeRecord.java:137-187`) and the new-styles lists ride
/// the `stateNewStyles` flag; each presence bit is independent on
/// the wire. A v3 shape header has no flags byte, so the reader's
/// non-scaling-strokes default is part of the expected value.
#[test]
fn style_change_record_fields_roundtrip_in_define_shape() {
    let make = || {
        Tag::DefineShape(Box::new(Shape {
            version: 3,
            id: 5,
            shape_bounds: rect(40.0, 20.0),
            edge_bounds: rect(40.0, 20.0),
            flags: ShapeFlag::HAS_NON_SCALING_STROKES,
            styles: ShapeStyles {
                fill_styles: vec![FillStyle::Color(color(255, 0, 0))],
                line_styles: vec![LineStyle::new().with_width(Twips::from_pixels(2.0))],
            },
            shape: vec![
                ShapeRecord::StyleChange(Box::new(StyleChangeData {
                    move_to: Some(Point {
                        x: Twips::from_pixels(3.0),
                        y: Twips::from_pixels(4.0),
                    }),
                    fill_style_0: Some(1),
                    fill_style_1: None,
                    line_style: Some(1),
                    new_styles: Some(ShapeStyles {
                        fill_styles: vec![FillStyle::Color(color(0, 255, 0))],
                        line_styles: vec![],
                    }),
                })),
                ShapeRecord::StyleChange(Box::new(StyleChangeData {
                    move_to: None,
                    fill_style_0: None,
                    fill_style_1: Some(1),
                    line_style: None,
                    new_styles: None,
                })),
                ShapeRecord::StraightEdge {
                    delta: PointDelta {
                        dx: Twips::from_pixels(5.0),
                        dy: Twips::ZERO,
                    },
                },
            ],
        }))
    };
    with_parsed(&[make(), Tag::ShowFrame], |parsed| {
        assert_eq!(&parsed[0], &make());
    });
    let bytes = bytes_of(&[make(), Tag::ShowFrame]);
    let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
    assert_eq!(mem.reencoded, bytes);
}
