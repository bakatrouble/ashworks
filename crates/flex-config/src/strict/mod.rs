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
use support::{Kind, decode, is_child_config, lookup};

/// Validate one config file's text. `Ok` means the reference accepts the
/// structure (values still flow through the lenient model).
pub fn validate_text(text: &str) -> Result<(), StrictError> {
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
    if root.name != "flex-config" {
        return Err(StrictError::at(
            text,
            root.line,
            format!("unexpected element '{}', expected 'flex-config'", root.name),
        ));
    }
    for child in &root.children {
        match child {
            Child::Elem(elem) => check_element(text, elem, "")?,
            Child::Text(t) => {
                if !t.trim().is_empty() {
                    return Err(StrictError::at(
                        text,
                        root.line,
                        "unexpected CDATA".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// A child config (`FileConfigurator.java:274-298`): recurse with the dotted
/// base; bare text before a child is `UnexpectedCDATA` (`:220-225`).
fn check_container(text: &str, node: &Node, base: &str) -> Result<(), StrictError> {
    for child in &node.children {
        match child {
            Child::Elem(elem) => check_element(text, elem, base)?,
            Child::Text(t) => {
                if !t.trim().is_empty() {
                    return Err(StrictError::at(
                        text,
                        node.line,
                        "unexpected CDATA".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn check_element(text: &str, node: &Node, base: &str) -> Result<(), StrictError> {
    let fullname = if base.is_empty() {
        node.name.clone()
    } else {
        format!("{base}.{}", node.name)
    };
    if is_child_config(&fullname) {
        return check_container(text, node, &fullname);
    }
    let Some((count, names, types)) = lookup(&fullname) else {
        return Err(StrictError::at(
            text,
            node.line,
            format!("unknown configuration variable '{fullname}'"),
        ));
    };
    validate_var(text, node, &fullname, count, names, types)
}

fn validate_var(
    text: &str,
    node: &Node,
    fullname: &str,
    count: i32,
    names: &[&str],
    types: &[&str],
) -> Result<(), StrictError> {
    let mut items: Vec<(&str, String, u32)> = Vec::new();
    let mut text_buf = String::new();
    for child in &node.children {
        match child {
            Child::Elem(elem) => {
                if count == 1 {
                    return Err(StrictError::at(
                        text,
                        elem.line,
                        format!("unexpected element '{}'", elem.name),
                    ));
                }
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
    // Fixed count: `ConfigurationBuffer.setVar` :144-151 and
    // `FileConfigurator.endElement` :360-366.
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
    // `FileConfigurator.endElement` :378-385 (also startElement :220-225).
    if count != 1 && !trimmed.is_empty() {
        return Err(StrictError::at(
            text,
            node.line,
            "unexpected CDATA".to_string(),
        ));
    }
    if count == 1 {
        let kind = Kind::from_schema(types.first().copied().unwrap_or("Str"));
        validate_single(text, node.line, fullname, kind, trimmed)?;
        return Ok(());
    }
    validate_items(text, fullname, count, &items, names)
}

fn validate_single(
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
/// `:414-464` (MissingArgument / UnexpectedArgument) plus the corpus-pinned
/// source-path existence check (`CompilerConfiguration.java:1982-2024`).
fn validate_items(
    text: &str,
    fullname: &str,
    count: i32,
    items: &[(&str, String, u32)],
    names: &[&str],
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
    // (`CompilerConfiguration.cfgSourcePath`, `:1982-2024`), after `setVar`.
    if fullname == "compiler.source-path" {
        for (value, line) in items.iter().map(|(_, v, l)| (v, l)) {
            if value.contains('$') || value.contains('{') || value.contains('}') {
                continue;
            }
            if !Path::new(value).exists() {
                return Err(StrictError::at(
                    text,
                    *line,
                    format!("unable to open '{value}'"),
                ));
            }
        }
    }
    Ok(())
}

fn item_text(elem: &Node) -> String {
    let mut out = String::new();
    for child in &elem.children {
        if let Child::Text(t) = child {
            out.push_str(t);
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------

mod scan;

use scan::{Child, Node, parse_tree};
