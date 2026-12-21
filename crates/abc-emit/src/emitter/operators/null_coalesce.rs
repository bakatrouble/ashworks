//! Null-coalesce binary emission (`left ?? right`, synthesized
//! decompiler form): jump to the end with the dup'd left value
//! when it is not strictly null.

use super::super::Result;
use super::super::frame::Frame;
use ash_abc_core::op::{OP_DUP, OP_IFTRUE, OP_NOT, OP_POP, OP_PUSHNULL, OP_STRICTEQUALS};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    pub(in crate::emitter) fn gen_null_coalesce(
        &mut self,
        fr: &mut Frame,
        left: &A::Expr,
        right: &A::Expr,
    ) -> Result<()> {
        self.gen_nested_logical_operand(fr, left)?;
        fr.op0(OP_DUP, 1);
        fr.op0(OP_PUSHNULL, 1);
        fr.op0(OP_STRICTEQUALS, -1);
        fr.op0(OP_NOT, 0);
        let l_end = fr.asm.label();
        fr.br(OP_IFTRUE, l_end);
        fr.op0(OP_POP, -1);
        self.gen_nested_logical_operand(fr, right)?;
        fr.asm.bind(l_end);
        Ok(())
    }
}
