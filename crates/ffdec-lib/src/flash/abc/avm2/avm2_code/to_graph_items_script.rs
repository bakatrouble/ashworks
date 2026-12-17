// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script/class tail of `toGraphTargetItems`
//! (identity maps port as structural matches).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::package_avm2_item::PackageAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::trait_slot_const_avm2_item::TraitSlotConstAvm2Item;
use crate::flash::abc::types::assigned_value::AssignedValue;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::helpers::graph_text_writer::{TRAIT_CLASS_INITIALIZER, TRAIT_SCRIPT_INITIALIZER};
use crate::graph::graph_target_item::helpers::visit_recursively;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;

/// Reconstructs the in-tree trait from its key
/// (metadata is not keyed; see `TraitKey`).
fn trait_from_key(key: &TraitKey) -> Trait {
    Trait {
        name: key.name_index,
        kind: key.kind,
        slot_or_disp: key.slot_or_disp,
        type_or_target: key.type_or_target,
        value: key.value,
        value_kind: key.value_kind,
        metadata: None,
    }
}

/// Position of a trait key in an init-traits list
/// (Java `initTraits.traits.indexOf(tsc)`; -1 absent).
fn init_trait_index(init_traits: Option<&[Trait]>, key: &TraitKey) -> i32 {
    let Some(traits) = init_traits else {
        return -1;
    };
    traits
        .iter()
        .position(|trait_| TraitKey::of(trait_) == *key)
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(-1))
}

/// Clones an assigned value (commands are clones in
/// the port; see module doc).
fn clone_assigned(value: &AssignedValue) -> AssignedValue {
    AssignedValue::new(
        value.command.as_ref().map(|c| c.clone_box()),
        value.value.clone_box(),
        value.initializer,
        value.method,
    )
}

/// Allocation-address key (Java identity).
fn item_addr(item: &dyn GraphTargetItem) -> usize {
    std::ptr::from_ref(item).cast::<()>() as usize
}

/// Java script/class-initializer tail (conversion, grouping, rebuild).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::implicit_hasher,
    reason = "Java tail segment over the shared toGraphTargetItems locals; standard-hasher sets like Java"
)]
pub fn finish_trait_list(
    mut list: Vec<Box<dyn GraphTargetItem>>,
    initializer_type: i32,
    is_static: bool,
    script_index: i32,
    class_index: i32,
    method_index: i32,
    abc: &Rc<Abc>,
    convert_data: &ConvertData,
    init_traits: Option<&[Trait]>,
    script_local_initializers: &HashSet<usize>,
) -> Vec<Box<dyn GraphTargetItem>> {
    if initializer_type != TRAIT_CLASS_INITIALIZER && initializer_type != TRAIT_SCRIPT_INITIALIZER {
        return list;
    }
    let constants = Avm2ConstantPool::new(abc.clone());
    // Command -> assigned/trait mappings by structural
    // match (Java IdentityHashMap; see module doc).
    let mut command_entries: Vec<(Box<dyn GraphTargetItem>, TraitKey, AssignedValue)> = Vec::new();
    let assigned_snapshot: Vec<(TraitKey, AssignedValue)> = convert_data
        .assigned_values
        .iter()
        .map(|(key, value)| (key.clone(), clone_assigned(value)))
        .collect();
    for (key, asv) in &assigned_snapshot {
        if let Some(traits) = init_traits
            && !traits.iter().any(|t| TraitKey::of(t) == *key)
        {
            continue;
        }
        if let Some(command) = &asv.command {
            command_entries.push((command.clone_box(), key.clone(), clone_assigned(asv)));
        } else {
            let script_init_method = abc
                .scripts
                .get(usize::try_from(script_index).unwrap_or(usize::MAX))
                .map_or(0, |script| i32::try_from(script.init_method).unwrap_or(0));
            list.push(Box::new(TraitSlotConstAvm2Item::new(
                None,
                None,
                trait_from_key(key),
                Some(asv.value.clone_box()),
                true,
                script_index,
                class_index,
                TRAIT_SCRIPT_INITIALIZER,
                script_init_method,
                init_trait_index(init_traits, key),
            )));
        }
    }

    let mut i = 0usize;
    while i < list.len() {
        let matched = command_entries
            .iter()
            .find(|(command, _, _)| objects_value_equals(command.as_ref(), list[i].as_ref()))
            .map(|(command, key, asv)| (command.clone_box(), key.clone(), clone_assigned(asv)));
        if let Some((_, key, asv)) = matched {
            let trait_name_index = i32::try_from(key.name_index).unwrap_or(0);
            let ns_kind = constants.multiname_simple_namespace_kind(trait_name_index);
            if class_index == -1
                && (ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE
                    || ns_kind
                        == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL)
            {
                list.remove(i);
                continue;
            }
            let item = TraitSlotConstAvm2Item::new_with_src(
                list[i].base().src.clone(),
                list[i].base().line_start_item.clone(),
                trait_from_key(&key),
                Some(asv.value.clone_box()),
                is_static,
                script_index,
                class_index,
                initializer_type,
                method_index,
                init_trait_index(init_traits, &key),
            );
            list[i] = Box::new(item);
        }
        i += 1;
    }

    if initializer_type == TRAIT_SCRIPT_INITIALIZER {
        let used_registers = script_used_registers(&list, script_local_initializers);
        replace_unused_setlocals(&mut list, &used_registers);
        group_script_packages(&mut list, abc, &constants, script_index, init_traits);
    }

    let new_list: Vec<Box<dyn GraphTargetItem>> = list
        .into_iter()
        .filter(|item| {
            if item.as_any().downcast_ref::<ReturnVoidAvm2Item>().is_some() {
                return false;
            }
            if item
                .as_any()
                .downcast_ref::<InitPropertyAvm2Item>()
                .is_none()
            {
                return true;
            }
            script_local_initializers.contains(&item_addr(item.as_ref()))
        })
        .collect();
    new_list
}

struct RegVisitor<'a>(&'a mut HashSet<i32>);

impl GraphTargetVisitorInterface for RegVisitor<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        let any = item.as_any();
        if let Some(local) = any.downcast_ref::<LocalRegAvm2Item>() {
            self.0.insert(local.reg_index);
        } else if let Some(local) = any.downcast_ref::<IncLocalAvm2Item>() {
            self.0.insert(local.reg_index);
        } else if let Some(local) = any.downcast_ref::<DecLocalAvm2Item>() {
            self.0.insert(local.reg_index);
        }
        true
    }
}

/// Registers read by script-local initializers
/// (Java visitor over the whole list).
fn script_used_registers(
    list: &[Box<dyn GraphTargetItem>],
    script_local_initializers: &HashSet<usize>,
) -> HashSet<i32> {
    let mut used: HashSet<i32> = HashSet::new();
    if script_local_initializers.is_empty() {
        return used;
    }
    for item in list {
        let mut visitor = RegVisitor(&mut used);
        visitor.visit(item.as_ref());
        visit_recursively(item.as_ref(), &mut visitor);
    }
    used
}

/// Java BlockVisitor: setlocals to unused registers
/// become their values (recursing into blocks).
fn replace_unused_setlocals(list: &mut [Box<dyn GraphTargetItem>], used: &HashSet<i32>) {
    for item in list.iter_mut() {
        let replacement = item
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .and_then(|set_local| {
                (!used.contains(&set_local.reg_index))
                    .then(|| {
                        set_local
                            .get_value()
                            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box)
                    })
                    .flatten()
            });
        if let Some(replacement) = replacement {
            *item = replacement;
        }
        if crate::graph::block::is_block_item(item.as_ref())
            && let Some(subs) = crate::graph::block::block_subs_mut(item)
        {
            for sub in subs {
                replace_unused_setlocals(sub, used);
            }
        }
    }
}

/// Java script package grouping segment.
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "faithful port of the Java package grouping segment"
)]
fn group_script_packages(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    _script_index: i32,
    init_traits: Option<&[Trait]>,
) {
    let _ = abc;
    let mut current_pkg_index: Option<usize> = None;
    let mut i = 0usize;
    while i < list.len() {
        let trait_item = list[i]
            .as_any()
            .downcast_ref::<TraitSlotConstAvm2Item>()
            .cloned();
        if let Some(tsci) = trait_item {
            let trait_name_index = i32::try_from(tsci.trait_.name).unwrap_or(0);
            let ns_kind = constants.multiname_simple_namespace_kind(trait_name_index);
            let is_package = ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE
                || ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL;
            if is_package {
                let new_pkg_name = constants
                    .multiname_simple_namespace_name(trait_name_index)
                    .map_or_else(String::new, |chain| chain.to_raw_string());
                let same_as_current = current_pkg_index.is_some_and(|pkg_index| {
                    list.get(pkg_index)
                        .and_then(|item| item.as_any().downcast_ref::<PackageAvm2Item>())
                        .is_some_and(|pkg| pkg.get_package_name() == new_pkg_name)
                });
                if current_pkg_index.is_none() || !same_as_current {
                    let taken = list.remove(i);
                    let mut pkg = PackageAvm2Item::new(Vec::new(), new_pkg_name);
                    pkg.add_item(taken);
                    list.insert(i, Box::new(pkg));
                    current_pkg_index = Some(i);
                } else if let Some(pkg_index) = current_pkg_index {
                    let taken = list.remove(i);
                    if let Some(pkg) = list[pkg_index]
                        .as_any_mut()
                        .downcast_mut::<PackageAvm2Item>()
                    {
                        pkg.add_item(taken);
                    }
                    continue;
                }
                i += 1;
                continue;
            }
        }
        if let Some(pkg_index) = current_pkg_index {
            let current_pkg_name = list
                .get(pkg_index)
                .and_then(|item| item.as_any().downcast_ref::<PackageAvm2Item>())
                .map_or_else(String::new, |pkg| pkg.get_package_name().to_string());
            let inside = !references_other_package_trait(
                list[i].as_ref(),
                constants,
                init_traits,
                &current_pkg_name,
            );
            if inside {
                let taken = list.remove(i);
                if let Some(pkg) = list[pkg_index]
                    .as_any_mut()
                    .downcast_mut::<PackageAvm2Item>()
                {
                    pkg.add_item(taken);
                }
                continue;
            }
            current_pkg_index = None;
        }
        i += 1;
    }
}

/// Whether an item references a global slot trait
/// from another package (or private) — Java package
/// grouping visitor.
fn references_other_package_trait(
    item: &dyn GraphTargetItem,
    constants: &Avm2ConstantPool,
    init_traits: Option<&[Trait]>,
    current_pkg_name: &str,
) -> bool {
    struct Scan<'a> {
        constants: &'a Avm2ConstantPool,
        init_traits: Option<&'a [Trait]>,
        current_pkg_name: &'a str,
        found: bool,
    }
    impl GraphTargetVisitorInterface for Scan<'_> {
        fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
            if self.found {
                return false;
            }
            if let Some(gs) = item
                .as_any()
                .downcast_ref::<crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item>()
                && gs
                    .slot_object
                    .as_any()
                    .downcast_ref::<GlobalAvm2Item>()
                    .is_some()
                && let Some(traits) = self.init_traits
            {
                for trait_ in traits {
                    if crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait(trait_)
                        && i32::try_from(trait_.slot_or_disp).unwrap_or(-1) == gs.slot_index
                    {
                        let name_index = i32::try_from(trait_.name).unwrap_or(0);
                        let ns_kind = self.constants.multiname_simple_namespace_kind(name_index);
                        let raw_ns_name = self
                            .constants
                            .multiname_simple_namespace_name(name_index)
                            .map_or_else(String::new, |chain| chain.to_raw_string());
                        if (ns_kind
                            == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL
                            && raw_ns_name != self.current_pkg_name)
                            || ns_kind
                                == crate::flash::abc::avm2::avm2_constant_pool::KIND_PRIVATE
                        {
                            self.found = true;
                            return false;
                        }
                    }
                }
            }
            true
        }
    }
    let mut scan = Scan {
        constants,
        init_traits,
        current_pkg_name,
        found: false,
    };
    scan.visit(item);
    visit_recursively(item, &mut scan);
    scan.found
}
