// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declarations tail of `AVM2Code.toGraphTargetItems`
//! (layout split): parameter declarations,
//! `injectDeclarations`, and type unification.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

use super::inject_declarations::inject_declarations;
use super::to_graph_items_helpers::unite_locals_declaration_types;

/// Java declarations tail of `toGraphTargetItems`
/// (parameter declarations + inject + unite).
/// The Java `body.getLocalRegNames` computation is
/// dead (its result is unused) and skipped.
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::implicit_hasher,
    reason = "faithful port of the Java declarations tail; callers pass standard-hasher registries"
)]
pub fn inject_to_graph_declarations(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    abc: &Rc<Abc>,
    body: &MethodBody,
    used_deobfuscations: &HashSet<String>,
    local_reg_names: &HashMap<i32, String>,
    reg_count: i32,
) {
    let constants = Avm2ConstantPool::new(abc.clone());
    let mut declared: Vec<Option<Box<DeclarationAvm2Item>>> =
        vec![None; usize::try_from(reg_count).unwrap_or(0)];
    let param_types = &abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX))
        .map_or_else(Vec::new, |method| method.params.clone());
    let flags = abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX))
        .map_or(0, |method| method.flags);
    let mut r: i32 = 1;
    for param_type in param_types {
        let type_item: Box<dyn GraphTargetItem> = if *param_type == 0 {
            TypeItem::unbounded_boxed()
        } else {
            let chain = constants.multiname_get_name_with_namespace(
                i32::try_from(*param_type).unwrap_or(0),
                used_deobfuscations,
                true,
            );
            Box::new(TypeItem::from_chain(chain))
        };
        if let Some(slot) = declared.get_mut(usize::try_from(r).unwrap_or(usize::MAX)) {
            let set_local = SetLocalAvm2Item::new(
                None,
                None,
                r,
                Some(Box::new(NullAvm2Item::new(None, None))),
                Some(type_item.clone_box()),
            );
            *slot = Some(Box::new(DeclarationAvm2Item::new(
                Box::new(set_local),
                Some(type_item),
            )));
        }
        r += 1;
    }
    // FFDec MethodInfo flags: 1=need_arguments, 4=need_rest.
    for flag in [1u8, 4u8] {
        if flags & flag == flag {
            if let Some(slot) = declared.get_mut(usize::try_from(r).unwrap_or(usize::MAX)) {
                let set_local = SetLocalAvm2Item::new(
                    None,
                    None,
                    r,
                    Some(Box::new(NullAvm2Item::new(None, None))),
                    Some(Box::new(TypeItem::array())),
                );
                *slot = Some(Box::new(DeclarationAvm2Item::new(
                    Box::new(set_local),
                    Some(Box::new(TypeItem::array())),
                )));
            }
            r += 1;
        }
    }
    let param_names: Vec<String> = (0..r)
        .map(|ir| local_reg_name(local_reg_names, ir, used_deobfuscations))
        .collect();
    inject_declarations(
        used_deobfuscations,
        0,
        &param_names,
        list,
        1,
        &mut declared,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &constants,
        body,
    );
    unite_locals_declaration_types(&declared, list);
}
