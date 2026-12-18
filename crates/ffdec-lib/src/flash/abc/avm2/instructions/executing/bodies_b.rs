// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (call_prop_void_ins, call_property_ins, call_static_ins, call_super_ins) — FLEX-264 S5.
//! Each inline module is the former `executing::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod call_prop_void_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallPropVoidIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        multiname_stack_extra, unwrap_temporary_find_property,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// CallPropVoid instruction behavior (Java
    /// `CallPropVoidIns`).
    pub struct CallPropVoidIns;

    impl InsBehavior for CallPropVoidIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallPropVoid,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CallPropVoid,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let obj = ctx.pop_required();
            let obj = unwrap_temporary_find_property(ctx, obj);

            let resolution = crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type(
                ctx,
                obj.as_ref(),
                &multiname,
            );
            let (is_static, call_type) = (resolution.is_static, Some(resolution.call_type));

            ctx.stack.add_to_output(Box::new(CallPropertyAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                true,
                obj,
                Box::new(multiname),
                args,
                call_type,
                is_static,
            )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pushes nothing (void call).
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            let arg_count = ins.get_param_as_long(constants, 1);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            resolve_multiname_lda(lda, constants, multiname_index);
            lda.operand_stack.pop();
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            ins.operands.get(1).copied().unwrap_or(0)
                + 1
                + multiname_stack_extra(abc, multiname_index)
        }
    }
}

pub mod call_property_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallPropertyIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        multiname_stack_extra, unwrap_temporary_find_property,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// CallProperty instruction behavior (Java
    /// `CallPropertyIns`).
    pub struct CallPropertyIns;

    impl InsBehavior for CallPropertyIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallProperty,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CallProperty,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let obj = ctx.pop_required();
            let obj = unwrap_temporary_find_property(ctx, obj);

            let resolution = crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type(
                ctx,
                obj.as_ref(),
                &multiname,
            );
            let (is_static, call_type) = (resolution.is_static, Some(resolution.call_type));

            ctx.stack.push(Box::new(CallPropertyAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                false,
                obj,
                Box::new(multiname),
                args,
                call_type,
                is_static,
            )));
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
            lda.operand_stack
                .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            ins.operands.get(1).copied().unwrap_or(0)
                + 1
                + multiname_stack_extra(abc, multiname_index)
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod call_static_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallStaticIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::method_name_of;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// CallStatic instruction behavior (Java `CallStaticIns`).
    pub struct CallStaticIns;

    impl InsBehavior for CallStaticIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallStatic,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CallStatic,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let method_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let receiver = ctx.pop_required();
            let method_name = method_name_of(ctx, method_index);
            ctx.stack.push(Box::new(CallStaticAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                receiver,
                method_name,
                args,
            )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pushes NotCompileTime.INSTANCE and returns
            // true (see CallIns.execute).
            let arg_count = ins.get_param_as_long(constants, 1);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            lda.operand_stack
                .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            ins.operands.get(1).copied().unwrap_or(0) + 1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod call_super_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallSuperIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// CallSuper instruction behavior (Java `CallSuperIns`).
    pub struct CallSuperIns;

    impl InsBehavior for CallSuperIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallSuper,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CallSuper,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let receiver = ctx.pop_required();
            ctx.stack.push(Box::new(CallSuperAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                false,
                receiver,
                Box::new(multiname),
                args,
            )));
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
            lda.operand_stack
                .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            ins.operands.get(1).copied().unwrap_or(0)
                + 1
                + multiname_stack_extra(abc, multiname_index)
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
