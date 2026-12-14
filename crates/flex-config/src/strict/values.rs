//! Config-value validation helpers split from `strict/mod.rs` (layout cap).

use std::path::Path;

use super::{
    Ctx, StrictError,
    scan::{Child, Node},
    support::{Kind, decode, expand_locale},
};

/// `${…}` substitution check mirroring `ConfigurationBuffer.processValues`
/// (`ConfigurationBuffer.java:200-266`), applied per committed value at
/// `buildArgList:918`: first `${` wins, missing `}` is
/// `Token.MissingDelimiter`, an unresolvable name is
/// `Token.UnknownToken`, and 100 nested rounds without resolving is
/// `Token.RecursionLimit` (messages from
/// `ConfigurationException_en.properties:27-30`).
pub(super) fn check_tokens(
    text: &str,
    line: u32,
    var: &str,
    value: &str,
    ctx: &Ctx,
) -> Result<(), StrictError> {
    let mut cur = value.to_string();
    for _ in 0..100 {
        let Some(open) = cur.find("${") else {
            return Ok(());
        };
        let Some(close_rel) = cur[open + 2..].find('}') else {
            return Err(StrictError::at(
                text,
                line,
                format!(
                    "\"configuration variable '{var}' contains token sequence without closing '}}'"
                ),
            ));
        };
        let close = open + 2 + close_rel;
        let token = &cur[open + 2..close];
        let Some(replacement) = ctx.tokens.token_value(token) else {
            return Err(StrictError::at(
                text,
                line,
                format!("configuration variable '{var}' value contains unknown token '{token}'"),
            ));
        };
        cur.replace_range(open..=close, &replacement);
    }
    Err(StrictError::at(
        text,
        line,
        format!(
            "configuration variable '{var}' value contains too many levels of recursive token indirection"
        ),
    ))
}

pub(super) fn validate_single(
    text: &str,
    line: u32,
    fullname: &str,
    kind: Kind,
    value: &str,
) -> Result<(), StrictError> {
    match kind {
        Kind::Bool => {
            if value != "true" && value != "false" {
                return Err(StrictError::at(
                    text,
                    line,
                    format!(
                        "configuration variable '{fullname}' requires 'true' or 'false', got '{value}'"
                    ),
                ));
            }
        }
        Kind::Int => {
            if decode(value).and_then(|v| i32::try_from(v).ok()).is_none() {
                return Err(StrictError::at(
                    text,
                    line,
                    format!(
                        "configuration variable '{fullname}' requires an integer, got '{value}'"
                    ),
                ));
            }
        }
        Kind::Long => {
            if decode(value).and_then(|v| i64::try_from(v).ok()).is_none() {
                return Err(StrictError::at(
                    text,
                    line,
                    format!("configuration variable '{fullname}' requires a long, got '{value}'"),
                ));
            }
        }
        Kind::Str => {}
    }
    Ok(())
}

/// Item rules for named-fixed and open-list vars: `FileConfigurator.setVar`
/// `:414-464` (MissingArgument / UnexpectedArgument) plus the
/// source-path existence check (`CompilerConfiguration.java:1982-2024`).
pub(super) fn validate_items(
    text: &str,
    fullname: &str,
    count: i32,
    items: &[(&str, String, u32)],
    names: &[&str],
    ctx: &Ctx,
) -> Result<(), StrictError> {
    if names.is_empty() {
        return Ok(());
    }
    // `ConfigurationInfo.getArgName` :108-121: names past the table reuse the
    // last name. For fixed vars (`FileConfigurator.java:414-448`) a duplicate
    // item name disables by-name matching; for open lists (`:450-464`) names
    // are checked positionally.
    let expected = |idx: usize| -> &str { names[idx.min(names.len() - 1)] };
    let mut duplicate = false;
    for i in 0..items.len() {
        for j in 0..i {
            if items[i].0 == items[j].0 {
                duplicate = true;
            }
        }
    }
    // `FileConfigurator.setVar` :414: `byName = (varArgCount > 1)`; open
    // lists (-1) are always checked positionally.
    let by_name = count > 1 && !duplicate;
    // `FileConfigurator.setVar` :435-448: fixed named vars require every
    // expected argument to be present.
    if by_name {
        for idx in 0..items.len() {
            let want = expected(idx);
            if !items.iter().any(|item| item.0 == want) {
                return Err(StrictError::at(
                    text,
                    items[0].2,
                    format!("configuration variable '{fullname}' requires a value for '{want}'"),
                ));
            }
        }
        return Ok(());
    }
    // `FileConfigurator.setVar` :450-464: positional name check.
    for (idx, (got, _, line)) in items.iter().enumerate() {
        let want = expected(idx);
        if *got != want {
            return Err(StrictError::at(
                text,
                *line,
                format!("configuration variable '{fullname}' expected '{want}', got '{got}'"),
            ));
        }
    }
    // Path resolution is a commit-time setter check
    // (`CompilerConfiguration.cfgSourcePath:1983-2024`), after `setVar`.
    // `fullname` is canonical, so the `sp` alias reaches it too.
    if fullname == "compiler.source-path" {
        check_source_paths(text, items, ctx)?;
    }
    Ok(())
}

/// `CompilerConfiguration.cfgSourcePath:1983-2024`: `expandTokens` (the
/// `{locale}` arm at `:263-303`) followed by `checkNewSourcePathElements`
/// (`:2004-2024`). Tokens the CLI path resolver expands before the setter
/// (`${flexlib}`, `{playerglobalHome}`, `{targetPlayerMajorVersion}`, …)
/// cannot be resolved from one file's text; those path elements are skipped.
/// The hermetic locale list is `en_US` (`FlexConfig::defaults()`).
pub(super) fn check_source_paths(
    text: &str,
    items: &[(&str, String, u32)],
    ctx: &Ctx,
) -> Result<(), StrictError> {
    const LOCALES: &[&str] = &["en_US"];
    for (_, value, line) in items {
        for expanded in expand_locale(value, LOCALES) {
            if expanded.contains('$') || expanded.contains('{') || expanded.contains('}') {
                continue;
            }
            // `FileConfigurator.getFilePath:168-179`: a relative entry in
            // a config file always resolves beside that file (the
            // `contextPath`), never against the working directory.
            let joined;
            let path = match ctx.dir {
                Some(dir) if !Path::new(&expanded).is_absolute() => {
                    joined = dir.join(&expanded);
                    &joined
                }
                _ => Path::new(&expanded),
            };
            if !path.exists() {
                // `ConfigurationPathResolver.getVirtualFile` throws, wrapped
                // by `addPathElementToListAsVirtualFile:320-337` as
                // `CannotOpen` ("unable to open '…'", en.properties:50).
                return Err(StrictError::at(
                    text,
                    *line,
                    format!("unable to open '{expanded}'"),
                ));
            }
            if !path.is_dir() {
                // `checkNewSourcePathElements:2004-2024` -> `NotDirectory`
                // ("'…' is not a directory", en.properties:41).
                return Err(StrictError::at(
                    text,
                    *line,
                    format!("'{expanded}' is not a directory"),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn item_text(elem: &Node) -> String {
    let mut out = String::new();
    for child in &elem.children {
        if let Child::Text(t) = child {
            out.push_str(t);
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------
