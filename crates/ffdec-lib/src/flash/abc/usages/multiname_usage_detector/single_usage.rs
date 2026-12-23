// SPDX-License-Identifier: LGPL-3.0-or-later
//! Single-multiname searches of
//! `MultinameUsageDetector` (split of
//! `multiname_usage_detector` for the layout limit).

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;

use super::super::multinames::{MultinameUsage, TRAITS_TYPE_SCRIPT};
use super::single_usage_traits::{
    class_trait_bodies, class_trait_names, method_trait_usage, slot_const_usage,
};
use super::{Ctx, lookup_body_by_index};
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

/// Usages of one multiname (Java
/// `findUsages` = `findMultinameUsage(.., true)`).
#[must_use]
pub fn find_usages(abc: &Abc, index: usize) -> Vec<MultinameUsage> {
    find_multiname_usage(abc, index, true)
}

/// Usages of one multiname (Java
/// `findMultinameUsage`).
#[must_use]
pub fn find_multiname_usage(
    abc: &Abc,
    multiname_index: usize,
    exact_match: bool,
) -> Vec<MultinameUsage> {
    let mut ret = Vec::new();
    if multiname_index == 0 {
        return ret;
    }
    for (script_pos, script) in abc.scripts.iter().enumerate() {
        let script_index = i32::try_from(script_pos).unwrap_or(i32::MAX);
        let ctx = Ctx {
            script_index,
            class_index: -1,
            trait_index: 0,
            traits_type: TRAITS_TYPE_SCRIPT,
            is_initializer: true,
            parent_trait_index: -1,
        };
        check_multiname_in_method(
            abc,
            multiname_index,
            exact_match,
            script.init_method,
            &mut ret,
            ctx,
        );
        find_multiname_in_traits(
            abc,
            &script.traits,
            multiname_index,
            exact_match,
            ctx,
            &mut ret,
        );
    }
    'typename_loop: for (t, multiname) in abc.pool.multinames.iter().enumerate().skip(1) {
        if let Multiname::TypeName { name, params } = multiname {
            if usize::try_from(*name).unwrap_or(usize::MAX) == multiname_index {
                ret.push(MultinameUsage::TypeName {
                    multiname_index,
                    typename_index: t,
                    script_index: -1,
                });
                continue;
            }
            for param in params {
                if usize::try_from(*param).unwrap_or(usize::MAX) == multiname_index {
                    ret.push(MultinameUsage::TypeName {
                        multiname_index,
                        typename_index: t,
                        script_index: -1,
                    });
                    continue 'typename_loop;
                }
            }
        }
    }
    ret
}

/// Whether a checked multiname matches the expected
/// one (Java `isSameName`, MultinameUsageDetector.java:194-222).
pub(super) fn is_same_name(
    abc: &Abc,
    expected_index: usize,
    checked_index: usize,
    exact_match: bool,
) -> bool {
    if expected_index == checked_index {
        return true;
    }
    if exact_match {
        return false;
    }
    let count = abc.pool.multinames.len();
    if expected_index >= count || checked_index >= count {
        return false;
    }
    let pool = Avm2ConstantPool::new(std::rc::Rc::new(abc.clone()));
    let expected_name = pool.multiname_name_index(i32::try_from(expected_index).unwrap_or(0));
    let checked_name = pool.multiname_name_index(i32::try_from(checked_index).unwrap_or(0));
    if expected_name != checked_name {
        return false;
    }
    match &abc.pool.multinames[checked_index] {
        Multiname::QName { ns, .. } => {
            pool.multiname_namespace_index(i32::try_from(expected_index).unwrap_or(0))
                == i32::try_from(*ns).unwrap_or(0)
        }
        Multiname::Multiname { ns_set, .. } => {
            let expected_ns =
                pool.multiname_namespace_index(i32::try_from(expected_index).unwrap_or(0));
            abc.pool
                .ns_sets
                .get(usize::try_from(*ns_set).unwrap_or(usize::MAX))
                .is_some_and(|set| {
                    set.iter()
                        .any(|ns| i32::try_from(*ns).unwrap_or(-1) == expected_ns)
                })
        }
        _ => false,
    }
}

pub(super) fn check_multiname_in_method(
    abc: &Abc,
    multiname_index: usize,
    exact_match: bool,
    method_info: u32,
    ret: &mut Vec<MultinameUsage>,
    ctx: Ctx,
) {
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_info).unwrap_or(usize::MAX))
    else {
        return;
    };
    for &param in &method.params {
        let param_index = usize::try_from(param).unwrap_or(usize::MAX);
        if is_same_name(abc, multiname_index, param_index, exact_match) {
            ret.push(MultinameUsage::MethodParams {
                multiname_index,
                script_index: ctx.script_index,
                class_index: ctx.class_index,
                trait_index: ctx.trait_index,
                traits_type: ctx.traits_type,
                parent_trait_index: ctx.parent_trait_index,
                is_initializer: ctx.is_initializer,
            });
            break;
        }
    }
    let return_index = usize::try_from(method.return_type).unwrap_or(usize::MAX);
    if is_same_name(abc, multiname_index, return_index, exact_match) {
        ret.push(MultinameUsage::MethodReturnType {
            multiname_index,
            script_index: ctx.script_index,
            class_index: ctx.class_index,
            trait_index: ctx.trait_index,
            traits_type: ctx.traits_type,
            parent_trait_index: ctx.parent_trait_index,
            is_initializer: ctx.is_initializer,
        });
    }
    let Some(body) = lookup_body_by_index(abc, method_info) else {
        return;
    };
    find_multiname_in_traits(
        abc,
        &body.traits,
        multiname_index,
        exact_match,
        Ctx {
            parent_trait_index: i32::try_from(ctx.trait_index).unwrap_or(i32::MAX),
            ..ctx
        },
        ret,
    );
    for exception in &body.exceptions {
        let name_match = is_same_name(
            abc,
            multiname_index,
            usize::try_from(exception.variable_name).unwrap_or(usize::MAX),
            exact_match,
        );
        let type_match = is_same_name(
            abc,
            multiname_index,
            usize::try_from(exception.type_name).unwrap_or(usize::MAX),
            exact_match,
        );
        if name_match || type_match {
            ret.push(MultinameUsage::MethodBody {
                multiname_index,
                script_index: ctx.script_index,
                class_index: ctx.class_index,
                trait_index: ctx.trait_index,
                traits_type: ctx.traits_type,
                parent_trait_index: ctx.parent_trait_index,
                is_initializer: ctx.is_initializer,
            });
            return;
        }
    }
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    for ins in &decoded.code {
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            if *operand_kind == DAT_MULTINAME_INDEX {
                let operand = ins.operands.get(operand_pos).copied().unwrap_or(0);
                let operand_index = usize::try_from(operand).unwrap_or(usize::MAX);
                if operand_index < abc.pool.multinames.len()
                    && is_same_name(abc, multiname_index, operand_index, exact_match)
                {
                    ret.push(MultinameUsage::MethodBody {
                        multiname_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: ctx.trait_index,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                        is_initializer: ctx.is_initializer,
                    });
                    return;
                }
            }
        }
    }
}

pub(super) fn find_multiname_in_traits(
    abc: &Abc,
    traits: &[Trait],
    multiname_index: usize,
    exact_match: bool,
    ctx: Ctx,
    ret: &mut Vec<MultinameUsage>,
) {
    for (t, trait_) in traits.iter().enumerate() {
        match trait_.tag() {
            4 => {
                class_trait_names(abc, trait_, multiname_index, exact_match, ctx, ret);
                let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                class_trait_bodies(abc, class_pos, multiname_index, exact_match, ctx, ret);
            }
            0 | 6 => slot_const_usage(abc, trait_, t, multiname_index, exact_match, ctx, ret),
            1..=3 => method_trait_usage(abc, trait_, t, multiname_index, exact_match, ctx, ret),
            _ => {}
        }
    }
}
