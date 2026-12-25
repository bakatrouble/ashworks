//! Value decoding helpers for the converter (booleans, Java ints,
//! wrapper lists, named-arg pairs); see `super`.

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};
use roxmltree::Node;

use super::{
    Acc, ConvertError, Ctx, append_attr, apply_list, apply_scalar, check_container_text, elems,
    local, scalar_text, xml_line,
};

pub(super) fn parse_bool(ctx: &Ctx<'_>, node: Node, dotted: &str) -> Result<bool, ConvertError> {
    let raw = scalar_text(ctx, node, dotted)?;
    match raw.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ctx.error(
            format!("configuration variable '{dotted}' requires 'true' or 'false', got '{raw}'"),
            dotted.rsplit('.').next().unwrap_or(dotted),
        )),
    }
}

/// Java `Integer.decode` (`ConfigurationBuffer.java`, strict walker
/// twin): sign, then `0x`/`#` hex, leading-`0` octal, or decimal.
pub(super) fn decode_int(raw: &str) -> Option<i128> {
    let s = raw.trim();
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (radix, digits) =
        if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, r)
        } else if let Some(r) = rest.strip_prefix('#') {
            (16, r)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (8, &rest[1..])
        } else {
            (10, rest)
        };
    if digits.is_empty() {
        return None;
    }
    i128::from_str_radix(digits, radix)
        .ok()
        .map(|v| if negative { -v } else { v })
}

pub(super) fn int_value(ctx: &Ctx<'_>, node: Node, dotted: &str) -> Result<i128, ConvertError> {
    let raw = scalar_text(ctx, node, dotted)?;
    decode_int(&raw).ok_or_else(|| {
        ctx.error(
            format!("configuration variable '{dotted}' requires an integer, got '{raw}'"),
            dotted.rsplit('.').next().unwrap_or(dotted),
        )
    })
}

pub(super) fn warn(acc: &mut Acc, ctx: &Ctx<'_>, dotted: &str) {
    let line = xml_line(ctx.text, dotted.rsplit('.').next().unwrap_or(dotted));
    let message = format!(
        "unsupported configuration variable '{dotted}' is not representable in ashworks.toml and was omitted"
    );
    let block = match line {
        Some(line) => DiagnosticBlock::file_positioned_line(
            ctx.shown,
            u32::try_from(line).unwrap_or(u32::MAX),
            ReportedSeverity::Warning,
            message,
        ),
        None => DiagnosticBlock::file_error_with(ctx.shown, ReportedSeverity::Warning, message),
    }
    .with_code(ReportedCode::Config);
    acc.warnings.push(block);
}

/// Wrapper list (`<theme><filename>…</filename></theme>` shape):
/// item texts in document order, unknown items are errors.
pub(super) fn wrapper_values(
    ctx: &Ctx<'_>,
    node: Node,
    dotted: &str,
    item: &str,
) -> Result<Vec<String>, ConvertError> {
    check_container_text(ctx, node, dotted)?;
    let mut values = Vec::new();
    for child in elems(node) {
        if local(child) != item {
            return Err(ctx.error(
                format!(
                    "configuration variable '{dotted}' expected '{item}', got '{}'",
                    local(child)
                ),
                local(child),
            ));
        }
        let text = scalar_text(ctx, child, dotted)?;
        values.push(text);
    }
    Ok(values)
}

pub(super) fn rebased_list(ctx: &Ctx<'_>, values: &[String]) -> Vec<String> {
    values.iter().map(|v| ctx.rebase(v)).collect()
}

pub(super) fn bool_slot(
    srcs: &mut std::collections::HashMap<&'static str, usize>,
    ctx: &Ctx<'_>,
    node: Node,
    dotted: &'static str,
    key: &'static str,
    slot: &mut Option<bool>,
) -> Result<(), ConvertError> {
    let append = append_attr(ctx, node, dotted)?;
    let value = parse_bool(ctx, node, dotted)?;
    apply_scalar(srcs, ctx, slot, key, value, append, dotted, local(node))
}

pub(super) fn list_slot(
    acc: &mut Acc,
    ctx: &Ctx<'_>,
    node: Node,
    dotted: &str,
    key: &'static str,
    item: &str,
    rebase: bool,
) -> Result<(), ConvertError> {
    let append = append_attr(ctx, node, dotted)?;
    let mut values = wrapper_values(ctx, node, dotted, item)?;
    if rebase {
        values = rebased_list(ctx, &values);
    }
    let Acc { compiler, srcs, .. } = acc;
    let slot = match key {
        "source-path" => &mut compiler.source_path,
        "library-path" => &mut compiler.library_path,
        "external-library-path" => &mut compiler.external_library_path,
        "locale" => &mut compiler.locale,
        "theme" => &mut compiler.theme,
        "include-libraries" => &mut compiler.include_libraries,
        "runtime-shared-libraries" => &mut compiler.runtime_shared_libraries,
        "externs" => &mut compiler.externs,
        "includes" => &mut compiler.includes,
        "keep-as3-metadata" => &mut compiler.keep_as3_metadata,
        _ => unreachable!("list_slot key whitelist"),
    };
    // `cfgLocale` merges new locales first (CompilerConfiguration.java:1249).
    let prepend = key == "locale";
    apply_list(slot, srcs, key, values, append, ctx.src, prepend);
    Ok(())
}

pub(super) fn named_children<'a>(
    ctx: &Ctx<'_>,
    node: Node<'a, 'a>,
    dotted: &str,
    allowed: &[&str],
) -> Result<Vec<(String, String)>, ConvertError> {
    check_container_text(ctx, node, dotted)?;
    let mut out = Vec::new();
    for child in elems(node) {
        let name = local(child).to_string();
        if !allowed.contains(&name.as_str()) {
            return Err(ctx.error(
                format!(
                    "configuration variable '{dotted}' expected one of {}, got '{name}'",
                    allowed.join("/")
                ),
                &name.clone(),
            ));
        }
        if out.iter().any(|(n, _)| n == &name) {
            return Err(ctx.error(
                format!("configuration variable '{dotted}' repeats argument '{name}'"),
                &name.clone(),
            ));
        }
        out.push((name, scalar_text(ctx, child, dotted)?));
    }
    Ok(out)
}

pub(super) fn required_arg<'a>(
    ctx: &Ctx<'_>,
    items: &'a [(String, String)],
    dotted: &str,
    want: &str,
) -> Result<&'a str, ConvertError> {
    items
        .iter()
        .find(|(n, _)| n == want)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| {
            ctx.error(
                format!("configuration variable '{dotted}' requires a value for '{want}'"),
                want,
            )
        })
}

#[expect(
    clippy::too_many_arguments,
    reason = "one pair-slot helper, two call sites"
)]
pub(super) fn pair_slot(
    srcs: &mut std::collections::HashMap<&'static str, usize>,
    ctx: &Ctx<'_>,
    node: Node,
    dotted: &'static str,
    key: &'static str,
    first: &str,
    second: &str,
    slot: &mut Option<Vec<i64>>,
) -> Result<(), ConvertError> {
    let append = append_attr(ctx, node, dotted)?;
    let items = named_children(ctx, node, dotted, &[first, second])?;
    let mut pair = Vec::new();
    for name in [first, second] {
        let raw = required_arg(ctx, &items, dotted, name)?;
        let value = decode_int(raw).ok_or_else(|| {
            ctx.error(
                format!("configuration variable '{dotted}' requires an integer, got '{raw}'"),
                name,
            )
        })?;
        pair.push(i64::try_from(value).map_err(|_| {
            ctx.error(
                format!("configuration variable '{dotted}' requires an integer, got '{raw}'"),
                name,
            )
        })?);
    }
    apply_scalar(srcs, ctx, slot, key, pair, append, dotted, local(node))
}

pub(super) fn check_no_comma(
    ctx: &Ctx<'_>,
    dotted: &str,
    what: &str,
    value: &str,
    elem: &str,
) -> Result<(), ConvertError> {
    if value.contains(',') {
        Err(ctx.error(
            format!("configuration variable '{dotted}' {what} '{value}' must not contain commas"),
            elem,
        ))
    } else {
        Ok(())
    }
}
