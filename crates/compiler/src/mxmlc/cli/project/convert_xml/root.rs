//! Top-level `flex-config` element dispatch and file layering for
//! the converter (see `super`).

use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};
use roxmltree::Node;

use super::parse::{parse_compiler, parse_frame};
use super::values::{
    bool_slot, check_no_comma, int_value, list_slot, pair_slot, rebased_list, warn, wrapper_values,
};
use super::{
    Acc, ConvertError, ConvertInput, ConvertedConfig, Ctx, append_attr, apply_list, apply_scalar,
    check_container_text, elems, err, local, scalar_text, xml_line,
};

fn parse_rsl_path(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    let dotted = "runtime-shared-library-path";
    let append = append_attr(ctx, node, dotted)?;
    check_container_text(ctx, node, dotted)?;
    let mut swc: Option<String> = None;
    let mut urls = Vec::new();
    let mut policy_seen = false;
    for child in elems(node) {
        match local(child) {
            "path-element" => {
                if swc.is_some() {
                    return Err(ctx.error(
                        format!("configuration variable '{dotted}' expected 'rsl-url', got 'path-element'"),
                        "path-element",
                    ));
                }
                swc = Some(ctx.rebase(&scalar_text(ctx, child, dotted)?));
            }
            "rsl-url" => {
                let url = scalar_text(ctx, child, dotted)?;
                check_no_comma(ctx, dotted, "rsl-url", &url, "rsl-url")?;
                urls.push(url);
            }
            "policy-file-url" => {
                let _ = scalar_text(ctx, child, dotted)?;
                if !policy_seen {
                    policy_seen = true;
                    acc.warnings.push(
                        DiagnosticBlock::file_error_with(
                            ctx.shown,
                            ReportedSeverity::Warning,
                            "unsupported configuration variable 'runtime-shared-library-path.policy-file-url' policy file URLs are not representable in ashworks.toml runtime-shared-library-path values; the policy URL was omitted",
                        )
                        .with_code(ReportedCode::Config),
                    );
                }
            }
            other => {
                return Err(ctx.error(
                    format!("configuration variable '{dotted}' expected 'path-element', 'rsl-url' or 'policy-file-url', got '{other}'"),
                    other,
                ));
            }
        }
    }
    let Some(swc) = swc else {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires a value for 'path-element'"),
            "runtime-shared-library-path",
        ));
    };
    if urls.is_empty() {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires a value for 'rsl-url'"),
            "runtime-shared-library-path",
        ));
    }
    let mut value = vec![swc];
    value.extend(urls);
    apply_list(
        &mut acc.compiler.runtime_shared_library_path,
        &mut acc.srcs,
        "runtime-shared-library-path",
        vec![value.join(",")],
        append,
        ctx.src,
        false,
    );
    Ok(())
}

fn int_scalar<T>(
    srcs: &mut std::collections::HashMap<&'static str, usize>,
    ctx: &Ctx<'_>,
    node: Node,
    dotted: &'static str,
    slot: &mut Option<T>,
) -> Result<(), ConvertError>
where
    T: TryFrom<i128>,
{
    let append = append_attr(ctx, node, dotted)?;
    let raw = int_value(ctx, node, dotted)?;
    let value = T::try_from(raw).map_err(|_| {
        ctx.error(
            format!("configuration variable '{dotted}' requires an integer"),
            dotted,
        )
    })?;
    apply_scalar(srcs, ctx, slot, dotted, value, append, dotted, dotted)
}

/// `benchmark` + `benchmark-compiler-details` slots (top-level
/// `Configuration` vars, converted like the other root scalars).
fn parse_benchmark(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<bool, ConvertError> {
    match local(node) {
        "benchmark" => {
            bool_slot(
                &mut acc.srcs,
                ctx,
                node,
                "benchmark",
                "benchmark",
                &mut acc.compiler.benchmark,
            )?;
            Ok(true)
        }
        "benchmark-compiler-details" => {
            let value = i64::try_from(int_value(ctx, node, "benchmark-compiler-details")?)
                .map_err(|_| {
                    ctx.error(
                        "configuration variable 'benchmark-compiler-details' requires an integer in i64 range".to_string(),
                        "benchmark-compiler-details",
                    )
                })?;
            apply_scalar(
                &mut acc.srcs,
                ctx,
                &mut acc.compiler.benchmark_compiler_details,
                "benchmark-compiler-details",
                value,
                false,
                "benchmark-compiler-details",
                "benchmark-compiler-details",
            )?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn parse_root_scalar(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<bool, ConvertError> {
    match local(node) {
        "target-player" => {
            let append = append_attr(ctx, node, "target-player")?;
            let value = scalar_text(ctx, node, "target-player")?;
            apply_scalar(
                &mut acc.srcs,
                ctx,
                &mut acc.compiler.target_player,
                "target-player",
                value,
                append,
                "target-player",
                "target-player",
            )?;
        }
        "swf-version" => int_scalar(
            &mut acc.srcs,
            ctx,
            node,
            "swf-version",
            &mut acc.compiler.swf_version,
        )?,
        "default-frame-rate" => int_scalar(
            &mut acc.srcs,
            ctx,
            node,
            "default-frame-rate",
            &mut acc.compiler.default_frame_rate,
        )?,
        "default-background-color" => int_scalar(
            &mut acc.srcs,
            ctx,
            node,
            "default-background-color",
            &mut acc.compiler.default_background_color,
        )?,
        "default-size" => pair_slot(
            &mut acc.srcs,
            ctx,
            node,
            "default-size",
            "default-size",
            "width",
            "height",
            &mut acc.compiler.default_size,
        )?,
        "default-script-limits" => pair_slot(
            &mut acc.srcs,
            ctx,
            node,
            "default-script-limits",
            "default-script-limits",
            "max-recursion-depth",
            "max-execution-time",
            &mut acc.compiler.default_script_limits,
        )?,
        "use-network" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "use-network",
            "use-network",
            &mut acc.compiler.use_network,
        )?,
        "benchmark" | "benchmark-compiler-details" => {
            parse_benchmark(acc, ctx, node)?;
        }
        "warnings" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "warnings",
            "warnings",
            &mut acc.compiler.warnings,
        )?,
        "static-link-runtime-shared-libraries" => bool_slot(
            &mut acc.srcs,
            ctx,
            node,
            "static-link-runtime-shared-libraries",
            "static-link-runtime-shared-libraries",
            &mut acc.compiler.static_link_runtime_shared_libraries,
        )?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_root_child(acc: &mut Acc, ctx: &Ctx<'_>, node: Node) -> Result<(), ConvertError> {
    if parse_root_scalar(acc, ctx, node)? {
        return Ok(());
    }
    match local(node) {
        "runtime-shared-libraries" => list_slot(
            acc,
            ctx,
            node,
            "runtime-shared-libraries",
            "runtime-shared-libraries",
            "url",
            false,
        )?,
        "runtime-shared-library-path" => parse_rsl_path(acc, ctx, node)?,
        "externs" => list_slot(acc, ctx, node, "externs", "externs", "symbol", false)?,
        "includes" => list_slot(acc, ctx, node, "includes", "includes", "symbol", false)?,
        "compiler" => parse_compiler(acc, ctx, node)?,
        "frames" => {
            check_container_text(ctx, node, "frames")?;
            for frame in elems(node) {
                if local(frame) == "frame" {
                    parse_frame(acc, ctx, frame)?;
                } else {
                    warn(acc, ctx, &format!("frames.{}", local(frame)));
                }
            }
        }
        "output" => {
            let append = append_attr(ctx, node, "output")?;
            let value = ctx.rebase(&scalar_text(ctx, node, "output")?);
            apply_scalar(
                &mut acc.srcs,
                ctx,
                &mut acc.output,
                "output",
                value,
                append,
                "output",
                "output",
            )?;
        }
        "file-specs" => {
            let append = append_attr(ctx, node, "file-specs")?;
            let raw = wrapper_values(ctx, node, "file-specs", "path-element")?;
            let values = rebased_list(ctx, &raw);
            apply_list(
                &mut acc.file_specs,
                &mut acc.srcs,
                "file-specs",
                values,
                append,
                ctx.src,
                false,
            );
        }
        "load-config" => {
            let append = append_attr(ctx, node, "load-config")?;
            let value = ctx.rebase(&scalar_text(ctx, node, "load-config")?);
            apply_list(
                &mut acc.compiler.load_config,
                &mut acc.srcs,
                "load-config",
                vec![value],
                append,
                ctx.src,
                false,
            );
        }
        other => warn(acc, ctx, other),
    }
    Ok(())
}

fn parse_file(
    acc: &mut Acc,
    input: &ConvertInput,
    out_base: &Path,
    src: usize,
) -> Result<(), ConvertError> {
    let text = &input.text;
    if text.trim().is_empty() {
        return Err(err(
            &input.shown,
            "exception 'org.xml.sax.SAXParseException; Premature end of file.' while setting variable ''".to_string(),
            None,
        ));
    }
    let doc =
        roxmltree::Document::parse(text).map_err(|e| err(&input.shown, e.to_string(), None))?;
    let root = doc.root().children().find(Node::is_element).ok_or_else(|| {
        err(&input.shown, "exception 'org.xml.sax.SAXParseException; Premature end of file.' while setting variable ''".to_string(), None)
    })?;
    if local(root) != "flex-config" {
        return Err(err(
            &input.shown,
            format!(
                "unexpected element '{}', expected 'flex-config'",
                local(root)
            ),
            xml_line(text, local(root)),
        ));
    }
    let dir = input
        .abs_path
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let ctx = Ctx {
        shown: &input.shown,
        text,
        dir,
        out_base,
        src,
    };
    check_container_text(&ctx, root, "flex-config")?;
    for child in elems(root) {
        parse_root_child(acc, &ctx, child)?;
    }
    Ok(())
}

/// Convert layered inputs (in order) into compiler options.
/// `out_base` is the absolute directory rebased paths resolve
/// against (the output TOML's directory, or cwd for stdout).
pub(crate) fn convert_files(
    inputs: &[ConvertInput],
    out_base: &Path,
) -> Result<ConvertedConfig, ConvertError> {
    let mut acc = Acc::default();
    for (src, input) in inputs.iter().enumerate() {
        if let Err(mut e) = parse_file(&mut acc, input, out_base, src) {
            e.warnings = std::mem::take(&mut acc.warnings);
            return Err(e);
        }
    }
    // `cfgKeepAs3Metadata` unions across values (order-preserving here).
    let mut seen = Vec::new();
    acc.compiler.keep_as3_metadata.retain(|name| {
        if seen.contains(name) {
            false
        } else {
            seen.push(name.clone());
            true
        }
    });
    Ok(ConvertedConfig {
        compiler: acc.compiler,
        output: acc.output,
        file_specs: acc.file_specs,
        warnings: acc.warnings,
    })
}
