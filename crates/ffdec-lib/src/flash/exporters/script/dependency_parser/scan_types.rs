// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call-property return-type and outer-scope
//! dependency parsing (split of
//! `dependency_parser::scan` for the layout
//! gate).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname as PoolMultiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type;
use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::{AbcIndexing, TypeRef};
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;

pub(super) fn parse_outer_scope(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    dependencies: &mut Vec<Dependency>,
    depth: i32,
) {
    let class_pos = usize::try_from(class_index).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_pos) else {
        return;
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let type_chain = pool.multiname_get_name_with_namespace(
        i32::try_from(instance.name).unwrap_or(0),
        &HashSet::new(),
        true,
    );
    let abc_pos = abc_index
        .abcs()
        .iter()
        .position(|candidate| Rc::ptr_eq(candidate, abc));
    let Some(cls) = abc_index.find_class(&type_chain.to_raw_string(), abc_pos, Some(script_index))
    else {
        return;
    };
    let cls = cls.clone();
    let mut cls_list: Vec<(usize, usize)> = Vec::new();
    let mut current = cls.parent;
    while let Some((pos, index)) = current {
        cls_list.insert(0, (pos, index));
        current = abc_index
            .class_rec_at(pos, index)
            .and_then(|rec| rec.parent);
    }
    let depth_usize = usize::try_from(depth).unwrap_or(usize::MAX);
    if depth_usize >= 1 && depth_usize - 1 < cls_list.len() {
        let (pos, index) = cls_list[depth_usize - 1];
        if let Some(owner) = abc_index.abc_at(pos)
            && let Some(owner_instance) = owner.instances.get(index)
        {
            let owner_pool = Avm2ConstantPool::new(Rc::new(owner.clone()));
            let nimport = owner_pool.multiname_get_name_with_namespace(
                i32::try_from(owner_instance.name).unwrap_or(0),
                &HashSet::new(),
                true,
            );
            let dep_exp = Dependency::new(nimport, DependencyType::Expression);
            if !dependencies.contains(&dep_exp) {
                dependencies.push(dep_exp);
            }
        }
    }
}

/// Read-only inputs of [`parse_call_property_return_type`].
pub(super) struct ParseCallPropertyReturnTypeInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub ignore_package: Option<&'a DottedChain>,
    pub prev_ins: &'a Avm2Instruction,
    pub call_ins: &'a Avm2Instruction,
}

/// Mutable outputs of [`parse_call_property_return_type`].
pub(super) struct ParseCallPropertyReturnTypeOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

pub(super) fn parse_call_property_return_type(
    inputs: &ParseCallPropertyReturnTypeInputs<'_>,
    outputs: &mut ParseCallPropertyReturnTypeOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let ignore_package = inputs.ignore_package;
    let prev_ins = inputs.prev_ins;
    let call_ins = inputs.call_ins;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let _ = script_index;
    let pool = Avm2ConstantPool::new(abc.clone());
    let class_pos = usize::try_from(class_index).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_pos) else {
        return;
    };
    let mut receiver_type: Option<TypeRef> = None;
    let mut receiver_owner: Option<Rc<Abc>> = Some(abc.clone());
    if matches!(prev_ins.definition.code, op::GetLex | op::GetProperty) {
        let operand = prev_ins.operands.first().copied().unwrap_or(0);
        let Some(receiver_mn) = pool.get_multiname(operand) else {
            return;
        };
        let receiver_name = pool.multiname_get_name(operand, &HashSet::new(), &[], true, true);
        if receiver_name.is_empty() {
            return;
        }
        let receiver_ns = match receiver_mn {
            PoolMultiname::QName { ns, .. } => i32::try_from(*ns).unwrap_or(0),
            _ => 0,
        };
        let current_class = pool.multiname_get_name_with_namespace(
            i32::try_from(instance.name).unwrap_or(0),
            &HashSet::new(),
            true,
        );
        let found = abc_index.find_property_type(&current_class, &receiver_name, receiver_ns);
        receiver_type = Some(found.clone());
        if matches!(found, TypeRef::Unbounded) {
            // getlex of a class itself (static
            // call): treat multiname as the type.
            let item = multiname_to_type(&pool, &HashSet::new(), operand);
            if let Some(chain) = item.and_then(type_item_chain) {
                let item = chain;
                add_type_chain_dependency(&item, dependencies, ignore_package);
                receiver_type = None;
                receiver_owner = None;
            }
        }
    }
    let (Some(receiver_type), Some(owner_abc)) = (receiver_type, receiver_owner) else {
        return;
    };
    if matches!(receiver_type, TypeRef::Unbounded) {
        return;
    }
    let lookup_chain = type_ref_chain(abc_index, &owner_abc, receiver_type);
    let Some(lookup_chain) = lookup_chain else {
        return;
    };
    let call_operand = call_ins.operands.first().copied().unwrap_or(0);
    let prop_name = pool.multiname_get_name(call_operand, &HashSet::new(), &[], true, true);
    if prop_name.is_empty() {
        return;
    }
    let call_type = abc_index.find_property_call_type(&lookup_chain, &prop_name, 0);
    parse_type_ref(
        abc_index,
        &owner_abc,
        call_type,
        dependencies,
        ignore_package,
        uses,
    );
}

/// Deps from a resolved type ref (Java
/// `parseDependenciesFromTypeItem` over the
/// `TypeRef` adapter).
fn parse_type_ref(
    abc_index: &AbcIndexing,
    owner_abc: &Rc<Abc>,
    type_ref: TypeRef,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    _uses: &mut NamespaceUses,
) {
    let _ = abc_index;
    let Some(chain) = type_ref_chain(abc_index, owner_abc, type_ref) else {
        return;
    };
    add_type_chain_dependency(&chain, dependencies, ignore_package);
}

fn type_ref_chain(
    abc_index: &AbcIndexing,
    owner_abc: &Rc<Abc>,
    type_ref: TypeRef,
) -> Option<DottedChain> {
    match type_ref {
        TypeRef::Unbounded | TypeRef::Unknown | TypeRef::Null => None,
        TypeRef::Function => Some(DottedChain::function()),
        TypeRef::ApplyType { base, .. } => type_ref_chain(abc_index, owner_abc, *base),
        TypeRef::Private(index) | TypeRef::Multiname(index) => {
            let pool = Avm2ConstantPool::new(owner_abc.clone());
            let _ = abc_index;
            Some(pool.multiname_get_name_with_namespace(
                i32::try_from(index).unwrap_or(0),
                &HashSet::new(),
                true,
            ))
        }
    }
}

fn type_item_chain(item_id: ItemId) -> Option<DottedChain> {
    use crate::graph::type_item::TypeItem;

    let direct = with_item(item_id, |item| {
        item.as_item::<TypeItem>()
            .map(|type_item| type_item.full_type_name.clone())
    })
    .flatten();
    if direct.is_some() {
        return direct;
    }
    let object_id = with_item(item_id, |item| {
        item.as_item::<ApplyTypeAvm2Item>()
            .map(|apply| apply.object)
    })
    .flatten();
    object_id.and_then(type_item_chain)
}

fn add_type_chain_dependency(
    full: &DottedChain,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
) {
    if full.is_empty() {
        return;
    }
    if full.get_last() == "*" && full.len() <= 1 {
        return;
    }
    if full.get_without_last() == InitVectorAvm2Item::vector_package() {
        return;
    }
    let dep = Dependency::new(full.clone(), DependencyType::Expression);
    let ignored = ignore_package.is_some_and(|ignore| full.get_without_last() == *ignore);
    if !ignored && !dependencies.contains(&dep) {
        dependencies.push(dep);
    }
}
