// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (new_object_ins) — FLEX-264 S5.
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod new_object_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewObjectIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::flash::ecma::object_type::ObjectType;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
    use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
    use crate::graph::model::pop_item::PopItem;

    /// NewObject instruction behavior (Java `NewObjectIns`).
    pub struct NewObjectIns;

    impl InsBehavior for NewObjectIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java NewObjectIns.execute: 0 args pushes
            // EMPTY_OBJECT (6e-112); other counts report
            // not-executed upstream (`//TODO: moar`).
            if ins.operands.first().copied().unwrap_or(0) == 0 {
                lda.operand_stack
                    .push(EcmaValue::Object(ObjectType::empty_object()));
                return Ok(true);
            }
            Ok(false)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let arg_count = ctx.checked_arg_count(ctx.operand(0));
            let mut args: Vec<NameValuePair> = Vec::new();
            for _ in 0..arg_count.max(0) {
                // No PopItems in this loop (upstream comment).
                let value = ctx.pop_required();
                if value.as_any().downcast_ref::<PopItem>().is_some() {
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack
                        .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                    return;
                }
                let name = ctx.pop_required();
                if value.as_any().downcast_ref::<PopItem>().is_some() {
                    // Upstream re-checks `value` (not `name`)
                    // here -- preserved as written (dead).
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack
                        .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                    return;
                }
                args.insert(0, NameValuePair::new(name, Some(value)));
            }
            ctx.stack.push(Box::new(NewObjectAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                args,
            )));
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0) * 2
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
