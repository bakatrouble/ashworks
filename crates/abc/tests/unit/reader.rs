//! `Reader`/`Writer` cursor tests (moved from `crates/abc/src/reader.rs`):
//! `u30` edge values and negative-`int` five-byte forms round-trip.

use abc::reader::{Error, Reader, Writer};

#[test]
fn u30_round_trip_edge_values() {
    for v in [
        0u32,
        1,
        127,
        128,
        16_383,
        16_384,
        2_097_151,
        2_097_152,
        268_435_455,
        268_435_456,
        u32::MAX,
    ] {
        let mut w = Writer::new();
        w.write_u30(v);
        let bytes = w.into_inner();
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read_u30().unwrap(), v, "u30 {v}");
        assert_eq!(r.remaining(), 0);
    }
}

#[test]
fn int_negative_takes_five_bytes() {
    for v in [0i32, -1, -2, i32::MIN, i32::MAX, 42] {
        let mut w = Writer::new();
        w.write_int(v);
        let bytes = w.into_inner();
        if v < 0 {
            assert_eq!(bytes.len(), 5, "negative {v} must use 5 bytes");
        }
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read_int().unwrap(), v);
    }
}

#[test]
fn eof_is_an_error() {
    let mut r = Reader::new(&[0x80]);
    assert!(matches!(r.read_u30(), Err(Error::UnexpectedEof { .. })));
}

#[test]
fn s24_sign_extends_and_round_trips() {
    for v in [
        0i32, 1, -1, 127, -128, 8_388_607, -8_388_608, 0x12_3456, -0x12_3456,
    ] {
        let raw = v & 0x00ff_ffff;
        let bytes = [
            u8::try_from(raw & 0xff).unwrap(),
            u8::try_from((raw >> 8) & 0xff).unwrap(),
            u8::try_from((raw >> 16) & 0xff).unwrap(),
        ];
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read_s24().unwrap(), v, "s24 {v}");
        assert_eq!(r.remaining(), 0);
    }
    let mut r = Reader::new(&[0, 0]);
    assert!(matches!(r.read_s24(), Err(Error::UnexpectedEof { .. })));
}

#[test]
fn seek_and_mark_are_bounded() {
    let bytes = [1u8, 2, 3, 4];
    let mut r = Reader::new(&bytes);
    assert_eq!(r.read_u8().unwrap(), 1);
    let at = r.mark();
    assert_eq!(r.read_u8().unwrap(), 2);
    r.seek(at).unwrap();
    assert_eq!(r.read_u8().unwrap(), 2);
    r.seek(bytes.len()).unwrap();
    assert_eq!(r.remaining(), 0);
    assert!(matches!(
        r.seek(bytes.len() + 1),
        Err(Error::UnexpectedEof { .. })
    ));
}

#[test]
fn u30_len_matches_the_writer() {
    for v in [
        0u32,
        1,
        127,
        128,
        16_383,
        16_384,
        2_097_151,
        2_097_152,
        268_435_455,
        268_435_456,
        u32::MAX,
    ] {
        let mut w = Writer::new();
        w.write_u30(v);
        assert_eq!(w.into_inner().len(), Reader::u30_len(v), "u30 {v}");
    }
}

#[test]
fn s24_writer_round_trips_and_truncates() {
    for v in [0i32, 1, -1, 0x7f_ffff, -0x80_0000, 0x12_3456, -0x12_3456] {
        let mut w = Writer::new();
        w.write_s24(v);
        let bytes = w.into_inner();
        assert_eq!(bytes.len(), 3, "s24 {v} must be 3 bytes");
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read_s24().unwrap(), v, "s24 {v}");
    }
    // FFDec `writeS24` keeps the low 24 bits, no range check.
    let mut w = Writer::new();
    w.write_s24(0x0123_4567);
    assert_eq!(w.into_inner(), [0x67, 0x45, 0x23]);
}
