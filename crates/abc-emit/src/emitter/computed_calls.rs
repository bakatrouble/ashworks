//! Computed member call shape (`o[key](args)`), split out of `calls.rs`.
//!
//! Java map: `CodeGenerator.evaluate(CallExpressionNode)` treats a
//! bracket/computed ref as `DISP_CallClosure` with `CALL_EnvThisArgs`
//! (`CodeGenerator.java:800-807`). Because `this_kind` is `THIS_Base`
//! and the call sequence pushes the environment, the base is spilled to
//! a temp with `Dup(); StoreRegister` (`CodeGenerator.java:942-947`),
//! the property is fetched with `GetProperty` on the runtime name over
//! `used_namespaces_sets.back()` (`CodeGenerator.java:1010`;
//! `ActionBlockEmitter.java:3015-3017`), the temp is reloaded as `this`
//! (`CodeGenerator.java:1053`), the call is an `InvokeClosure`
//! (`CodeGenerator.java:1086-1087`; `ActionBlockEmitter.java:7162`
//! emits `OP_call`), a statement result is popped
//! (`CodeGenerator.java:1100-1102`; `ActionBlockEmitter.java:7103`), and
//! the temp is freed with `OP_kill` (`CodeGenerator.java:1106-1107`;
//! `ActionBlockEmitter.java:8443`).
//!
//! This is the general rule for every computed callee, not a call-site
//! special case: the receiver temp is always spilled and killed, and the
//! property load is a `MultinameL` over the current namespace set.

use super::Result;
use super::frame::Frame;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{OP_CALL, OP_DUP, OP_GETPROPERTY, OP_KILL, OP_POP};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Whether `callee` is a computed member call (`o[key](...)`).
    pub(super) fn is_computed_member_call(fr: &Frame, callee: &A::Expr) -> bool {
        let _ = fr;
        matches!(
            callee.kind,
            A::ExprKind::Member {
                selector: A::Selector {
                    kind: A::SelectorKind::Computed(_),
                    ..
                },
                ..
            }
        )
    }

    /// Emit the Java computed-call shape and return the receiver temp.
    /// The caller emits `OP_POP` (statement position) and then kills the
    /// temp; value position only kills it.
    pub(super) fn emit_computed_member_call(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        selector: &A::Selector,
        args: &[A::Expr],
    ) -> Result<u32> {
        let A::SelectorKind::Computed(key) = &selector.kind else {
            return Err(super::EmitError::NotComputedSelector {
                span: selector.span,
            });
        };
        self.gen_value(fr, base)?;
        fr.op0(OP_DUP, 1);
        let t = fr.tmp();
        fr.setlocal(t);
        self.gen_value(fr, key)?;
        // `GetProperty(false, is_super, is_attribute,
        // used_namespaces_sets.back())` (CodeGenerator.java:1010): the
        // runtime-name load searches the current namespace set, not just
        // the public one (ActionBlockEmitter.java:3015-3017).
        let set = self.e4x_scope_ns_set().unwrap_or_else(|| {
            let pns = self.pool.public_ns();
            self.pool.ns_set(&[pns])
        });
        let mn = self.pool.multiname(Multiname::MultinameL { ns_set: set });
        fr.op1(OP_GETPROPERTY, mn, -1);
        fr.getlocal(t);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op1(OP_CALL, n, -(n as i32) - 1);
        Ok(t)
    }

    /// Kill a computed-call receiver temp and release its register.
    pub(super) fn kill_computed_temp(fr: &mut Frame, t: u32) {
        fr.asm.u8(OP_KILL);
        fr.asm.u30(t);
        fr.free_tmp(t);
    }

    /// Statement-position computed member call: result popped before the
    /// receiver temp is killed (Java `void_result` Pop, then `freeTemp`).
    pub(super) fn gen_computed_call_stmt(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        selector: &A::Selector,
        args: &[A::Expr],
    ) -> Result<()> {
        let t = self.emit_computed_member_call(fr, base, selector, args)?;
        fr.op0(OP_POP, -1);
        Self::kill_computed_temp(fr, t);
        Ok(())
    }
}
