//! Stage 5 serial trait-keep transfers: one trait's keep
//! effects for the serial fixpoint in `super::reach` (the
//! parallel delta form lives in `super::reach_delta`). Moved
//! out of `reach.rs` for the layout cap.

use crate::constant_pool::ConstantPool;
use crate::structured::Trait;

use super::reach_names::{ClassName, ref_matches};

pub(super) fn trait_keeps(
    pool: &ConstantPool,
    names: &[Option<ClassName>],
    excisable: &[bool],
    script_level: bool,
    keep_class: &mut [bool],
    keep_method: &mut [bool],
    t: &Trait,
) -> bool {
    let mut changed = false;
    match t.tag() {
        1..=3 | 5 => {
            let m = t.type_or_target as usize;
            if !keep_method[m] {
                keep_method[m] = true;
                changed = true;
            }
        }
        4 => {
            let c = t.type_or_target as usize;
            if !keep_class[c] && (!script_level || !excisable[c]) {
                keep_class[c] = true;
                changed = true;
            }
        }
        0 | 6 => {
            for (c, name) in names.iter().enumerate() {
                if !keep_class[c]
                    && name
                        .as_ref()
                        .is_some_and(|n| ref_matches(pool, t.type_or_target, n))
                {
                    keep_class[c] = true;
                    changed = true;
                }
            }
        }
        _ => {}
    }
    changed
}
