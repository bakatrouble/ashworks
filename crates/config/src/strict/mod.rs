//! Strict `flex-config.xml` walker (`FileConfigurator` parity).
//!
//! Reference rules, applied to **every** element of the shipped config schema:
//!
//! * `FileConfigurator.startElement` (`FileConfigurator.java:196-316`):
//!   root element check (`:199-206`, `IncorrectElement`), stray text before a
//!   child (`:220-225`, `UnexpectedCDATA`), element under a single-arg var
//!   (`:239-246`, `UnexpectedElement`), var vs. child-config vs. unknown
//!   (`:249-315`, `UnknownVariable`), with `getVarArgCount` at `:252`.
//! * `FileConfigurator.endElement` (`FileConfigurator.java:318-406`):
//!   empty named-arg list (`:360-366`, `IncorrectArgumentCount`), text under
//!   named/open args (`:378-385`, `UnexpectedCDATA`).
//! * `FileConfigurator.setVar` (`FileConfigurator.java:408-466`):
//!   by-name argument map (`:414-432`), missing/duplicate names
//!   (`:435-448`, `MissingArgument`), positional argument names
//!   (`:450-464`, `UnexpectedArgument`).
//! * `ConfigurationBuffer.setVar` (`ConfigurationBuffer.java:135-159`):
//!   unknown var (`:138-139`) and fixed argument count (`:144-151`).
//! * `ConfigurationInfo` (`ConfigurationInfo.java:84-137`):
//!   arg count/names/types, resolved from `getXxxInfo()` or the setter.
//! * `ConfigurationBuffer.buildArgList` (`ConfigurationBuffer.java:974-1027`):
//!   `Integer.decode` / `Long.decode` / boolean type checks (`TypeMismatch`).
//! * `ConfigurationPathResolver` via `CompilerConfiguration.cfgSourcePath`
//!   (`CompilerConfiguration.java:1982-2024`): path existence for source-path.
//!
//! The schema table (`schema.generated.rs`) is derived from the same Java
//! config classes: every `cfgXxx` setter reachable from
//! `CommandLineConfiguration` (mxmlc) and every `getXxxConfiguration()` child.
//! The serde model (`file.rs`) tolerates unknown elements by design; this
//! walker runs first and rejects like the reference, with `{path}({line}):
//! Error: {body}` + excerpt lines (or the path-only shape for empty files).

use std::path::Path;

#[path = "schema.generated.rs"]
mod schema;

mod support;

pub use support::StrictError;
use support::{Kind, is_child_config, lookup};

use crate::TokenContext;

/// Walker context: the config file's own directory (relative
/// source-path entries resolve beside it, `FileConfigurator.getFilePath`
/// `FileConfigurator.java:168-179`) and the buffer token table
/// (`ConfigurationBuffer.processValues` `${…}` expansion).
struct Ctx<'a> {
    dir: Option<&'a Path>,
    tokens: &'a TokenContext,
}

/// Validate one config file's text. `Ok` means the reference accepts the
/// structure (values still flow through the lenient model).
pub fn validate_text(text: &str) -> Result<(), StrictError> {
    validate_file(text, None, &TokenContext::new("", ""))
}

/// [`validate_text`] with the file's directory (for config-relative
/// `source-path` resolution) and the live token table (custom
/// `+name=value` tokens included) for `${…}` substitution checks.
pub fn validate_file(
    text: &str,
    dir: Option<&Path>,
    tokens: &TokenContext,
) -> Result<(), StrictError> {
    let ctx = Ctx { dir, tokens };
    if text.trim().is_empty() {
        return Err(StrictError {
            line: None,
            body: "exception 'org.xml.sax.SAXParseException; Premature end of file.' while setting variable ''".to_string(),
            excerpt: None,
        });
    }
    let root = parse_tree(text).ok_or_else(|| StrictError {
        line: None,
        body: "exception 'org.xml.sax.SAXParseException; Premature end of file.' while setting variable ''".to_string(),
        excerpt: None,
    })?;
    // `FileConfigurator.startElement:199-206` checks the root element on the
    // first start event, before any children are visited.
    if root.name != "flex-config" {
        return Err(StrictError::at(
            text,
            root.line,
            format!("unexpected element '{}', expected 'flex-config'", root.name),
        ));
    }
    check_children(text, &root, "", &ctx)
}

/// Walk a container's children in document order, mirroring the SAX stack's
/// `text` buffer: character data pending when the next element starts is
/// `UnexpectedCDATA` at *that element's* line
/// (`FileConfigurator.java:220-225`). Unprefixed whitespace is trimmed away by
/// `Handler.characters:467-470`, so only non-blank text is pending.
fn check_children(text: &str, node: &Node, base: &str, ctx: &Ctx) -> Result<(), StrictError> {
    let mut pending_text = false;
    for child in &node.children {
        match child {
            Child::Elem(elem) => {
                if pending_text {
                    return Err(StrictError::at(
                        text,
                        elem.line,
                        "unexpected CDATA".to_string(),
                    ));
                }
                check_element(text, elem, base, ctx)?;
            }
            Child::Text(t) => {
                if !t.trim().is_empty() {
                    pending_text = true;
                }
            }
        }
    }
    Ok(())
}

/// A child config (`FileConfigurator.java:274-298`): recurse with the dotted
/// base. `isChildConfig` does **not** unalias (`ConfigurationBuffer.java:620`),
/// unlike `isValidVar`, so the raw dotted name is kept here.
fn check_container(text: &str, node: &Node, base: &str, ctx: &Ctx) -> Result<(), StrictError> {
    check_children(text, node, base, ctx)
}

fn check_element(text: &str, node: &Node, base: &str, ctx: &Ctx) -> Result<(), StrictError> {
    let fullname = if base.is_empty() {
        node.name.clone()
    } else {
        format!("{base}.{}", node.name)
    };
    if is_child_config(&fullname) {
        return check_container(text, node, &fullname, ctx);
    }
    // `lookup` models `isValidVar`/`getInfo`: it unaliases before the schema
    // lookup (Java `ConfigurationBuffer.java:1064,613,594`). On a miss the
    // handler reports the raw element name (`Handler.startElement:313-315`,
    // `UnknownVariable(fullname, …)`), not the canonical one.
    let Some((canonical, count, names, types)) = lookup(&fullname) else {
        return Err(StrictError::at(
            text,
            node.line,
            format!("unknown configuration variable '{fullname}'"),
        ));
    };
    validate_var(text, node, canonical, count, names, types, ctx)
}

fn validate_var(
    text: &str,
    node: &Node,
    // Canonical (unaliased) var: what Java's `setVar` passes into
    // `ConfigurationValue` and its exception messages
    // (`ConfigurationBuffer.java:136,148,1064`).
    fullname: &str,
    count: i32,
    names: &[&str],
    types: &[&str],
    ctx: &Ctx,
) -> Result<(), StrictError> {
    // `FileConfigurator.startElement:256-272`: the `append` attribute is
    // read (namespace "") and validated when the var is first seen, before
    // its children. `BadAppendValue` has no `${var}` placeholder.
    if let Some((_, a)) = node.attrs.iter().find(|(key, _)| key == "append")
        && !a.eq_ignore_ascii_case("true")
        && !a.eq_ignore_ascii_case("false")
    {
        return Err(StrictError::at(
            text,
            node.line,
            "'append' value must be 'true' or 'false'".to_string(),
        ));
    }
    let mut items: Vec<(&str, String, u32)> = Vec::new();
    let mut text_buf = String::new();
    for child in &node.children {
        match child {
            Child::Elem(elem) => {
                // `Handler.startElement:239-246`: an element under a
                // single-arg var is UnexpectedElement, at that element's line.
                if count == 1 {
                    return Err(StrictError::at(
                        text,
                        elem.line,
                        format!("unexpected element '{}'", elem.name),
                    ));
                }
                // `Handler.startElement:229-236`: a nested element under an
                // item is UnexpectedElement; `name(element, ctx.base)` uses
                // the new element's name.
                if elem.children.iter().any(|c| matches!(c, Child::Elem(_))) {
                    let nested = elem
                        .children
                        .iter()
                        .find_map(|c| match c {
                            Child::Elem(n) => Some(n.name.as_str()),
                            Child::Text(_) => None,
                        })
                        .unwrap_or(&elem.name);
                    return Err(StrictError::at(
                        text,
                        elem.line,
                        format!("unexpected element '{nested}'"),
                    ));
                }
                items.push((&elem.name, item_text(elem), elem.line));
            }
            Child::Text(t) => text_buf.push_str(t),
        }
    }
    let trimmed = text_buf.trim();
    // `FileConfigurator.endElement:360-366`: an empty named-arg list fails
    // before `setVar` is called at all.
    if count > 1 && items.is_empty() {
        return Err(StrictError::at(
            text,
            node.line,
            format!("configuration variable '{fullname}' expected {count} argument(s), got 0"),
        ));
    }
    // `FileConfigurator.endElement:378-385` (also startElement :220-225).
    if count != 1 && !trimmed.is_empty() {
        return Err(StrictError::at(
            text,
            node.line,
            "unexpected CDATA".to_string(),
        ));
    }
    if count == 1 {
        // `ConfigurationBuffer.buildArgList:913-1035` calls
        // `processValues:200-266` first: `${…}` substitution happens
        // before the decoded type check, so `${rate}` with `+rate=30`
        // is a valid integer and `${rate}` with a bad value reports
        // the decoded value, not the token spelling.
        let expanded = check_tokens(text, node.line, fullname, trimmed, ctx)?;
        let kind = Kind::from_schema(types.first().copied().unwrap_or("Str"));
        validate_single(text, node.line, fullname, kind, &expanded)?;
        return Ok(());
    }
    // `FileConfigurator.setVar:408-466` assembles args (by name or by
    // position) BEFORE calling `ConfigurationBuffer.setVar:135-159`, which
    // then checks the fixed argument count at :144-151. Keep that order:
    // a wrong item name is MissingArgument/UnexpectedArgument, not an
    // argument-count error.
    validate_items(text, fullname, count, &items, names)?;
    if count > 1 && items.len() != usize::try_from(count).unwrap_or(usize::MAX) {
        return Err(StrictError::at(
            text,
            node.line,
            format!(
                "configuration variable '{fullname}' expected {count} argument(s), got {}",
                items.len()
            ),
        ));
    }
    // Commit-time `processValues` expands each argument before the
    // setter runs; relative source-path entries are then resolved
    // against the config file's directory (`getFilePath:168-179`).
    let mut expanded_items: Vec<(&str, String, u32)> = Vec::with_capacity(items.len());
    for (name, value, line) in &items {
        expanded_items.push((
            name,
            check_tokens(text, *line, fullname, value, ctx)?,
            *line,
        ));
    }
    if fullname == "compiler.source-path" {
        check_source_paths(text, &expanded_items, ctx)?;
    }
    Ok(())
}

mod values;
use values::{check_source_paths, check_tokens, item_text, validate_items, validate_single};

mod scan;

use scan::{Child, Node, parse_tree};
