// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `injectDeclarations` and
//! `moveSuperOutOfEarlyReturn` from `AVM2Code.java`
//! (Java lines 2393-2732). Java mutates sub-items in
//! place through shared references; the port scans
//! snapshot clones and applies list-structural edits
//! (declaration insertion/replacement) to the live
//! list, so declaration back-links set on nested
//! (non-top-level) snapshot clones are lost
//! (documented port-wide clone limitation). Types
//! from trait multinames use the ported
//! `multiname_to_type` core (the `AbcIndexing`
//! cyclic check approximation rides along).

use std::collections::HashSet;

use abc::structured::{MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::graph::block::{block_subs_mut, block_subs_ref, is_block_item};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::model::for_item::ForItem;

use super::declarations::{DeclarationList, Slot, handle_declare_reg_inner};
use super::inject_begin_declarations::begin_declarations;
use super::inject_declaration_handlers::{
    handle_for_in_object, handle_set_property_declaration, handle_set_slot_declaration,
};

/// Visitor collecting sub-item clones (Java
/// `itemsOnLine` accumulation).
struct CollectClones(Vec<Box<dyn GraphTargetItem>>);

impl GraphTargetRecursiveVisitorInterface for CollectClones {
    fn visit(&mut self, item: &dyn GraphTargetItem, _parent_stack: &[Box<dyn GraphTargetItem>]) {
        self.0.push(item.clone_box());
    }
}

/// Injects declarations of registers/slots/properties
/// (Java `injectDeclarations`).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::implicit_hasher,
    clippy::needless_range_loop,
    clippy::expect_used,
    reason = "Java signature carries the shared declaration registries and HashSet<String> usedDeobfuscations; loop bounds mirror Java indexed loops over mutating lists; downcasts are is_some-checked upstream in the same blocks"
)]
pub fn inject_declarations(
    used_deobfuscations: &HashSet<String>,
    level: i32,
    param_names: &[String],
    items: &mut Vec<Box<dyn GraphTargetItem>>,
    minreg: i32,
    declared_registers: &mut Vec<Option<Box<DeclarationAvm2Item>>>,
    declared_slots: &mut Vec<Slot>,
    declared_slots_dec: &mut DeclarationList,
    declared_properties: &mut Vec<String>,
    declared_props_dec: &mut DeclarationList,
    constants: &Avm2ConstantPool,
    body: &MethodBody,
) {
    // FLEX-248: the caller builds the constant pool once;
    // cloning the whole ABC on every recursive call made
    // declaration injection quadratic in blocks x ABC size.
    // traits map: insertion-ordered name -> TraitSlotConst
    let mut trait_entries: Vec<(String, Trait)> = Vec::new();
    for trait_ in &body.traits {
        if is_slot_const_trait(trait_) {
            let name_index = i32::try_from(trait_.name).unwrap_or(i32::MAX);
            let body_trait_name =
                constants.multiname_get_name(name_index, used_deobfuscations, &[], true, true);
            trait_entries.push((body_trait_name, trait_.clone()));
        }
    }
    let trait_names: Vec<String> = trait_entries.iter().map(|(name, _)| name.clone()).collect();

    if level == 0 {
        begin_declarations(
            used_deobfuscations,
            param_names,
            items,
            declared_slots,
            declared_slots_dec,
            declared_properties,
            declared_props_dec,
            constants,
            &trait_entries,
            &trait_names,
        );
    }

    let mut i = 0usize;
    while i < items.len() {
        // ForItem first commands declare their registers
        // before the loop expression.
        if items[i].as_any().downcast_ref::<ForItem>().is_some() {
            let mut first_commands = {
                let for_item = items[i]
                    .as_any_mut()
                    .downcast_mut::<ForItem>()
                    .expect("for item");
                for_item.first_commands.take().unwrap_or_default()
            };
            inject_declarations(
                used_deobfuscations,
                level + 1,
                param_names,
                &mut first_commands,
                minreg,
                declared_registers,
                declared_slots,
                declared_slots_dec,
                declared_properties,
                declared_props_dec,
                constants,
                body,
            );
            let for_item = items[i]
                .as_any_mut()
                .downcast_mut::<ForItem>()
                .expect("for item");
            for_item.first_commands = Some(first_commands);
        }

        handle_for_in_object(&mut items[i], minreg, declared_registers);

        // itemsOnLine snapshot (current + descendants).
        let mut snapshot: Vec<Box<dyn GraphTargetItem>> = vec![items[i].clone_box()];
        {
            let mut collect = CollectClones(Vec::new());
            crate::graph::graph_target_item::helpers::visit_recursively_no_block(
                items[i].as_ref(),
                &mut collect,
            );
            snapshot.extend(collect.0);
        }

        let mut inserted = 0usize;
        for (position, sub_item) in snapshot.iter().enumerate() {
            let is_current = position == 0;
            let any = sub_item.as_any();

            if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
                let reg = set_local.reg_index;
                let (declaration, declared_now) =
                    handle_declare_reg_inner(minreg, sub_item.clone_box(), declared_registers, reg);
                if declared_now {
                    if is_current {
                        items[i] = declaration;
                    } else {
                        let mut declaration = declaration;
                        if let Some(decl) = declaration
                            .as_any_mut()
                            .downcast_mut::<DeclarationAvm2Item>()
                        {
                            decl.show_value = false;
                        }
                        items.insert(i, declaration);
                        inserted += 1;
                    }
                }
            }

            // Java checks PreIncrementAVM2Item twice
            // (upstream duplicate, subsumed).
            let inc_dec_object: Option<Box<dyn GraphTargetItem>> =
                if let Some(post_inc) = any.downcast_ref::<PostIncrementAvm2Item>() {
                    Some(post_inc.object.clone_box())
                } else if let Some(post_dec) = any.downcast_ref::<PostDecrementAvm2Item>() {
                    Some(post_dec.object.clone_box())
                } else if let Some(pre_inc) = any.downcast_ref::<PreIncrementAvm2Item>() {
                    pre_inc
                        .get_object()
                        .map(crate::graph::graph_target_item::GraphTargetItem::clone_box)
                } else {
                    None
                };
            if let Some(object) = inc_dec_object
                && let Some(local_reg) = object.as_any().downcast_ref::<LocalRegAvm2Item>()
            {
                let reg = local_reg.reg_index;
                let _ =
                    handle_declare_reg_inner(minreg, sub_item.clone_box(), declared_registers, reg);
            }

            if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
                handle_set_property_declaration(
                    set_property,
                    sub_item.as_ref(),
                    is_current,
                    i,
                    items,
                    &mut inserted,
                    param_names,
                    &trait_entries,
                    constants,
                    used_deobfuscations,
                    declared_slots,
                    declared_slots_dec,
                    declared_properties,
                    declared_props_dec,
                );
            }

            if let Some(set_slot) = any.downcast_ref::<SetSlotAvm2Item>() {
                handle_set_slot_declaration(
                    set_slot,
                    sub_item.as_ref(),
                    is_current,
                    i,
                    items,
                    &mut inserted,
                    param_names,
                    &trait_entries,
                    constants,
                    used_deobfuscations,
                    declared_slots,
                    declared_slots_dec,
                    declared_properties,
                    declared_props_dec,
                );
            }
        }

        if is_block_item(items[i].as_ref()) {
            let mut sub_index = 0usize;
            loop {
                let subs_len = block_subs_ref(items[i].as_ref()).map_or(0, |subs| subs.len());
                if sub_index >= subs_len {
                    break;
                }
                {
                    let mut subs = block_subs_mut(&mut items[i]).expect("block subs");
                    inject_declarations(
                        used_deobfuscations,
                        level + 1,
                        param_names,
                        subs[sub_index],
                        minreg,
                        declared_registers,
                        declared_slots,
                        declared_slots_dec,
                        declared_properties,
                        declared_props_dec,
                        constants,
                        body,
                    );
                }
                sub_index += 1;
            }
        }

        i += 1 + inserted;
    }
}

/// Moves the code after an early return of a
/// constructor into the negated condition when
/// `super()` follows it (Java
/// `moveSuperOutOfEarlyReturn`).
pub fn move_super_out_of_early_return(list: &mut Vec<Box<dyn GraphTargetItem>>) {
    use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
    use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
    use crate::graph::model::if_item::IfItem;

    let mut super_pos: i32 = -1;
    for (i, item) in list.iter().enumerate() {
        if item
            .as_any()
            .downcast_ref::<ConstructSuperAvm2Item>()
            .is_some()
        {
            super_pos = i32::try_from(i).unwrap_or(i32::MAX);
            break;
        }
    }
    let super_usize = usize::try_from(super_pos).unwrap_or(0);
    for i in 0..super_usize.min(list.len()) {
        let Some(if_item) = list[i].as_any().downcast_ref::<IfItem>() else {
            continue;
        };
        if !(if_item.on_false.is_empty()
            && if_item.on_true.len() == 1
            && if_item.on_true[0]
                .as_any()
                .downcast_ref::<ReturnVoidAvm2Item>()
                .is_some())
        {
            continue;
        }
        let dialect = if_item.base().dialect.clone();
        let src = if_item.base().src.clone();
        let line_start_item = if_item.base().line_start_item.clone();
        let inverted = if_item.expression.invert(None);
        let mut rest: Vec<Box<dyn GraphTargetItem>> = list.split_off(i + 1);
        list.remove(i);
        move_super_out_of_early_return(&mut rest);
        list.push(Box::new(IfItem::new(
            dialect,
            src,
            line_start_item,
            inverted,
            rest,
            Vec::new(),
        )));
        return;
    }
}
