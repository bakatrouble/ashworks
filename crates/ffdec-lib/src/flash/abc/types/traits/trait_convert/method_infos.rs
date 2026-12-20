// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `getMethodInfos` hierarchy
//! (Java `Trait.getMethodInfos` dispatch:
//! TraitMethodGetterSetter.java:299,
//! TraitFunction.java:218, TraitClass.java:756-770,
//! TraitSlotConst.java:401 (empty); `Traits`
//! wrapper Traits.java:484-489; `ABC.
//! getGlobalTraitId` METHOD branch ABC.java:2023-2031)
//! over in-tree `ash_abc_core::structured::Trait` records
//! (slice 6e-96).

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER,
};
use crate::flash::search::MethodId;

/// Global trait id for the METHOD trait type
/// (Java `ABC.getGlobalTraitId`, ABC.java:2010-2032,
/// `TraitType.METHOD` non-initializer branch):
/// script traits and static class traits keep
/// their local index; instance traits are offset
/// by the static trait count.
#[must_use]
pub fn global_trait_id(abc: &Abc, is_static: bool, class_index: i32, index: i32) -> i32 {
    if class_index == -1 || is_static {
        return index;
    }
    let static_count = abc
        .classes
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
        .map_or(0, |class| {
            i32::try_from(class.traits.len()).unwrap_or(i32::MAX)
        });
    static_count + index
}

/// Method ids of one trait (Java polymorphic
/// `Trait.getMethodInfos`).
pub fn trait_get_method_infos(
    abc: &Abc,
    trait_: &Trait,
    trait_id: i32,
    class_index: i32,
    method_infos: &mut Vec<MethodId>,
) {
    match trait_.tag() {
        1..=3 | 5 => {
            method_infos.push(MethodId::new(
                trait_id,
                class_index,
                i32::try_from(trait_.method_info()).unwrap_or(i32::MAX),
            ));
        }
        4 => {
            let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
            let (Some(instance), Some(class)) =
                (abc.instances.get(class_pos), abc.classes.get(class_pos))
            else {
                return;
            };
            method_infos.push(MethodId::new(
                TRAIT_CLASS_INITIALIZER,
                class_index_of(trait_),
                i32::try_from(class.init_method).unwrap_or(i32::MAX),
            ));
            method_infos.push(MethodId::new(
                TRAIT_INSTANCE_INITIALIZER,
                class_index_of(trait_),
                i32::try_from(instance.init_method).unwrap_or(i32::MAX),
            ));
            traits_get_method_infos(
                abc,
                &class.traits,
                true,
                class_index_of(trait_),
                method_infos,
            );
            traits_get_method_infos(
                abc,
                &instance.traits,
                false,
                class_index_of(trait_),
                method_infos,
            );
        }
        _ => {}
    }
}

fn class_index_of(trait_: &Trait) -> i32 {
    i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX)
}

/// Method ids of a trait list (Java
/// `Traits.getMethodInfos`).
pub fn traits_get_method_infos(
    abc: &Abc,
    traits: &[Trait],
    is_static: bool,
    class_index: i32,
    method_infos: &mut Vec<MethodId>,
) {
    for (index, trait_) in traits.iter().enumerate() {
        let trait_id = global_trait_id(
            abc,
            is_static,
            class_index,
            i32::try_from(index).unwrap_or(i32::MAX),
        );
        trait_get_method_infos(abc, trait_, trait_id, class_index, method_infos);
    }
}
