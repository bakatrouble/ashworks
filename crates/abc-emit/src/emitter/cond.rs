//! Condition fusion: `if`/`?:`/loop tests over comparisons.
//!
//! The reference backend fuses a top-level comparison in a test position
//! into a single conditional branch (`If` for `if`/`?:` with negated
//! polarity, `LoopEnd` for loops with positive polarity) instead of
//! emitting the comparison plus a generic `iffalse`/`iftrue`. The
//! recognized shape mirrors `CodeGenerator.If`/`LoopEnd`: a binary
//! comparison, optionally wrapped in a single-expression paren list or a
//! boolean coercion.

use super::frame::Frame;
use ash_abc_core::op::{
    OP_IFEQ, OP_IFGE, OP_IFGT, OP_IFLE, OP_IFLT, OP_IFNE, OP_IFNGE, OP_IFNGT, OP_IFNLE, OP_IFNLT,
    OP_IFSTRICTEQ, OP_IFSTRICTNE,
};
use ash_asc_parser::ast as A;

/// Fused comparison polarity: `if`/`?:` branch past the `then` side when
/// the test is false (negated opcodes); loops branch back to the body
/// when the test is true (positive opcodes).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Polarity {
    /// `if`/`?:`: jump when the comparison is false.
    Negated,
    /// Loops: jump when the comparison is true.
    Positive,
}

/// A recognized fused comparison: opcode plus its two operand expressions.
pub(super) struct FusedCmp<'x> {
    pub(super) op: u8,
    pub(super) left: &'x A::Expr,
    pub(super) right: &'x A::Expr,
}

/// Classify a test-position condition: `Some` when it is a bare
/// comparison (through one paren/coerce wrapper), with the branch opcode
/// for `polarity`.
pub(super) fn classify(cond: &A::Expr, polarity: Polarity) -> Option<FusedCmp<'_>> {
    let mut node = cond;
    loop {
        match &node.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => node = &items[0],
            A::ExprKind::Coerce { expr, .. } => node = expr,
            A::ExprKind::Binary { op, left, right } => {
                let opcode = fused_opcode(*op, polarity)?;
                return Some(FusedCmp {
                    op: opcode,
                    left,
                    right,
                });
            }
            _ => return None,
        }
    }
}

/// Classify a ternary condition. The reference `If` only fuses when the
/// condition arrives as a parenthesized list node (a single paren level,
/// optionally wrapping one boolean coercion): a bare comparison cond
/// (`a > b ? …`) evaluates as a value instead. Verified against
/// `-optimize=false` probes (`(a > b) ? …` fuses, `a > b ? …` and
/// `((a > b)) ? …` do not).
pub(super) fn classify_ternary(cond: &A::Expr, polarity: Polarity) -> Option<FusedCmp<'_>> {
    let node = match &cond.kind {
        A::ExprKind::Paren(items) if items.len() == 1 => &items[0],
        _ => return None,
    };
    classify_bare(node, polarity)
}

fn classify_bare(node: &A::Expr, polarity: Polarity) -> Option<FusedCmp<'_>> {
    match &node.kind {
        A::ExprKind::Coerce { expr, .. } => classify_bare(expr, polarity),
        A::ExprKind::Binary { op, left, right } => Some(FusedCmp {
            op: fused_opcode(*op, polarity)?,
            left,
            right,
        }),
        _ => None,
    }
}

/// Branch opcode for a comparison operator under `polarity` (`None` for
/// operators the reference never fuses: `in`, logic, shifts, arithmetic).
fn fused_opcode(op: A::BinOp, polarity: Polarity) -> Option<u8> {
    let negated = polarity == Polarity::Negated;
    match op {
        A::BinOp::Lt => Some(if negated { OP_IFNLT } else { OP_IFLT }),
        A::BinOp::LtEq => Some(if negated { OP_IFNLE } else { OP_IFLE }),
        A::BinOp::Gt => Some(if negated { OP_IFNGT } else { OP_IFGT }),
        A::BinOp::GtEq => Some(if negated { OP_IFNGE } else { OP_IFGE }),
        A::BinOp::EqEq => Some(if negated { OP_IFNE } else { OP_IFEQ }),
        A::BinOp::BangEq => Some(if negated { OP_IFEQ } else { OP_IFNE }),
        A::BinOp::EqEqEq => Some(if negated {
            OP_IFSTRICTNE
        } else {
            OP_IFSTRICTEQ
        }),
        A::BinOp::BangEqEq => Some(if negated {
            OP_IFSTRICTEQ
        } else {
            OP_IFSTRICTNE
        }),
        _ => None,
    }
}

impl super::Emitter<'_> {
    /// Emit a fused comparison branch: both operands, then the conditional
    /// branch (which pops both values).
    pub(super) fn gen_fused_branch(
        &mut self,
        fr: &mut Frame,
        cmp: &FusedCmp<'_>,
        target: super::frame::Label,
    ) -> super::Result<()> {
        self.gen_value(fr, cmp.left)?;
        self.gen_value(fr, cmp.right)?;
        fr.dbg_before_op(cmp.op);
        fr.asm.branch(cmp.op, target);
        fr.sd(-2);
        Ok(())
    }
}
