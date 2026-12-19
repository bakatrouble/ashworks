//! `Reader`/`Writer` cursor tests (moved from `crates/abc/src/reader.rs`):
//! `u30` edge values and negative-`int` five-byte forms round-trip.

use abc_core::reader::{Error, Reader, Writer};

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

// Java `BytecodeBuffer.writeU8(pos, v)` (BytecodeBuffer.java:105):
// `bytecodes[pos] = (byte) v` — overwrite in place, no resize.
#[test]
fn write_u8_at_overwrites_in_place() {
    let mut w = Writer::new();
    w.write_bytes(&[1, 2, 3]);
    assert_eq!(w.len(), 3);
    w.write_u8_at(1, 0xff);
    assert_eq!(w.len(), 3, "overwrite must not grow the buffer");
    assert_eq!(w.as_slice(), [1, 0xff, 3]);
    w.write_u8_at(0, 0);
    w.write_u8_at(2, 0x7f);
    assert_eq!(w.into_inner(), [0, 0xff, 0x7f]);
}

// Java throws ArrayIndexOutOfBoundsException past the array end; the Rust
// `Vec` indexing panic is the analogue (no slack capacity is exposed).
#[test]
#[should_panic(expected = "index out of bounds")]
fn write_u8_at_panics_past_end() {
    let mut w = Writer::new();
    w.write_bytes(&[1]);
    w.write_u8_at(1, 0);
}

// Java `BytecodeBuffer.writeS24(pos, v)` (BytecodeBuffer.java:122): the
// low 24 bits land at `pos..pos+3`; used by `Encoder` peephole
// `setOpcodeAt`-style patching and `BytecodeBuffer2.updateOffset`
// (Encoder.java:3033, 3059).
#[test]
fn write_s24_at_overwrites_low_24_bits() {
    let mut w = Writer::new();
    w.write_bytes(&[0xaa, 0, 0, 0, 0xbb]);
    w.write_s24_at(1, 0x12_3456);
    assert_eq!(w.as_slice(), [0xaa, 0x56, 0x34, 0x12, 0xbb]);
    w.write_s24_at(1, -1);
    assert_eq!(w.as_slice(), [0xaa, 0xff, 0xff, 0xff, 0xbb]);
    // Truncation to the low 24 bits, like the append form.
    w.write_s24_at(1, 0x0123_4567);
    assert_eq!(w.into_inner(), [0xaa, 0x67, 0x45, 0x23, 0xbb]);

    // Placeholder-then-patch (the `Asm::finish` branch pattern).
    let mut w = Writer::new();
    w.write_u8(0x10);
    w.write_s24(0);
    w.write_s24_at(1, -5);
    let bytes = w.into_inner();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.read_u8().unwrap(), 0x10);
    assert_eq!(r.read_s24().unwrap(), -5);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn write_s24_at_panics_when_field_crosses_end() {
    let mut w = Writer::new();
    w.write_bytes(&[0, 0]);
    w.write_s24_at(0, 1);
}

// Java `BytecodeBuffer.writeBytes(b, start, end)` (BytecodeBuffer.java:195):
// appends `b[start..end]` (inclusive start, exclusive end).
#[test]
fn write_bytes_range_appends_subrange() {
    let src = [10u8, 11, 12, 13, 14];
    let mut w = Writer::new();
    w.write_bytes_range(&src, 1, 4);
    assert_eq!(w.as_slice(), [11, 12, 13]);
    // Empty and reversed ranges append nothing (the Java loop body
    // never runs for `end <= start`), even past the source end.
    w.write_bytes_range(&src, 3, 3);
    w.write_bytes_range(&src, 4, 2);
    w.write_bytes_range(&src, 99, 99);
    assert_eq!(w.into_inner(), [11, 12, 13]);
}

#[test]
#[should_panic(expected = "range end index 3 out of range")]
fn write_bytes_range_panics_past_source_end() {
    let src = [1u8, 2];
    let mut w = Writer::new();
    w.write_bytes_range(&src, 0, 3);
}

// Java `BytecodeBuffer.readBytes(length)` (BytecodeBuffer.java:284):
// owned copy, cursor advances by `length`.
#[test]
fn read_bytes_owned_copies_and_advances() {
    let mut r = Reader::new(&[1u8, 2, 3, 4, 5]);
    let owned = r.read_bytes_owned(2).unwrap();
    assert_eq!(owned, [1, 2]);
    assert_eq!(r.pos(), 2);
    assert_eq!(r.remaining(), 3);
    assert_eq!(r.read_bytes_owned(3).unwrap(), [3, 4, 5]);
    assert!(matches!(
        r.read_bytes_owned(1),
        Err(Error::UnexpectedEof { .. })
    ));
}
