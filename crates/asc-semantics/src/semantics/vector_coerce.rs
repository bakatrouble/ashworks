//! Semantics: Vector-family type helpers for the coercion walk
//! (`Context.coerce` Vector arms, `Context.java:765-795`).
//!
//! Structured on [`TypeRef`]: family membership and
//! element extraction read the apply shape directly; printed
//! diagnostic forms render from the structured value. The
//! `&str` entry points parse the printed form once at the boundary
//! (the coercion walk's printed lattice), preserving the historical
//! texts.

use ash_asc_parser::ast::TypeRef;
use ash_asc_parser::lexer::Span;

/// Printed form of a `Vector` (family) type as written
/// (`Vector.<int>`, bare `Vector`, or qualified
/// `__AS3__.vec.Vector.<int>`), or `None` for non-Vector types.
pub(crate) fn vector_form(ty: &str) -> Option<String> {
    let ty = TypeRef::from_printed(ty, Span::default());
    is_vector_ty(&ty).then(|| ty.qualified())
}

fn is_vector_ty(ty: &TypeRef) -> bool {
    ty.last_segment().is_some_and(|s| s.as_str() == "Vector")
}

pub(crate) fn is_vector_type(ty: &str) -> bool {
    is_vector_ty(&TypeRef::from_printed(ty, Span::default()))
}

/// Whether the (`expected`, `actual`) Vector pairing reaches the
/// reference widening carve-out (`Context.java:770-775`: the
/// actual's widened type includes the expected, and a
/// `Vector.<*>` → `Vector.<T>` pairing is allowed). Reference
/// probes show both directions accepted at return sites only
/// (`Vector.<int>` → `Vector.<*>`/bare and `Vector.<*>` →
/// `Vector.<int>`), while initializer/assignment/argument sites
/// reject every element-mismatched pairing.
pub(crate) fn vector_widening(expected: &str, actual: &str) -> bool {
    fn element(ty: &TypeRef) -> Option<TypeRef> {
        ty.args().first().cloned()
    }
    fn untyped(ty: &TypeRef) -> bool {
        // Historical text rule: bare `Vector` exactly, or element `*`.
        (ty.is_name("Vector")) || element(ty).is_some_and(|e| e.is_star())
    }
    let expected = TypeRef::from_printed(expected, Span::default());
    let actual = TypeRef::from_printed(actual, Span::default());
    if !is_vector_ty(&expected) || !is_vector_ty(&actual) {
        return false;
    }
    // One side untyped (`Vector.<*>` or bare `Vector`): widening.
    untyped(&expected) || untyped(&actual)
}

/// Diagnostic printing for Vector types mirrors
/// `TypeValue.getName` (`__AS3__.vec:Vector.<int>`; bare `Vector`
/// prints without the element list).
pub(crate) fn vector_printed(ty: &str) -> String {
    let parsed = TypeRef::from_printed(ty, Span::default());
    match vector_form(ty) {
        Some(form) if form == "Vector" => "__AS3__.vec:Vector".to_string(),
        Some(form) if form.starts_with("Vector.<") => {
            // Historical element extraction trimmed every trailing
            // `>` from the element list text; preserved verbatim
            // (nested applies lose their closing brackets here).
            let elem = parsed
                .args()
                .iter()
                .map(TypeRef::qualified)
                .collect::<Vec<_>>()
                .join(", ");
            let elem = format!("{elem}>").trim_end_matches('>').to_string();
            format!("__AS3__.vec:Vector.<{elem}>")
        }
        Some(form) => form,
        None => printed_type_name(&parsed),
    }
}

/// Vector-target diagnostic for one coercion pair
/// (`ImplicitCoercion`/`ImplicitCoercionToSubtype` messages,
/// `Context.java:778,788`): `Some` when the pair must error,
/// `None` when silent (identical forms, or `Object` targets).
/// Templatized types are distinct TypeValues, so only identity
/// silences (`TypeValue.includes`, `TypeValue.java:196-231`).
pub(crate) fn vector_target_diag(expected: &str, actual: &str) -> Option<(String, bool)> {
    let target_vector = is_vector_type(expected);
    let actual_vector = is_vector_type(actual) && expected != "Object";
    if !target_vector && !actual_vector {
        return None;
    }
    if actual == "Object" {
        return Some((
            format!(
                "Implicit coercion of a value with static type Object to a possibly unrelated type {}",
                vector_printed(expected)
            ),
            true,
        ));
    }
    if is_vector_type(expected) && is_vector_type(actual) && actual == expected {
        return None;
    }
    Some((
        format!(
            "Implicit coercion of a value of type {} to an unrelated type {}",
            vector_printed(actual),
            vector_printed(expected)
        ),
        false,
    ))
}

/// `Vector.<T>.sort` arity: exactly one comparator argument
/// (`ConstantEvaluator.java:2177-2196`).
pub(crate) fn check_vector_sort_arity(
    diagnostics: &mut Vec<crate::semantics::Diagnostic>,
    path: String,
    callee: &ash_asc_parser::ast::Expr,
    args: &[ash_asc_parser::ast::Expr],
) {
    let span = if args.is_empty() {
        callee.span
    } else if args.len() > 1 {
        args[1].span
    } else {
        return;
    };
    let (expected, code) = if args.is_empty() {
        ("1", ash_asc_parser::diag::AscCode::WrongNumberOfArguments)
    } else {
        (
            "no more than 1",
            ash_asc_parser::diag::AscCode::TooManyArguments,
        )
    };
    diagnostics.push(crate::semantics::Diagnostic {
        path,
        message: format!(
            "Incorrect number of arguments.  Expected {expected}.{}",
            super::util::position_trailer(&span)
        ),
        span,
        severity: crate::semantics::Severity::Error,
        code,
    });
}

fn printed_type_name(ty: &TypeRef) -> String {
    if ty.is_apply() || ty.has_qualified() {
        return ty.qualified();
    }
    match ty.head_named() {
        Some(qname) if qname.segment_count() > 1 => {
            let segments: Vec<&str> = qname.segments().map(ash_ids::Symbol::as_str).collect();
            let (pkg, simple) = segments.split_at(segments.len() - 1);
            format!("{}:{}", pkg.join("."), simple[0])
        }
        _ => ty.head(),
    }
}
