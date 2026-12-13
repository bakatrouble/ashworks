//! Binary operators in value mode (`gen_binary`), including the
//! `&&`/`||` `convert_b` shapes.

use super::super::Result;
use super::super::frame::Frame;
use crate::op::{
    OP_ADD, OP_BITAND, OP_BITOR, OP_BITXOR, OP_CONVERT_B, OP_DIVIDE, OP_DUP, OP_EQUALS,
    OP_GREATEREQUALS, OP_GREATERTHAN, OP_IFFALSE, OP_IFTRUE, OP_IN, OP_LESSEQUALS, OP_LESSTHAN,
    OP_LSHIFT, OP_MODULO, OP_MULTIPLY, OP_NOT, OP_POP, OP_RSHIFT, OP_STRICTEQUALS, OP_SUBTRACT,
    OP_URSHIFT,
};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Whether an `&&`/`||` operand already yields `Boolean`, so the
    /// operand `convert_b` is skipped (the shape's own trailing convert
    /// did it): nested `&&`/`||` results. Comparisons, locals and
    /// literals always convert (`a && b` with `a:Boolean` still emits
    /// `getlocal; convert_b`).
    fn is_bool_yielding(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => Self::is_bool_yielding(&items[0]),
            A::ExprKind::Binary {
                op: A::BinOp::And | A::BinOp::Or,
                ..
            } => true,
            _ => false,
        }
    }

    /// Whether `e` statically yields `Boolean` (comparisons, logicals,
    /// `!`, `is`/`instanceof`, boolean literals and locals): the
    /// reference emits the post-`dup` test `convert_b` only for such
    /// left operands (or when the expected type is `Boolean`).
    fn static_is_bool(fr: &Frame, e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => Self::static_is_bool(fr, &items[0]),
            A::ExprKind::Binary { op, .. } => matches!(
                op,
                A::BinOp::EqEq
                    | A::BinOp::EqEqEq
                    | A::BinOp::BangEq
                    | A::BinOp::BangEqEq
                    | A::BinOp::Lt
                    | A::BinOp::LtEq
                    | A::BinOp::Gt
                    | A::BinOp::GtEq
                    | A::BinOp::In
                    | A::BinOp::And
                    | A::BinOp::Or
            ),
            A::ExprKind::Unary {
                op: A::UnOp::Not, ..
            }
            | A::ExprKind::InstanceOf { .. }
            | A::ExprKind::Is { .. }
            | A::ExprKind::Bool(_) => true,
            A::ExprKind::Ident(name) => fr
                .local_types
                .get(name)
                .is_some_and(|t| t.base == "Boolean"),
            _ => false,
        }
    }

    /// Operand conversion for `&&`/`||`: to the carried expected type
    /// (`*` → `coerce_a`, `Object` → `coerce`, `Boolean` → `convert_b`),
    /// or `convert_b` with no expectation (test contexts). Nested
    /// logical operands already converted (bool-yielding skip).
    fn convert_logical_operand(&mut self, fr: &mut Frame, e: &A::Expr) {
        if Self::is_bool_yielding(e) {
            return;
        }
        match &fr.expected_ty.clone() {
            Some(ty) => self.convert_to_type(fr, ty),
            None => fr.op0(OP_CONVERT_B, 0),
        }
    }

    /// Whether the post-`dup` test `convert_b` is emitted.
    fn dup_convert_needed(fr: &Frame, left: &A::Expr) -> bool {
        Self::static_is_bool(fr, left)
            || match &fr.expected_ty {
                Some(ty) => ty.base == "Boolean",
                None => true,
            }
    }

    pub(in crate::emitter) fn gen_binary(
        &mut self,
        fr: &mut Frame,
        op: A::BinOp,
        left: &A::Expr,
        right: &A::Expr,
    ) -> Result<()> {
        match op {
            A::BinOp::And => {
                self.gen_value(fr, left)?;
                self.convert_logical_operand(fr, left);
                fr.op0(OP_DUP, 1);
                if Self::dup_convert_needed(fr, left) {
                    fr.op0(OP_CONVERT_B, 0);
                }
                let l_end = fr.asm.label();
                fr.br(OP_IFFALSE, l_end);
                fr.op0(OP_POP, -1);
                self.gen_value(fr, right)?;
                self.convert_logical_operand(fr, right);
                fr.asm.bind(l_end);
                return Ok(());
            }
            A::BinOp::Or => {
                self.gen_value(fr, left)?;
                self.convert_logical_operand(fr, left);
                fr.op0(OP_DUP, 1);
                if Self::dup_convert_needed(fr, left) {
                    fr.op0(OP_CONVERT_B, 0);
                }
                let l_end = fr.asm.label();
                fr.br(OP_IFTRUE, l_end);
                fr.op0(OP_POP, -1);
                self.gen_value(fr, right)?;
                self.convert_logical_operand(fr, right);
                fr.asm.bind(l_end);
                return Ok(());
            }
            _ => {}
        }
        self.gen_value_expected(fr, left, Some(Self::star_ty(left)))?;
        self.gen_value_expected(fr, right, Some(Self::star_ty(right)))?;
        let code = match op {
            A::BinOp::BitOr => OP_BITOR,
            A::BinOp::BitXor => OP_BITXOR,
            A::BinOp::BitAnd => OP_BITAND,
            A::BinOp::EqEq => OP_EQUALS,
            A::BinOp::EqEqEq => OP_STRICTEQUALS,
            A::BinOp::BangEq => {
                fr.op0(OP_EQUALS, -1);
                fr.op0(OP_NOT, 0);
                return Ok(());
            }
            A::BinOp::BangEqEq => {
                fr.op0(OP_STRICTEQUALS, -1);
                fr.op0(OP_NOT, 0);
                return Ok(());
            }
            A::BinOp::Lt => OP_LESSTHAN,
            A::BinOp::LtEq => OP_LESSEQUALS,
            A::BinOp::Gt => OP_GREATERTHAN,
            A::BinOp::GtEq => OP_GREATEREQUALS,
            A::BinOp::Shl => OP_LSHIFT,
            A::BinOp::Shr => OP_RSHIFT,
            A::BinOp::ShrU => OP_URSHIFT,
            A::BinOp::Add => OP_ADD,
            A::BinOp::Sub => OP_SUBTRACT,
            A::BinOp::Mul => OP_MULTIPLY,
            A::BinOp::Div => OP_DIVIDE,
            A::BinOp::Mod => OP_MODULO,
            A::BinOp::In => OP_IN,
            A::BinOp::And | A::BinOp::Or => unreachable!(),
        };
        fr.op0(code, -1);
        Ok(())
    }
}
