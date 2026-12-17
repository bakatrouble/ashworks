// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructPropIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::instructions::ins_behavior::{
    multiname_required_stack_size, resolve_multiname_translate,
};
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::construct_ins::walk_xml;

/// ConstructProp instruction behavior (Java
/// `ConstructPropIns`).
pub struct ConstructPropIns;

impl InsBehavior for ConstructPropIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::ConstructProp,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConstructProp,
            )
        })
    }

    // Java execute body is commented out upstream and
    // returns false (trait default ports it).

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let multiname_index = ctx.operand(0);
        let arg_count = ctx.operand(1);
        let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for _ in 0..arg_count.max(0) {
            args.insert(0, ctx.pop_required());
        }
        let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
        let obj = ctx.pop_required();

        if let Some(abc) = ctx.local_data.abc.as_deref()
            && multiname.is_xml(
                abc,
                &ctx.local_data.local_reg_names,
                &ctx.local_data.fully_qualified_names,
                &ctx.local_data.seen_methods,
            )
            && args.len() == 1
        {
            let mut xml_lines = Vec::new();
            if walk_xml(args[0].as_ref(), &mut xml_lines) {
                ctx.stack.push(Box::new(XmlAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    xml_lines,
                )));
                return;
            }
        }
        let is_reg_exp = ctx.local_data.abc.as_deref().is_some_and(|abc| {
            multiname.is_top_level(
                "RegExp",
                abc,
                &ctx.local_data.local_reg_names,
                &ctx.local_data.fully_qualified_names,
                &ctx.local_data.seen_methods,
            )
        });
        if is_reg_exp
            && !args.is_empty()
            && args[0].as_any().downcast_ref::<StringAvm2Item>().is_some()
            && (args.len() == 1
                || (args.len() == 2 && args[1].as_any().downcast_ref::<StringAvm2Item>().is_some()))
        {
            let pattern = args[0]
                .as_any()
                .downcast_ref::<StringAvm2Item>()
                .map_or_else(String::new, |item| item.value.clone());
            let modifiers = if args.len() == 2 {
                args[1]
                    .as_any()
                    .downcast_ref::<StringAvm2Item>()
                    .map_or_else(String::new, |item| item.value.clone())
            } else {
                String::new()
            };
            ctx.stack.push(Box::new(RegExpAvm2Item::new(
                pattern,
                modifiers,
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            )));
            return;
        }

        // Java: GetPropertyIns.resolvePropertyType fills
        // (isStatic, type, callType) here. That helper
        // lands with the GetPropertyIns slice; until then
        // the defaults (false, None) are used (documented
        // deferral).
        let (is_static, type_item): (bool, Option<Box<dyn GraphTargetItem>>) = (false, None);

        if obj
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some()
        {
            multiname.property = false;
        }
        ctx.stack.push(Box::new(ConstructPropAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            obj,
            Box::new(multiname),
            args,
            type_item,
            is_static,
        )));
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&abc::structured::Abc>) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        ins.operands.get(1).copied().unwrap_or(0) + 1 + multiname_extra(abc, multiname_index)
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}

fn multiname_extra(abc: Option<&abc::structured::Abc>, multiname_index: i32) -> i32 {
    match abc {
        Some(abc) => {
            let constants = crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(
                std::rc::Rc::new(abc.clone()),
            );
            multiname_required_stack_size(&constants, multiname_index)
        }
        None => 0,
    }
}
