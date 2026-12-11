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
