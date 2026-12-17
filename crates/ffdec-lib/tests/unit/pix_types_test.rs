// SPDX-License-Identifier: LGPL-3.0-or-later
//! PIX15/PIX24 struct type + stream forms
//! (FLEX-218 tags2 slice 1): Java
//! `types/PIX15.java`, `types/PIX24.java`,
//! `SWFInputStream.readPIX15/readPIX24{,Int}`
//! (3691-3755) and
//! `SWFOutputStream.writePIX15/writePIX24`
//! overloads. Struct and int forms round-trip
//! against each other and against raw bytes.

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
use ffdec_lib::flash::types::pix15::Pix15;
use ffdec_lib::flash::types::pix24::Pix24;

#[test]
fn pix24_struct_round_trip_and_display() {
    let value = Pix24 {
        reserved: 0xAA,
        red: 1,
        green: 2,
        blue: 3,
    };
    assert_eq!(value.to_string(), "[PIX24 red:1, green:2, blue:3]");
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_pix24(&value).expect("write pix24");
    let bytes = sos.finish();
    assert_eq!(bytes, vec![0xAA, 1, 2, 3]);

    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_pix24().expect("read pix24"), value);
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(
        sis.read_pix24_int().expect("read pix24 int"),
        0xAA01_0203u32.cast_signed()
    );

    // Int form writes the same bytes.
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_pix24_int(0xAA01_0203u32.cast_signed())
        .expect("write pix24 int");
    assert_eq!(sos.finish(), bytes);
    assert_eq!(Pix24::new(), Pix24::default());
}

#[test]
fn pix15_struct_round_trip() {
    let value = Pix15 {
        reserved: 1,
        red: 0b10101,
        green: 0b01010,
        blue: 0b11111,
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_pix15(&value).expect("write pix15");
    let bytes = sos.finish();
    // 1 + 10101 01010 11111 = 0xD5 0x5F (MSB-first).
    assert_eq!(bytes, vec![0xD5, 0x5F]);

    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(sis.read_pix15().expect("read pix15"), value);
    let mut sis = SwfInputStream::new(&bytes);
    assert_eq!(
        sis.read_pix15_int().expect("read pix15 int"),
        (1 << 24) | (0b10101 << 19) | (0b01010 << 11) | (0b11111 << 3)
    );

    // Int form writes the same bytes when the
    // reserved bit is 0 (Java `writePIX15(int)`
    // extracts `(value >> 19) & 0xff` into UB[5],
    // so a set reserved bit makes the red field
    // overflow UB[5] and throw upstream too).
    let zero_reserved = Pix15 {
        reserved: 0,
        ..value
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_pix15(&zero_reserved).expect("write pix15 zero");
    let zero_bytes = sos.finish();
    let packed = (0b10101 << 19) | (0b01010 << 11) | (0b11111 << 3);
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_pix15_int(packed).expect("write pix15 int");
    assert_eq!(sos.finish(), zero_bytes);
    assert_eq!(Pix15::new(), Pix15::default());
}
