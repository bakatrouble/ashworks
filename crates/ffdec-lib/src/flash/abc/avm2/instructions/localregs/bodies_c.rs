// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (set_local2_ins, set_local3_ins, set_local_ins) — FLEX-264 S5.
//! Each inline module is the former `localregs::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod set_local2_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal2Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;

    /// SetLocal2Ins instruction behavior (Java `SetLocal2Ins`).
    pub struct SetLocal2Ins;

    impl InsBehavior for SetLocal2Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal2,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal2,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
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

    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;

    /// SetLocal3Ins instruction behavior (Java `SetLocal3Ins`).
    pub struct SetLocal3Ins;

    impl InsBehavior for SetLocal3Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal3,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal3,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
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

    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;

    /// SetLocalIns instruction behavior (Java `SetLocalIns`).
    pub struct SetLocalIns;

    impl InsBehavior for SetLocalIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocalIns {
        fn register_id(&self, ins: &Avm2Instruction) -> i32 {
            ins.operands.first().copied().unwrap_or(0)
        }
    }
}
