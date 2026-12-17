// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/abc/usages`:
//! `MultinameUsageDetector` + the multiname usage
//! records, plus `ABC.getCollidingMultinameUsages`.
//! The `simple/` detector subpackage
//! (`ABCSimpleUsageDetector`/`ABCWalker`/`ABCCleaner`)
//! is not ported (no consumer in this lane).

pub mod multiname_usage_detector;
pub mod multinames;
pub mod usage;

pub use usage::Usage;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::constant_pool::Multiname;
use abc::structured::Abc;

pub use multiname_usage_detector::{find_all_usage, find_multiname_usage, find_usages};
pub use multinames::MultinameUsage;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

/// Colliding multiname usages (Java
/// `ABC.getCollidingMultinameUsages`,
/// ABC.java:1792-1847; deduplicated by structural
/// equality — Java `HashSet<MultinameUsage>`).
/// The display-namespace reset side effect has no
/// in-tree flag and is skipped.
#[must_use]
pub fn get_colliding_multiname_usages(abc: &Abc) -> Vec<MultinameUsage> {
    let pool = Avm2ConstantPool::new(Rc::new(abc.clone()));
    let empty: HashSet<String> = HashSet::new();
    let mut name_to_indices: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, multiname) in abc.pool.multinames.iter().enumerate().skip(1) {
        if matches!(
            multiname,
            Multiname::QName { .. } | Multiname::QNameA { .. }
        ) {
            let name = pool.multiname_get_name(
                i32::try_from(index).unwrap_or(0),
                &empty,
                &[],
                true,
                false,
            );
            name_to_indices.entry(name).or_default().push(index);
        }
    }
    let usages_list = find_all_usage(abc);
    let mut colliding: Vec<MultinameUsage> = Vec::new();
    let mut seen: HashSet<MultinameUsage> = HashSet::new();
    for indices in name_to_indices.values() {
        if indices.len() <= 1 {
            continue;
        }
        let mut all_usages: Vec<Vec<MultinameUsage>> = Vec::new();
        for &index in indices {
            let Some(usages) = usages_list.get(index) else {
                continue;
            };
            for usage in usages {
                for prev_usages in &all_usages {
                    for prev_usage in prev_usages {
                        if prev_usage.collides(usage, abc) {
                            for colliding_usage in [usage.clone(), prev_usage.clone()] {
                                if seen.insert(colliding_usage.clone()) {
                                    colliding.push(colliding_usage);
                                }
                            }
                        }
                    }
                }
            }
            all_usages.push(usages.clone());
        }
    }
    colliding
}
