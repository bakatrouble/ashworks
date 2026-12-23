//! Statement codegen: expression statements, declarations and jumps.
//!
//! Declaration emission (`decls`) and jump/scope statements
//! (`jumps`) live in the child modules.

mod decls;
mod jumps;

use super::Result;
use super::frame::Frame;
use ash_abc_core::op::{
    OP_COERCE, OP_COERCE_A, OP_COERCE_S, OP_CONVERT_B, OP_CONVERT_D, OP_CONVERT_I, OP_CONVERT_U,
    OP_POP,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    pub(super) fn gen_expr_stmt(&mut self, fr: &mut Frame, e: &A::Expr) -> Result<()> {
        // `omit-trace-statements` (flex-config default `true`): the
        // reference parser replaces a bare `trace(...)` call with an empty
        // statement (`NodeFactory.callExpression`), so neither the call
        // nor its arguments reach the pool or the bytecode.
        if self.omit_trace && is_bare_trace_call(e) {
            return Ok(());
        }
        // Qualified-namespace calls pop their result before the
        // receiver temp is killed (the reference temp-scope exit).
        if let A::ExprKind::Call { callee, args } = &e.kind
            && self.is_qualified_ns_call(fr, callee)
        {
            return self.gen_qualified_call_stmt(fr, callee, args);
        }
        // Computed member calls are closure calls with a spilled
        // receiver: the result must be popped before the temp is killed
        // (`CodeGenerator.java:1100-1102,1106-1107`,
        // `ActionBlockEmitter.java:8443`).
        if let A::ExprKind::Call { callee, args } = &e.kind
            && Self::is_computed_member_call(fr, callee)
            && let A::ExprKind::Member { base, selector } = &callee.kind
        {
            return self.gen_computed_call_stmt(fr, base, selector, args);
        }
        // Void `++`/`--` (pre or post): no old-value juggling, no temps —
        // the incremented value stores straight back (the reference only
        // dups/temps when the value is used).
        if let A::ExprKind::Unary { op, operand } = &e.kind
            && matches!(
                op,
                A::UnOp::PreInc | A::UnOp::PreDec | A::UnOp::PostInc | A::UnOp::PostDec
            )
        {
            return self.gen_void_incr(fr, *op, operand);
        }
        if let A::ExprKind::Member {
            base,
            selector: sel,
        } = &e.kind
            && let A::SelectorKind::Filter(conds) = &sel.kind
        {
            // Statement-position filter: the loop runs, the result is
            // killed (no load/coerce/pop in the reference).
            self.gen_filter(fr, base, conds, false)
        } else if let A::ExprKind::Assign { op, target, value } = &e.kind {
            self.gen_assign_stmt(fr, *op, target, value)
        } else {
            self.gen_value(fr, e)?;
            fr.op0(OP_POP, -1);
            Ok(())
        }
    }

    pub(super) fn gen_stmts(&mut self, fr: &mut Frame, stmts: &[A::Stmt]) -> Result<()> {
        self.dbg_list_slots(fr, stmts);
        for s in stmts {
            self.gen_stmt(fr, s)?;
        }
        Ok(())
    }

    /// Convert/coerce the stack top to a declared local type (for stores
    /// into typed locals). Mirrors the reference: numerics convert,
    /// `String` coerces (no operand), `*` coerces to Any, classes and
    /// parameterizations coerce to their multiname.
    pub(super) fn convert_to_type(&mut self, fr: &mut Frame, ty: &A::TypeRef) {
        if ty.is_star() {
            fr.op0(OP_COERCE_A, 0);
            return;
        }
        if !ty.args().is_empty() {
            let mn = self.type_to_mn(ty);
            if mn != 0 {
                fr.op1(OP_COERCE, mn, 0);
            }
            return;
        }
        match ty.head().as_str() {
            "int" => fr.op0(OP_CONVERT_I, 0),
            "uint" => fr.op0(OP_CONVERT_U, 0),
            "Number" => fr.op0(OP_CONVERT_D, 0),
            "Boolean" => fr.op0(OP_CONVERT_B, 0),
            "String" => fr.op0(OP_COERCE_S, 0),
            "void" | "" => {}
            _ => {
                let mn = self.type_to_mn(ty);
                if mn != 0 {
                    fr.op1(OP_COERCE, mn, 0);
                }
            }
        }
    }

    pub(super) fn gen_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) -> Result<()> {
        // Debug position for this statement: a var statement's slots land
        // before its line flush (single-statement contexts missed by the
        // list passes). The line flush itself defers to the first
        // flushing op (`Frame::dbg_before_op`): the reference flushes
        // inside its op emitters, so a statement starting with a
        // non-flushing op (`pushstring`) carries its `DebugLine` to the
        // next flushing op — except while the file is still dirty, where
        // the entry flush owns the `DebugFile`+`DebugLine` pair.
        if self.debug {
            if let A::StmtKind::Var(v) = &stmt.kind {
                for b in &v.bindings {
                    self.dbg_binding_slot(fr, b);
                }
            }
            if let Some(line) = super::debug_info::stmt_line(stmt) {
                self.dbg_set_line(fr, line);
                if fr.dbg.file_dirty {
                    self.dbg_flush(fr);
                }
            }
        }
        match &stmt.kind {
            A::StmtKind::Block(ss) => self.gen_stmts(fr, ss),
            A::StmtKind::Expr(e) => self.gen_expr_stmt(fr, e),
            A::StmtKind::Var(_)
            | A::StmtKind::Function(_)
            | A::StmtKind::Class(_)
            | A::StmtKind::Interface(_)
            | A::StmtKind::NamespaceDef { .. } => self.gen_decl_stmt(fr, stmt),
            A::StmtKind::If { .. }
            | A::StmtKind::While { .. }
            | A::StmtKind::DoWhile { .. }
            | A::StmtKind::For { .. }
            | A::StmtKind::ForIn { .. }
            | A::StmtKind::Switch { .. }
            | A::StmtKind::Try { .. } => self.gen_control_stmt(fr, stmt),
            A::StmtKind::Return { .. }
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. }
            | A::StmtKind::Throw(_)
            | A::StmtKind::Labeled { .. }
            | A::StmtKind::SuperCall { .. }
            | A::StmtKind::With { .. }
            | A::StmtKind::DefaultXmlNamespace(_) => self.gen_jump_stmt(fr, stmt),
            A::StmtKind::Import(_)
            | A::StmtKind::Include(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Empty
            | A::StmtKind::RawText(_)
            | A::StmtKind::Placeholder(_)
            | A::StmtKind::Comment(_)
            | A::StmtKind::Error(_) => Ok(()),
        }
    }
}

/// Whether `e` is a bare `trace(...)` call (callee is the plain `trace`
/// identifier, not a qualified/member access): the shape the reference
/// parser drops under `omit-trace-statements`.
pub(crate) fn is_bare_trace_call(e: &A::Expr) -> bool {
    if let A::ExprKind::Call { callee, .. } = &e.kind {
        matches!(&callee.kind, A::ExprKind::Ident(name) if name == "trace")
    } else {
        false
    }
}
