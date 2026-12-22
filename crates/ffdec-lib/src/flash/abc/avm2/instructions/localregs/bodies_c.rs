// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (set_local2_ins, set_local3_ins, set_local_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod set_local2_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal2Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal2;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local;

    /// SetLocal2Ins instruction behavior (Java `SetLocal2Ins`).
    pub struct SetLocal2Ins;

    impl InsBehavior for SetLocal2Ins {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetLocal2)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetLocal2))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocal2Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            2
        }
    }
}

pub mod set_local3_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal3Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal3;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local;

    /// SetLocal3Ins instruction behavior (Java `SetLocal3Ins`).
    pub struct SetLocal3Ins;

    impl InsBehavior for SetLocal3Ins {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetLocal3)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetLocal3))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocal3Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            3
        }
    }
}

pub mod set_local_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocalIns`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local;

    /// SetLocalIns instruction behavior (Java `SetLocalIns`).
    pub struct SetLocalIns;

    impl InsBehavior for SetLocalIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetLocal)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetLocal))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocalIns {
        fn register_id(&self, ins: &Avm2Instruction) -> i32 {
            ins.operands.first().copied().unwrap_or(0)
        }
    }
}
