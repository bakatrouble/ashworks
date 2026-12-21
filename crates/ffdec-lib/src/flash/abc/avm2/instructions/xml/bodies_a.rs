// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (check_filter_ins, dxns_ins, dxns_late_ins, esc_x_attr_ins, esc_x_elem_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod check_filter_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.CheckFilterIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;

    /// CheckFilter instruction behavior (Java
    /// `CheckFilterIns`).
    pub struct CheckFilterIns;

    impl InsBehavior for CheckFilterIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CheckFilter,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CheckFilter,
                )
            })
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: body is a comment ("if pop() is not
            // XML|XMLList throw") returning false; the trait
            // default ports it (documented anchor here).
            Ok(false)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(FilteredCheckAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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

pub mod dxns_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.DXNSIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
    use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;

    /// DXNS instruction behavior (Java `DXNSIns`).
    pub struct DxnsIns;

    impl InsBehavior for DxnsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DXNS,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DXNS,
                )
            })
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java prints "Set default XML space ..." to
            // stdout (side effect not ported); the string
            // lookup itself is preserved.
            let str_index = i32::try_from(ins.get_param_as_long(constants, 0)).unwrap_or(0);
            let _ = constants.get_string(str_index);
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            // FIXME upstream: search namespace. The string
            // comes from the constant pool (empty when no
            // pool is wired; Java NPEs then).
            let value = ctx
                .local_data
                .constants_avm2
                .as_ref()
                .map_or_else(String::new, |constants| {
                    constants.get_string(ctx.operand(0))
                });
            ctx.stack.add_to_output(Box::new(DefaultXmlNamespace::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    value,
                ))),
            )));
        }
    }
}

pub mod dxns_late_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.DXNSLateIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;

    /// DXNSLate instruction behavior (Java `DXNSLateIns`).
    pub struct DxnsLateIns;

    impl InsBehavior for DxnsLateIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DXNSLate,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DXNSLate,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java prints the popped value to stdout (side
            // effect not ported).
            let _ = pop_operand(lda);
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (xmlns, _xmlns_ir) = ctx.pop_entry_required();
            ctx.stack.add_to_output(Box::new(DefaultXmlNamespace::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(xmlns)),
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod esc_x_attr_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.EscXAttrIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;

    /// EscXAttrIns instruction behavior (Java `EscXAttrIns`).
    pub struct EscXAttrIns;

    impl InsBehavior for EscXAttrIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::EscXAttr,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::EscXAttr,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: toString(pop) (escape is a todo
            // upstream), push result.
            let value = pop_operand(lda);
            lda.operand_stack
                .push(EcmaValue::Str(value.to_string_value()));
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(EscapeXAttrAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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

pub mod esc_x_elem_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.xml.EscXElemIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;

    /// EscXElemIns instruction behavior (Java `EscXElemIns`).
    pub struct EscXElemIns;

    impl InsBehavior for EscXElemIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::EscXElem,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::EscXElem,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: toString(pop) (escape is a todo
            // upstream), push result.
            let value = pop_operand(lda);
            lda.operand_stack
                .push(EcmaValue::Str(value.to_string_value()));
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(EscapeXElemAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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
