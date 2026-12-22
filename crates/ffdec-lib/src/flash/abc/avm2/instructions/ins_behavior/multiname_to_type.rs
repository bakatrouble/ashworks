// SPDX-License-Identifier: LGPL-3.0-or-later
//! `multinameToType` split of `ins_behavior` (Java
//! `AbcIndexing.multinameToType` core).

use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::{
    Avm2VerifyErrorException, CPOOL_INDEX_OUT_OF_RANGE,
};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_FLOAT4_INDEX, DAT_INT_INDEX,
    DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_STRING_INDEX, DAT_UINT_INDEX,
};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

/// Multiname as a type item (Java
/// `AbcIndexing.multinameToType`,
/// AbcIndexing.java:1048-1079, incl. the full
/// cyclic-typename check via
/// `abc_indexing::is_cyclic_type_name`).
#[must_use]
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> usedDeobfuscations is the port HashSet"
)]
pub fn multiname_to_type(
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    index: i32,
) -> Option<crate::graph::item_arena::ItemId> {
    use ash_abc_core::constant_pool::Multiname;

    use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
    use crate::graph::type_item::TypeItem;

    if index == 0 {
        return Some(crate::graph::item_arena::alloc_current(
            TypeItem::unbounded_boxed(),
        ));
    }
    let multiname = constants.get_multiname(index)?;
    if crate::flash::abc::avm2::parser::script::abc_indexing::is_cyclic_type_name(constants, index)
    {
        return None;
    }
    if let Multiname::TypeName { name, params } = multiname {
        let qname_index = i32::try_from(*name).ok()?;
        let obj = multiname_to_type(constants, used_deobfuscations, qname_index)?;
        let mut param_items = Vec::new();
        for param in params {
            let param_index = i32::try_from(*param).ok()?;
            if param_index == 0 {
                param_items.push(crate::graph::item_arena::alloc_current(Box::new(
                    NullAvm2Item::new(None, None),
                )));
                continue;
            }
            param_items.push(multiname_to_type(
                constants,
                used_deobfuscations,
                param_index,
            )?);
        }
        Some(crate::graph::item_arena::alloc_current(Box::new(
            ApplyTypeAvm2Item::new(None, None, obj, param_items),
        )))
    } else {
        let name = constants.multiname_get_name(index, used_deobfuscations, &[], true, true);
        let chain = crate::graph::dotted_chain::DottedChain::parse_with_suffix(Some(&name));
        let ns_index = constants.multiname_namespace_index(index);
        if ns_index != 0
            && constants.namespace_kind(ns_index)
                == crate::flash::abc::avm2::avm2_constant_pool::KIND_PRIVATE
        {
            return Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::with_ns(chain, Some(format!("ns:{ns_index}"))),
            )));
        }
        let full = constants.multiname_get_name_with_namespace(index, used_deobfuscations, true);
        Some(crate::graph::item_arena::alloc_current(Box::new(
            TypeItem::from_chain(full),
        )))
    }
}

/// Default verify (Java `InstructionDefinition.verify`):
/// constant-pool index range checks per DAT operand
/// type. Note the upstream namespace/float float4/
/// decimal branches mistakenly report the string count
/// in the message params — preserved as written.
pub fn default_verify(
    definition: &InstructionDefinition,
    lda: &LocalDataArea,
    constants: &Avm2ConstantPool,
    ins: &Avm2Instruction,
) -> Result<(), Avm2VerifyErrorException> {
    for (i, operand_type) in definition.operands.iter().enumerate() {
        let idx = ins.operands.get(i).copied().unwrap_or(0);
        let count = match *operand_type {
            DAT_MULTINAME_INDEX => Some(constants.get_multiname_count()),
            DAT_DOUBLE_INDEX => Some(constants.get_double_count()),
            DAT_INT_INDEX => Some(constants.get_int_count()),
            DAT_UINT_INDEX => Some(constants.get_uint_count()),
            DAT_STRING_INDEX => Some(constants.get_string_count()),
            DAT_NAMESPACE_INDEX => Some(constants.get_namespace_count()),
            DAT_FLOAT_INDEX => Some(constants.get_float_count()),
            DAT_FLOAT4_INDEX => Some(constants.get_float4_count()),
            DAT_DECIMAL_INDEX => Some(constants.get_decimal_count()),
            _ => None,
        };
        if let Some(count) = count
            && (idx <= 0 || idx >= count)
        {
            let reported = if matches!(
                *operand_type,
                DAT_NAMESPACE_INDEX | DAT_FLOAT_INDEX | DAT_FLOAT4_INDEX | DAT_DECIMAL_INDEX
            ) {
                constants.get_string_count()
            } else {
                count
            };
            return Err(Avm2VerifyErrorException::with_params(
                CPOOL_INDEX_OUT_OF_RANGE,
                lda.is_debug(),
                &[idx.to_string(), reported.to_string()],
            ));
        }
    }
    Ok(())
}
