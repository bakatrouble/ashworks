// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-247 minimized regression: a deep but
//! finite chain of nested if-branches must
//! decompile on both batch paths instead of
//! aborting with a native stack overflow.
//!
//! Java `printGraph` recursion level is
//! bounded by the part count (`Graph.java:4748`
//! throws past `allParts.size() + 1`), so the
//! nesting depth below is finite by
//! construction; it only exceeded the default
//! worker/main thread stacks in Rust.

use ffdec_lib::flash::abc::types::method_body::{
    BatchBodyOutcome, decompile_bodies_parallel, decompile_bodies_sequential,
};

use crate::batch_decompile_test::synthetic_abc;

/// `N` units of `pushbyte 1; pushbyte 0;
/// ifeq END`, then one shared `returnvoid`.
/// Each conditional's two successors share
/// only the final return part, so printing
/// the fallthrough branch recurses one
/// `printGraph` level per unit.
fn deep_if_chain_code(n: usize) -> Vec<u8> {
    let unit = 8usize;
    let mut code = Vec::new();
    for i in 0..n {
        let offset = (n - i - 1) * unit;
        code.extend_from_slice(&[0x24, 1, 0x24, 0, 0x13]);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "offset fits in 24 bits"
        )]
        code.extend_from_slice(&(offset as i32).to_le_bytes()[..3]);
    }
    code.push(0x47);
    code
}

#[test]
fn deep_if_chain_completes_sequential_and_parallel() {
    const N: usize = 1000;
    let mut abc = synthetic_abc();
    abc.bodies[0].code = deep_if_chain_code(N);
    abc.bodies[0].max_stack = 4;
    let seq = decompile_bodies_sequential(&abc, &[0]);
    // Two entries force the rayon pool path.
    let par = decompile_bodies_parallel(&abc, &[0, 0], 4);
    assert_eq!(seq.len(), 1);
    assert!(
        seq[0].is_ok(),
        "sequential deep chain must complete, got: {:?}",
        seq[0].failure
    );
    assert_eq!(par.len(), 2);
    assert!(
        par.iter().all(BatchBodyOutcome::is_ok),
        "parallel deep chain must complete, got: {:?}",
        par.iter().map(|o| &o.failure).collect::<Vec<_>>()
    );
    assert!(seq[0].item_count > 0, "items produced");
    // Batch renders through the IR token printer (FLEX-282),
    // whose `if (...)` spacing differs from the legacy
    // `appendTo` text; compare whitespace-normalized.
    let normalized: String = seq[0].text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(
        normalized.matches("if(1!=0)").count(),
        N,
        "every nested conditional is printed"
    );
}
