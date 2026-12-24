// SPDX-License-Identifier: LGPL-3.0-or-later
//! ColorTransform apply + BUTTONRECORD
//! conversions (tags2; Java
//! `Filtering.colorEffect` Filtering.java:634-646,
//! `ColorTransform.apply` ColorTransform.java:64-113,
//! `BUTTONRECORD.fromPlaceObject/toPlaceObject`
//! BUTTONRECORD.java:284-339).

use ffdec_swf::tags::place_object3_tag::PlaceObject3Tag;
use ffdec_swf::types::button_record::ButtonRecord;
use ffdec_swf::types::color_transform::ColorTransform;
use ffdec_swf::types::cxform_with_alpha::CxformWithAlpha;
use ffdec_swf::types::filters::filtering::{ColorEffectInputs, color_effect};
use ffdec_swf::types::grad_record::GradRecord;
use ffdec_swf::types::rgb::Rgb;
use ffdec_swf::types::rgba::Rgba;

fn half_red_cx() -> CxformWithAlpha {
    let mut cx = CxformWithAlpha::new();
    cx.has_mult_terms = true;
    cx.has_add_terms = true;
    cx.red_mult_term = 128;
    cx.red_add_term = 5;
    cx
}

#[test]
fn color_effect_int_formula() {
    // Identity.
    assert_eq!(
        color_effect(
            256,
            &ColorEffectInputs {
                rgb: 0x1122_3344,
                red_add: 0,
                green_add: 0,
                blue_add: 0,
                alpha_add: 0,
                red_mult: 256,
                green_mult: 256,
                blue_mult: 256,
            },
        ),
        0x1122_3344
    );
    // Halved red (100 * 128 / 256 = 50) + add 5.
    assert_eq!(
        color_effect(
            256,
            &ColorEffectInputs {
                rgb: 0x0064_0000,
                red_add: 5,
                green_add: 0,
                blue_add: 0,
                alpha_add: 0,
                red_mult: 128,
                green_mult: 256,
                blue_mult: 256,
            },
        ),
        0x0037_0000
    );
    // Saturation clamps at 255; negative clamps at 0.
    assert_eq!(
        color_effect(
            256,
            &ColorEffectInputs {
                rgb: 0x00FA_0000,
                red_add: 10,
                green_add: 0,
                blue_add: 0,
                alpha_add: -300,
                red_mult: 256,
                green_mult: 256,
                blue_mult: 256,
            },
        ),
        0x00FF_0000
    );
}

#[test]
fn color_transform_apply_overloads() {
    // Base getters are the upstream constants:
    // identity + unit rescale op.
    let base = ColorTransform::default();
    assert_eq!(base.apply_int(0x0102_0304), 0x0102_0304);
    assert_eq!(
        base.to_rescale_op(),
        ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
        base.apply_rgb(Some(&Rgb::new(10, 20, 30))),
        Some(Rgba::new(10, 20, 30, 255))
    );
    assert_eq!(base.apply_rgb(None), None);
    assert_eq!(
        base.apply_rgba(Some(&Rgba::new(1, 2, 3, 4))),
        Some(Rgba::new(1, 2, 3, 4))
    );

    // CXFORMWITHALPHA subclass getters drive the
    // inherited apply (Java dynamic dispatch).
    let cx = half_red_cx();
    assert_eq!(cx.apply_int(0x0064_0000), 0x0037_0000);
}

#[test]
fn folded_color_transform_getters_return_terms() {
    // A subclass value folded into the base fields (timeline
    // place conversion) reads back its terms through the
    // getters; the identity default keeps multipliers 256.
    let ct = ColorTransform {
        red_add: 56,
        green_add: 100,
        blue_add: 137,
        alpha_add: 0,
        red_multi: 0,
        green_multi: 0,
        blue_multi: 0,
        alpha_multi: 192,
    };
    assert_eq!(ct.get_red_add(), 56);
    assert_eq!(ct.get_green_add(), 100);
    assert_eq!(ct.get_blue_add(), 137);
    assert_eq!(ct.get_alpha_add(), 0);
    assert_eq!(ct.get_red_multi(), 0);
    assert_eq!(ct.get_alpha_multi(), 192);
    let cx = CxformWithAlpha::from_color_transform(&ct);
    assert_eq!(cx.get_red_add(), 56);
    assert_eq!(cx.get_green_multi(), 0);
    assert_eq!(cx.get_alpha_multi(), 192);
    let identity = ColorTransform::default();
    assert_eq!(identity.get_red_multi(), 256);
    assert_eq!(identity.get_alpha_multi(), 256);
    assert_eq!(identity.get_red_add(), 0);
}

#[test]
fn color_transform_grad_records_and_merge() {
    let cx = half_red_cx();

    // Gradient records: ratio/flag copied, color
    // transformed (Java apply(GRADRECORD[])).
    let records = vec![GradRecord {
        ratio: 128,
        in_shape3: true,
        color: Rgba::new(100, 0, 0, 255),
    }];
    let applied = cx.apply_grad_records(&records);
    assert_eq!(applied[0].ratio, 128);
    assert!(applied[0].in_shape3);
    assert_eq!(applied[0].color, Rgba::new(55, 0, 0, 255));
}

#[test]
fn color_transform_merge() {
    let cx = half_red_cx();
    // Merge combines getter values (Java merge).
    let mut other = cx.clone();
    other.red_add_term = 3;
    let merged = cx.merge_with(&other);
    assert_eq!(merged.get_red_add(), 8);
    // red mult: (128 / 256) * 128 = 64.
    assert_eq!(merged.get_red_multi(), 64);
    assert_eq!(merged.get_green_multi(), 256);
}

#[test]
fn button_record_place_object_conversion() {
    let mut record = ButtonRecord::new();
    record.place_depth = 3;
    record.character_id = 9;
    record.color_transform = Some(CxformWithAlpha::new());
    record.blend_mode = 2;
    record.button_has_blend_mode = true;

    let place = record.to_place_object();
    assert_eq!(place.depth, 3);
    assert_eq!(place.character_id, 9);
    assert!(place.place_flag_has_character);
    assert!(place.place_flag_has_color_transform);
    assert!(place.place_flag_has_matrix);
    assert!(place.place_flag_has_blend_mode);
    assert_eq!(place.blend_mode, 2);
    assert!(!place.place_flag_has_filter_list);
}

#[test]
fn button_record_place_object_back_conversion() {
    let mut record = ButtonRecord::new();
    record.place_depth = 3;
    record.character_id = 9;
    record.color_transform = Some(CxformWithAlpha::new());
    record.blend_mode = 2;
    record.button_has_blend_mode = true;
    let place = record.to_place_object();

    // Back-conversion from the PO3 form.
    let mut back = ButtonRecord::new();
    back.from_place_object(&place);
    assert_eq!(back.place_depth, 3);
    assert_eq!(back.character_id, 9);
    assert!(back.button_has_blend_mode);
    assert!(!back.button_has_filter_list);
    assert!(back.color_transform.is_some());

    // Flag-off PO3 imports a default color
    // transform (Java `new CXFORMWITHALPHA()`).
    let bare = PlaceObject3Tag::new();
    let mut record2 = ButtonRecord::new();
    record2.from_place_object(&bare);
    assert!(record2.color_transform.is_some());
    assert!(!record2.button_has_blend_mode);
}
