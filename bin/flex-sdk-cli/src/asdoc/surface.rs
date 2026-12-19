//! Compile-surface analysis over one parsed `.as` unit: the
//! externally visible top-level definitions and the declaration
//! surface type references (extends/implements, signatures, field
//! types, and `new` initializers), collected with source offsets so
//! `select` can emit reference-shaped compile diagnostics in stage
//! order.
//!
//! Java anchors:
//! - definitions: `As3Compiler.transferDefinitions`
//!   (`As3Compiler.java:1051-1096`) — class/interface/function/
//!   variable/namespace definitions unless `private`-attributed
//!   (`isNotPrivate`, `:996-1009`), config namespaces excluded.
//! - count check: `CompilerAPI.analyze` (`CompilerAPI.java:3044-3055`)
//!   for `SourcePath`/`SourceList`-owned units.
//! - messages: `flex2.compiler_en.properties` (`MoreThanOneDefinition`
//!   `:399`, `MustHaveOneDefinition` `:400`) and the ASC texts
//!   (`The definition of base class … was not found.`,
//!   `Interface … was not found.`,
//!   `Type was not found or was not a compile-time constant: …`,
//!   `Call to a possibly undefined method …`,
//!   `Access of undefined property …`,
//!   `Parameter initializer unknown or is not a compile-time
//!   constant.`), probed against the reference binary.
//! - rendering: `diag` (`ConsoleLogger.java:179-186,284-294`).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{ClassDef, StmtKind};

use crate::asdoc::memberdecl::MemberDecl;

pub(crate) use crate::asdoc::sigrefs::{
    BUILTINS, VALUE_BUILTINS, leaf_of, literal_sig_refs_fun, type_refs,
};

/// Compilation stage a surface reference belongs to. Stages run
/// globally in this order (all probed): a header error in any file
/// suppresses every later stage; a named-signature error suppresses
/// literal-signature, field and body errors; a literal-signature
/// error suppresses field and body errors; field errors do **not**
/// suppress body errors (both report, field blocks first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefStage {
    Header,
    /// Definition-conflict errors (duplicate definitions,
    /// const conflicts, interface var declarations, ctor-name
    /// misuse): reported after header errors but not
    /// suppressed by them, and suppressing every later stage
    /// in every unit when any unit reports one (probed).
    Conflict,
    Signature,
    LiteralSig,
    Field,
    Body,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefKind {
    BaseClass,
    Interface,
    Type,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NewCtx {
    FieldInit,
    ParamDefault { start: usize, stage: RefStage },
    Body,
}

impl NewCtx {
    #[must_use]
    pub(crate) fn stage(self) -> RefStage {
        match self {
            NewCtx::FieldInit => RefStage::Field,
            NewCtx::ParamDefault { stage, .. } => stage,
            NewCtx::Body => RefStage::Body,
        }
    }

    /// Field initializers report each failure twice (probed).
    #[must_use]
    pub(crate) fn repeat(self) -> usize {
        match self {
            NewCtx::FieldInit => 2,
            NewCtx::ParamDefault { .. } | NewCtx::Body => 1,
        }
    }
}

/// Receiver side of a member-access check (`a.b.c`, `this.b`,
/// `Type.b`), resolved in `select` against member tables built
/// from the parsed universe.
#[derive(Clone, Debug)]
pub enum MemberRoot {
    /// `this.…` in the named owner class (dotted).
    This(String),
    /// Receiver declared with a type token (candidates).
    Typed(Vec<String>),
    /// Receiver spelled as a type name (root identifier plus its
    /// candidates, including dotted prefixes of the full chain).
    TypeName(String, Vec<String>),
    /// Result of a plain function call (`fn().member`), resolved
    /// through the declared return types of package-level
    /// functions (candidates).
    FunctionCall(Vec<String>),
}

/// Member-existence check payload (see `select` resolution).
#[derive(Clone, Debug)]
pub struct MemberCheck {
    pub root: MemberRoot,
    /// `(member name, byte offset, called)` per selector; an
    /// empty name marks a computed (`[e]`) step. `called` is set
    /// when the selector's value is immediately called.
    pub chain: Vec<(String, usize, bool)>,
    /// Field-initializer `this` reports static type `Class`
    /// (probed), not the owner class.
    pub display_class: bool,
}

/// One checkable surface reference: candidate dotted names it may
/// resolve to, and the `(byte offset, message body)` diagnostics
/// to emit (in order) when it resolves nowhere.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent resolution flags (unconditional/allow_file/param_default/is_call)"
)]
pub struct SurfaceRef {
    pub stage: RefStage,
    pub candidates: Vec<String>,
    pub diagnostics: Vec<(usize, String)>,
    /// Emit diagnostics even when the reference resolves
    /// (parameter-initializer constant checks).
    pub unconditional: bool,
    /// A candidate file under `-source-path` counts as resolved
    /// (type references and simple names pull units; dotted
    /// expression references do not — probed).
    pub allow_file: bool,
    /// Root identifier name for value references (ancestry lookup).
    pub ident: Option<String>,
    /// Owner type (dotted) whose inherited members may bind
    /// `ident`; suppressed entirely when the owner's ancestry is
    /// open (SWC/unknown base — probed shapes in `select`).
    pub ancestry_for: Option<String>,
    pub member_check: Option<MemberCheck>,
    /// Times each diagnostic repeats (field initializers: 2).
    pub repeat: usize,
    /// Bare reference in a parameter default: binding results
    /// still report the parameter-initializer diagnostic unless
    /// the bound callable declares a `void` return (probed).
    pub param_default: bool,
    /// Bare reference is in call position.
    pub is_call: bool,
}

impl SurfaceRef {
    #[must_use]
    pub(crate) fn new(
        stage: RefStage,
        candidates: Vec<String>,
        diagnostics: Vec<(usize, String)>,
    ) -> Self {
        Self {
            stage,
            candidates,
            diagnostics,
            unconditional: false,
            allow_file: true,
            ident: None,
            ancestry_for: None,
            member_check: None,
            repeat: 1,
            param_default: false,
            is_call: false,
        }
    }
}

/// Static class facts the expression/body walkers need about the
/// enclosing class definition.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClassInfo {
    /// Dotted owner name (`pkg.Name`, or `Name` in default package).
    pub owner: String,
    pub members: HashSet<String>,
    /// Field name → declared type token (member receiver typing).
    pub member_types: HashMap<String, String>,
    /// Method name → declared return type token (call-result
    /// receiver typing for `ownMethod().member`).
    pub method_returns: HashMap<String, String>,
    /// Members callable only as values (fields/accessors with
    /// non-function declared types): calling one reports the
    /// plain undefined-method error (probed).
    pub noncallable: HashSet<String>,
}

/// Whether a declared type token can be called (`Function`,
/// `Class` or `*` typed values).
pub(crate) fn is_callable_type_token(token: &str) -> bool {
    let base = token.split('<').next().unwrap_or(token);
    let leaf = base.rsplit(['.', ':']).next().unwrap_or(base);
    matches!(leaf, "Function" | "Class" | "*")
}

#[must_use]
pub(crate) fn class_info(def: &ClassDef, pkg: &str) -> ClassInfo {
    let owner = if pkg.is_empty() {
        def.name.to_string()
    } else {
        format!("{pkg}.{}", def.name)
    };
    let mut info = ClassInfo {
        owner,
        ..ClassInfo::default()
    };
    for member in &def.members {
        match &member.kind {
            StmtKind::Function(fun) => {
                if let Some(name) = &fun.name {
                    info.members.insert(name.to_string());
                    if let Some(ret) = &fun.sig.return_type {
                        info.method_returns
                            .insert(name.to_string(), ret.qualified());
                    }
                    let ret_callable = fun
                        .sig
                        .return_type
                        .as_ref()
                        .is_none_or(|ret| is_callable_type_token(&ret.qualified()));
                    if fun.is_setter || (fun.is_getter && !ret_callable) {
                        info.noncallable.insert(name.to_string());
                    }
                }
            }
            StmtKind::Var(var) => {
                for binding in &var.bindings {
                    info.members.insert(binding.name.to_string());
                    if let Some(ty) = &binding.ty {
                        info.member_types
                            .insert(binding.name.to_string(), ty.qualified());
                        if !is_callable_type_token(&ty.qualified()) {
                            info.noncallable.insert(binding.name.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    info
}

/// Receiver descriptor for a deferred `NegativeUintLiteral`
/// check (see `lint` module docs): candidate type names with
/// the number of selector segments each candidate already
/// consumes (joined type-path prefixes), or a `super` walk
/// from the enclosing class, plus the selector names after
/// the root (the last segment is the field/method checked).
#[derive(Clone, Debug, Default)]
pub struct NegUintReceiver {
    pub starts: Vec<(String, usize)>,
    pub super_owner: Option<String>,
    pub segments: Vec<String>,
}

/// Callee descriptor for a deferred `NegativeUintLiteral`
/// argument check, resolved against parsed documents at the
/// stage gate (callee parameter types are not available to
/// the per-file walk; builtin/SWC signatures carry no
/// parameter types here and stay unchecked).
#[derive(Clone, Debug)]
pub enum NegUintCallee {
    /// `recv.segments…method(…)` / `this.method(…)`.
    Receiver(NegUintReceiver),
    /// Bare `name(…)`: enclosing-class method first, then
    /// package-level functions by candidate name.
    Bare {
        owner: Option<String>,
        candidates: Vec<String>,
        name: String,
    },
    /// `new Type(…)` by type-name candidates.
    Ctor(Vec<String>),
    /// `super(…)` inside the named owner class.
    Super(String),
}

/// One deferred `NegativeUintLiteral` check: warn at
/// `offset` when the resolved target/parameter type is
/// `uint`.
#[derive(Clone, Debug)]
pub struct NegUintCandidate {
    pub offset: usize,
    pub kind: NegUintKind,
}

#[derive(Clone, Debug)]
pub enum NegUintKind {
    /// Plain assignment of a negative literal to a field
    /// reached through the receiver descriptor.
    Assign(NegUintReceiver),
    /// Assignment of a negative literal to a package-level
    /// variable (script-style code with no enclosing class).
    AssignPkg(Vec<String>, String),
    /// Negative-literal call/new/super argument at the given
    /// parameter index.
    Arg(NegUintCallee, usize),
}

/// Top-level (package-scope) definition kinds bound for one
/// name in a unit, for duplicate-definition checks (see
/// `conflict`).
#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent top-level definition-kind flags"
)]
pub(crate) struct TopKinds {
    pub class: bool,
    pub interface: bool,
    pub function: bool,
    pub var_: bool,
}

impl TopKinds {
    #[must_use]
    pub(crate) fn any(&self) -> bool {
        self.class || self.interface || self.function || self.var_
    }
}

/// Surface facts for one parsed unit.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    /// Externally visible top-level definitions, colon form
    /// (`q:First`), source order, duplicates removed
    /// (`QNameList.add`, `QNameList.java:59-67`).
    pub definitions: Vec<String>,
    pub refs: Vec<SurfaceRef>,
    /// Lint warnings `(byte offset, message)` collected during
    /// the walk (see `lint`); emitted by `select` for units
    /// with no errors of their own.
    pub warnings: Vec<(usize, String)>,
    /// Deferred `NegativeUintLiteral` checks resolved at the
    /// stage gate against the parsed documents.
    pub neg_uint: Vec<NegUintCandidate>,
    /// Package-scope definition kinds by name (transient
    /// during the walk; duplicate-definition checks).
    pub(crate) top_frame: HashMap<String, TopKinds>,
    /// Rest-parameter collision use counts by name, recorded
    /// during the walk (see `conflict`).
    pub(crate) rest_uses: HashMap<String, usize>,
    /// Member declarations for inherited-conflict resolution
    /// (see `inheritconflict`).
    pub(crate) member_decls: Vec<MemberDecl>,
}

impl Surface {
    /// Shift every diagnostic offset (MXML script → file).
    /// Offset 0 is the positionless synthetic singleton (the
    /// reference's omitted-`trace` empty statement, Java
    /// `EmptyStatementNode`): it is not script-relative, so it
    /// stays 0 (rendered `(−1)` for MXML, see `diag`).
    pub(crate) fn shift(&mut self, base: usize) {
        for reference in &mut self.refs {
            for (offset, _) in &mut reference.diagnostics {
                if *offset != 0 {
                    *offset = offset.saturating_add(base);
                }
            }
            if let Some(check) = &mut reference.member_check {
                for (_, offset, _) in &mut check.chain {
                    *offset = offset.saturating_add(base);
                }
            }
        }
        for (offset, _) in &mut self.warnings {
            *offset = offset.saturating_add(base);
        }
        for candidate in &mut self.neg_uint {
            candidate.offset = candidate.offset.saturating_add(base);
        }
        for decl in &mut self.member_decls {
            decl.offset = decl.offset.saturating_add(base);
            decl.attrs_offset = decl.attrs_offset.saturating_add(base);
        }
    }
}
