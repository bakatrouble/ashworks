// SPDX-License-Identifier: LGPL-3.0-or-later
//! `CallPropLexIns` behavior (split from `call_method`
//! for the layout limit).

pub mod call_prop_lex_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallPropLexIns`
    //! (Java extends `CallPropertyIns` with a new
    //! instructionCode/name).

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::instructions::avm2_instructions::CallPropLex;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;
    use crate::flash::abc::avm2::model::call_property_avm2_item::{
        CallPropertyAvm2Item, CallPropertyAvm2ItemInputs,
    };
    use crate::flash::ecma::not_compile_time::NotCompileTime;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CallPropLex instruction behavior (Java
    /// `CallPropLexIns`).
    pub struct CallPropLexIns;

    impl InsBehavior for CallPropLexIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CallPropLex)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CallPropLex))
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<ItemId> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let (item, _item_ir) = ctx.pop_entry_required();
                args.insert(0, item);
            }
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let (obj, _obj_ir) = ctx.pop_entry_required();

            let resolution = resolve_property_type(ctx, obj, &multiname);
            let (is_static, call_type) = (resolution.is_static, Some(resolution.call_type));

            ctx.stack.push_auto(
                alloc_current(Box::new(CallPropertyAvm2Item::new(
                    CallPropertyAvm2ItemInputs {
                        instruction: Some(ctx.ins_rc()),
                        line_start_ins: ctx.line_start_instruction.clone(),
                        is_void: false,
                        receiver: obj,
                        property_name: alloc_current(Box::new(multiname)),
                        arguments: args,
                        type_item: call_type,
                        is_static,
                    },
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pushes NotCompileTime.INSTANCE and returns
            // true (see CallIns.execute).
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            let arg_count = ins.get_param_as_long(constants, 1);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            resolve_multiname_lda(lda, constants, multiname_index);
            lda.operand_stack.pop();
            lda.operand_stack.push(NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            ins.operands.get(1).copied().unwrap_or(0)
                + 1
                + multiname_stack_extra(abc, multiname_index)
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
