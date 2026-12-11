//! `AbcFile` section-walk tests (moved from `crates/abc/src/abc.rs`):
//! decode through the public `abc` API and assert counts, pools and
//! byte-exact round-trips.

use abc::constant_pool::{Multiname, C_PACKAGE_NS};
use abc::reader::Writer;
use abc::AbcFile;

/// Minimal hand-built ABC: minor 16 / major 46, one string, one
/// QName + namespace, one method, one script, one empty body.
fn tiny_abc() -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    // pool
    w.write_u30(0); // ints
    w.write_u30(0); // uints
    w.write_u30(0); // doubles
                    // strings: ["", "Foo"]
    w.write_u30(2);
    w.write_u30(3);
    w.write_bytes(b"Foo");
    // namespaces: ["", package("Foo")]
    w.write_u30(2);
    w.write_u8(C_PACKAGE_NS);
    w.write_u30(1);
    // nssets: empty
    w.write_u30(0);
    // multinames: ["", QName(ns=1, name=1)]
    w.write_u30(2);
    w.write_u8(abc::constant_pool::C_QNAME);
    w.write_u30(1);
    w.write_u30(1);
    // methods: one `() -> void`
    w.write_u30(1);
    w.write_u30(0); // params
    w.write_u30(0); // return type (0 = Object/Any)
    w.write_u30(0); // name
    w.write_u8(0); // flags
                   // metadata: none
    w.write_u30(0);
    // classes: none
    w.write_u30(0);
    // scripts: one, init = method 0, no traits
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    // bodies: one empty body for method 0
    w.write_u30(1);
    w.write_u30(0); // method
    w.write_u30(1); // max_stack
    w.write_u30(1); // max_regs
    w.write_u30(0); // scope_depth
    w.write_u30(0); // max_scope
    w.write_u30(1); // code length
    w.write_u8(0x47); // returnvoid
    w.write_u30(0); // exceptions
    w.write_u30(0); // traits
    w.into_inner()
}

#[test]
fn tiny_file_round_trips_byte_exact() {
    let bytes = tiny_abc();
    let file = AbcFile::round_trip(&bytes).unwrap();
    assert_eq!((file.minor, file.major), (16, 46));
    assert_eq!(file.counts.methods, 1);
    assert_eq!(file.counts.scripts, 1);
    assert_eq!(file.counts.bodies, 1);
    assert_eq!(file.counts.classes, 0);
    assert_eq!(file.pool.multinames[1], Multiname::QName { ns: 1, name: 1 });
    assert_eq!(file.pool.get_string(1), Some(Ok("Foo")));
}

#[test]
fn truncated_file_errors() {
    let mut bytes = tiny_abc();
    bytes.truncate(bytes.len() - 3);
    assert!(AbcFile::decode(&bytes).is_err());
}

#[test]
fn trailing_bytes_error() {
    let mut bytes = tiny_abc();
    bytes.push(0);
    assert!(AbcFile::decode(&bytes).is_err());
}
