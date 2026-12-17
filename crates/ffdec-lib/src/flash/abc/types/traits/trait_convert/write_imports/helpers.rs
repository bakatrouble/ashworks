// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helpers for `Trait.writeImports` (split
//! for the layout gate).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;

const KIND_PACKAGE: i32 = 22;
const KIND_PROTECTED: i32 = 24;
const KIND_STATIC_PROTECTED: i32 = 26;

pub(super) fn abc_pos_of(abc_index: &AbcIndexing, abc: &Rc<Abc>) -> Option<usize> {
    abc_index
        .abcs()
        .iter()
        .position(|candidate| Rc::ptr_eq(candidate, abc))
}

pub(super) fn trait_plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        true,
        true,
    )
}

/// All trait names of a class and its parents
/// (Java `getAllClassTraitNames`).
pub(super) fn get_all_class_trait_names(
    abc_index: &AbcIndexing,
    abc: &Abc,
    abc_pos: Option<usize>,
    class_pos: usize,
    script_index: i32,
    is_parent: bool,
    out: &mut Vec<String>,
) {
    let (Some(instance), Some(class)) = (abc.instances.get(class_pos), abc.classes.get(class_pos))
    else {
        return;
    };
    let pool = Avm2ConstantPool::new(Rc::new(abc.clone()));
    for trait_ in &instance.traits {
        if is_parent {
            let kind =
                pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0));
            if kind != KIND_PACKAGE && kind != KIND_PROTECTED {
                continue;
            }
        }
        out.push(trait_plain_name(&pool, trait_));
    }
    for trait_ in &class.traits {
        if is_parent {
            let kind =
                pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0));
            if kind != KIND_PACKAGE && kind != KIND_STATIC_PROTECTED {
                continue;
            }
        }
        out.push(trait_plain_name(&pool, trait_));
    }
    if instance.super_name == 0 {
        return;
    }
    let super_chain = pool.multiname_get_name_with_namespace(
        i32::try_from(instance.super_name).unwrap_or(0),
        &HashSet::new(),
        true,
    );
    let Some(rec) = abc_index.find_class(&super_chain.to_raw_string(), abc_pos, Some(script_index))
    else {
        return;
    };
    let (parent_pos, parent_index, parent_script) = (rec.abc_pos, rec.index, rec.script_index);
    if let Some(parent_abc) = abc_index.abc_at(parent_pos) {
        get_all_class_trait_names(
            abc_index,
            parent_abc,
            Some(parent_pos),
            parent_index,
            parent_script.unwrap_or(-1),
            true,
            out,
        );
    }
}

pub(super) fn pool_string_id(pool: &Avm2ConstantPool, value: &str) -> i32 {
    let count = pool.get_string_count();
    for index in 0..count {
        if pool.get_string(index) == value {
            return index;
        }
    }
    -1
}
