// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait arms of the single-multiname search
//! (split of `single_usage` for the layout limit).

use ash_abc_core::structured::{Abc, Trait};

use super::super::multinames::{MultinameUsage, TRAITS_TYPE_CLASS, TRAITS_TYPE_INSTANCE};
use super::Ctx;
use super::single_usage::{check_multiname_in_method, find_multiname_in_traits, is_same_name};

/// TraitClass name usages (single-name search).
pub(super) fn class_trait_names(
    abc: &Abc,
    trait_: &Trait,
    multiname_index: usize,
    exact_match: bool,
    ctx: Ctx,
    ret: &mut Vec<MultinameUsage>,
) {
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
        return;
    };
    let Some(_class) = abc.classes.get(class_pos) else {
        return;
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
}

/// TraitClass method/trait recursion (single-name search).
pub(super) fn class_trait_bodies(
    abc: &Abc,
    class_pos: usize,
    multiname_index: usize,
    exact_match: bool,
    ctx: Ctx,
    ret: &mut Vec<MultinameUsage>,
) {
    let Some(instance) = abc.instances.get(class_pos) else {
        return;
    };
    let Some(class) = abc.classes.get(class_pos) else {
        return;
    };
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

/// TraitSlotConst usages (single-name search).
pub(super) fn slot_const_usage(
    abc: &Abc,
    trait_: &Trait,
    t: usize,
    multiname_index: usize,
    exact_match: bool,
    ctx: Ctx,
    ret: &mut Vec<MultinameUsage>,
) {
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

/// TraitMethodGetterSetter usage (single-name search).
pub(super) fn method_trait_usage(
    abc: &Abc,
    trait_: &Trait,
    t: usize,
    multiname_index: usize,
    exact_match: bool,
    ctx: Ctx,
    ret: &mut Vec<MultinameUsage>,
) {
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
        trait_.method_info(),
        ret,
        Ctx {
            trait_index: t,
            is_initializer: false,
            ..ctx
        },
    );
}
