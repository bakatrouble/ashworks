// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-250 regression: a `dup <binop>` chain must
//! decompile in linear time/memory.
//!
//! Corpus shape (idx1813-class bodies): straight-line
//! obfuscated bytecode repeating `dup` + arithmetic, so
//! each binary op consumes two copies of the *same*
//! subtree and produces one twice as large. Java shares
//! the subtree object (`DupIns` pushes the same
//! reference into `SetTemporaryItem`/
//! `DuplicateSourceItem`/`DuplicateItem`), making the
//! graph a linear-size DAG. The port deep-cloned it per
//! level (exponential memory, 73-86 GiB corpus peaks)
//! and rendered both operands expanded via a hardcoded
//! temp index 0 (exponential text).
//!
//! The test itself is capped: the decompile runs on a
//! worker thread behind a receive timeout, and the
//! rendered text length is asserted linear in the
//! chain length. Pre-fix this shape OOM-killed at an
//! 8 GiB cap in ~17s for 30 pairs; 200 pairs here is
//! unreachable pre-fix by either bound.

use std::sync::mpsc;
use std::time::Duration;

use abc::constant_pool::ConstantPool;
use abc::structured::{Abc, Method, MethodBody};
use ffdec_lib::flash::abc::types::method_body::decompile_bodies_sequential;

/// `getlocal0 pushscope (dup add) x pairs pop returnvoid`.
fn dup_add_abc(pairs: usize) -> Abc {
    let mut code = vec![0xd0, 0x30];
    for _ in 0..pairs {
        code.extend_from_slice(&[0x2a, 0xa0]);
    }
    code.extend_from_slice(&[0x29, 0x47]);
    Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: Vec::new(),
        },
        methods: vec![Method {
            return_type: 0,
            params: Vec::new(),
            name: 0,
            flags: 0,
            optional: Vec::new(),
            param_names: Vec::new(),
        }],
        metadata: Vec::new(),
        instances: Vec::new(),
        classes: Vec::new(),
        scripts: Vec::new(),
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 8,
            max_locals: 1,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code,
            exceptions: Vec::new(),
            traits: Vec::new(),
        }],
    }
}

#[test]
fn dup_binop_chain_decompiles_in_bounded_time_and_text() {
    const PAIRS: usize = 200;
    let abc = dup_add_abc(PAIRS);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let outcomes = decompile_bodies_sequential(&abc, &[0]);
        let outcome = outcomes.into_iter().next();
        let _ = tx.send(outcome.map(|o| (o.item_count, o.text.len(), o.failure.is_some())));
    });
    let (item_count, text_len, failed) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("dup-add chain decompile exceeded 30s bound (FLEX-250)")
        .expect("body outcome missing");
    assert!(!failed, "dup-add chain body must decompile cleanly");
    // Linear text: one temp assignment per pair plus the
    // final statement; exponential rendering would never
    // reach this bound (or the timeout above).
    assert!(
        text_len < PAIRS * 64,
        "rendered text {text_len} not linear in {PAIRS} dup-add pairs"
    );
    assert!(
        item_count <= PAIRS * 2 + 8,
        "item count {item_count} not linear in {PAIRS} dup-add pairs"
    );
}
