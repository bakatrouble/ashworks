//! ASC lint warnings emitted under the reference default
//! config, probed against the binary SDK 4.16.1 `ASDoc`:
//! `NoTypeDecl` (untyped variables/parameters/return values,
//! `LintEvaluator.java:1785-1786,2024-2043`),
//! `MissingNamespaceDecl` (members/classes without an access
//! qualifier being scoped internal,
//! `LintEvaluator.java:1826-1828,1871-1873,2426-2442`;
//! messages `WarningConstants.java:692-693,717`),
//! `DuplicateVariableDef` + `DuplicateArgumentNames`
//! (`LintEvaluator.java:1748-1760,1968-1978`),
//! `ConstNotInitialized` (`LintEvaluator.java:1764-1768`),
//! `AssignmentWithinConditional` (if-statements only,
//! `LintEvaluator.java:1454`), and `NegativeUintLiteral`
//! (assignment, argument-list and return sites,
//! `LintEvaluator.java:767-772,1310-1312,1640-1644`). All are
//! enabled by default (`flex-config.xml`
//! warn-no-type-decl / warn-missing-namespace-decl /
//! warn-duplicate-variable-def / warn-duplicate-argument-names
//! / warn-const-not-initialized /
//! warn-assignment-within-conditional /
//! warn-negative-uint-literal). Non-`new` `Array(x)` / `Date(x)`
//! call-conversion warnings (`kWarning_BadArrayCast` /
//! `kWarning_BadDateCast`, `LintEvaluator.java:317-326`) are
//! pushed from the expression walk (`news::cast_call_warning`).
//! Other enabled ASC lint categories (bad null/bool assignments,
//! …) are not emitted here; see `docs/workflow/asdoc.md` §7.
//!
//! Semantics (probed): lint runs per unit only when that
//! unit's own constant evaluation produced no errors, after
//! the error stage (`As3Compiler.java:792-811`); warnings
//! never affect the exit code; `-warnings=false` disables
//! them (`As3Compiler.java:798`). Emission order in `select`
//! follows the unit/stage rules there.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use asc_frontend::ast::{
    Expr, ExprKind, FunctionDef, FunctionSig, Param, TypeRef, UnOp, VarBinding,
};

use crate::asdoc::surface::{ClassInfo, Surface};

/// `kWarning_NegativeUintLiteral_specific` text.
pub(crate) const NEG_UINT_MSG: &str =
    "Negative value used where a uint (non-negative) value is expected.";
/// `kWarning_AssignmentWithinConditional_specific` text.
pub(crate) const ASSIGN_COND_MSG: &str =
    "Assignment within conditional.  Did you mean == instead of =?";
/// `kWarning_ConstNotInitialized_specific` text.
pub(crate) const CONST_NOT_INIT_MSG: &str = "The constant was not initialized.";
/// `kWarning_DuplicateVariableDef` text.
pub(crate) const DUP_VAR_MSG: &str = "Duplicate variable definition.";
/// `kWarning_BadArrayCast_specific` text (`WarningConstants.java:741`).
pub(crate) const BAD_ARRAY_CAST_MSG: &str = "Array(x) behaves the same as new Array(x).  To cast a value to type Array use the \
     expression x as Array instead of Array(x).";
/// `kWarning_BadDateCast_specific` text (`WarningConstants.java:1181`).
pub(crate) const BAD_DATE_CAST_MSG: &str = "Date(x) behaves the same as new Date().toString(). To cast a value to type Date use \
     \"x as Date\" instead of Date(x).";

/// Whether a declared type token's leaf is exactly `uint`
/// (`uint`, not `Vector.<uint>`).
#[must_use]
pub(crate) fn is_uint_token(token: &str) -> bool {
    !token.contains('<') && token.rsplit(['.', ':']).next() == Some("uint")
}

/// Whether a declared type expression is the bare `uint` type.
#[must_use]
pub(crate) fn is_uint_ty(ty: &TypeRef) -> bool {
    ty.head_is("uint")
}

/// Whether a numeric literal's value is strictly negative once
/// a unary minus is applied (zero magnitudes never warn:
/// `-0`, `-0.0`, `0e5` are all zero).
fn number_is_negative(text: &str) -> bool {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return hex.chars().any(|c| c.is_ascii_hexdigit() && c != '0');
    }
    let mantissa = text.split(['e', 'E']).next().unwrap_or(text);
    mantissa.chars().any(|c| matches!(c, '1'..='9'))
}

/// Byte offset of a direct negative numeric literal (`-1`,
/// `-0x10`, `-1.5`): unary minus over a number token with a
/// non-zero magnitude. Parenthesized/binary forms are not
/// literal nodes in the reference (`LintEvaluator` checks
/// `instanceof LiteralNumberNode` only).
#[must_use]
pub(crate) fn negative_literal(expr: &Expr) -> Option<usize> {
    if let ExprKind::Unary {
        op: UnOp::Neg,
        operand,
    } = &expr.kind
        && let ExprKind::Number(text) = &operand.kind
        && number_is_negative(text)
    {
        Some(expr.span.offset)
    } else {
        None
    }
}

/// [`negative_literal`] through single-item parentheses (the
/// reference return-statement check unwraps them, probed:
/// `return (-1);` warns where `var u:uint = (-1);` does not).
#[must_use]
pub(crate) fn negative_literal_unwrapped(expr: &Expr) -> Option<usize> {
    let mut current = expr;
    loop {
        match &current.kind {
            ExprKind::Paren(items) if items.len() == 1 => current = &items[0],
            _ => return negative_literal(current),
        }
    }
}

/// `kWarning_NoTypeDecl` for one untyped `var`/`const` binding.
pub(crate) fn var_warning(surface: &mut Surface, binding: &VarBinding) {
    if binding.ty.is_none() {
        surface.warnings.push((
            binding.span.offset,
            format!("variable '{}' has no type declaration.", binding.name),
        ));
    }
}

/// All binding-position warnings for one `var`/`const`
/// binding, in emission order: `NoTypeDecl`,
/// `ConstNotInitialized` (const without initializer;
/// `LintEvaluator.java:1764-1768`), and the binding-init form
/// of `NegativeUintLiteral` (declared `uint` type with a
/// direct negative-literal initializer, warned at the binding
/// name; `LintEvaluator.java:767-772`).
pub(crate) fn binding_warnings(
    surface: &mut Surface,
    is_const: bool,
    binding: &VarBinding,
    suppress_const: bool,
) {
    var_warning(surface, binding);
    if is_const && binding.init.is_none() && !suppress_const {
        surface
            .warnings
            .push((binding.span.offset, CONST_NOT_INIT_MSG.to_string()));
    }
    if let Some(ty) = &binding.ty
        && is_uint_ty(ty)
        && let Some(init) = &binding.init
        && negative_literal(init).is_some()
    {
        surface
            .warnings
            .push((binding.span.offset, NEG_UINT_MSG.to_string()));
    }
}

/// First-declaration facts for `DuplicateVariableDef`
/// tracking (`LintEvaluator.java:1748-1760`): the concrete
/// declared type token (`None` for untyped/`*`) and constness.
pub(crate) struct DeclaredBinding {
    ty: Option<String>,
    is_const: bool,
    /// A conflicting redeclaration was seen; the reference
    /// reports a definition-conflict error for the unit there
    /// (suppressing all its lint), so later repeats of the
    /// name stay silent here as well (probed mixed triple).
    conflicted: bool,
}

/// Function-scope declared-binding set shared (via `Rc`)
/// across nested blocks of one function body. Parameters and
/// catch parameters never seed it (probed: `var` redeclaring a
/// parameter or catch name does not warn).
pub(crate) type DeclaredMap = Rc<RefCell<HashMap<String, DeclaredBinding>>>;

#[must_use]
pub(crate) fn new_declared_map() -> DeclaredMap {
    Rc::new(RefCell::new(HashMap::new()))
}

/// `kWarning_DuplicateVariableDef` for a repeated
/// function-local binding (probed): warns at the repeated
/// binding name when the first declaration is not const and
/// the concrete types do not conflict (an untyped/`*`
/// declaration is compatible with any type). A const-first or
/// concrete-type-mismatched redeclaration is the reference's
/// definition-conflict *error* (`A conflict exists with
/// definition …`), which suppresses lint there; our error
/// machinery does not emit that yet, so no warning is added.
pub(crate) fn dup_var_warning(
    surface: &mut Surface,
    is_const: bool,
    binding: &VarBinding,
    declared: &DeclaredMap,
) {
    let current_ty = binding.ty.as_ref().and_then(|ty| {
        if ty.is_star() {
            None
        } else {
            Some(ty.qualified())
        }
    });
    let mut declared = declared.borrow_mut();
    if let Some(previous) = declared.get_mut(binding.name.as_str()) {
        let conflict = previous.is_const
            || (previous.ty.is_some() && current_ty.is_some() && previous.ty != current_ty);
        if conflict {
            previous.conflicted = true;
        } else if !previous.conflicted {
            surface
                .warnings
                .push((binding.span.offset, DUP_VAR_MSG.to_string()));
        }
    } else {
        declared.insert(
            binding.name.to_string(),
            DeclaredBinding {
                ty: current_ty,
                is_const,
                conflicted: false,
            },
        );
    }
}

/// `kWarning_AssignmentWithinConditional` for an `if`
/// condition that is exactly an assignment expression
/// (plain or compound; `LintEvaluator.java:1454` checks
/// `if` statements only — while/do/for/switch/ternary
/// conditions do not warn, probed). Warned at the assignment
/// target's span.
pub(crate) fn assign_cond_warning(surface: &mut Surface, cond: &Expr) {
    if let ExprKind::Assign { target, .. } = &cond.kind {
        surface
            .warnings
            .push((target.span.offset, ASSIGN_COND_MSG.to_string()));
    }
}

/// `kWarning_NegativeUintLiteral` at a return site
/// (`LintEvaluator.java:1640-1644`): the enclosing function
/// declares a `uint` return type and the returned expression
/// is a negative numeric literal (parentheses unwrapped).
pub(crate) fn return_neg_uint_warning(surface: &mut Surface, expr: &Expr, return_ty: Option<&str>) {
    if let Some(token) = return_ty
        && is_uint_token(token)
        && let Some(offset) = negative_literal_unwrapped(expr)
    {
        surface.warnings.push((offset, NEG_UINT_MSG.to_string()));
    }
}

/// `kWarning_NoTypeDecl` for one untyped parameter (incl. catch).
pub(crate) fn param_warning(surface: &mut Surface, param: &Param) {
    if param.ty.is_none() && !param.rest {
        surface.warnings.push((
            param.span.offset,
            format!("parameter '{}' has no type declaration.", param.name),
        ));
    }
}

/// Parameter + return-value `NoTypeDecl` warnings and
/// `DuplicateArgumentNames` warnings for one signature.
/// Constructors are exempt from the return warning only
/// (`LintEvaluator.java:2024`). Duplicate parameter names
/// warn at each repeated parameter (`LintEvaluator.java:
/// 1968-1978`); rest parameters are excluded (a rest-name
/// collision is the reference's ambiguous-reference error,
/// probed, which suppresses lint in that unit).
pub(crate) fn sig_warnings(
    surface: &mut Surface,
    sig: &FunctionSig,
    name: &str,
    is_constructor: bool,
) {
    let mut seen: HashSet<&str> = HashSet::new();
    for param in &sig.params {
        param_warning(surface, param);
        if !param.rest && !seen.insert(param.name.as_str()) {
            surface.warnings.push((
                param.span.offset,
                format!(
                    "More than one argument named '{}' specified.  \
                     References to that argument will always resolve to the last one.",
                    param.name
                ),
            ));
        }
    }
    if sig.return_type.is_none()
        && !is_constructor
        && let Some(span) = &sig.no_return_span
    {
        surface.warnings.push((
            span.offset,
            format!("return value for function '{name}' has no type declaration."),
        ));
    }
}

/// Whether a function is the constructor of `class` (named
/// after the class leaf), exempt from return/namespace warnings.
pub(crate) fn is_constructor(name: &str, class: Option<&ClassInfo>) -> bool {
    class.is_some_and(|info| info.owner.rsplit('.').next().unwrap_or(&info.owner) == name)
}

/// Whether an attribute list carries an access specifier or a
/// user-namespace qualifier (`LintEvaluator` attrs checks).
#[must_use]
pub(crate) fn has_access(attrs: &asc_frontend::ast::Attrs) -> bool {
    attrs.words().any(|attr| {
        matches!(
            attr.as_str(),
            "public" | "private" | "protected" | "internal"
        ) || !matches!(
            attr.as_str(),
            "static"
                | "final"
                | "override"
                | "dynamic"
                | "native"
                | "const"
                | "function"
                | "get"
                | "set"
        )
    })
}

/// `kWarning_MissingNamespaceDecl` for one MXML `<fx:Script>`
/// function: script functions without an access qualifier are
/// scoped to the generated class's internal namespace
/// (constructors exempt; probed).
pub(crate) fn script_function_namespace_warning(
    surface: &mut Surface,
    fun: &FunctionDef,
    class: &ClassInfo,
    is_constructor: bool,
) {
    if !has_access(&fun.attrs)
        && !is_constructor
        && let Some(name) = &fun.name
    {
        let ns = format!("{}:", class.owner);
        namespace_warning(
            surface,
            "function",
            name,
            fun.name_span.map_or(fun.span.offset, |s| s.offset),
            &ns,
        );
    }
}

/// `kWarning_MissingNamespaceDecl` for one declaration.
pub(crate) fn namespace_warning(
    surface: &mut Surface,
    kind: &str,
    name: &str,
    offset: usize,
    ns: &str,
) {
    surface.warnings.push((
        offset,
        format!(
            "{kind} '{name}' will be scoped to the default namespace: {ns} internal.  \
             It will not be visible outside of this package."
        ),
    ));
}
