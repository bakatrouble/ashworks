//! Text-scanned AS3 warnings the AST-based passes cannot see (the
//! parser drops `[...]` metadata): `BindableFirstPassEvaluator`
//! redundant/requires-event warnings, `LintEvaluator` deprecation
//! warnings, and the `SignatureExtension` remote-class alias collision.
//! Entries are `(path, line, col, rendered block)` for the caller's
//! source-order merge.

use super::text_scan::{Meta, Scanner, excerpt_line, following_decl, read_metadata};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;
use std::collections::HashMap;
use std::path::Path;

pub(crate) type WarningEntry = (String, u32, u32, DiagnosticBlock);

/// `[Bindable]` evaluator warnings for one file (path is display form).
#[must_use]
pub(crate) fn bindable_warnings(path: &str, text: &str) -> Vec<WarningEntry> {
    let lines: Vec<&str> = text.lines().collect();
    let mut sc = Scanner::new(text);
    let mut out = Vec::new();
    // (body depth, is_bindable, is_managed) per enclosing class.
    let mut class_stack: Vec<(u32, bool, bool)> = Vec::new();
    let mut depth: u32 = 0;
    let mut pending: Option<(bool, bool)> = None; // (bindable, managed)
    while let Some(c) = sc.peek() {
        match c {
            '"' | '\'' => sc.skip_string(),
            '/' if matches!(sc.peek_at(1), Some('/' | '*')) => sc.skip_ws_comments(),
            '[' => {
                let save = (sc.pos, sc.line, sc.col);
                let Some(meta) = read_metadata(&mut sc) else {
                    continue;
                };
                if !matches!(meta.name.as_str(), "Bindable" | "Managed") {
                    continue;
                }
                let Some((kind, name, line, col, getter, setter)) = following_decl(&mut sc) else {
                    sc.pos = save.0;
                    sc.line = save.1;
                    sc.col = save.2;
                    continue;
                };
                let has_event = meta.has_event();
                if kind == "class" {
                    let bindable = meta.name == "Bindable" && !has_event;
                    let managed = meta.name == "Managed";
                    pending = Some((bindable, managed));
                    continue;
                }
                if meta.name != "Bindable" || has_event {
                    continue;
                }
                let (in_bindable, in_managed) = class_stack
                    .last()
                    .map_or((false, false), |&(_, b, m)| (b, m));
                let message = if in_managed {
                    Some(
                        "Properties of a [Managed] class are automatically [Bindable] - metadata will be ignored.",
                    )
                } else if in_bindable {
                    Some(
                        "Class already marked [Bindable]; property-level [Bindable] is redundant and will be ignored.",
                    )
                } else if kind == "function" && !getter && !setter {
                    Some(
                        "[Bindable] requires an event name parameter when applied to a function that is not a getter or setter.",
                    )
                } else {
                    None
                };
                let _ = name;
                if let Some(message) = message {
                    out.push((
                        path.to_string(),
                        line,
                        col,
                        DiagnosticBlock::warn_col_colon(
                            path,
                            line,
                            col,
                            message,
                            excerpt_line(&lines, line),
                        )
                        .with_code(ReportedCode::BindableWarning),
                    ));
                }
            }
            '{' => {
                sc.bump();
                depth += 1;
                if let Some((bindable, managed)) = pending.take() {
                    class_stack.push((depth, bindable, managed));
                }
            }
            '}' => {
                sc.bump();
                depth = depth.saturating_sub(1);
                while class_stack.last().is_some_and(|&(d, _, _)| d > depth) {
                    class_stack.pop();
                }
            }
            _ => {
                sc.bump();
            }
        }
    }
    out
}

fn deprecation_message(meta: &Meta, name: &str) -> String {
    let message = meta.arg_value("message").or_else(|| meta.keyless());
    let replacement = meta.arg_value("replacement");
    let since = meta.arg_value("since");
    match (message, replacement, since) {
        (Some(m), _, _) => m,
        (None, Some(r), Some(s)) => {
            format!("'{name}' has been deprecated since {s}.  Please use '{r}'.")
        }
        (None, Some(r), None) => format!("'{name}' has been deprecated.  Please use '{r}'."),
        (None, None, Some(s)) => format!("'{name}' has been deprecated since {s}."),
        (None, None, None) => format!("'{name}' has been deprecated."),
    }
}

/// `LintEvaluator` deprecation warnings for `[Deprecated]`-marked
/// functions called in this file.
#[must_use]
pub(crate) fn deprecation_warnings(path: &str, text: &str) -> Vec<WarningEntry> {
    let lines: Vec<&str> = text.lines().collect();
    let mut sc = Scanner::new(text);
    let mut deprecated: HashMap<String, String> = HashMap::new();
    while let Some(c) = sc.peek() {
        match c {
            '"' | '\'' => sc.skip_string(),
            '/' if matches!(sc.peek_at(1), Some('/' | '*')) => sc.skip_ws_comments(),
            '[' => {
                let save = (sc.pos, sc.line, sc.col);
                let Some(meta) = read_metadata(&mut sc) else {
                    continue;
                };
                if meta.name != "Deprecated" {
                    continue;
                }
                if let Some((_, name, _, _, _, _)) = following_decl(&mut sc) {
                    let message = deprecation_message(&meta, &name);
                    deprecated.insert(name, message);
                } else {
                    sc.pos = save.0;
                    sc.line = save.1;
                    sc.col = save.2;
                }
            }
            _ => {
                sc.bump();
            }
        }
    }
    if deprecated.is_empty() {
        return Vec::new();
    }
    deprecated_call_sites(path, text, &lines, &deprecated)
}

/// Call sites of deprecated names: bare `name(` (not the
/// `function name(` definition itself).
fn deprecated_call_sites(
    path: &str,
    text: &str,
    lines: &[&str],
    deprecated: &HashMap<String, String>,
) -> Vec<WarningEntry> {
    let mut out = Vec::new();
    let mut sc = Scanner::new(text);
    let mut prev_word = String::new();
    while let Some(c) = sc.peek() {
        match c {
            '"' | '\'' => {
                sc.skip_string();
                prev_word.clear();
            }
            '/' if matches!(sc.peek_at(1), Some('/' | '*')) => {
                sc.skip_ws_comments();
            }
            c if c.is_ascii_alphabetic() || c == '_' || c == '$' => {
                let (line, col) = (sc.line, sc.col);
                let word = sc.read_word();
                let mut p = sc.pos;
                while p < sc.chars.len() && sc.chars[p].is_whitespace() {
                    p += 1;
                }
                if word != "function"
                    && prev_word != "function"
                    && sc.chars.get(p) == Some(&'(')
                    && let Some(message) = deprecated.get(&word)
                {
                    out.push((
                        path.to_string(),
                        line,
                        col,
                        DiagnosticBlock::warn_col(
                            path,
                            line,
                            col,
                            message,
                            excerpt_line(lines, line),
                        )
                        .with_code(ReportedCode::DeprecationWarning),
                    ));
                }
                prev_word = word;
            }
            _ => {
                sc.bump();
            }
        }
    }
    out
}

/// Recursively collect `.as` files under `root` (depth-capped), sorted.
pub(crate) fn collect_as_files(root: &Path, depth: u32, out: &mut Vec<std::path::PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_as_files(&path, depth + 1, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("as"))
        {
            out.push(path);
        }
    }
}

/// `SignatureExtension` remote-class alias collisions across the
/// target tree: the first class registering an alias wins; later
/// duplicates warn once per collision.
#[must_use]
pub(crate) fn remote_class_alias_warnings(
    root: &Path,
    display_root: &str,
    wanted: &[String],
) -> Vec<WarningEntry> {
    let mut files = Vec::new();
    collect_as_files(root, 0, &mut files);
    files.sort();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let display = format!("{display_root}/{rel}");
        for hit in remote_class_hits(&text) {
            let gated = wanted.is_empty()
                || wanted.iter().any(|w| {
                    w == &hit.qname || w.rsplit(['.', ':']).next() == Some(hit.name.as_str())
                });
            if !gated {
                continue;
            }
            match seen.get(&hit.alias) {
                None => {
                    seen.insert(hit.alias, hit.qname);
                }
                Some(first) => {
                    let message = format!(
                        "A mapping for '{first}' to the remote class alias '{}' was found while processing class '{}'. Flex now generates code to check if an alias has already been registered. When deserializing remote data an alias can only map to a single class.",
                        hit.alias, hit.qname
                    );
                    let mut block = DiagnosticBlock::pathless_warning(message)
                        .with_code(ReportedCode::RemoteClassAlias);
                    block.record.file = Some(display.clone());
                    block.record.line = (hit.line > 0).then_some(hit.line);
                    block.record.column = (hit.col > 0).then_some(hit.col);
                    out.push((display.clone(), hit.line, hit.col, block));
                }
            }
        }
    }
    out
}

/// One `[RemoteClass(alias=…)] class` hit in a source text.
struct RemoteHit {
    alias: String,
    qname: String,
    name: String,
    line: u32,
    col: u32,
}

fn remote_class_hits(text: &str) -> Vec<RemoteHit> {
    let mut hits = Vec::new();
    let mut sc = Scanner::new(text);
    let mut package = String::new();
    while let Some(c) = sc.peek() {
        match c {
            '"' | '\'' => sc.skip_string(),
            '/' if matches!(sc.peek_at(1), Some('/' | '*')) => sc.skip_ws_comments(),
            '[' => {
                let save = (sc.pos, sc.line, sc.col);
                let Some(meta) = read_metadata(&mut sc) else {
                    continue;
                };
                if meta.name != "RemoteClass" {
                    continue;
                }
                let Some(alias) = meta.arg_value("alias") else {
                    continue;
                };
                let (line, col) = (sc.line, sc.col);
                if let Some((kind, name, _, _, _, _)) = following_decl(&mut sc)
                    && kind == "class"
                {
                    let qname = if package.is_empty() {
                        name.clone()
                    } else {
                        format!("{package}.{name}")
                    };
                    hits.push(RemoteHit {
                        alias,
                        qname,
                        name,
                        line,
                        col,
                    });
                } else {
                    sc.pos = save.0;
                    sc.line = save.1;
                    sc.col = save.2;
                }
            }
            c if c.is_ascii_alphabetic() || c == '_' || c == '$' => {
                let word = sc.read_word();
                if word == "package" {
                    sc.skip_ws_comments();
                    package.clear();
                    loop {
                        let part = sc.read_word();
                        if part.is_empty() {
                            break;
                        }
                        if !package.is_empty() {
                            package.push('.');
                        }
                        package.push_str(&part);
                        if sc.peek() == Some('.') {
                            sc.bump();
                        } else {
                            break;
                        }
                    }
                }
            }
            _ => {
                sc.bump();
            }
        }
    }
    hits
}
