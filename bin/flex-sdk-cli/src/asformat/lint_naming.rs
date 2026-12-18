//! Naming-pattern rules (FLEX-21 follow-up): `class-name`,
//! `interface-name`, `package-name`, `function-name`,
//! `field-name`, and `constant-name`.
//!
//! Each mirrors its Royale node visitor (`ClassNameRule`,
//! `InterfaceNameRule`, `PackageNameRule`, `FunctionNameRule`,
//! `FieldNameRule`, `ConstantNameRule`): a default regex
//! pattern per rule, the declaration's name token as the
//! diagnostic position, and Royale's problem description with
//! the pattern (and name, where Royale carries it) rendered
//! in. The patterns are hand-rolled character-class matches
//! (no regex dependency): each is a whole-string, ASCII-only
//! test equivalent to its Royale regexp.
//!
//! Scope notes mirroring Royale:
//! - `function-name` skips constructors (the enclosing class
//!   name is checked by `class-name` instead) and unnamed
//!   functions; interface method signatures are not
//!   `FunctionID` nodes in Royale and are not checked here.
//! - `field-name` applies only to non-`const` variables whose
//!   containing scope is a type (class fields here); locals
//!   and package-level variables are out.
//! - `constant-name` applies to every `const` variable
//!   (fields, locals, package-level alike), as Royale's
//!   `VariableID` visitor does.
//! - `package-name` skips the unnamed (default) package.
//!
//! One appendix/source divergence: the docs page lists the
//! field pattern as `^[_a-z][a-zA-Z0-9]*$`, but
//! `FieldNameRule.DEFAULT_NAME_PATTERN` is
//! `^_?[a-z][a-zA-Z0-9]*$` (an optional single leading
//! underscore followed by a lowercase letter). The source
//! pattern is implemented.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId};
use crate::asformat::lint_checks::{check_wildcard_import, push_diag};
use crate::asformat::lint_suppress::Suppressions;
use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, Package, PackageItem, Param, Program, VarBinding,
};

pub(crate) const CLASS_PATTERN: &str = "^[A-Z][a-zA-Z0-9]*$";
pub(crate) const CONSTANT_PATTERN: &str = "^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$";
pub(crate) const FIELD_PATTERN: &str = "^_?[a-z][a-zA-Z0-9]*$";
pub(crate) const FUNCTION_PATTERN: &str = "^[a-z][a-zA-Z0-9]*$";
pub(crate) const INTERFACE_PATTERN: &str = "^I[A-Z][a-zA-Z0-9]*$";
pub(crate) const PACKAGE_PATTERN: &str = "^[a-z][a-zA-Z0-9]*(\\.[a-z][a-zA-Z0-9]*)*$";
pub(crate) const LOCAL_VAR_PATTERN: &str = "^[a-z][a-zA-Z0-9]*$";

fn is_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// `[A-Z]` then `[a-zA-Z0-9]*` (class names).
fn matches_class(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_uppercase()) && chars.all(is_alnum)
}

/// `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*` (constant names).
fn matches_constant(name: &str) -> bool {
    let mut segments = name.split('_');
    let Some(first) = segments.next() else {
        return false;
    };
    let mut first_chars = first.chars();
    if !matches!(first_chars.next(), Some(c) if c.is_ascii_uppercase())
        || !first_chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return false;
    }
    segments.all(|seg| {
        !seg.is_empty()
            && seg
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    })
}

/// `_?[a-z][a-zA-Z0-9]*` (field names; Royale source pattern).
fn matches_field(name: &str) -> bool {
    let rest = name.strip_prefix('_').unwrap_or(name);
    let mut chars = rest.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase()) && chars.all(is_alnum)
}

/// `[a-z][a-zA-Z0-9]*` (function names).
fn matches_function(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase()) && chars.all(is_alnum)
}

/// `I[A-Z][a-zA-Z0-9]*` (interface names).
fn matches_interface(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('I')
        && matches!(chars.next(), Some(c) if c.is_ascii_uppercase())
        && chars.all(is_alnum)
}

/// `[a-z][a-zA-Z0-9]*(\.[a-z][a-zA-Z0-9]*)*` (package names).
fn matches_package(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(matches_function)
}

/// `class-name`: the class name matches [`CLASS_PATTERN`].
pub(crate) fn check_class_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &ClassDef,
) {
    if !matches_class(&def.name) {
        let span = def.name_span.unwrap_or(def.span);
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::ClassName,
            span,
            span.offset,
            format!("Class name does not match the pattern '{CLASS_PATTERN}'"),
        );
    }
}

/// `interface-name`: the interface name matches
/// [`INTERFACE_PATTERN`].
pub(crate) fn check_interface_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &InterfaceDef,
) {
    if !matches_interface(&def.name) {
        let span = def.name_span.unwrap_or(def.span);
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::InterfaceName,
            span,
            span.offset,
            format!("Interface name does not match the pattern '{INTERFACE_PATTERN}'"),
        );
    }
}

/// `package-name`: every package segment matches
/// [`PACKAGE_PATTERN`]; the unnamed package is skipped.
/// Royale reports at the package node.
pub(crate) fn check_package_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    pkg: &Package,
) {
    if let Some(name) = &pkg.name
        && !name.is_empty()
        && !matches_package(name)
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::PackageName,
            pkg.span,
            pkg.span.offset,
            format!("Package name '{name}' does not match the pattern '{PACKAGE_PATTERN}'"),
        );
    }
}

/// `function-name`: non-constructor function names match
/// [`FUNCTION_PATTERN`]; unnamed functions are skipped
/// (Royale: null/empty name). `enclosing_class` is the
/// lexically enclosing class name, when any (constructor
/// detection mirrors Royale's `isConstructor` skip).
pub(crate) fn check_function_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
    enclosing_class: Option<&str>,
) {
    let Some(name) = &def.name else {
        return;
    };
    if name.is_empty() || enclosing_class == Some(name.as_str()) {
        return;
    }
    if !matches_function(name) {
        let span = def.name_span.unwrap_or(def.span);
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::FunctionName,
            span,
            span.offset,
            format!("Function name '{name}' does not match the pattern '{FUNCTION_PATTERN}'"),
        );
    }
}

/// `field-name`: a non-`const` class field matches
/// [`FIELD_PATTERN`]. Called only for variables directly in
/// a class body (Royale's containing-scope-is-a-type test).
pub(crate) fn check_field_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    if !matches_field(&binding.name) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::FieldName,
            binding.span,
            binding.span.offset,
            format!(
                "Field name '{}' does not match the pattern '{FIELD_PATTERN}'",
                binding.name
            ),
        );
    }
}

/// `constant-name`: a `const` variable (any scope) matches
/// [`CONSTANT_PATTERN`].
pub(crate) fn check_constant_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    if !matches_constant(&binding.name) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::ConstantName,
            binding.span,
            binding.span.offset,
            format!("Constant name does not match the pattern '{CONSTANT_PATTERN}'"),
        );
    }
}

/// `local-var-param-name` (parameter side): every
/// parameter name matches [`LOCAL_VAR_PATTERN`]. Mirrors
/// `LocalVarAndParameterNameRule`'s `ArgumentID` visitor,
/// which has no scope gate: definition, closure, and
/// interface-signature parameters all count (catch
/// parameters are excluded — their Royale node kind is
/// undecided, so we stay conservative there).
pub(crate) fn check_param_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    param: &Param,
) {
    if !matches_function(&param.name) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::LocalVarParamName,
            param.span,
            param.span.offset,
            format!(
                "Parameter name '{}' does not match the pattern '{LOCAL_VAR_PATTERN}'",
                param.name
            ),
        );
    }
}

/// `local-var-param-name` (local side): a non-`const` local
/// variable name matches [`LOCAL_VAR_PATTERN`]. Called only
/// for `Scope::Other` bindings (Royale's
/// containing-scope-parent-is-not-type/package test).
pub(crate) fn check_local_var_name(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    if !matches_function(&binding.name) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::LocalVarParamName,
            binding.span,
            binding.span.offset,
            format!(
                "Variable name '{}' does not match the pattern '{LOCAL_VAR_PATTERN}'",
                binding.name
            ),
        );
    }
}

/// Package-head hooks run before the walker borrows the
/// diagnostic sink: `package-name` per package and
/// `no-wildcard-import` per import item.
pub(crate) fn check_package_head(
    program: &Program,
    toks: &[asc_frontend::lexer::Token],
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
) {
    for package in &program.packages {
        check_package_name(opts, out, suppressions, package);
        for item in &package.items {
            if let PackageItem::Import(import) = item {
                check_wildcard_import(opts, out, suppressions, toks, import);
            }
        }
    }
}
