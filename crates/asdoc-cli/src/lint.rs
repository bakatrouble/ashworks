//! ASC lint warnings emitted under the reference default
//! config, probed against the binary SDK 4.16.1 `ASDoc`:
//! only two categories are implemented — `NoTypeDecl`
//! (untyped variables/parameters/return values,
//! `LintEvaluator.java:1785-1786,2024-2043`) and
//! `MissingNamespaceDecl` (members/classes without an access
//! qualifier being scoped internal,
//! `LintEvaluator.java:1826-1828,1871-1873,2426-2442`;
//! messages `WarningConstants.java:692-693,717`). Both are
//! enabled by default (`flex-config.xml` warn-no-type-decl /
//! warn-missing-namespace-decl). Other enabled ASC lint
//! categories (duplicate definitions, bad casts, …) are not
//! emitted here; see `docs/workflow/asdoc.md` §7.
//!
//! Semantics (probed): lint runs per unit only when that
//! unit's own constant evaluation produced no errors, after
//! the error stage (`As3Compiler.java:792-811`); warnings
//! never affect the exit code; `-warnings=false` disables
//! them (`As3Compiler.java:798`). Emission order in `select`
//! follows the unit/stage rules there.

use asc_frontend::ast::{FunctionSig, Param, VarBinding};

use crate::surface::{ClassInfo, Surface};

/// `kWarning_NoTypeDecl` for one untyped `var`/`const` binding.
pub(crate) fn var_warning(surface: &mut Surface, binding: &VarBinding) {
    if binding.ty.is_none() {
        surface.warnings.push((
            binding.span.offset,
            format!("variable '{}' has no type declaration.", binding.name),
        ));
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

/// Parameter + return-value `NoTypeDecl` warnings for one
/// signature. Constructors are exempt from the return warning
/// only (`LintEvaluator.java:2024`).
pub(crate) fn sig_warnings(
    surface: &mut Surface,
    sig: &FunctionSig,
    name: &str,
    is_constructor: bool,
) {
    for param in &sig.params {
        param_warning(surface, param);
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
pub(crate) fn has_access(attrs: &[String]) -> bool {
    attrs.iter().any(|attr| {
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
