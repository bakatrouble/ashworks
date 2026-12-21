//! Binary operators in value mode (`gen_binary`), including the
//! `&&`/`||` `convert_b` shapes.

use super::super::Result;
use super::super::frame::{Frame, LogicalTy};
use ash_abc_core::op::{
    OP_ADD, OP_BITAND, OP_BITOR, OP_BITXOR, OP_COERCE_A, OP_CONVERT_B, OP_DIVIDE, OP_DUP,
    OP_EQUALS, OP_GREATEREQUALS, OP_GREATERTHAN, OP_IFFALSE, OP_IFTRUE, OP_IN, OP_LESSEQUALS,
    OP_LESSTHAN, OP_LSHIFT, OP_MODULO, OP_MULTIPLY, OP_NOT, OP_POP, OP_RSHIFT, OP_STRICTEQUALS,
    OP_SUBTRACT, OP_URSHIFT,
};
use ash_asc_parser::ast as A;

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
    fn static_is_bool(&self, fr: &Frame, e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => self.static_is_bool(fr, &items[0]),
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
            A::ExprKind::Ident(name) => match self.fact_local_type(e) {
                Some(Some(ty)) => ty.head_is("Boolean"),
                Some(None) => false,
                None => fr
                    .local_types
                    .get(name)
                    .is_some_and(|t| t.head_is("Boolean")),
            },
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
        // Nested logical operand in a branch test: convert to the
        // inner node's unified type first (reference `coerce_a` to
        // `Object`), then `convert_b` for the branch test. A `*`
        // unified type needs no coercion. Carried expected types
        // (assignments, returns) keep their own conversion.
        if fr.expected_ty.is_none() {
            match fr.nested_logical {
                Some(LogicalTy::Object) => {
                    fr.op0(OP_COERCE_A, 0);
                    fr.op0(OP_CONVERT_B, 0);
                    return;
                }
                Some(LogicalTy::Star) => {
                    fr.op0(OP_CONVERT_B, 0);
                    return;
                }
                _ => {}
            }
        }
        match &fr.expected_ty.clone() {
            Some(ty) => self.convert_to_type(fr, ty),
            None => fr.op0(OP_CONVERT_B, 0),
        }
    }

    /// Whether the post-`dup` test `convert_b` is emitted.
    fn dup_convert_needed(&self, fr: &Frame, left: &A::Expr) -> bool {
        if fr.expected_ty.is_none() {
            match fr.nested_logical {
                // Inner operands were just `coerce_a`+converted for the
                // test; the reference still converts the dup copy.
                Some(LogicalTy::Object) => return true,
                // `*`-typed inner logicals convert the dup copy only
                // for statically-Boolean left operands.
                Some(LogicalTy::Star) => return self.static_is_bool(fr, left),
                _ => {}
            }
        }
        self.static_is_bool(fr, left)
            || match &fr.expected_ty {
                Some(ty) => ty.head_is("Boolean"),
                None => true,
            }
    }

    /// Generate one `&&`/`||` operand. In a branch test, a nested
    /// logical operand carries its unified type (`nested_logical`)
    /// for the inner conversions; restored afterwards so the outer
    /// operand conversion sees the outer context again.
    pub(super) fn gen_nested_logical_operand(&mut self, fr: &mut Frame, e: &A::Expr) -> Result<()> {
        let saved = fr.nested_logical;
        if fr.nested_logical.is_some()
            && let Some(node) = Self::as_logical_node(e)
        {
            // `coerce_a` fires only for mixed-type inner operands
            // (reference: `Object || Object` and `* || *` convert
            // plainly); same-type operands keep the plain path.
            let mixed = match &node.kind {
                A::ExprKind::Binary { left, right, .. } => {
                    self.logical_operand_ty(fr, left) != self.logical_operand_ty(fr, right)
                }
                _ => false,
            };
            let ty = self.logical_type_of(fr, node);
            fr.nested_logical = Some(if ty == LogicalTy::Object && !mixed {
                LogicalTy::Boolean
            } else {
                ty
            });
        }
        let r = self.gen_value(fr, e);
        fr.nested_logical = saved;
        r
    }

    /// The `&&`/`||` node under single-element parenthesizations.
    fn as_logical_node(e: &A::Expr) -> Option<&A::Expr> {
        match &e.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => Self::as_logical_node(&items[0]),
            A::ExprKind::Binary {
                op: A::BinOp::And | A::BinOp::Or,
                ..
            } => Some(e),
            _ => None,
        }
    }

    /// Unified type of a logical node: `Boolean` when both operands
    /// are statically `Boolean`, `Star` when both are untyped, else
    /// `Object` (probe-pinned against the reference's inner-operand
    /// `coerce_a` insertion).
    fn logical_type_of(&self, fr: &Frame, e: &A::Expr) -> LogicalTy {
        let A::ExprKind::Binary { left, right, .. } = &e.kind else {
            return LogicalTy::Star;
        };
        let (l, r) = (
            self.logical_operand_ty(fr, left),
            self.logical_operand_ty(fr, right),
        );
        match (l, r) {
            (LogicalTy::Boolean, LogicalTy::Boolean) => LogicalTy::Boolean,
            (LogicalTy::Star, LogicalTy::Star) => LogicalTy::Star,
            _ => LogicalTy::Object,
        }
    }

    fn ty3_of_type(ty: &A::TypeRef) -> LogicalTy {
        if ty.is_star() {
            LogicalTy::Star
        } else if ty.is_name("Boolean") {
            LogicalTy::Boolean
        } else {
            LogicalTy::Object
        }
    }

    /// Static type class of one logical operand for `logical_type_of`.
    /// Unknown call/member types are `Star` (the reference types
    /// dynamic members and untyped returns as `*`); own-class methods
    /// and members resolve through the same-file declarations.
    fn logical_operand_ty(&self, fr: &Frame, e: &A::Expr) -> LogicalTy {
        match &e.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => self.logical_operand_ty(fr, &items[0]),
            A::ExprKind::Binary {
                op: A::BinOp::And | A::BinOp::Or,
                ..
            } => self.logical_type_of(fr, e),
            A::ExprKind::Binary { .. } => {
                if self.static_is_bool(fr, e) {
                    LogicalTy::Boolean
                } else {
                    LogicalTy::Object
                }
            }
            A::ExprKind::Unary {
                op: A::UnOp::Not, ..
            }
            | A::ExprKind::Is { .. }
            | A::ExprKind::InstanceOf { .. }
            | A::ExprKind::Bool(_)
            | A::ExprKind::Delete(_) => LogicalTy::Boolean,
            A::ExprKind::Ident(name) => {
                if let Some(Some(ty)) = self.fact_local_type(e) {
                    Self::ty3_of_type(&ty)
                } else if let Some(ty) = fr.local_types.get(name) {
                    Self::ty3_of_type(ty)
                } else if let Some(ty) = self.member_type(name) {
                    Self::ty3_of_type(&ty)
                } else {
                    LogicalTy::Star
                }
            }
            A::ExprKind::Member { base, selector } => {
                if matches!(base.kind, A::ExprKind::This)
                    && let A::SelectorKind::Name(name) = &selector.kind
                    && let Some(ty) = self.member_type(name)
                {
                    Self::ty3_of_type(&ty)
                } else {
                    LogicalTy::Star
                }
            }
            A::ExprKind::Call { callee, .. } => self.call_return_ty(callee),
            A::ExprKind::Coerce { target, .. } => Self::ty3_of_type(target),
            A::ExprKind::Null => LogicalTy::Star,
            A::ExprKind::Conditional {
                then_branch,
                else_branch,
                ..
            } => {
                let (t, x) = (
                    self.branch_type_name(fr, then_branch),
                    self.branch_type_name(fr, else_branch),
                );
                match (t.as_deref(), x.as_deref()) {
                    (Some("Boolean"), Some("Boolean")) => LogicalTy::Boolean,
                    (None, None) => LogicalTy::Star,
                    _ => LogicalTy::Object,
                }
            }
            _ => LogicalTy::Object,
        }
    }

    /// Return-type class of a call callee: own/inherited methods
    /// resolve through the same-file declarations; conversion calls
    /// type as their target; anything else is untyped (`Star`).
    fn call_return_ty(&self, callee: &A::Expr) -> LogicalTy {
        let ret_of = |decl: &super::super::MemberDecl| -> LogicalTy {
            decl.ret.as_ref().map_or(LogicalTy::Star, Self::ty3_of_type)
        };
        match &callee.kind {
            A::ExprKind::Ident(name) => {
                if matches!(
                    name.as_str(),
                    "String"
                        | "Number"
                        | "Boolean"
                        | "int"
                        | "uint"
                        | "Object"
                        | "Array"
                        | "Class"
                        | "Function"
                        | "Date"
                        | "RegExp"
                        | "Error"
                ) {
                    return if name == "Boolean" {
                        LogicalTy::Boolean
                    } else {
                        LogicalTy::Object
                    };
                }
                if let Some(m) = self.own_member(name) {
                    ret_of(&m)
                } else if let Some((_, m)) = self.chain_member(name) {
                    ret_of(&m)
                } else {
                    LogicalTy::Star
                }
            }
            A::ExprKind::Member { base, selector } => {
                if matches!(base.kind, A::ExprKind::This | A::ExprKind::Super)
                    && let A::SelectorKind::Name(name) = &selector.kind
                {
                    if let Some(m) = self.own_member(name) {
                        ret_of(&m)
                    } else if let Some((_, m)) = self.chain_member(name) {
                        ret_of(&m)
                    } else {
                        LogicalTy::Star
                    }
                } else {
                    LogicalTy::Star
                }
            }
            _ => LogicalTy::Star,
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
                self.gen_nested_logical_operand(fr, left)?;
                self.convert_logical_operand(fr, left);
                fr.op0(OP_DUP, 1);
                if self.dup_convert_needed(fr, left) {
                    fr.op0(OP_CONVERT_B, 0);
                }
                let l_end = fr.asm.label();
                fr.br(OP_IFFALSE, l_end);
                fr.op0(OP_POP, -1);
                self.gen_nested_logical_operand(fr, right)?;
                self.convert_logical_operand(fr, right);
                fr.asm.bind(l_end);
                return Ok(());
            }
            A::BinOp::Or => {
                self.gen_nested_logical_operand(fr, left)?;
                self.convert_logical_operand(fr, left);
                fr.op0(OP_DUP, 1);
                if self.dup_convert_needed(fr, left) {
                    fr.op0(OP_CONVERT_B, 0);
                }
                let l_end = fr.asm.label();
                fr.br(OP_IFTRUE, l_end);
                fr.op0(OP_POP, -1);
                self.gen_nested_logical_operand(fr, right)?;
                self.convert_logical_operand(fr, right);
                fr.asm.bind(l_end);
                return Ok(());
            }
            A::BinOp::NullCoalesce => {
                self.gen_null_coalesce(fr, left, right)?;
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
            A::BinOp::And | A::BinOp::Or | A::BinOp::NullCoalesce => unreachable!(),
        };
        fr.op0(code, -1);
        Ok(())
    }
}
