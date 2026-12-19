//! Declaration-scope rules (FLEX-21 follow-up 2):
//! `no-any-type`, `missing-type`, `static-constants`,
//! `no-dynamic-class`, and `missing-namespace`.
//!
//! Each mirrors its Royale visitor (`NoAnyTypeRule`,
//! `MissingTypeRule`, `StaticConstantsRule`,
//! `NoDynamicClassRule`, `MissingNamespaceRule`): syntactic
//! node-shape tests only — type annotations are present or
//! absent in the AST (`None` vs an explicit `*`), modifiers
//! are the parser's attribute tokens, and namespace presence
//! is an attribute-token test (see `has_namespace`). No name
//! resolution is needed or performed.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId};
use crate::asformat::lint_checks::push_diag;
use crate::asformat::lint_suppress::Suppressions;
use asc_frontend::ast::{FunctionDef, Param, TypeRef, VarBinding, VarDef};

/// The parser's non-namespace attribute keywords
/// (`program.rs parse_attrs`): every other attribute token —
/// `public`/`private`/`protected`/`internal`, the `*`
/// wildcard qualifier, and user-namespace qualifier
/// identifiers — is a namespace decoration.
const NON_NAMESPACE_ATTRS: [&str; 5] = ["static", "final", "override", "dynamic", "native"];

/// Whether the attribute list carries a namespace decoration
/// (Royale `hasNamespace`: a non-implicit namespace node).
pub(crate) fn has_namespace(attrs: &asc_frontend::ast::Attrs) -> bool {
    attrs
        .words()
        .any(|a| !NON_NAMESPACE_ATTRS.contains(&a.as_str()))
}

fn is_any_type(ty: &TypeRef) -> bool {
    ty.is_star()
}

/// `no-any-type` on a variable: explicit `*` annotation,
/// reported at the type node.
pub(crate) fn check_no_any_var(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    if let Some(ty) = &binding.ty
        && is_any_type(ty)
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoAnyType,
            ty.span,
            binding.span.offset,
            format!("Must not use the * type for variable '{}'", binding.name),
        );
    }
}

/// `no-any-type` on parameters: explicit `*` annotation,
/// reported at the parameter's type node.
pub(crate) fn check_no_any_param(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    param: &Param,
) {
    if let Some(ty) = &param.ty
        && is_any_type(ty)
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoAnyType,
            ty.span,
            param.span.offset,
            format!(
                "Must not use the * type for function parameter '{}'",
                param.name
            ),
        );
    }
}

/// `no-any-type` on a return type (constructors skipped, as
/// in Royale — they cannot declare one anyway).
pub(crate) fn check_no_any_return(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
    is_constructor: bool,
) {
    if is_constructor {
        return;
    }
    if let Some(ty) = &def.sig.return_type
        && is_any_type(ty)
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoAnyType,
            ty.span,
            def.span.offset,
            "Must not use the * type for function return type".to_string(),
        );
    }
}

/// `missing-type` on a variable: no type annotation.
/// Rest-style bindings do not exist for variables.
pub(crate) fn check_missing_type_var(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    if binding.ty.is_none() {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::MissingType,
            binding.span,
            binding.span.offset,
            format!("Missing type for variable '{}'", binding.name),
        );
    }
}

/// `missing-type` on a parameter (`...rest` parameters are
/// exempt, as in Royale; an explicit `*` counts as a type).
pub(crate) fn check_missing_type_param(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    param: &Param,
) {
    if !param.rest && param.ty.is_none() {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::MissingType,
            param.span,
            param.span.offset,
            format!("Missing type for function parameter '{}'", param.name),
        );
    }
}

/// `missing-type` on a return type (constructors skipped).
pub(crate) fn check_missing_type_return(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
    is_constructor: bool,
) {
    if !is_constructor && def.sig.return_type.is_none() {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::MissingType,
            def.span,
            def.span.offset,
            "Missing function return type".to_string(),
        );
    }
}

/// `static-constants`: a `const` directly in a class body
/// without the `static` attribute (caller supplies the
/// in-class context), reported per binding at its name.
pub(crate) fn check_static_constant(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &VarDef,
    binding: &VarBinding,
) {
    if def.is_const && !def.attrs.has_modifier(asc_frontend::ast::Modifiers::STATIC) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::StaticConstants,
            binding.span,
            binding.span.offset,
            "Constant must be static".to_string(),
        );
    }
}

/// `no-dynamic-class`: the `dynamic` attribute on a class.
pub(crate) fn check_dynamic_class(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &asc_frontend::ast::ClassDef,
) {
    if def
        .attrs
        .has_modifier(asc_frontend::ast::Modifiers::DYNAMIC)
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoDynamicClass,
            def.span,
            def.span.offset,
            format!("Class '{}' must not be dynamic", def.name),
        );
    }
}

/// Which declaration scope a `missing-namespace` finding
/// belongs to (Royale's per-kind problem variants).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NsKind {
    Class,
    Interface,
    PackageFunction,
    Method,
    PackageVariable,
    Field,
}

impl NsKind {
    fn message(self, name: &str) -> String {
        match self {
            NsKind::Class => format!("Missing namespace on class '{name}'"),
            NsKind::Interface => format!("Missing namespace on interface '{name}'"),
            NsKind::PackageFunction => format!("Missing namespace on package function '{name}'"),
            NsKind::Method => format!("Missing namespace on method '{name}'"),
            NsKind::PackageVariable => {
                format!("Missing namespace on package variable '{name}'")
            }
            NsKind::Field => format!("Missing namespace on field '{name}'"),
        }
    }
}

/// `missing-namespace` for one declaration, when its
/// attribute list carries no namespace decoration. `name` is
/// the already-qualified display name (package-qualified for
/// package-level declarations, bare otherwise — Royale's
/// `getQualifiedName()` vs `getName()` split).
pub(crate) fn check_missing_namespace(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    kind: NsKind,
    attrs: &asc_frontend::ast::Attrs,
    name: &str,
    span: asc_frontend::lexer::Span,
) {
    if !has_namespace(attrs) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::MissingNamespace,
            span,
            span.offset,
            kind.message(name),
        );
    }
}
