//! Per-run text initializer diagnostics (`text_run_errors`):
//! split from `validate_text.rs` for the layout line cap.

use crate::dom::Node;

use super::values::{TextParseDiag, TextParseErrorKind};

/// Text-rvalue diagnostics for the non-whitespace CDATA/text runs
/// of one initializer (`AbstractBuilder.processPropertyText` /
/// `processPropertyNodes`, AbstractBuilder.java:356-390,917-970):
/// each run is its own initializer. A single run against an
/// `Array`-typed lvalue whose element type is not text-serializable
/// logs the `parseArray` pair (`TextParser.java:439-461`):
/// `TypeNotSerializable` for the element type, then
/// `InvalidTextForType` for `Array[element]`. Two or more runs trip
/// the multiple-initializer family per run
/// (`AbstractBuilder.java:1242-1251,569-589`): the
/// `DefaultPropertyNotMultiple` / `TypeNotMultiple` /
/// `MultiRValueNotElementType` wording, followed (for
/// non-serializable lvalues) by the parse diagnostic.
pub(crate) fn text_run_errors_for(
    name: &str,
    ty: &str,
    element_type: Option<&str>,
    is_default: bool,
    runs: &[String],
    line: u32,
) -> Vec<super::model::ValidationError> {
    text_run_errors(name, ty, element_type, is_default, runs, line)
}

pub(crate) fn text_run_errors(
    name: &str,
    ty: &str,
    element_type: Option<&str>,
    is_default: bool,
    runs: &[String],
    line: u32,
) -> Vec<super::model::ValidationError> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<super::model::ValidationError>, message: String| {
        out.push(super::model::ValidationError { line, message });
    };
    let diag = |out: &mut Vec<super::model::ValidationError>,
                kind: TextParseErrorKind,
                type_name: &str,
                suffix: &str,
                text: &str| {
        push(
            out,
            TextParseDiag {
                kind,
                text: text.to_string(),
                type_name: type_name.to_string(),
                array_suffix: suffix.to_string(),
            }
            .message(name),
        );
    };
    if ty == "Array"
        && let Some(elem) = element_type.filter(|e| !matches!(*e, "Object" | "*"))
    {
        if runs.len() == 1 {
            diag(
                &mut out,
                TextParseErrorKind::TypeNotSerializable,
                elem,
                "",
                &runs[0],
            );
            diag(
                &mut out,
                TextParseErrorKind::InvalidTextForType,
                "Array",
                &format!("[{elem}]"),
                &runs[0],
            );
            return out;
        }
        for _ in runs {
            push(
                &mut out,
                format!(
                    "In initializer for '{name}', type Object is not assignable to target Array element type {elem}."
                ),
            );
        }
        return out;
    }
    if runs.len() < 2 {
        return out;
    }
    let serializable = matches!(
        ty,
        "Object" | "*" | "String" | "Boolean" | "int" | "uint" | "Number"
    );
    for run in runs {
        if is_default {
            push(
                &mut out,
                format!(
                    "Multiple initializer values for default property, '{name}', of type '{ty}'."
                ),
            );
        } else {
            push(
                &mut out,
                format!(
                    "In initializer for '{name}', multiple initializer values for target type {ty}."
                ),
            );
        }
        if !serializable {
            diag(
                &mut out,
                TextParseErrorKind::TypeNotSerializable,
                ty,
                "",
                run,
            );
        }
    }
    out
}

/// Non-whitespace text runs of `children`, in document order.
pub(crate) fn text_runs(children: &[Node]) -> Vec<String> {
    children
        .iter()
        .filter_map(|child| match child {
            Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        })
        .collect()
}

/// Java `Property.getLValueType` (`TypeTable.java:1007-1021`): an
/// `IDeferredInstance`/`ITransientDeferredInstance`-typed property
/// (type equality only, `StandardDefs.java:844-849`) takes rvalues as
/// instances of its `[InstanceType]` (default `Object`,
/// `TypeTable.java:1089-1092`), which the generated factory wraps
/// (`ValueInitializer.java:203-213`). Every other property is its
/// own lvalue type.
pub(crate) fn lvalue_type(prop: &super::model::PropertyInfo) -> Option<String> {
    let ty = prop.type_name.as_deref()?;
    if matches!(
        ty,
        "mx.core.IDeferredInstance" | "mx.core.ITransientDeferredInstance"
    ) {
        Some(
            prop.instance_type
                .clone()
                .unwrap_or_else(|| "Object".to_string()),
        )
    } else {
        Some(ty.to_string())
    }
}
