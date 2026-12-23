// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (call_prop_void_ins, call_property_ins, call_static_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod call_prop_void_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallPropVoidIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::{
        multiname_stack_extra, unwrap_temporary_find_property,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::instructions::avm2_instructions::CallPropVoid;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;
    use crate::flash::abc::avm2::model::call_property_avm2_item::{
        CallPropertyAvm2Item, CallPropertyAvm2ItemInputs,
    };
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CallPropVoid instruction behavior (Java
    /// `CallPropVoidIns`).
    pub struct CallPropVoidIns;

    impl InsBehavior for CallPropVoidIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CallPropVoid)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CallPropVoid))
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
            let obj = unwrap_temporary_find_property(ctx, obj);

            let resolution = resolve_property_type(ctx, obj, &multiname);
            let (is_static, call_type) = (resolution.is_static, Some(resolution.call_type));

            ctx.stack
                .add_to_output(alloc_current(Box::new(CallPropertyAvm2Item::new(
                    CallPropertyAvm2ItemInputs {
                        instruction: Some(ctx.ins_rc()),
                        line_start_ins: ctx.line_start_instruction.clone(),
                        is_void: true,
                        receiver: obj,
                        property_name: alloc_current(Box::new(multiname)),
                        arguments: args,
                        type_item: call_type,
                        is_static,
                    },
                ))));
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
            abc: Option<&ash_abc_core::structured::Abc>,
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

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::{
        multiname_stack_extra, unwrap_temporary_find_property,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, resolve_multiname_lda, resolve_multiname_translate,
    };

    use crate::flash::abc::avm2::instructions::avm2_instructions::CallProperty;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;
    use crate::flash::abc::avm2::model::call_property_avm2_item::{
        CallPropertyAvm2Item, CallPropertyAvm2ItemInputs,
    };
    use crate::flash::ecma::not_compile_time::NotCompileTime;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CallProperty instruction behavior (Java
    /// `CallPropertyIns`).
    pub struct CallPropertyIns;

    impl InsBehavior for CallPropertyIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CallProperty)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CallProperty))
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
            let obj = unwrap_temporary_find_property(ctx, obj);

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

pub mod call_static_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallStaticIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::method_name_of;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::CallStatic;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
    use crate::flash::ecma::not_compile_time::NotCompileTime;

    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CallStatic instruction behavior (Java `CallStaticIns`).
    pub struct CallStaticIns;

    impl InsBehavior for CallStaticIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CallStatic)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CallStatic))
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let method_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<ItemId> = Vec::new();
            let mut args_ir: Vec<crate::ir::ExprRef> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let (item, item_ir) = ctx.pop_entry_required();
                args.insert(0, item);
                args_ir.insert(0, item_ir);
            }
            let (receiver, receiver_ir) = ctx.pop_entry_required();
            let method_name = method_name_of(ctx, method_index);
            let old_item = CallStaticAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                receiver,
                method_name.clone(),
                args,
            );
            let line = old_item.get_line();
            ctx.stack.push_ir(
                alloc_current(Box::new(old_item)),
                crate::ir::Expr::at(
                    crate::ir::ExprKind::CallMethod {
                        receiver: receiver_ir,
                        method: std::rc::Rc::from(method_name.as_str()),
                        args: args_ir,
                    },
                    line,
                ),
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
            let arg_count = ins.get_param_as_long(constants, 1);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            lda.operand_stack.push(NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.get(1).copied().unwrap_or(0) + 1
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
