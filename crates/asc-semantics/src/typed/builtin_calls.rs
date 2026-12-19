//! Table-driven builtin-call facts (FLEX-328, R3 of
//! `docs/workflow/rascal-vs-flex-architecture.md` §10).
//!
//! [`BUILTIN_CALLS`] inventories the compiler-known top-level intrinsics
//! with fixed signatures: bare-call arity bounds and the lowering
//! [`BuiltinKind`]. Both diagnostic passes (the resolver coercion walk
//! in `semantics/coerce_args.rs` and the validate walker in
//! `semantics/validate/walk_call.rs`) read arity verdicts from here via
//! [`BuiltinCall::violation`], and [`super::CallSite::builtin`] publishes the
//! kind for the lowering. Bounds mirror the `playerglobal.swc`
//! top-level signatures, probe-verified against the reference `mxmlc`
//! (bin SDK, 2026-12-20): the global functions accept zero arguments
//! (every parameter defaulted) and reject excess arguments; the
//! conversion functions require exactly one. Error texts and spans
//! follow the shared ArgumentListNode arity rule
//! (`ConstantEvaluator.java:2175-2197`): too many reports the first
//! excess argument, too few the first argument or the callee.
//!
//! Deliberately absent:
//!
//! - `trace` — a rest builtin (`0..∞`); no arity violates it, so it has
//!   no error fixture. Its [`BuiltinKind::Trace`] lowering kind is
//!   still published through [`builtin_kind`].
//! - Classes callable as constructors (`Array`, `Object`, `Date`, …):
//!   their `new`-form signatures come from the playerglobal catalog,
//!   and bare-call forms are not fixed-arity (`Array(1)` folds to a
//!   length, `Object(1)` is silent in the reference).
//! - Shell-only globals (`print`, `TEST`): bound for avmplus-shell
//!   parity in `semantics::util::BUILTINS`, not player intrinsics.

/// How a bare call to a compiler-known intrinsic lowers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinKind {
    /// Top-level global function (`parseInt`, `decodeURI`, …): an
    /// ordinary call to a playerglobal top-level definition.
    GlobalFunction,
    /// Conversion function (`int`, `uint`, `Number`, `String`,
    /// `Boolean`): the bare-call cast form, exactly one argument.
    Conversion,
    /// `trace(...)`: rest-argument call the emitter may omit under
    /// `omit_trace` (see `abc-emit`).
    Trace,
}

/// One compiler-known top-level intrinsic: name, bare-call arity
/// bounds, and lowering kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinCall {
    pub name: &'static str,
    /// Fewest accepted arguments.
    pub min_args: u32,
    /// Most accepted arguments; `None` for rest builtins.
    pub max_args: Option<u32>,
    pub kind: BuiltinKind,
}

/// Which bound an arity violation crosses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArityViolation {
    /// Fewer than [`BuiltinCall::min_args`] arguments: the reference
    /// reports `Expected {min_args}.` (`kError_WrongNumberOfArguments`).
    TooFew,
    /// More than [`BuiltinCall::max_args`] arguments: the reference
    /// reports `Expected no more than {max_args}.`
    /// (`kError_TooManyArguments`).
    TooMany,
}

impl BuiltinCall {
    /// Arity verdict for one bare call under this row, if any.
    #[must_use]
    pub fn violation(&self, nargs: u32) -> Option<ArityViolation> {
        if nargs < self.min_args {
            Some(ArityViolation::TooFew)
        } else if self.max_args.is_some_and(|max| nargs > max) {
            Some(ArityViolation::TooMany)
        } else {
            None
        }
    }

    /// Excess-argument index for the too-many span (first excess
    /// argument, `ConstantEvaluator.java:2182-2197`).
    #[must_use]
    pub fn excess_index(&self) -> usize {
        usize::try_from(self.max_args.unwrap_or(0)).unwrap_or(usize::MAX)
    }
}

const fn global(name: &'static str, max_args: u32) -> BuiltinCall {
    BuiltinCall {
        name,
        min_args: 0,
        max_args: Some(max_args),
        kind: BuiltinKind::GlobalFunction,
    }
}

const fn conversion(name: &'static str) -> BuiltinCall {
    BuiltinCall {
        name,
        min_args: 1,
        max_args: Some(1),
        kind: BuiltinKind::Conversion,
    }
}

/// Compiler-known top-level intrinsics with fixed bare-call arity.
/// One error fixture per row lives in
/// `tests/fabricated/builtin_errors/<name>.as`; a test in
/// `crates/asc-semantics/tests/unit/builtin_calls.rs` asserts the
/// fixture set equals this table.
pub const BUILTIN_CALLS: &[BuiltinCall] = &[
    global("parseInt", 2),
    global("parseFloat", 1),
    global("isNaN", 1),
    global("isFinite", 1),
    global("decodeURI", 1),
    global("encodeURI", 1),
    global("decodeURIComponent", 1),
    global("encodeURIComponent", 1),
    global("escape", 1),
    global("unescape", 1),
    conversion("int"),
    conversion("uint"),
    conversion("Number"),
    conversion("String"),
    conversion("Boolean"),
];

/// Table row for a bare callee name, if the name is a fixed-arity
/// intrinsic.
#[must_use]
pub fn builtin_call(name: &str) -> Option<&'static BuiltinCall> {
    BUILTIN_CALLS.iter().find(|row| row.name == name)
}

/// Lowering kind for a bare callee name that resolves to a builtin
/// intrinsic (table rows plus the rest-arity `trace`), for
/// [`super::CallSite::builtin`].
#[must_use]
pub fn builtin_kind(name: &str) -> Option<BuiltinKind> {
    if name == "trace" {
        return Some(BuiltinKind::Trace);
    }
    builtin_call(name).map(|row| row.kind)
}
