//! AVM2 bytecode verifier (structural + stack-depth checks).
//!
//! Reference parity: the Flex 4.16.1 sources ship no standalone Java
//! verifier class — the runtime verifier is the AVM2 (`avmplus`) verifier,
//! referenced from `adobe.abc.GlobalOptimizer` (`appeaseLegacyVerifier`,
//! `getLocalVarState`: parameters typed, locals `ANY`, handler entry holds
//! the exception). The check *set* here follows the task list against the
//! in-tree structural references: `macromedia.abc.Decoder` (operand
//! widths, `lookupswitch` layout, exception fields, `minor == 15` rule),
//! `macromedia.abc.Scanner`, and the optimizer's verifier notes. Error
//! wording mirrors `DecoderException` messages (`unknown opcode?? N`).
//!
//! Implemented checks (deterministic, cheap):
//! - body owner index within the method table;
//! - linear decode: unknown/truncated operands rejected;
//! - every pool operand in bounds (multiname index 0 = absent allowed),
//!   with operand-domain rules beyond the numeric bound: `newcatch`
//!   indexes the exception table, scope-search ops
//!   (`findpropstrict`/`findproperty`/`finddef`/`getlex`) need a
//!   nonzero multiname, and `coerce`/`astype`/`istype` need a
//!   compile-time type multiname (not a runtime-name form);
//! - method/class operands (`newfunction`/`callstatic`/`newclass`) in
//!   bounds; register operands (`getlocal`/`setlocal`/`kill`/`inclocal`/
//!   `declocal`/`hasnext2`/`debug` …) below `max_registers`;
//! - branch and `lookupswitch` targets of reachable instructions on
//!   instruction boundaries (dead relocated jumps past returns are
//!   tolerated, as the reference codegen emits them);
//! - `lookupswitch` case displacements non-decreasing (sorted; stacked
//!   cases legitimately share one target);
//! - exception ranges: `from < to <= len`, `from`/`to`/`target` on
//!   boundaries or at the code end, type/name indices in bounds;
//! - stack dataflow: no underflow at any reachable instruction or join
//!   (joins merge to the shallower depth, as the reference verifier
//!   tolerates asc's short-circuit/loop slack), depth bounded by
//!   `max_stack` plus the asc off-by-one header slack, control never
//!   falls off the end of the code;
//! - scope dataflow: `pushscope`/`pushwith`/`newcatch` push one scope,
//!   `popscope` pops one (never below the body's initial depth), peak
//!   scope depth bounded by `max_scope` plus the same header slack;
//! - return-kind compatibility: declared non-void ⇒ `returnvalue`,
//!   declared `:void` ⇒ either (a returned value is coerced away;
//!   the reference codegen emits such bodies), undeclared (index 0)
//!   ⇒ either.
//!
//! Out of scope (documented gaps): full type analysis (operand/local
//! types, coercions, scope-stack *contents*, slot/disp-id tables
//! (`getslot`/`setslot` slot space is not modelled), `callmethod` disp
//! ids), exact stack depth at `return` beyond the underflow check, and
//! stack/scope checks on unreachable code (unreachable instructions
//! still get operand/boundary checks).
//! Opcode metadata is an explicit table in [`tables`] (widths from the
//! reference decoder, cross-checked against the `swf` 0.5 enumeration);
//! nothing is copied from other ports.

mod checks;
// Shared with `crate::optimizer::ir` (stage 1–2 decode→emit foundation):
// the IR decodes with the verifier's own widths so decode→emit→verify
// cannot drift apart on operand shapes.
pub(crate) mod decode;
mod error;
pub(crate) mod stack;
pub(crate) mod tables;

use std::collections::{HashMap, HashSet};

pub use self::error::VerifyError;

use crate::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};

/// Declared signature facts the verifier needs from the method table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MethodInfo {
    /// Return-type multiname index (0 = undeclared, `QName(public,"void")`
    /// for an explicit `:void`).
    pub return_type: u32,
    /// Number of declared parameters (informational; depth analysis only
    /// needs register bounds via `max_registers`).
    pub param_count: u32,
}

/// One exception-table entry (`from`/`to`/`target` are code offsets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExceptionEntry {
    pub from: u32,
    pub to: u32,
    pub target: u32,
    pub type_name: u32,
    pub name: u32,
}

/// One method body to verify.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MethodBody {
    /// Index into the method table.
    pub method: u32,
    pub max_stack: u32,
    pub max_registers: u32,
    pub scope_depth: u32,
    pub max_scope: u32,
    pub code: Vec<u8>,
    pub exceptions: Vec<ExceptionEntry>,
}

/// One body's first failure (`verify_abc` aggregation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyFailure {
    /// Index of the body in the file's body table.
    pub body: usize,
    pub error: VerifyError,
}

/// Aggregate result. For [`verify_body`] the report is empty of failures
/// on `Ok`; [`verify_abc`] collects one failure per failing body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    /// Bodies attempted (for `verify_abc`: the file's body count).
    pub bodies_checked: usize,
    /// Instructions in bodies that passed.
    pub instructions_checked: usize,
    /// Peak stack depth seen in bodies that passed.
    pub max_stack_seen: u32,
    pub failures: Vec<BodyFailure>,
}

impl VerifyReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.failures.is_empty()
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Declared return kind from the pool + return-type index.
fn return_kind(pool: &ConstantPool, return_type: u32) -> stack::ReturnKind {
    if return_type == 0 {
        return stack::ReturnKind::Undeclared;
    }
    let is_void =
        matches!(pool.multinames.get(return_type as usize), Some(mn) if is_void_mn(pool, mn));
    if is_void {
        stack::ReturnKind::Void
    } else {
        stack::ReturnKind::Declared
    }
}

fn is_void_mn(pool: &ConstantPool, mn: &Multiname) -> bool {
    let (Multiname::QName { ns, name } | Multiname::QNameA { ns, name }) = mn else {
        return false;
    };
    let name_is_void = pool
        .strings
        .get(*name as usize)
        .is_some_and(|b| b == b"void");
    let ns_is_public = pool
        .namespaces
        .get(*ns as usize)
        .is_some_and(|(kind, uri)| {
            *kind == C_PACKAGE_NS && pool.strings.get(*uri as usize).is_some_and(Vec::is_empty)
        });
    name_is_void && ns_is_public
}

/// Verify one body against its pool, declared method and table sizes.
/// Fails fast on the first error (in check order: owner, decode,
/// operands, branches, exceptions, stack flow).
pub fn verify_method(
    pool: &ConstantPool,
    method: &MethodInfo,
    body: &MethodBody,
    method_count: u32,
    class_count: u32,
) -> Result<VerifyReport, VerifyError> {
    if body.method >= method_count {
        return Err(VerifyError::InvalidMethodIndex {
            method: body.method,
            method_count,
        });
    }
    let instrs = decode::decode(&body.code)?;
    checks::check_operands(pool, body, &instrs, method_count, class_count)?;
    let boundaries: HashSet<usize> = instrs.iter().map(|i| i.pc).collect();
    let by_pc: HashMap<usize, usize> = instrs
        .iter()
        .enumerate()
        .map(|(i, ins)| (ins.pc, i))
        .collect();
    let reachable = checks::reachable(&instrs, body, &by_pc);
    checks::check_branches(&instrs, &boundaries, &reachable)?;
    checks::check_exceptions(pool, body, &boundaries)?;
    let peak = stack::run(
        pool,
        &instrs,
        body,
        return_kind(pool, method.return_type),
        &by_pc,
    )?;
    Ok(VerifyReport {
        bodies_checked: 1,
        instructions_checked: instrs.len(),
        max_stack_seen: peak,
        failures: Vec::new(),
    })
}

/// Verify every body of one ABC image. Malformed bytes yield
/// [`VerifyError::Decode`]; per-body failures are collected in the
/// report (the first failure per body, in body order).
pub fn verify_abc(bytes: &[u8]) -> Result<VerifyReport, VerifyError> {
    let decoded = crate::model::decode(bytes).map_err(|e| VerifyError::Decode(format!("{e:?}")))?;
    let method_count = to_u32(decoded.methods.len());
    let class_count = to_u32(decoded.classes.len());
    let mut report = VerifyReport {
        bodies_checked: decoded.bodies.len(),
        ..VerifyReport::default()
    };
    for (i, b) in decoded.bodies.iter().enumerate() {
        let Some(m) = decoded.methods.get(b.method.get()) else {
            report.failures.push(BodyFailure {
                body: i,
                error: VerifyError::InvalidMethodIndex {
                    method: b.method.raw(),
                    method_count,
                },
            });
            continue;
        };
        let method = MethodInfo {
            return_type: m.return_type.raw(),
            param_count: to_u32(m.params.len()),
        };
        let body = MethodBody {
            method: b.method.raw(),
            max_stack: b.max_stack,
            max_registers: b.max_locals,
            scope_depth: b.init_scope_depth,
            max_scope: b.max_scope_depth,
            code: b.code.clone(),
            exceptions: b
                .exceptions
                .iter()
                .map(|e| ExceptionEntry {
                    from: e.from_offset,
                    to: e.to_offset,
                    target: e.target_offset,
                    type_name: e.type_name.raw(),
                    name: e.variable_name.raw(),
                })
                .collect(),
        };
        match verify_method(&decoded.pool, &method, &body, method_count, class_count) {
            Ok(r) => {
                report.instructions_checked += r.instructions_checked;
                report.max_stack_seen = report.max_stack_seen.max(r.max_stack_seen);
            }
            Err(error) => report.failures.push(BodyFailure { body: i, error }),
        }
    }
    Ok(report)
}
