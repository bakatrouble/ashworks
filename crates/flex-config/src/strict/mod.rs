//! Strict `flex-config.xml` walker (`FileConfigurator` parity).
//!
//! Java: `FileConfigurator.Handler` (SAX) + `ConfigurationBuffer`
//! (`isValidVar`, `getVarArgCount`, `setVar` → `TypeMismatch`,
//! `IncorrectArgumentCount`, `UnexpectedCDATA`, `UnexpectedElement`,
//! `UnknownVariable`, `IncorrectElement`) and `ConfigurationPathResolver`
//! (`CannotOpen` for `compiler.source-path`). The covered-subset serde
//! model (`file.rs`) tolerates unknown elements by design; this walker runs
//! first and rejects like the reference, with `{path}({line}): Error:
//! {body}` + excerpt lines (or the path-only shape for empty files).
//!
//! Only the shapes the fabricated corpus pins are strict; everything else
//! falls through to the lenient model. Table entries mirror the shipped
//! `flex-config.xml` leaf paths plus the fabricated extras (`compiler.debug`,
//! `compiler.source-path`, `default-*`, `load-config`,
//! `compiler.minimum-supported-version`).

use std::path::Path;

/// One strict rejection: reference `{path}({line}): Error: {body}` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrictError {
    /// Source line (1-based). `None` for whole-file errors (empty input).
    pub line: Option<u32>,
    /// Reference message body (no `Error:` prefix, no source).
    pub body: String,
    /// Offending source line (reference excerpt).
    pub excerpt: Option<String>,
}

impl StrictError {
    fn at(text: &str, line: u32, body: String) -> Self {
        let excerpt = text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .map(str::to_string);
        Self {
            line: Some(line),
            body,
            excerpt,
        }
    }

    /// Render against a display path (`<WORKDIR>/bad.xml`).
    #[must_use]
    pub fn to_reference_line(&self, path: &str) -> String {
        match (self.line, &self.excerpt) {
            (Some(line), Some(excerpt)) => {
                format!("{path}({line}): Error: {}\n\n{excerpt}\n", self.body)
            }
            _ => format!("{path}: Error: {}\n", self.body),
        }
    }
}

/// Value kind for single-arg vars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Bool,
    Int,
    Str,
}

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

/// Pure containers (elements whose children are vars or deeper containers).
fn is_container(dotted: &str) -> bool {
    matches!(
        dotted,
        "compiler"
            | "compiler.fonts"
            | "compiler.fonts.managers"
            | "compiler.namespaces"
            | "compiler.namespaces.namespace"
            | "metadata"
            | "namespaces"
            | "namespaces.namespace"
            | "namespace"
            | "frames"
    )
}

/// `(arg_count, kind)` for a dotted var. `arg_count`: 1 single, N fixed
/// named args, -1 open list. `None` means unknown.
fn spec(dotted: &str) -> Option<(i32, Kind)> {
    let (count, kind) = match dotted {
        "target-player"
        | "swf-version"
        | "default-background-color"
        | "load-config"
        | "compiler.minimum-supported-version"
        | "compiler.mxml.compatibility-version"
        | "compiler.mxml.minimum-supported-version"
        | "compiler.namespaces.namespace.uri"
        | "compiler.namespaces.namespace.manifest"
        | "namespaces.namespace.uri"
        | "namespaces.namespace.manifest"
        | "namespace.uri"
        | "namespace.manifest"
        | "compiler.fonts.managers.manager-class"
        | "metadata.title"
        | "metadata.description"
        | "metadata.publisher"
        | "metadata.creator"
        | "metadata.language" => (1, Kind::Str),
        "remove-unused-rsls"
        | "static-link-runtime-shared-libraries"
        | "use-network"
        | "compiler.accessible"
        | "compiler.strict"
        | "compiler.as3"
        | "compiler.es"
        | "compiler.optimize"
        | "compiler.omit-trace-statements"
        | "compiler.show-actionscript-warnings"
        | "compiler.show-deprecation-warnings"
        | "show-deprecation-warnings"
        | "compiler.show-binding-warnings"
        | "compiler.show-unused-type-selector-warnings"
        | "compiler.verbose-stacktraces"
        | "compiler.allow-source-path-overlap"
        | "compiler.keep-generated-actionscript"
        | "compiler.debug"
        | "compiler.fonts.advanced-anti-aliasing"
        | "compiler.fonts.flash-type" => (1, Kind::Bool),
        "default-frame-rate"
        | "compiler.fonts.max-cached-fonts"
        | "compiler.fonts.max-glyphs-per-face" => (1, Kind::Int),
        "default-size" | "default-script-limits" => (2, Kind::Str),
        "compiler.source-path"
        | "compiler.theme"
        | "compiler.locale"
        | "compiler.library-path"
        | "compiler.external-library-path"
        | "runtime-shared-library-path"
        | "frames.frame" => (-1, Kind::Str),
        _ => {
            if let Some(rest) = dotted.strip_prefix("compiler.warn-") {
                if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                    return Some((1, Kind::Bool));
                }
                return None;
            }
            return None;
        }
    };
    Some((count, kind))
}

fn check_element(text: &str, node: &Node, base: &str) -> Result<(), StrictError> {
    let fullname = if base.is_empty() {
        node.name.clone()
    } else {
        format!("{base}.{}", node.name)
    };
    if is_container(&fullname) {
        for child in &node.children {
            match child {
                Child::Elem(elem) => check_element(text, elem, &fullname)?,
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
        return Ok(());
    }
    let Some((count, kind)) = spec(&fullname) else {
        return Err(StrictError::at(
            text,
            node.line,
            format!("unknown configuration variable '{fullname}'"),
        ));
    };
    validate_var(text, node, &fullname, count, kind)
}

fn validate_var(
    text: &str,
    node: &Node,
    fullname: &str,
    count: i32,
    kind: Kind,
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
    if count != 1 && !trimmed.is_empty() {
        return Err(StrictError::at(
            text,
            node.line,
            "unexpected CDATA".to_string(),
        ));
    }
    if count == 1 {
        validate_single(text, node.line, fullname, kind, trimmed)?;
        return Ok(());
    }
    validate_items(text, fullname, &items)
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
            if value.parse::<i32>().is_err() {
                return Err(StrictError::at(
                    text,
                    line,
                    format!(
                        "configuration variable '{fullname}' requires an integer, got '{value}'"
                    ),
                ));
            }
        }
        Kind::Str => {}
    }
    Ok(())
}

fn validate_items(
    text: &str,
    fullname: &str,
    items: &[(&str, String, u32)],
) -> Result<(), StrictError> {
    if fullname == "compiler.source-path" {
        for (name, value, line) in items {
            let _ = name;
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
