//! Element parsers for the converter (define/namespace/frame/RSL/
//! compiler container); see `super`.

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};
use roxmltree::Node;

use crate::mxmlc::cli::project::types::FrameDef;

use super::values::{bool_slot, check_no_comma, list_slot, named_children, required_arg, warn};
use super::{
    Acc, ConvertError, Ctx, append_attr, apply_list, check_container_text, elems, local,
    scalar_text,
};

pub(super) fn parse_define(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    let dotted = "compiler.define";
    let append = append_attr(ctx, node, dotted)?;
    let items = named_children(ctx, node, dotted, &["name", "value"])?;
    let name = required_arg(ctx, &items, dotted, "name")?;
    let value = required_arg(ctx, &items, dotted, "value")?;
    if name.is_empty() || value.is_empty() {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires non-empty name and value"),
            "define",
        ));
    }
    check_no_comma(ctx, dotted, "name", name, "name")?;
    check_no_comma(ctx, dotted, "value", value, "value")?;
    apply_list(
        &mut acc.compiler.defines,
        &mut acc.srcs,
        "defines",
        vec![format!("{name},{value}")],
        append,
        ctx.src,
        false,
    );
    Ok(())
}

pub(super) fn parse_namespace(
    acc: &mut Acc,
    ctx: &Ctx<'_>,
    node: Node,
) -> Result<(), ConvertError> {
    let dotted = "compiler.namespaces.namespace";
    let append = append_attr(ctx, node, dotted)?;
    check_container_text(ctx, node, dotted)?;
    let mut uri: Option<String> = None;
    let mut manifests: Vec<String> = Vec::new();
    for child in elems(node) {
        match local(child) {
            "uri" => {
                if uri.is_some() {
                    return Err(ctx.error(
                        format!("configuration variable '{dotted}' repeats argument 'uri'"),
                        "uri",
                    ));
                }
                uri = Some(scalar_text(ctx, child, dotted)?);
            }
            "manifest" => manifests.push(scalar_text(ctx, child, dotted)?),
            other => {
                return Err(ctx.error(
                    format!("configuration variable '{dotted}' expected 'uri' or 'manifest', got '{other}'"),
                    other,
                ));
            }
        }
    }
    let Some(uri) = uri else {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires a value for 'uri'"),
            "namespace",
        ));
    };
    if manifests.is_empty() {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires a value for 'manifest'"),
            "namespace",
        ));
    }
    check_no_comma(ctx, dotted, "uri", &uri, "uri")?;
    let mut entries = Vec::new();
    for manifest in &manifests {
        check_no_comma(ctx, dotted, "manifest", manifest, "manifest")?;
        entries.push(format!("{uri},{}", ctx.rebase(manifest)));
    }
    apply_list(
        &mut acc.compiler.namespace,
        &mut acc.srcs,
        "namespace",
        entries,
        append,
        ctx.src,
        false,
    );
    Ok(())
}

pub(super) fn parse_frame(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    let dotted = "frames.frame";
    let append = append_attr(ctx, node, dotted)?;
    check_container_text(ctx, node, dotted)?;
    let mut labels = Vec::new();
    let mut classes = Vec::new();
    for child in elems(node) {
        match local(child) {
            "label" => labels.push(scalar_text(ctx, child, dotted)?),
            "classname" | "className" => classes.push(scalar_text(ctx, child, dotted)?),
            other => {
                return Err(ctx.error(
                    format!("configuration variable '{dotted}' expected 'label' or 'classname', got '{other}'"),
                    other,
                ));
            }
        }
    }
    if labels.len() != 1 {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' expected at least 2 argument(s) (label, classname...), got {}", labels.len() + classes.len()),
            "frame",
        ));
    }
    let label = &labels[0];
    let bad = |s: &str| s.chars().any(|c| c == ',' || c.is_whitespace());
    if label.is_empty() || bad(label) {
        return Err(ctx.error(
            format!("'{dotted}' label '{label}' must be non-empty without commas or whitespace"),
            "label",
        ));
    }
    if classes.is_empty() {
        return Err(ctx.error(format!("configuration variable '{dotted}' expected at least 2 argument(s) (label, classname...), got 1"), "frame"));
    }
    for class in &classes {
        if class.is_empty() || bad(class) {
            return Err(ctx.error(
                format!("'{dotted}' class names must be non-empty without commas or whitespace"),
                "classname",
            ));
        }
    }
    let frame = FrameDef {
        label: label.clone(),
        classes,
    };
    apply_list(
        &mut acc.compiler.frames,
        &mut acc.srcs,
        "frames",
        vec![frame],
        append,
        ctx.src,
        false,
    );
    Ok(())
}

fn compiler_bool(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    match local(node) {
        "accessible" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.accessible",
            "accessible",
            &mut acc.compiler.accessible,
        ),
        "strict" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.strict",
            "strict",
            &mut acc.compiler.strict,
        ),
        "debug" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.debug",
            "debug",
            &mut acc.compiler.debug,
        ),
        "optimize" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.optimize",
            "optimize",
            &mut acc.compiler.optimize,
        ),
        "show-actionscript-warnings" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.show-actionscript-warnings",
            "show-actionscript-warnings",
            &mut acc.compiler.show_actionscript_warnings,
        ),
        "show-binding-warnings" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.show-binding-warnings",
            "show-binding-warnings",
            &mut acc.compiler.show_binding_warnings,
        ),
        "show-deprecation-warnings" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.show-deprecation-warnings",
            "show-deprecation-warnings",
            &mut acc.compiler.show_deprecation_warnings,
        ),
        "keep-generated-actionscript" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "compiler.keep-generated-actionscript",
            "keep-generated-actionscript",
            &mut acc.compiler.keep_generated_actionscript,
        ),
        _ => unreachable!("compiler_bool call-site whitelist"),
    }
}

pub(super) fn parse_compiler(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    if node.attribute("file-path").is_some() {
        acc.warnings.push(
            DiagnosticBlock::file_error_with(
                ctx.shown,
                ReportedSeverity::Warning,
                "unsupported attribute 'file-path' on 'compiler' (child config files are not loaded by the converter) and was omitted",
            )
            .with_code(ReportedCode::Config),
        );
    }
    check_container_text(ctx, node, "compiler")?;
    for child in elems(node) {
        match local(child) {
            "accessible"
            | "strict"
            | "debug"
            | "optimize"
            | "show-actionscript-warnings"
            | "show-binding-warnings"
            | "show-deprecation-warnings"
            | "keep-generated-actionscript" => compiler_bool(acc, ctx, child)?,
            "locale" => list_slot(
                acc,
                ctx,
                child,
                "compiler.locale",
                "locale",
                "locale-element",
                false,
            )?,
            "source-path" => list_slot(
                acc,
                ctx,
                child,
                "compiler.source-path",
                "source-path",
                "path-element",
                true,
            )?,
            "library-path" => list_slot(
                acc,
                ctx,
                child,
                "compiler.library-path",
                "library-path",
                "path-element",
                true,
            )?,
            "external-library-path" => list_slot(
                acc,
                ctx,
                child,
                "compiler.external-library-path",
                "external-library-path",
                "path-element",
                true,
            )?,
            "include-libraries" => list_slot(
                acc,
                ctx,
                child,
                "compiler.include-libraries",
                "include-libraries",
                "library",
                true,
            )?,
            "theme" => list_slot(acc, ctx, child, "compiler.theme", "theme", "filename", true)?,
            "keep-as3-metadata" => list_slot(
                acc,
                ctx,
                child,
                "compiler.keep-as3-metadata",
                "keep-as3-metadata",
                "name",
                false,
            )?,
            "define" => parse_define(acc, ctx, child)?,
            "namespaces" => {
                check_container_text(ctx, child, "compiler.namespaces")?;
                for ns in elems(child) {
                    if local(ns) == "namespace" {
                        parse_namespace(acc, ctx, ns)?;
                    } else {
                        warn(acc, ctx, &format!("compiler.namespaces.{}", local(ns)));
                    }
                }
            }
            "mxml" | "fonts" | "extensions" => {
                warn(acc, ctx, &format!("compiler.{}", local(child)));
            }
            other => warn(acc, ctx, &format!("compiler.{other}")),
        }
    }
    Ok(())
}
