// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fast non-cryptographic hasher for integer/pointer keys in
//! hot graph walks (Java `HashMap`/`HashSet` over identity or
//! `(start,end)` keys; the std SipHash per lookup dominated
//! reachability walks). FxHash-style multiply-xor;
//! only for internal small-key maps, never for untrusted input.

use crate::numconv::wrap_u64_usize;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

/// Multiply-xor hasher state.
#[derive(Debug, Default)]
pub struct FastHasher {
    hash: u64,
}

impl FastHasher {
    fn add(&mut self, value: u64) {
        self.hash = (self.hash.rotate_left(5) ^ value).wrapping_mul(SEED);
    }
}

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.hash
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.add(u64::from(*byte));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.add(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.add(wrap_u64_usize(value));
    }

    fn write_i8(&mut self, value: i8) {
        self.add(u64::from(value.cast_unsigned()));
    }

    fn write_i16(&mut self, value: i16) {
        self.add(u64::from(value.cast_unsigned()));
    }

    fn write_i32(&mut self, value: i32) {
        self.add(u64::from(value.cast_unsigned()));
    }

    fn write_i64(&mut self, value: i64) {
        self.add(value.cast_unsigned());
    }

    fn write_isize(&mut self, value: isize) {
        self.add(wrap_u64_usize(value.cast_unsigned()));
    }
}

/// `BuildHasherDefault` alias for [`FastHasher`].
pub type FastBuildHasher = BuildHasherDefault<FastHasher>;

/// Fast-hasher map alias.
pub type FastHashMap<K, V, S = FastBuildHasher> = HashMap<K, V, S>;

/// Fast-hasher set alias.
pub type FastHashSet<K, S = FastBuildHasher> = HashSet<K, S>;

/// Empty fast-hasher map.
#[must_use]
pub fn fast_hash_map<K, V>() -> HashMap<K, V, FastBuildHasher> {
    HashMap::with_hasher(FastBuildHasher::default())
}

/// Empty fast-hasher set.
#[must_use]
pub fn fast_hash_set<K>() -> HashSet<K, FastBuildHasher> {
    HashSet::with_hasher(FastBuildHasher::default())
}
