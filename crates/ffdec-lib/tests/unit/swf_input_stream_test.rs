// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-10 tests: SWF header decode, primitive
//! readers, bit readers, RECT, byte skipping.

use ffdec_lib::flash::swf_compression::SwfCompression;
use ffdec_lib::flash::swf_header::{SWF_SIGNATURES, decode_header};
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::types::rect::Rect;

#[test]
fn decode_header_validates_signature_and_reads_fields() {
    let mut header_data = b"CWS".to_vec();
    header_data.push(11);
    header_data.extend_from_slice(&12345u32.to_le_bytes());
    let header = decode_header(&header_data).unwrap();
    assert_eq!(header.version, 11);
    assert_eq!(header.file_size, 12345);
    assert!(!header.gfx);
    assert_eq!(header.compression, SwfCompression::None);
    assert!(!header.encrypted);
    assert_eq!(SWF_SIGNATURES.len(), 9);

    // GFX signature flips the gfx flag.
    let mut gfx_data = b"GFX".to_vec();
    gfx_data.push(3);
    gfx_data.extend_from_slice(&8u32.to_le_bytes());
    assert!(decode_header(&gfx_data).unwrap().gfx);

    // Unknown signature and short input error.
    let mut bad = b"XYZ".to_vec();
    bad.push(1);
    bad.extend_from_slice(&8u32.to_le_bytes());
    assert!(decode_header(&bad).is_err());
    assert!(decode_header(b"FWS").is_err());
}

#[test]
fn primitive_readers_little_endian_and_signed() {
    let mut stream = SwfInputStream::new(&[0x01, 0x02, 0x03, 0x04, 0xff, 0xfe, 0xff]);
    assert_eq!(stream.read_ui16().unwrap(), 0x0201);
    assert_eq!(stream.read_ui24().unwrap(), 0x00ff_0403);
    assert_eq!(stream.read_si8().unwrap(), -2);

    let mut stream = SwfInputStream::new(&[0xff, 0xff, 0xff, 0xff]);
    assert_eq!(stream.read_si32().unwrap(), -1);
    assert!(stream.read_ui8().is_err());

    let mut stream = SwfInputStream::new(&[0x00, 0x80, 0x01, 0x00]);
    assert_eq!(stream.read_fixed().unwrap(), 1.5);

    let mut stream = SwfInputStream::new(&[0x80, 0xfe]);
    assert_eq!(stream.read_fixed8().unwrap(), -1.5);

    let mut stream = SwfInputStream::new(&[0x01, 0x01]);
    assert_eq!(stream.read_ufixed8().unwrap(), 257.0 / 256.0);
}

#[test]
fn string_and_net_string_readers() {
    let mut stream = SwfInputStream::new(b"abc\0def");
    assert_eq!(stream.read_string().unwrap(), "abc");
    assert_eq!(stream.read_ui8().unwrap(), i32::from(b'd'));

    let mut stream = SwfInputStream::new(&[3, b'a', b'b', b'c', 0x7f]);
    assert_eq!(stream.read_net_string().unwrap(), "abc");
    assert_eq!(stream.read_ui8().unwrap(), 0x7f);
}

#[test]
fn bit_readers_ub_sb_fb_and_align() {
    // 101 10000 0... -> UB3 = 5, SB5 = 0b10000 = -16.
    let mut stream = SwfInputStream::new(&[0b1011_0000, 0x42]);
    assert_eq!(stream.read_ub(3).unwrap(), 5);
    assert_eq!(stream.read_sb(5).unwrap(), -16);
    stream.align_byte();
    assert_eq!(stream.read_ui8().unwrap(), 0x42);

    // FB: SB4 of 0b0100 = 4 -> 4 / 65536.
    let mut stream = SwfInputStream::new(&[0b0100_0000]);
    assert_eq!(stream.read_fb(4).unwrap(), 4.0 / 65536.0);
    assert_eq!(stream.read_ub(0).unwrap(), 0);
    assert_eq!(stream.read_sb(0).unwrap(), 0);
}

#[test]
fn rect_read_and_bit_calculation() {
    // nbits=5, xmin=1, xmax=2, ymin=-1, ymax=3 (25 bits).
    let mut stream = SwfInputStream::new(&[0x28, 0x45, 0xf1, 0x80]);
    let rect = stream.read_rect().unwrap();
    assert_eq!(
        rect,
        Rect {
            x_min: 1,
            x_max: 2,
            y_min: -1,
            y_max: 3,
            nbits: 5,
        }
    );
    assert_eq!(stream.get_pos(), 4);
    assert_eq!(rect.to_string(), "[RECT x=1 to 2, y=-1 to 3]");
    assert_eq!(rect.get_width(), 1);
    assert_eq!(rect.get_height(), 4);
    assert_eq!(rect.get_top_left(), (1, -1));

    let mut small = Rect::new(1, 2, -1, 3);
    small.calculate_bits();
    assert_eq!(small.nbits, 3);
    let clamped = Rect::new(5, 3, 0, 0);
    assert_eq!(clamped.get_width(), 0);
    assert!(!small.is_too_large());

    let mut huge = Rect::new(1 << 30, 0, 0, 0);
    assert!(huge.is_too_large());
    assert_eq!(huge.nbits, 32);
}

#[test]
fn bytes_skip_and_truncation() {
    let mut stream = SwfInputStream::new(&[1, 2, 3, 4, 5]);
    assert_eq!(stream.read_bytes_ex(2).unwrap(), vec![1, 2]);
    stream.skip_bytes_ex(2).unwrap();
    assert_eq!(stream.read_ui8().unwrap(), 5);
    assert_eq!(stream.get_pos(), 5);
    assert!(stream.read_bytes_ex(1).is_err());
    assert!(stream.skip_bytes_ex(1).is_err());

    // Truncated readBytes returns what is available.
    let mut stream = SwfInputStream::new(&[9, 8]);
    assert_eq!(stream.read_bytes(5), vec![9, 8]);

    stream.seek(0);
    assert_eq!(stream.read_bytes_ex(0).unwrap(), Vec::<u8>::new());
    stream.skip_bytes(1);
    assert_eq!(stream.read_ui8().unwrap(), 8);
}

#[test]
fn float_readers_and_float16_conversion() {
    // 1.5f32 little-endian.
    let mut stream = SwfInputStream::new(&[0x00, 0x00, 0xc0, 0x3f]);
    assert_eq!(stream.read_float().unwrap(), 1.5);

    // 1.5f64 in Java readLong byte order.
    let mut stream = SwfInputStream::new(&[0x00, 0x00, 0xf8, 0x3f, 0, 0, 0, 0]);
    assert_eq!(stream.read_double().unwrap(), 1.5);

    assert_eq!(SwfInputStream::int16_bits_to_float(0x3c00), 1.0);
    assert_eq!(SwfInputStream::int16_bits_to_float(0x0000), 0.0);
    let negative_zero = SwfInputStream::int16_bits_to_float(0x8000);
    assert_eq!(negative_zero, 0.0);
    assert!(negative_zero.is_sign_negative());
    // Smallest subnormal half -> normalized with exp 103<<23.
    assert_eq!(
        SwfInputStream::int16_bits_to_float(0x0001).to_bits(),
        103 << 23
    );

    let mut stream = SwfInputStream::new(&[0x00, 0x3c]);
    assert_eq!(stream.read_float16().unwrap(), 1.0);
}

#[test]
fn encoded_u32_variable_length() {
    let mut stream = SwfInputStream::new(&[0x05, 0x85, 0x01]);
    assert_eq!(stream.read_encoded_u32().unwrap(), 5);
    assert_eq!(stream.read_encoded_u32().unwrap(), 133);
}
