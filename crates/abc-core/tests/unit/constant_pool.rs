//! `ConstantPool` round-trip tests (moved from
//! `crates/abc/src/constant_pool.rs`): encode through the public pool API
//! and decode back.

use abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use abc_core::reader::{Error, Reader, Writer};

fn sample_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, -1, 0, 42, i32::MIN, i32::MAX],
        uints: vec![0, 0, 300, u32::MAX],
        doubles: vec![0, 0.5f64.to_bits(), f64::NAN.to_bits()],
        decimals: None,
        strings: vec![Vec::new(), b"hello".to_vec(), "héllo⚡".as_bytes().to_vec()],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 1)],
        ns_sets: vec![Vec::new(), vec![1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::Multiname { name: 2, ns_set: 1 },
            Multiname::TypeName {
                name: 1,
                params: vec![1, 1],
            },
            Multiname::RTQNameL,
        ],
    }
}

#[test]
fn pool_round_trip() {
    let pool = sample_pool();
    let mut w = Writer::new();
    pool.encode(&mut w);
    let bytes = w.into_inner();
    let mut r = Reader::new(&bytes);
    let back = ConstantPool::decode(&mut r, false).unwrap();
    assert_eq!(pool, back);
    assert_eq!(r.remaining(), 0);
}

#[test]
fn empty_pool_round_trip() {
    let pool = ConstantPool {
        ints: Vec::new(),
        uints: Vec::new(),
        doubles: Vec::new(),
        decimals: None,
        strings: Vec::new(),
        namespaces: Vec::new(),
        ns_sets: Vec::new(),
        multinames: Vec::new(),
    };
    let mut w = Writer::new();
    pool.encode(&mut w);
    let bytes = w.into_inner();
    assert_eq!(bytes, vec![0; 7]);
    let mut r = Reader::new(&bytes);
    assert_eq!(ConstantPool::decode(&mut r, false).unwrap(), pool);
}

#[test]
fn decimal_pool_gated_by_flag() {
    let mut pool = sample_pool();
    pool.decimals = Some(vec![[0u8; 16], [7u8; 16]]);
    let mut w = Writer::new();
    pool.encode(&mut w);
    let bytes = w.into_inner();
    let mut r = Reader::new(&bytes);
    assert_eq!(ConstantPool::decode(&mut r, true).unwrap(), pool);
}

#[test]
fn bad_multiname_kind_errors() {
    let bytes = [
        0x00, // ints
        0x00, // uints
        0x00, // doubles
        0x00, // strings
        0x00, // namespaces
        0x00, // nssets
        0x02, // multinames: count 2
        0xFF, // bad kind
    ];
    let mut r = Reader::new(&bytes);
    assert!(matches!(
        ConstantPool::decode(&mut r, false),
        Err(Error::InvalidData(_))
    ));
}
