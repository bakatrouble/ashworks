// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers for the executing (call) package:
//! method-name resolution (Java
//! `getMethodInfo().get(i).getName(constants)`, inlined
//! per Java file) and the TemporaryItem/FindProperty
//! unwrap (duplicated verbatim in CallPropertyIns and
//! CallPropVoidIns upstream).

use crate::graph::graph_target_item::GraphTargetItem;

use super::super::avm2_instruction::Avm2Instruction;
use super::super::instruction_definition::InstructionDefinition;
use super::{InsTranslateCtx, default_verify};
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

/// Resolved method name (Java
/// `localData.getMethodInfo().get(methodIndex)
/// .getName(localData.getConstants())`); empty string
/// when the ABC/method/constants are unavailable (Java
/// throws in those cases).
#[must_use]
pub fn method_name_of(ctx: &InsTranslateCtx, method_index: i32) -> String {
    let Some(abc) = ctx.local_data.abc.as_deref() else {
        return String::new();
    };
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    else {
        return String::new();
    };
    let name_index = i32::try_from(method.name).unwrap_or(i32::MAX);
    ctx.local_data
        .constants_avm2
        .as_ref()
        .map_or_else(String::new, |constants| {
            constants.multiname_get_name(
                name_index,
                &ctx.local_data.used_deobfuscations,
                &ctx.local_data.fully_qualified_names,
                false,
                false,
            )
        })
}

/// Whether an in-tree trait is slot/const (Java
/// `TraitSlotConst`/`TraitWithSlot`: ABC tags 0 and 6).
#[must_use]
pub fn is_slot_const_trait(trait_: &ash_abc_core::structured::Trait) -> bool {
    matches!(trait_.tag(), 0 | 6)
}

/// Multiname display string for comparisons (Java
/// `Multiname.getName(..., true, true)` with an empty
/// fully-qualified list); empty without a pool.
#[must_use]
pub fn multiname_str(ctx: &InsTranslateCtx, multiname_index: i32) -> String {
    ctx.local_data
        .constants_avm2
        .as_ref()
        .map_or_else(String::new, |constants| {
            constants.multiname_get_name(
                multiname_index,
                &ctx.local_data.used_deobfuscations,
                &[],
                true,
                true,
            )
        })
}

/// Java slot-const trait scan shared by
/// `resolvePropertyType`/`resolveLexType`: walks the
/// call-stack bodies' slot/const traits for a name
/// match and types it (AbcIndexing.multinameToType).
#[must_use]
pub fn scan_slot_const_type(
    ctx: &InsTranslateCtx,
    multiname_str: &str,
) -> Option<crate::graph::item_arena::ItemId> {
    let constants = ctx.local_data.constants_avm2.as_ref()?;
    for body in ctx.local_data.call_stack.iter().rev() {
        for trait_ in &body.traits {
            if is_slot_const_trait(trait_)
                && multiname_str_for(ctx, i32::try_from(trait_.name).unwrap_or(i32::MAX))
                    == multiname_str
            {
                return super::multiname_to_type::multiname_to_type(
                    constants,
                    &ctx.local_data.used_deobfuscations,
                    i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX),
                )
                .map(crate::graph::item_arena::alloc_current);
            }
        }
    }
    None
}

fn multiname_str_for(ctx: &InsTranslateCtx, multiname_index: i32) -> String {
    multiname_str(ctx, multiname_index)
}

/// Java `InstructionDefinition.searchSlotName`: finds
/// the slot multiname index for `slot_index` on `obj`
/// (and the real object when found). Returns
/// `(slot_name_index, real_obj)`.
#[must_use]
pub fn search_slot_name(
    ctx: &InsTranslateCtx,
    slot_index: i32,
    obj: crate::graph::item_arena::ItemId,
) -> (Option<i32>, Option<crate::graph::item_arena::ItemId>) {
    search_slot_name_inner(ctx, slot_index, obj, -1)
}

fn search_slot_name_inner(
    ctx: &InsTranslateCtx,
    slot_index: i32,
    obj: crate::graph::item_arena::ItemId,
    multi_name_index: i32,
) -> (Option<i32>, Option<crate::graph::item_arena::ItemId>) {
    use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
    use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
    use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
    use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
    use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
    use crate::graph::model::comma_expression_item::CommaExpressionItem;

    let obj_rc = crate::graph::unit_arena::must_rc(obj);
    let any = obj_rc.as_any();
    if let Some(comma) = any.downcast_ref::<CommaExpressionItem>()
        && let Some(last) = comma.commands.last()
    {
        return search_slot_name_inner(ctx, slot_index, *last, multi_name_index);
    }
    if let Some(exception) = any.downcast_ref::<ExceptionAvm2Item>() {
        let name_index = i32::try_from(exception.exception.type_name).unwrap_or(i32::MAX);
        if multi_name_index == -1 || name_index == multi_name_index {
            return (Some(name_index), None);
        }
    }
    if let Some(find_prop) = any.downcast_ref::<FindPropertyAvm2Item>() {
        let name_index = crate::graph::unit_arena::must_rc(find_prop.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .map_or(-1, |multiname| multiname.multiname_index);
        for item in ctx.local_scope_stack.items_ids() {
            let (found, real_obj) = search_slot_name_inner(ctx, slot_index, item, name_index);
            if found.is_some() {
                return (found, real_obj);
            }
        }
        return (None, None);
    }

    let traits: Option<&[ash_abc_core::structured::Trait]> =
        if any.downcast_ref::<NewActivationAvm2Item>().is_some() {
            ctx.method_body
                .as_deref()
                .map(|body| body.traits.as_slice())
        } else if any.downcast_ref::<ThisAvm2Item>().is_some() && ctx.local_data.class_index > -1 {
            ctx.local_data.abc.as_deref().and_then(|abc| {
                abc.instances
                    .get(usize::try_from(ctx.local_data.class_index).ok()?)
                    .map(|instance| instance.traits.as_slice())
            })
        } else if any.downcast_ref::<ClassAvm2Item>().is_some() && ctx.local_data.class_index > -1 {
            ctx.local_data.abc.as_deref().and_then(|abc| {
                abc.classes
                    .get(usize::try_from(ctx.local_data.class_index).ok()?)
                    .map(|class| class.traits.as_slice())
            })
        } else if any.downcast_ref::<GlobalAvm2Item>().is_some() {
            ctx.local_data.abc.as_deref().and_then(|abc| {
                abc.scripts
                    .get(usize::try_from(ctx.local_data.script_index).ok()?)
                    .map(|script| script.traits.as_slice())
            })
        } else {
            None
        };

    if let Some(traits) = traits
        && let Some(trait_) = resolved_slot_trait(traits, slot_index)
        && is_slot_const_trait(trait_)
        && (multi_name_index == -1
            || i32::try_from(trait_.name).unwrap_or(i32::MAX) == multi_name_index)
    {
        return (
            Some(i32::try_from(trait_.name).unwrap_or(i32::MAX)),
            Some(obj),
        );
    }
    (None, None)
}

/// Slot trait at `slot_index` under AVM runtime slot
/// assignment: explicit ids kept, id 0 takes the
/// smallest free positive id in trait order (Adobe ASC
/// emits method-body captured-var traits with id 0;
/// `sloppy_warnings::trait_scan::resolved_slots`).
fn resolved_slot_trait(
    traits: &[ash_abc_core::structured::Trait],
    slot_index: i32,
) -> Option<&ash_abc_core::structured::Trait> {
    let id = u32::try_from(slot_index).ok()?;
    let resolved = crate::flash::abc::sloppy_warnings::trait_scan::resolved_slots(traits);
    resolved.get(&id).map(|(pos, _)| &traits[*pos])
}

/// Java slot type lookup (GetSlotIns/GetGlobalSlotIns):
/// NewActivation objects take the matching slot trait's
/// type, everything else is UNBOUNDED.
#[must_use]
pub fn slot_type_of(
    ctx: &InsTranslateCtx,
    slot_index: i32,
    obj: crate::graph::item_arena::ItemId,
) -> crate::graph::item_arena::ItemId {
    use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
    use crate::graph::type_item::TypeItem;

    let obj_rc = crate::graph::unit_arena::must_rc(obj);
    if obj_rc
        .as_any()
        .downcast_ref::<NewActivationAvm2Item>()
        .is_some()
        && let Some(body) = ctx.method_body.as_deref()
        && let Some(constants) = &ctx.local_data.constants_avm2
        && let Some(trait_) = resolved_slot_trait(&body.traits, slot_index)
        && is_slot_const_trait(trait_)
        && let Some(ty) = super::multiname_to_type::multiname_to_type(
            constants,
            &ctx.local_data.used_deobfuscations,
            i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX),
        )
    {
        return crate::graph::item_arena::alloc_current(ty);
    }
    crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
}

/// Java `getMultinameRequiredStackSize(abc.constants,
/// idx)` (adapter rebuilt from the ABC).
///
/// Clone audit: Java reads the held `ABC`
/// reference here — no copy exists upstream. The port
/// previously deep-cloned the whole ABC (every method
/// body included) on each call, solely to wrap it in a
/// read-only constant pool. `multiname_required_stack_size`
/// reads only the constant pool (multiname count/kinds),
/// so the adapter now carries a pool-only clone with the
/// body/class/script tables empty — same results, no
/// per-instruction unfolding of the ABC tables.
///
/// even the pool-only clone deep-copied every
/// constant-pool entry per call (per multiname instruction
/// in every stack-count walk). The count depends only on
/// the multiname kind, so read `abc.pool` directly —
/// identical results (`multiname_needs_name` /
/// `multiname_needs_ns` variant sets), zero copies.
#[must_use]
pub fn multiname_stack_extra(
    abc: Option<&ash_abc_core::structured::Abc>,
    multiname_index: i32,
) -> i32 {
    use ash_abc_core::constant_pool::Multiname;

    let Some(abc) = abc else {
        return 0;
    };
    if multiname_index <= 0
        || usize::try_from(multiname_index).unwrap_or(usize::MAX) >= abc.pool.multinames.len()
    {
        return 0;
    }
    match &abc.pool.multinames[usize::try_from(multiname_index).unwrap_or(0)] {
        // Runtime name + namespace operands.
        Multiname::RTQNameL | Multiname::RTQNameLA => 2,
        // Runtime namespace operand only (RTQName*) or
        // runtime name operand only (Multiname*L).
        Multiname::RTQName { .. }
        | Multiname::RTQNameA { .. }
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => 1,
        Multiname::QName { .. }
        | Multiname::QNameA { .. }
        | Multiname::Multiname { .. }
        | Multiname::MultinameA { .. }
        | Multiname::TypeName { .. } => 0,
    }
}

/// Java TemporaryItem unwrap (CallPropertyIns /
/// CallPropVoidIns): when `obj` is a TemporaryItem
/// wrapping a FindProperty item and the output holds the
/// matching SetTemporaryItem, remove it and use the
/// wrapped value as the object.
pub fn unwrap_temporary_find_property(
    ctx: &mut InsTranslateCtx,
    obj: crate::graph::item_arena::ItemId,
) -> crate::graph::item_arena::ItemId {
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::model::temporary_item::TemporaryItem;

    let obj_rc = crate::graph::unit_arena::must_rc(obj);
    let Some(temp) = obj_rc.as_any().downcast_ref::<TemporaryItem>() else {
        return obj;
    };
    let temp_index = temp.temp_index;
    let Some(value) = temp.base().value.filter(|vid| {
        crate::graph::item_arena::with_item(*vid, |item| {
            item.as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .unwrap_or_default()
    }) else {
        return obj;
    };
    for index in (0..ctx.output.len()).rev() {
        let matches = {
            {
                {
                    ctx.output.get(index).is_some_and(|id| {
                        crate::graph::item_arena::current_arena().is_some_and(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<SetTemporaryItem>()
                                .is_some_and(|st| st.temp_index == temp_index)
                        })
                    })
                }
            }
        };
        if matches {
            ctx.output.remove(index);
            return value;
        }
    }
    obj
}

/// Java `illegalOpCode` guard shared by the
/// float/decimal/unknown verify overrides: Adobe Flash
/// rejects the opcode, other runtimes fall through to
/// the default verify.
pub fn verify_no_flash_player(
    definition: &InstructionDefinition,
    lda: &LocalDataArea,
    constants: &Avm2ConstantPool,
    ins: &Avm2Instruction,
) -> Result<(), Avm2VerifyErrorException> {
    use crate::flash::abc::avm2::avm2_runtime::Avm2Runtime;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::ILLEGAL_OPCODE;
    use crate::graph::graph_source_item::GraphSourceItem;

    if lda.get_runtime() == Avm2Runtime::AdobeFlash {
        return Err(Avm2VerifyErrorException::with_params(
            ILLEGAL_OPCODE,
            lda.is_debug(),
            &[
                lda.method_name.clone().unwrap_or_default(),
                definition.code.to_string(),
                ins.get_address().to_string(),
            ],
        ));
    }
    default_verify(definition, lda, constants, ins)
}
