// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `MultinameUsageDetector.java` over
//! in-tree `abc` records.
//!
//! Documented deviations:
//! - Out-of-range indices are skipped (Java throws
//!   index errors).
//! - Method bodies are found by last matching body
//!   (Java `ABC.findBody` map semantics).
//! - Instruction operands come from decoding the
//!   body bytes (Java `body.getCode()`).

use abc::constant_pool::Multiname;
use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;

use super::multinames::{
    MultinameUsage, TRAITS_TYPE_CLASS, TRAITS_TYPE_INSTANCE, TRAITS_TYPE_SCRIPT,
};

/// Trait-context arguments threaded through the
/// Java detector walks.
#[derive(Clone, Copy)]
struct Ctx {
    script_index: i32,
    class_index: i32,
    trait_index: usize,
    traits_type: i32,
    is_initializer: bool,
    parent_trait_index: i32,
}

/// Detector kind (Java `getKind` returns `"string"`
/// upstream — preserved as written).
#[must_use]
pub const fn kind() -> &'static str {
    "string"
}

/// All multiname usages by multiname index (Java
/// `findAllUsage`).
#[must_use]
pub fn find_all_usage(abc: &Abc) -> Vec<Vec<MultinameUsage>> {
    let count = abc.pool.multinames.len();
    let mut ret: Vec<Vec<MultinameUsage>> = (0..count).map(|_| Vec::new()).collect();

    for (script_pos, script) in abc.scripts.iter().enumerate() {
        let script_index = i32::try_from(script_pos).unwrap_or(i32::MAX);
        check_all_in_method(
            abc,
            script.init_method,
            &mut ret,
            Ctx {
                script_index,
                class_index: -1,
                trait_index: 0,
                traits_type: TRAITS_TYPE_SCRIPT,
                is_initializer: true,
                parent_trait_index: -1,
            },
        );
        find_all_in_traits(
            abc,
            &script.traits,
            Ctx {
                script_index,
                class_index: -1,
                trait_index: 0,
                traits_type: TRAITS_TYPE_SCRIPT,
                is_initializer: true,
                parent_trait_index: -1,
            },
            &mut ret,
        );
    }

    let mut found = vec![false; count];
    for (t, multiname) in abc.pool.multinames.iter().enumerate().skip(1) {
        if let Multiname::TypeName { name, params } = multiname {
            let qname_index = usize::try_from(*name).unwrap_or(usize::MAX);
            if qname_index < count && !found[qname_index] {
                push_usage(
                    &mut ret,
                    qname_index,
                    MultinameUsage::TypeName {
                        multiname_index: qname_index,
                        typename_index: t,
                        script_index: -1,
                    },
                );
                found[qname_index] = true;
            }
            for param in params {
                let param_index = usize::try_from(*param).unwrap_or(usize::MAX);
                if param_index < count && !found[param_index] {
                    push_usage(
                        &mut ret,
                        param_index,
                        MultinameUsage::TypeName {
                            multiname_index: param_index,
                            typename_index: t,
                            script_index: -1,
                        },
                    );
                    found[param_index] = true;
                }
            }
        }
    }
    ret
}

/// Pushes a usage when the index is in range
/// (Java `ret.get(index).add` throws out of range).
fn push_usage(ret: &mut [Vec<MultinameUsage>], index: usize, usage: MultinameUsage) {
    if let Some(slot) = ret.get_mut(index) {
        slot.push(usage);
    }
}

/// Last body for a method info (Java
/// `ABC.findBody` last-wins map).
fn find_body(abc: &Abc, method_info: u32) -> Option<&MethodBody> {
    abc.bodies
        .iter()
        .rev()
        .find(|body| body.method == method_info)
}

fn check_all_in_method(abc: &Abc, method_info: u32, ret: &mut [Vec<MultinameUsage>], ctx: Ctx) {
    let count = abc.pool.multinames.len();
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_info).unwrap_or(usize::MAX))
    else {
        return;
    };
    let mut found = vec![false; count];
    for &param in &method.params {
        let param_index = usize::try_from(param).unwrap_or(usize::MAX);
        if param_index < count && !found[param_index] {
            push_usage(
                ret,
                param_index,
                MultinameUsage::MethodParams {
                    multiname_index: param_index,
                    script_index: ctx.script_index,
                    class_index: ctx.class_index,
                    trait_index: ctx.trait_index,
                    traits_type: ctx.traits_type,
                    parent_trait_index: ctx.parent_trait_index,
                    is_initializer: ctx.is_initializer,
                },
            );
            found[param_index] = true;
        }
    }
    let return_index = usize::try_from(method.return_type).unwrap_or(usize::MAX);
    push_usage(
        ret,
        return_index,
        MultinameUsage::MethodReturnType {
            multiname_index: return_index,
            script_index: ctx.script_index,
            class_index: ctx.class_index,
            trait_index: ctx.trait_index,
            traits_type: ctx.traits_type,
            parent_trait_index: ctx.parent_trait_index,
            is_initializer: ctx.is_initializer,
        },
    );

    let Some(body) = find_body(abc, method_info) else {
        return;
    };
    find_all_in_traits(
        abc,
        &body.traits,
        Ctx {
            parent_trait_index: i32::try_from(ctx.trait_index).unwrap_or(i32::MAX),
            ..ctx
        },
        ret,
    );
    let mut found = vec![false; count];
    for exception in &body.exceptions {
        for &index in &[exception.variable_name, exception.type_name] {
            let index_pos = usize::try_from(index).unwrap_or(usize::MAX);
            if index_pos < count && !found[index_pos] {
                push_usage(
                    ret,
                    index_pos,
                    MultinameUsage::MethodBody {
                        multiname_index: index_pos,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: ctx.trait_index,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                        is_initializer: ctx.is_initializer,
                    },
                );
                found[index_pos] = true;
            }
        }
    }
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    for ins in &decoded.code {
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            if *operand_kind == DAT_MULTINAME_INDEX {
                let operand = ins.operands.get(operand_pos).copied().unwrap_or(0);
                let index = usize::try_from(operand).unwrap_or(usize::MAX);
                if index < count && !found[index] {
                    push_usage(
                        ret,
                        index,
                        MultinameUsage::MethodBody {
                            multiname_index: index,
                            script_index: ctx.script_index,
                            class_index: ctx.class_index,
                            trait_index: ctx.trait_index,
                            traits_type: ctx.traits_type,
                            parent_trait_index: ctx.parent_trait_index,
                            is_initializer: ctx.is_initializer,
                        },
                    );
                    found[index] = true;
                }
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "Java findAllMultinameUsageInTraits ports branch-by-branch"
)]
fn find_all_in_traits(abc: &Abc, traits: &[Trait], ctx: Ctx, ret: &mut [Vec<MultinameUsage>]) {
    for (t, trait_) in traits.iter().enumerate() {
        match trait_.tag() {
            // TraitClass
            4 => {
                let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    name_index,
                    MultinameUsage::ClassName {
                        multiname_index: name_index,
                        class_index: class_pos,
                        script_index: ctx.script_index,
                    },
                );
                let Some(instance) = abc.instances.get(class_pos) else {
                    continue;
                };
                let Some(class) = abc.classes.get(class_pos) else {
                    continue;
                };
                let instance_name = usize::try_from(instance.name).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    instance_name,
                    MultinameUsage::ClassName {
                        multiname_index: instance_name,
                        class_index: class_pos,
                        script_index: ctx.script_index,
                    },
                );
                let super_index = usize::try_from(instance.super_name).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    super_index,
                    MultinameUsage::SuperClass {
                        multiname_index: super_index,
                        class_index: class_pos,
                        script_index: ctx.script_index,
                    },
                );
                for interface in &instance.interfaces {
                    let interface_index = usize::try_from(*interface).unwrap_or(usize::MAX);
                    push_usage(
                        ret,
                        interface_index,
                        MultinameUsage::SuperInterface {
                            multiname_index: interface_index,
                            class_index: class_pos,
                            script_index: ctx.script_index,
                        },
                    );
                }
                let base = Ctx {
                    script_index: -1,
                    class_index: i32::try_from(class_pos).unwrap_or(i32::MAX),
                    trait_index: 0,
                    is_initializer: true,
                    parent_trait_index: -1,
                    traits_type: ctx.traits_type,
                };
                check_all_in_method(
                    abc,
                    instance.init_method,
                    ret,
                    Ctx {
                        traits_type: TRAITS_TYPE_INSTANCE,
                        ..base
                    },
                );
                check_all_in_method(
                    abc,
                    class.init_method,
                    ret,
                    Ctx {
                        traits_type: TRAITS_TYPE_CLASS,
                        ..base
                    },
                );
                find_all_in_traits(
                    abc,
                    &instance.traits,
                    Ctx {
                        traits_type: TRAITS_TYPE_INSTANCE,
                        ..base
                    },
                    ret,
                );
                find_all_in_traits(
                    abc,
                    &class.traits,
                    Ctx {
                        traits_type: TRAITS_TYPE_CLASS,
                        ..base
                    },
                    ret,
                );
            }
            // TraitSlotConst
            0 | 6 => {
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    name_index,
                    MultinameUsage::ConstVarName {
                        multiname_index: name_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                    },
                );
                let type_index = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    type_index,
                    MultinameUsage::ConstVarType {
                        multiname_index: type_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                    },
                );
            }
            // TraitMethodGetterSetter
            1..=3 => {
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                push_usage(
                    ret,
                    name_index,
                    MultinameUsage::MethodName {
                        multiname_index: name_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                        trait_kind: trait_.tag(),
                    },
                );
                check_all_in_method(
                    abc,
                    trait_.slot_or_disp,
                    ret,
                    Ctx {
                        trait_index: t,
                        is_initializer: false,
                        ..ctx
                    },
                );
            }
            _ => {}
        }
    }
}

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
fn is_same_name(abc: &Abc, expected_index: usize, checked_index: usize, exact_match: bool) -> bool {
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
    let pool = crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(
        std::rc::Rc::new(abc.clone()),
    );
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

fn check_multiname_in_method(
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
    let Some(body) = find_body(abc, method_info) else {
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

#[allow(
    clippy::too_many_lines,
    reason = "Java findMultinameUsageInTraits ports branch-by-branch"
)]
fn find_multiname_in_traits(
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
                let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                if is_same_name(abc, multiname_index, name_index, exact_match) {
                    ret.push(MultinameUsage::ClassName {
                        multiname_index,
                        class_index: class_pos,
                        script_index: ctx.script_index,
                    });
                }
                let Some(instance) = abc.instances.get(class_pos) else {
                    continue;
                };
                let Some(class) = abc.classes.get(class_pos) else {
                    continue;
                };
                let super_index = usize::try_from(instance.super_name).unwrap_or(usize::MAX);
                if is_same_name(abc, multiname_index, super_index, exact_match) {
                    ret.push(MultinameUsage::SuperClass {
                        multiname_index,
                        class_index: class_pos,
                        script_index: ctx.script_index,
                    });
                }
                for interface in &instance.interfaces {
                    let interface_index = usize::try_from(*interface).unwrap_or(usize::MAX);
                    if is_same_name(abc, multiname_index, interface_index, exact_match) {
                        ret.push(MultinameUsage::SuperInterface {
                            multiname_index,
                            class_index: class_pos,
                            script_index: ctx.script_index,
                        });
                    }
                }
                let base = Ctx {
                    script_index: -1,
                    class_index: i32::try_from(class_pos).unwrap_or(i32::MAX),
                    trait_index: 0,
                    traits_type: ctx.traits_type,
                    is_initializer: true,
                    parent_trait_index: -1,
                };
                check_multiname_in_method(
                    abc,
                    multiname_index,
                    exact_match,
                    instance.init_method,
                    ret,
                    Ctx {
                        traits_type: TRAITS_TYPE_INSTANCE,
                        ..base
                    },
                );
                check_multiname_in_method(
                    abc,
                    multiname_index,
                    exact_match,
                    class.init_method,
                    ret,
                    Ctx {
                        traits_type: TRAITS_TYPE_CLASS,
                        ..base
                    },
                );
                find_multiname_in_traits(
                    abc,
                    &instance.traits,
                    multiname_index,
                    exact_match,
                    Ctx {
                        traits_type: TRAITS_TYPE_INSTANCE,
                        ..base
                    },
                    ret,
                );
                find_multiname_in_traits(
                    abc,
                    &class.traits,
                    multiname_index,
                    exact_match,
                    Ctx {
                        traits_type: TRAITS_TYPE_CLASS,
                        ..base
                    },
                    ret,
                );
            }
            0 | 6 => {
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                if is_same_name(abc, multiname_index, name_index, exact_match) {
                    ret.push(MultinameUsage::ConstVarName {
                        multiname_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                    });
                }
                let type_index = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
                if is_same_name(abc, multiname_index, type_index, exact_match) {
                    ret.push(MultinameUsage::ConstVarType {
                        multiname_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                    });
                }
            }
            1..=3 => {
                let name_index = usize::try_from(trait_.name).unwrap_or(usize::MAX);
                if is_same_name(abc, multiname_index, name_index, exact_match) {
                    ret.push(MultinameUsage::MethodName {
                        multiname_index,
                        script_index: ctx.script_index,
                        class_index: ctx.class_index,
                        trait_index: t,
                        traits_type: ctx.traits_type,
                        parent_trait_index: ctx.parent_trait_index,
                        trait_kind: trait_.tag(),
                    });
                }
                check_multiname_in_method(
                    abc,
                    multiname_index,
                    exact_match,
                    trait_.slot_or_disp,
                    ret,
                    Ctx {
                        trait_index: t,
                        is_initializer: false,
                        ..ctx
                    },
                );
            }
            _ => {}
        }
    }
}
