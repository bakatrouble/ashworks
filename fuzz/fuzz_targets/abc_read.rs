#![no_main]
//! Fuzz the Ruffle AVM2 reader over raw DoABC payloads
//! (`swf::avm2::read::Reader::read`).
//!
//! Property: on success every pool count is bounded by the input length
//! (each entry consumes ≥1 input byte), so a corrupt `u30` count cannot
//! have produced an unbounded allocation that survived the read.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let Ok(abc) = flex_swf::limits::read_abc_checked(data) else {
        return;
    };
    let pool = &abc.constant_pool;
    let n = data.len();
    assert!(pool.ints.len() <= n, "ints count over input");
    assert!(pool.uints.len() <= n, "uints count over input");
    assert!(pool.doubles.len() <= n, "doubles count over input");
    assert!(pool.strings.len() <= n, "strings count over input");
    assert!(pool.namespaces.len() <= n, "namespaces count over input");
    assert!(pool.namespace_sets.len() <= n, "nssets count over input");
    assert!(pool.multinames.len() <= n, "multinames count over input");
    assert!(abc.methods.len() <= n, "methods count over input");
    assert!(abc.instances.len() <= n, "instances count over input");
    assert!(abc.classes.len() <= n, "classes count over input");
    assert!(abc.scripts.len() <= n, "scripts count over input");
    assert!(abc.method_bodies.len() <= n, "bodies count over input");
});
