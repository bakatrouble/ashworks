// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! `SWFOutputStream` port tests — primitive/bit
//! writers round-tripped through the paired
//! `SwfInputStream` readers, RECT/MATRIX/CXFORM
//! round-trips, and Java exception messages.

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::swf_output_stream::{SwfOutputException, SwfOutputStream};
use ffdec_lib::flash::types::cxform::Cxform;
use ffdec_lib::flash::types::cxform_with_alpha::CxformWithAlpha;
use ffdec_lib::flash::types::matrix::Matrix;
use ffdec_lib::flash::types::rect::Rect;

fn stream() -> SwfOutputStream {
    SwfOutputStream::new(10, "UTF-8")
}

#[test]
fn primitive_writers_round_trip() {
    let mut sos = stream();
    sos.write_ui8(0xab).unwrap();
    sos.write_ui16(0x1234).unwrap();
    sos.write_ui32(0xdead_beef).unwrap();
    sos.write_si32(-2).unwrap();
    sos.write_si16(-3).unwrap();
    sos.write_si8(-4).unwrap();
    sos.write_fixed(1.5).unwrap();
    sos.write_fixed8(-1.5).unwrap();
    sos.write_ufixed8(257.0 / 256.0).unwrap();
    sos.write_encoded_u32(300);
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_ui8().unwrap(), 0xab);
    assert_eq!(sis.read_ui16().unwrap(), 0x1234);
    assert_eq!(sis.read_ui32().unwrap(), 0xdead_beef);
    assert_eq!(sis.read_si32().unwrap(), -2);
    assert_eq!(sis.read_si16().unwrap(), -3);
    assert_eq!(sis.read_si8().unwrap(), -4);
    assert_eq!(sis.read_fixed().unwrap(), 1.5);
    assert_eq!(sis.read_fixed8().unwrap(), -1.5);
    assert_eq!(sis.read_ufixed8().unwrap(), 257.0 / 256.0);
    assert_eq!(sis.read_encoded_u32().unwrap(), 300);
}

#[test]
fn string_writers_round_trip_and_nul_rejected() {
    let mut sos = stream();
    sos.write_string("hello").unwrap();
    sos.write_net_string("abc").unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_string().unwrap(), "hello");
    assert_eq!(sis.read_net_string().unwrap(), "abc");

    let mut sos = stream();
    let err = sos.write_string("a\0b").unwrap_err();
    assert_eq!(
        err,
        SwfOutputException::Message("String should not contain null character.".to_string())
    );
}

#[test]
fn float_writers_round_trip() {
    let mut sos = stream();
    sos.write_double(1.5);
    sos.write_float(2.5).unwrap();
    sos.write_float16(1.5).unwrap();
    sos.write_float16(0.0).unwrap();
    sos.write_float16(-2.0).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_double().unwrap(), 1.5);
    assert_eq!(sis.read_float().unwrap(), 2.5);
    assert_eq!(sis.read_float16().unwrap(), 1.5);
    assert_eq!(sis.read_float16().unwrap(), 0.0);
    assert_eq!(sis.read_float16().unwrap(), -2.0);
}

#[test]
fn float16_raw_bits_match_half_ieee() {
    // Java floatToRawInt16Bits (SWFOutputStream.java:457).
    assert_eq!(SwfOutputStream::float_to_raw_int16_bits(1.0), 0x3c00);
    assert_eq!(SwfOutputStream::float_to_raw_int16_bits(-2.0), 0xc000);
    assert_eq!(SwfOutputStream::float_to_raw_int16_bits(0.0), 0);
    assert_eq!(
        SwfOutputStream::float_to_raw_int16_bits(f32::INFINITY),
        0x7c00
    );
    assert_eq!(
        SwfOutputStream::float_to_raw_int16_bits(f32::NEG_INFINITY),
        0xfc00
    );
}

#[test]
fn bit_writers_round_trip_and_bounds_checked() {
    let mut sos = stream();
    sos.write_ub(5, 17).unwrap();
    sos.write_sb(4, -3).unwrap();
    sos.write_fb(18, 1.5).unwrap();
    sos.write_ub(1, 1).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_ub(5).unwrap(), 17);
    assert_eq!(sis.read_sb(4).unwrap(), -3);
    assert_eq!(sis.read_sb(18).unwrap(), 98304);
    assert_eq!(sis.read_ub(1).unwrap(), 1);

    // Java ValueTooLargeException messages.
    let mut sos = stream();
    let err = sos.write_ub(2, 4).unwrap_err();
    assert_eq!(err.to_string(), "Value is too large for UB[2]: 4");
    let err = sos.write_sb(2, 2).unwrap_err();
    assert_eq!(err.to_string(), "Value is too large for SB[2]: 2");
    let err = sos.write_ui8(256).unwrap_err();
    assert_eq!(err.to_string(), "Value is too large for UI8: 256");
    let err = sos.write_ui16(70000).unwrap_err();
    assert_eq!(err.to_string(), "Value is too large for UI16: 70000");
}

#[test]
fn bit_count_statics_match_java() {
    assert_eq!(SwfOutputStream::get_needed_bits_s_single(0), 1);
    assert_eq!(SwfOutputStream::get_needed_bits_s_single(-1), 2);
    assert_eq!(SwfOutputStream::get_needed_bits_s_single(1), 2);
    assert_eq!(SwfOutputStream::get_needed_bits_s(&[0, 0]), 0);
    assert_eq!(SwfOutputStream::get_needed_bits_u_single(0), 0);
    assert_eq!(SwfOutputStream::get_needed_bits_u_single(1), 1);
    assert_eq!(SwfOutputStream::get_needed_bits_u_single(255), 8);
    assert_eq!(SwfOutputStream::enlarge_bit_count_s(3, 0), 3);
    assert_eq!(SwfOutputStream::enlarge_bit_count_u(0, 255), 8);
    assert!(SwfOutputStream::fits_in_ub(5, 31));
    assert!(!SwfOutputStream::fits_in_ub(5, 32));
    assert!(SwfOutputStream::fits_in_sb(4, -8));
    assert!(!SwfOutputStream::fits_in_sb(4, 8));
}

#[test]
fn rect_round_trip() {
    let rect = Rect::new(-100, 5500, 0, 4000);
    let mut sos = stream();
    sos.write_rect(&rect).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_rect().unwrap();
    assert_eq!(back.x_min, -100);
    assert_eq!(back.x_max, 5500);
    assert_eq!(back.y_min, 0);
    assert_eq!(back.y_max, 4000);
}

#[test]
fn matrix_round_trip() {
    let matrix = Matrix {
        has_scale: true,
        scale_x: 2.0,
        scale_y: 0.5,
        has_rotate: true,
        rotate_skew0: 0.25,
        rotate_skew1: -0.25,
        translate_x: 100,
        translate_y: -50,
        ..Matrix::default()
    };
    let mut sos = stream();
    sos.write_matrix(&matrix).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_matrix().unwrap();
    assert!(back.has_scale);
    assert_eq!(back.scale_x, 2.0);
    assert_eq!(back.scale_y, 0.5);
    assert!(back.has_rotate);
    assert_eq!(back.rotate_skew0, 0.25);
    assert_eq!(back.rotate_skew1, -0.25);
    assert_eq!(back.translate_x, 100);
    assert_eq!(back.translate_y, -50);
}

#[test]
fn cxform_round_trips() {
    let cx = Cxform {
        has_add_terms: true,
        has_mult_terms: true,
        red_mult_term: 200,
        green_mult_term: 128,
        blue_mult_term: 256,
        red_add_term: -10,
        green_add_term: 20,
        blue_add_term: 0,
        ..Cxform::default()
    };
    let mut sos = stream();
    sos.write_cxform(&cx).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_cxform().unwrap();
    assert_eq!(back.red_mult_term, 200);
    assert_eq!(back.green_mult_term, 128);
    assert_eq!(back.blue_mult_term, 256);
    assert_eq!(back.red_add_term, -10);
    assert_eq!(back.green_add_term, 20);

    let cxa = CxformWithAlpha {
        has_add_terms: true,
        has_mult_terms: false,
        alpha_add_term: 77,
        ..CxformWithAlpha::default()
    };
    let mut sos = stream();
    sos.write_cxform_with_alpha(&cxa).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_cxform_with_alpha().unwrap();
    assert_eq!(back.alpha_add_term, 77);
    assert!(!back.has_mult_terms);
}

#[test]
fn positions_track_java_stream() {
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    assert_eq!(sos.get_absolute_pos(), -1);
    sos.write_ui16(5).unwrap();
    assert_eq!(sos.get_pos(), 2);
    let mut sos = SwfOutputStream::with_absolute_offset(10, "UTF-8", 100);
    sos.write_ui16(5).unwrap();
    assert_eq!(sos.get_absolute_pos(), 102);
}

#[test]
fn filter_writers_round_trip() {
    use ffdec_lib::flash::types::filters::blur_filter::BlurFilter;
    use ffdec_lib::flash::types::filters::filter::Filter;
    let mut sos = stream();
    let filters = vec![Some(Filter::Blur(BlurFilter {
        blur_x: 4.0,
        blur_y: 2.0,
        passes: 3,
        reserved: 5,
        ..BlurFilter::new()
    }))];
    sos.write_filter_list(&filters).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_filter_list().unwrap();
    match &back[0] {
        Some(Filter::Blur(blur)) => {
            assert_eq!(blur.blur_x, 4.0);
            assert_eq!(blur.blur_y, 2.0);
            assert_eq!(blur.passes, 3);
            assert_eq!(blur.reserved, 5);
        }
        other => panic!("expected blur, got {other:?}"),
    }
}

#[test]
fn button_record_and_cond_action_round_trip() {
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::types::button_cond_action::ButtonCondAction;
    use ffdec_lib::flash::types::button_record::ButtonRecord;
    use std::rc::Rc;
    let record = ButtonRecord {
        reserved: 0,
        button_has_blend_mode: false,
        button_has_filter_list: false,
        button_state_hit_test: true,
        button_state_down: false,
        button_state_over: false,
        button_state_up: true,
        character_id: 7,
        place_depth: 2,
        place_matrix: Matrix::default(),
        color_transform: None,
        filter_list: None,
        blend_mode: 0,
    };
    let mut sos = stream();
    sos.write_button_record_list(&[record], false).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_button_record_list(false).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].character_id, 7);
    assert_eq!(back[0].place_depth, 2);
    assert!(back[0].button_state_hit_test);
    assert!(back[0].button_state_up);

    let action = ButtonCondAction {
        is_last: true,
        cond_idle_to_over_down: true,
        cond_out_down_to_idle: false,
        cond_out_down_to_over_down: false,
        cond_over_down_to_out_down: false,
        cond_over_down_to_over_up: false,
        cond_over_up_to_over_down: false,
        cond_over_up_to_iddle: false,
        cond_idle_to_over_up: false,
        cond_key_press: 13,
        cond_over_down_to_idle: false,
        action_bytes: ByteArrayRange::new(Rc::from(vec![0xaa_u8, 0xbb])),
    };
    let mut sos = stream();
    sos.write_button_cond_action_list(&[action]).unwrap();
    let bytes = sos.finish();
    let range = ByteArrayRange::new(Rc::from(bytes.clone()));
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_button_cond_action_list(&range).unwrap();
    assert_eq!(back.len(), 1);
    assert!(back[0].is_last);
    assert!(back[0].cond_idle_to_over_down);
    assert_eq!(back[0].cond_key_press, 13);
    assert_eq!(back[0].action_bytes.get_range_data(), vec![0xaa, 0xbb]);
}

#[test]
fn shape_with_style_and_sound_info_round_trip() {
    use ffdec_lib::flash::types::fill_style::FillStyle;
    use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
    use ffdec_lib::flash::types::line_style::LineStyle;
    use ffdec_lib::flash::types::line_style_array::LineStyleArray;
    use ffdec_lib::flash::types::rgba::Rgba;
    use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
    use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;
    let move_record = StyleChangeRecord {
        state_move_to: true,
        move_delta_x: 10,
        move_delta_y: 20,
        state_fill_style0: true,
        fill_style0: 1,
        ..StyleChangeRecord::default()
    };
    let shape = ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle {
                fill_style_type: FillStyle::SOLID,
                color: Some(Rgba {
                    red: 255,
                    green: 0,
                    blue: 0,
                    alpha: 255,
                }),
                ..FillStyle::default()
            }],
        },
        line_styles: LineStyleArray::V1(vec![LineStyle {
            width: 20,
            color: Some(Rgba {
                red: 0,
                green: 255,
                blue: 0,
                alpha: 255,
            }),
        }]),
        num_fill_bits: 0,
        num_line_bits: 0,
        shape_records: vec![
            ShapeRecord::StyleChange(move_record),
            ShapeRecord::Straight(StraightEdgeRecord {
                num_bits: 0,
                general_line_flag: false,
                vert_line_flag: false,
                delta_x: 30,
                delta_y: 0,
            }),
            ShapeRecord::End(
                ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord::default(),
            ),
        ],
    };
    let mut sos = stream();
    sos.write_shape_with_style(&shape, 3).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_shape_with_style(3, false).unwrap();
    assert_eq!(back.fill_styles.fill_styles.len(), 1);
    assert_eq!(
        back.fill_styles.fill_styles[0].fill_style_type,
        FillStyle::SOLID
    );
    match &back.shape_records[0] {
        ShapeRecord::StyleChange(scr) => {
            assert!(scr.state_move_to);
            assert_eq!(scr.move_delta_x, 10);
            assert_eq!(scr.move_delta_y, 20);
            assert_eq!(scr.fill_style0, 1);
        }
        other => panic!("expected style change, got {other:?}"),
    }
    match &back.shape_records[1] {
        ShapeRecord::Straight(ser) => assert_eq!(ser.delta_x, 30),
        other => panic!("expected straight edge, got {other:?}"),
    }
}

#[test]
fn sound_info_round_trip() {
    use ffdec_lib::flash::types::sound_info::SoundInfo;
    let info = SoundInfo {
        reserved: 0,
        sync_stop: false,
        sync_no_multiple: true,
        has_envelope: true,
        has_loops: true,
        has_out_point: true,
        has_in_point: true,
        in_point: 100,
        out_point: 200,
        loop_count: 3,
        envelope_records: vec![ffdec_lib::flash::types::sound_envelope::SoundEnvelope {
            pos44: 42,
            left_level: 1000,
            right_level: 2000,
        }],
    };
    let mut sos = stream();
    sos.write_sound_info(&info).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_sound_info().unwrap();
    assert!(back.sync_no_multiple);
    assert_eq!(back.in_point, 100);
    assert_eq!(back.out_point, 200);
    assert_eq!(back.loop_count, 3);
    assert_eq!(back.envelope_records[0].pos44, 42);
    assert_eq!(back.envelope_records[0].right_level, 2000);
}

#[test]
#[allow(
    clippy::cognitive_complexity,
    reason = "three independent record round-trips in one port test"
)]
fn text_zone_kerning_and_format_records_round_trip() {
    use ffdec_lib::flash::types::glyph_entry::GlyphEntry;
    use ffdec_lib::flash::types::kerning_record::KerningRecord;
    use ffdec_lib::flash::types::text::format::control_text_format_record::ControlTextFormatRecord;
    use ffdec_lib::flash::types::text::format::text_format_record::TextFormatRecord;
    use ffdec_lib::flash::types::text::format::text_text_format_record::TextTextFormatRecord;
    use ffdec_lib::flash::types::text_record::TextRecord;
    use ffdec_lib::flash::types::zone_data::ZoneData;
    use ffdec_lib::flash::types::zone_record::ZoneRecord;

    let record = TextRecord {
        style_flags_has_font: true,
        style_flags_has_color: true,
        style_flags_has_y_offset: false,
        style_flags_has_x_offset: true,
        font_id: 5,
        text_color: Some(ffdec_lib::flash::types::rgb::Rgb {
            red: 1,
            green: 2,
            blue: 3,
        }),
        text_color_a: None,
        x_offset: -7,
        y_offset: 0,
        text_height: 240,
        glyph_entries: vec![GlyphEntry {
            glyph_index: 3,
            glyph_advance: -10,
        }],
    };
    let mut sos = stream();
    sos.write_text_record(&record, 1, 4, 6).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_text_record(1, 4, 6).unwrap().expect("text record");
    assert_eq!(back.font_id, 5);
    assert_eq!(back.x_offset, -7);
    assert_eq!(back.text_height, 240);
    assert_eq!(back.glyph_entries[0].glyph_index, 3);
    assert_eq!(back.glyph_entries[0].glyph_advance, -10);
    assert_eq!(back.text_color.unwrap().red, 1);

    let mut sos = stream();
    sos.write_kerning_record(
        &KerningRecord {
            font_kerning_code1: 65,
            font_kerning_code2: 66,
            font_kerning_adjustment: -20,
        },
        false,
    )
    .unwrap();
    sos.write_lang_code(&ffdec_lib::flash::types::lang_code::LangCode::new(103))
        .unwrap();
    sos.write_zone_record(&ZoneRecord {
        zonedata: vec![ZoneData {
            alignment_coordinate: 1.5,
            range: 0.5,
        }],
        zone_mask_x: true,
        zone_mask_y: false,
    })
    .unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let kerning = sis.read_kerning_record(false).unwrap();
    assert_eq!(kerning.font_kerning_code1, 65);
    assert_eq!(kerning.font_kerning_adjustment, -20);
    assert_eq!(sis.read_lang_code().unwrap().language_code, 103);
    let zone = sis.read_zone_record().unwrap();
    assert_eq!(zone.zonedata[0].alignment_coordinate, 1.5);
    assert_eq!(zone.zonedata[0].range, 0.5);
    assert!(zone.zone_mask_x);
    assert!(!zone.zone_mask_y);

    let records = vec![
        TextFormatRecord::Text(TextTextFormatRecord {
            text: "Hi".to_string(),
        }),
        TextFormatRecord::Control(ControlTextFormatRecord {
            record_type: ControlTextFormatRecord::TYPE_FONT_ID,
            font_id: 9,
            ..ControlTextFormatRecord::default()
        }),
    ];
    let mut sos = stream();
    sos.write_text_format_records(&records).unwrap();
    let bytes = sos.finish();
    let mut sis = SwfInputStream::new(&bytes);
    let back = sis.read_text_format_records().unwrap();
    assert_eq!(back.len(), 2);
    match &back[0] {
        TextFormatRecord::Text(text) => assert_eq!(text.text, "Hi"),
        other => panic!("expected text record, got {other:?}"),
    }
    match &back[1] {
        TextFormatRecord::Control(control) => {
            assert_eq!(control.record_type, ControlTextFormatRecord::TYPE_FONT_ID);
            assert_eq!(control.font_id, 9);
        }
        other => panic!("expected control record, got {other:?}"),
    }
}
