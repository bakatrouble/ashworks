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
