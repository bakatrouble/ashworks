// SPDX-License-Identifier: LGPL-3.0-or-later
//! `findAllUsage` walks of `MultinameUsageDetector`
//! (split of `multiname_usage_detector` for the
//! layout limit).

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;

use super::super::multinames::{
    MultinameUsage, TRAITS_TYPE_CLASS, TRAITS_TYPE_INSTANCE, TRAITS_TYPE_SCRIPT,
};
use super::{Ctx, find_body, push_usage};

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

#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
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
                    trait_.method_info(),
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
