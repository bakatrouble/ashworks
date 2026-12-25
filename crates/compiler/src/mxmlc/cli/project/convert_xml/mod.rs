//! `flex-config.xml` -> `ashworks.toml` conversion core: parse layered
//! XML documents (Java `FileConfigurator` shapes) into the `ashworks.toml`
//! compiler options. Layering mirrors `ConfigurationBuffer.storeValue`
//! (`ConfigurationBuffer.java:291-315`, probed against reference
//! `mxmlc -dump-config` 4.16.1): a list occurrence replaces earlier
//! values from a different file unless `append="true"`; repeated
//! occurrences in one file accumulate; duplicate scalars in one file
//! are errors. Unsupported elements become warnings (never silently
//! dropped); malformed supported values are hard errors.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use roxmltree::Node;

use super::absolutize_lexical;
use super::types::CompilerOptions;

mod parse;
mod root;
mod values;

pub(crate) use root::convert_files;

/// One input document: display path (as given), text, absolute path
/// (for config-relative rebasing).
pub struct ConvertInput {
    shown: String,
    text: String,
    abs_path: PathBuf,
}

impl ConvertInput {
    #[must_use]
    pub fn new(shown: String, text: String, abs_path: PathBuf) -> Self {
        Self {
            shown,
            text,
            abs_path,
        }
    }
}

/// Converted compiler options plus conversion by-products.
#[derive(Debug, Default)]
pub struct ConvertedConfig {
    pub compiler: CompilerOptions,
    /// `<output>` value (rebased), when present.
    pub output: Option<String>,
    /// `<file-specs>` values (rebased), when present.
    pub file_specs: Vec<String>,
    /// Typed warning blocks in emission order.
    pub warnings: Vec<DiagnosticBlock>,
}

/// One conversion failure: `{path}({line}): Error: {message}` shape
/// plus any warnings collected before the failure.
#[derive(Debug)]
pub struct ConvertError {
    pub path: String,
    pub message: String,
    pub line: Option<usize>,
    pub warnings: Vec<DiagnosticBlock>,
}

fn err(path: &str, message: String, line: Option<usize>) -> ConvertError {
    ConvertError {
        path: path.to_string(),
        message,
        line,
        warnings: Vec::new(),
    }
}

/// 1-based line of the first `<name` tag open in `text` (diagnostic
/// aid only; repeated elements report the first occurrence).
fn xml_line(text: &str, local: &str) -> Option<usize> {
    let needle = format!("<{local}");
    let mut search = text;
    let mut base = 0usize;
    while let Some(at) = search.find(&needle) {
        let after = search[at + needle.len()..].chars().next();
        if matches!(after, Some('>' | ' ' | '\t' | '\r' | '\n' | '/')) {
            return Some(text[..base + at].matches('\n').count() + 1);
        }
        base += at + needle.len();
        search = &text[base.min(text.len())..];
    }
    None
}

/// Rebase a relative, token-free path value from `from_dir` (the
/// config file's directory) onto `to_dir` (the output TOML's
/// directory, or cwd for stdout): same-directory results stay
/// verbatim, cross-directory results become relative to `to_dir`
/// (absolute when no relative form exists). Absolute and
/// `{...}`-token values pass through verbatim.
pub(crate) fn rebase_value(value: &str, from_dir: &Path, to_dir: &Path) -> String {
    if value.is_empty() || value.contains('{') || Path::new(value).is_absolute() {
        return value.to_string();
    }
    let target = absolutize_lexical(from_dir, Path::new(value));
    relative_to(to_dir, &target)
}

fn relative_to(base: &Path, target: &Path) -> String {
    let base_abs = absolutize_lexical(Path::new("/"), base);
    let base_parts: Vec<_> = base_abs.components().collect();
    let target_parts: Vec<_> = target.components().collect();
    let mut common = 0;
    while common < base_parts.len()
        && common < target_parts.len()
        && base_parts[common] == target_parts[common]
    {
        common += 1;
    }
    let mut out = PathBuf::new();
    for _ in common..base_parts.len() {
        out.push("..");
    }
    for part in &target_parts[common..] {
        out.push(part.as_os_str());
    }
    if out.as_os_str().is_empty() {
        return ".".to_string();
    }
    out.to_string_lossy().into_owned()
}

#[derive(Default)]
struct Acc {
    compiler: CompilerOptions,
    srcs: HashMap<&'static str, usize>,
    output: Option<String>,
    file_specs: Vec<String>,
    warnings: Vec<DiagnosticBlock>,
}

struct Ctx<'a> {
    shown: &'a str,
    text: &'a str,
    dir: PathBuf,
    out_base: &'a Path,
    src: usize,
}

impl Ctx<'_> {
    fn error(&self, message: String, local: &str) -> ConvertError {
        err(self.shown, message, xml_line(self.text, local))
    }
    fn rebase(&self, value: &str) -> String {
        rebase_value(value, &self.dir, self.out_base)
    }
}

fn local<'a>(node: Node<'a, '_>) -> &'a str {
    node.tag_name().name()
}

fn elems<'a, 'b>(node: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    node.children().filter(Node::is_element)
}

fn direct_text(node: Node) -> String {
    let mut out = String::new();
    for child in node.children() {
        if child.is_text()
            && let Some(text) = child.text()
        {
            out.push_str(text);
        }
    }
    out.trim().to_string()
}

fn append_attr(acc_ctx: &Ctx<'_>, node: Node, dotted: &str) -> Result<bool, ConvertError> {
    match node.attribute("append") {
        None => Ok(false),
        Some(v) if v.eq_ignore_ascii_case("true") => Ok(true),
        Some(v) if v.eq_ignore_ascii_case("false") => Ok(false),
        Some(v) => Err(acc_ctx.error(
            format!("'append' value on '{dotted}' must be 'true' or 'false', got '{v}'"),
            local(node),
        )),
    }
}

fn check_container_text(ctx: &Ctx<'_>, node: Node, dotted: &str) -> Result<(), ConvertError> {
    if direct_text(node).is_empty() {
        Ok(())
    } else {
        Err(ctx.error(format!("unexpected CDATA in '{dotted}'"), local(node)))
    }
}

fn apply_list<T: Clone>(
    slot: &mut Vec<T>,
    srcs: &mut HashMap<&'static str, usize>,
    key: &'static str,
    values: Vec<T>,
    append: bool,
    src: usize,
    prepend: bool,
) {
    match srcs.get(key).copied() {
        None => {
            *slot = values;
            srcs.insert(key, src);
        }
        Some(first) if !append && first != src => {
            *slot = values;
            srcs.insert(key, src);
        }
        Some(_) if prepend => {
            let mut merged = values;
            merged.extend(slot.iter().cloned());
            *slot = merged;
        }
        Some(_) => slot.extend(values),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one scalar-apply helper, few call sites"
)]
fn apply_scalar<T>(
    srcs: &mut HashMap<&'static str, usize>,
    ctx: &Ctx<'_>,
    slot: &mut Option<T>,
    key: &'static str,
    value: T,
    append: bool,
    dotted: &str,
    elem: &str,
) -> Result<(), ConvertError> {
    if slot.is_some() {
        let first = srcs.get(key).copied().unwrap_or(ctx.src);
        if append || first == ctx.src {
            return Err(ctx.error(
                format!("configuration variable '{dotted}' must only be set once"),
                elem,
            ));
        }
    }
    *slot = Some(value);
    srcs.insert(key, ctx.src);
    Ok(())
}

fn scalar_text(ctx: &Ctx<'_>, node: Node, dotted: &str) -> Result<String, ConvertError> {
    if let Some(child) = elems(node).next() {
        return Err(ctx.error(
            format!("unexpected element '{}' in '{dotted}'", local(child)),
            local(child),
        ));
    }
    let text = direct_text(node);
    if text.is_empty() {
        return Err(ctx.error(
            format!("configuration variable '{dotted}' requires a value, got ''"),
            local(node),
        ));
    }
    Ok(text)
}
