// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetLexIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::{multiname_str, scan_slot_const_type};
use super::get_property_ins::PropertyTypeResolution;

use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::graph::type_item::TypeItem;

/// Java `GetLexIns.resolveLexType` (AbcIndexing
/// branches skipped while there is no `abcIndex`;
/// Java guards them with `abcIndex != null`).
#[must_use]
pub fn resolve_lex_type(ctx: &InsTranslateCtx, multiname_index: i32) -> PropertyTypeResolution {
    let mut resolution = PropertyTypeResolution {
        type_item: Box::new(TypeItem::unknown()),
        call_type: Box::new(TypeItem::unknown()),
        is_static: false,
    };
    let multiname_string = multiname_str(ctx, multiname_index);
    if let Some(ty) = scan_slot_const_type(ctx, &multiname_string) {
        resolution.type_item = ty.clone_box();
        resolution.call_type = ty;
    }
    resolution
}

/// GetLex instruction behavior (Java `GetLexIns`).
pub struct GetLexIns;

impl InsBehavior for GetLexIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetLex,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLex,
            )
        })
    }

    #[allow(
        clippy::expect_used,
        reason = "Java requires localData constants for the lex item"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        let resolution = resolve_lex_type(ctx, multiname_index);
        let constants = ctx
            .local_data
            .constants_avm2
            .as_ref()
            .expect("getlex requires constants in local data");
        ctx.stack.push(Box::new(GetLexAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            multiname_index,
            constants,
            Some(resolution.type_item),
            Some(resolution.call_type),
            resolution.is_static,
            &ctx.local_data.used_deobfuscations,
        )));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
