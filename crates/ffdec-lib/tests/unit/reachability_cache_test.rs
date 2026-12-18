// SPDX-License-Identifier: LGPL-3.0-or-later
//! `PartBitSet` range/intersection semantics (FLEX-252):
//! Java `BitSet` behavior behind the postdominator fixed
//! point and reachability cache.

use ffdec_lib::graph::graph::reachability_cache::PartBitSet;

#[test]
fn all_set_covers_exact_range() {
    for len in [0usize, 1, 63, 64, 65, 130] {
        let bits = PartBitSet::all_set(len);
        for index in 0..len {
            assert!(bits.get(index), "len {len} index {index}");
        }
        assert!(!bits.get(len), "len {len} past end");
    }
}

#[test]
fn and_with_intersects_and_trims() {
    let mut left = PartBitSet::all_set(130);
    left.and_with(&PartBitSet::all_set(65));
    assert!(left.get(64));
    assert!(!left.get(65));
    assert!(!left.get(129));
    // Logical equality ignores trailing zero words.
    let mut sparse = PartBitSet::new();
    sparse.set(64);
    left.and_with(&sparse);
    assert!(left.get(64));
    assert!(!left.get(0));
    assert_eq!(left, sparse);
}

#[test]
fn set_grows_and_reads_back() {
    let mut bits = PartBitSet::new();
    bits.set(0);
    bits.set(200);
    assert!(bits.get(0));
    assert!(bits.get(200));
    assert!(!bits.get(1));
    assert!(!bits.get(201));
}
