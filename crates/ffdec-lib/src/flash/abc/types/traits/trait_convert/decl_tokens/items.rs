// SPDX-License-Identifier: LGPL-3.0-or-later
//! Legacy AVM2 declaration-item token bridges (slotconst/class
//! items used inside converted initializer bodies).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::Abc;
use genco_as3::Tokens;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use crate::graph::model::local_data::LocalData;
use crate::ir::names::PrintCtx;
use crate::ir::tokens::expr_tokens;

use super::common::new_function_tokens;

/// Tokens for a `TraitSlotConstAvm2Item` declaration item
/// (visibility gate + fabricated `ConvertData`).
#[must_use]
pub fn slot_const_item_tokens(
    item: &crate::flash::abc::avm2::model::trait_slot_const_avm2_item::TraitSlotConstAvm2Item,
    local_data: &LocalData,
    indexing: &AbcIndexing,
) -> Tokens {
    let Some(abc) = &local_data.abc else {
        return Tokens::new();
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let name_index = i32::try_from(item.trait_.name).unwrap_or(0);
    let hide_skin_parts = item.is_static
        && item.trait_.tag() == 0
        && pool.multiname_get_name(
            name_index,
            &std::collections::HashSet::new(),
            &[],
            true,
            true,
        ) == "_skinParts"
        && pool.multiname_simple_namespace_kind(name_index) == 5;
    if hide_skin_parts {
        return Tokens::new();
    }
    let assigned = item.assigned_value.as_ref().map(|value| {
        let mut ctx = crate::ir::convert::ConvertCtx::new(local_data, crate::ir::Dialect::As3);
        ctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        ctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        crate::flash::abc::types::assigned_value::AssignedValueIr::new(
            None,
            crate::ir::convert::convert_expr(&mut ctx, value.as_ref()),
            item.initializer,
            item.method_index,
        )
    });
    let inside_interface = item.class_index > -1
        && abc
            .instances
            .get(usize::try_from(item.class_index).unwrap_or(usize::MAX))
            .is_some_and(|instance| instance.flags & 0x04 != 0);
    let mut generated = GeneratedNamespaces::new();
    super::slotconst::slot_const_tokens(
        abc,
        indexing,
        &item.trait_,
        assigned.as_ref(),
        local_data.swf_version,
        item.is_static,
        item.class_index,
        item.script_index,
        inside_interface,
        &local_data.fully_qualified_names,
        &mut generated,
    )
}

/// Text for a `ClassAvm2Item` (Java `appendTo`).
#[must_use]
pub fn class_item_text(
    item: &crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item,
    local_data: &LocalData,
) -> Option<String> {
    if let Some(chain) = &item.class_name_as_str {
        // Java ClassAVM2Item.appendTo
        // (ClassAVM2Item.java:70): fully-qualified →
        // printable chain, else printable last segment.
        if local_data.fully_qualified_names.contains(chain) {
            let mut used = local_data.used_deobfuscations.clone();
            return Some(chain.to_printable_string(&mut used, None, true));
        }
        let mut used = local_data.used_deobfuscations.clone();
        return Some(
            crate::flash::identifiers_deobfuscation::print::print_identifier(
                None,
                &mut used,
                true,
                chain.get_last(),
                &[],
            ),
        );
    }
    if let Some(index) = item.class_name_index
        && let Some(constants) = local_data.constants_avm2.as_deref()
    {
        return Some(constants.multiname_get_name(
            index,
            &local_data.used_deobfuscations,
            &local_data.fully_qualified_names,
            false,
            true,
        ));
    }
    None
}

/// Tokens for an IR `Stmt::TraitSlotConst` declaration
/// (finish-pass form; mirrors [`slot_const_item_tokens`]
/// over the structured value).
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "Java TraitSlotConst.toString arity mirrors the upstream signature"
)]
pub fn slot_const_stmt_tokens(
    abc: &abc::structured::Abc,
    indexing: &AbcIndexing,
    trait_: &abc::structured::Trait,
    value: Option<&crate::ir::ExprRef>,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    initializer: i32,
    method_index: i32,
    swf_version: i32,
    fully_qualified_names: &[crate::graph::dotted_chain::DottedChain],
) -> Tokens {
    let abc_rc = std::rc::Rc::new(abc.clone());
    let pool = Avm2ConstantPool::new(abc_rc.clone());
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let hide_skin_parts = is_static
        && trait_.tag() == 0
        && pool.multiname_get_name(
            name_index,
            &std::collections::HashSet::new(),
            &[],
            true,
            true,
        ) == "_skinParts"
        && pool.multiname_simple_namespace_kind(name_index) == 5;
    if hide_skin_parts {
        return Tokens::new();
    }
    let assigned = value.map(|value| {
        crate::flash::abc::types::assigned_value::AssignedValueIr::new(
            None,
            value.clone(),
            initializer,
            method_index,
        )
    });
    let inside_interface = class_index > -1
        && abc
            .instances
            .get(usize::try_from(class_index).unwrap_or(usize::MAX))
            .is_some_and(|instance| instance.flags & 0x04 != 0);
    let mut generated = GeneratedNamespaces::new();
    super::slotconst::slot_const_tokens(
        &abc_rc,
        indexing,
        trait_,
        assigned.as_ref(),
        swf_version,
        is_static,
        class_index,
        script_index,
        inside_interface,
        fully_qualified_names,
        &mut generated,
    )
}

/// Prints an assigned initializer value to tokens:
/// the value is already a converted IR expression, so only the
/// `NewFunction` reconstruction remains (via a rebuilt
/// legacy item carrying the retained identity fields).
#[expect(
    clippy::too_many_arguments,
    reason = "Java setter assignment arity mirrors the upstream signature"
)]
pub fn assigned_value_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    assignment: &AssignedValueIr,
    swf_version: i32,
    class_index: i32,
    script_index: i32,
    fully_qualified_names: &[crate::graph::dotted_chain::DottedChain],
    _generated: &mut GeneratedNamespaces,
) -> Tokens {
    let body_rc = abc
        .bodies
        .iter()
        .find(|body| body.method == assignment.method.cast_unsigned())
        .map(|body| Rc::new(body.clone()));
    let call_stack: Vec<Rc<abc::structured::MethodBody>> = body_rc.into_iter().collect();
    let mut local_data = LocalData::create(
        call_stack,
        abc,
        HashMap::new(),
        fully_qualified_names.to_vec(),
        HashSet::new(),
        swf_version,
        HashSet::new(),
        class_index,
        script_index,
    );
    local_data.abc_index = Some(Rc::new(abc_index.clone()));
    if let crate::ir::ExprKind::FunctionRef {
        name,
        method_index,
        script_index: fn_script_index,
        class_index: fn_class_index,
        is_static,
        path,
        ..
    } = &assignment.value.kind
    {
        let item = NewFunctionAvm2Item::new(
            None,
            None,
            name.to_string(),
            path.to_string(),
            *is_static,
            *fn_script_index,
            *fn_class_index,
            abc.clone(),
            *method_index,
            None,
        );
        return new_function_tokens(&item, &local_data, Some(abc_index));
    }
    let print_ctx = PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3);
    expr_tokens(&print_ctx, &assignment.value)
}
