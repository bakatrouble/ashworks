//! Unified model tests (FLEX-296): typed decode, semantic
//! decode->encode->decode equality, spans.

use abc_core::constant_pool::{C_PACKAGE_NS, C_QNAME};
use abc_core::model::{Abc, MultinameIdx, StringIdx};
use abc_core::reader::Writer;

fn tiny_abc() -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(2);
    w.write_u30(3);
    w.write_bytes(b"Foo");
    w.write_u30(2);
    w.write_u8(C_PACKAGE_NS);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(2);
    w.write_u8(C_QNAME);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u8(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u8(0x47);
    w.write_u30(0);
    w.write_u30(0);
    w.into_inner()
}

#[test]
fn tiny_model_decodes_typed() {
    let bytes = tiny_abc();
    let abc = Abc::decode(&bytes).expect("decode");
    assert_eq!((abc.minor, abc.major), (16, 46));
    assert_eq!(abc.counts().methods, 1);
    assert_eq!(abc.counts().scripts, 1);
    assert_eq!(abc.counts().bodies, 1);
    assert_eq!(abc.methods[0].return_type, MultinameIdx::ZERO);
    assert_eq!(abc.methods[0].name, StringIdx::ZERO);
    assert_eq!(abc.scripts[0].traits.len(), 0);
    assert_eq!(abc.bodies[0].code, vec![0x47]);
    assert_eq!(
        abc.pool.multiname(MultinameIdx(1)),
        Some(&abc_core::Multiname::QName { ns: 1, name: 1 })
    );
}

#[test]
fn semantic_round_trip_equal() {
    let bytes = tiny_abc();
    let first = Abc::decode(&bytes).expect("decode");
    let encoded = abc_core::model::encode(&first).expect("encode");
    let second = Abc::decode(&encoded).expect("re-decode");
    assert_eq!(first, second);
    // Canonical tiny input also re-encodes byte-identically.
    assert_eq!(encoded, bytes);
    let rt = Abc::round_trip(&bytes).expect("round trip");
    assert_eq!(rt, first);
}

#[test]
fn spans_cover_sections_and_body() {
    let bytes = tiny_abc();
    let (abc, spans) = abc_core::model::decode_with_spans(&bytes).expect("decode");
    assert_eq!(abc.bodies.len(), 1);
    let names: Vec<&str> = spans.sections.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "pool",
            "methods",
            "metadata",
            "instances",
            "classes",
            "scripts",
            "bodies"
        ]
    );
    let body = spans.bodies[0];
    assert_eq!(body.code_len, 1);
    assert_eq!(
        &bytes[body.code_offset..body.code_offset + body.code_len],
        &[0x47]
    );
    assert_eq!(body.offset + body.total_len, bytes.len());
}

#[test]
fn truncated_and_trailing_error() {
    let mut bytes = tiny_abc();
    bytes.truncate(bytes.len() - 3);
    assert!(Abc::decode(&bytes).is_err());
    let mut trailing = tiny_abc();
    trailing.push(0);
    assert!(Abc::decode(&trailing).is_err());
}

#[test]
fn skim_counts_matches_decode() {
    let bytes = tiny_abc();
    let skim = Abc::skim_counts(&bytes).expect("skim");
    assert_eq!(skim, Abc::decode(&bytes).expect("decode").counts());
}
