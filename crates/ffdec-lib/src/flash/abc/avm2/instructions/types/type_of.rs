// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (type_of_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod type_of_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.TypeOfIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::instructions::avm2_instructions::TypeOf;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// TypeOf instruction behavior (Java `TypeOfIns`).
    pub struct TypeOfIns;

    impl InsBehavior for TypeOfIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(TypeOf)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(TypeOf))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                alloc_current(Box::new(TypeOfAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    value,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            let type_str = match value {
                EcmaValue::Undefined => "undefined",
                EcmaValue::Null
                | EcmaValue::Object(_)
                | EcmaValue::Array(_)
                | EcmaValue::NotCompileTime(_)
                | EcmaValue::Decimal(_) => "object",
                EcmaValue::Float4(_) => "float4",
                EcmaValue::Bool(_) => "boolean",
                EcmaValue::Number(_) => "number",
                EcmaValue::Str(_) => "string",
            };
            lda.operand_stack.push(EcmaValue::Str(type_str.to_string()));
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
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
