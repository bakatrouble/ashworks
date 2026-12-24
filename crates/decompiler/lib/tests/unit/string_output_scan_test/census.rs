// SPDX-License-Identifier: LGPL-3.0-or-later
//! The `syn` walk behind `string_output_scan_test`: collects
//! `op-literal` and `as-format` violations (see the parent
//! module docs for the pattern definitions and scope).
use proc_macro2::TokenTree;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use syn::spanned::Spanned;
use syn::visit::Visit;

/// Directory prefixes (relative to `crates/ffdec-lib/src`)
/// scanned for `as-format`.
const FORMAT_PREFIXES: &[&str] = &[
    "graph/action_model/",
    "graph/avm2_model/",
    "graph/",
    "graph/ir/tokens/",
];
/// Directory prefixes scanned for `op-literal`.
const OP_PREFIXES: &[&str] = &[
    "graph/action_model/",
    "graph/avm2_model/",
    "graph/",
    "graph/ir/tokens/",
    "graph/ir/convert/",
];
/// Exact operator / keyword spellings that must not
/// appear as string literals in scoped files.
const OP_TOKENS: &[&str] = &[
    "+",
    "-",
    "*",
    "/",
    "%",
    "<<",
    ">>",
    ">>>",
    "&",
    "|",
    "^",
    "==",
    "===",
    "!=",
    "!==",
    "<",
    "<=",
    ">",
    ">=",
    "&&",
    "||",
    "??",
    "in",
    "instanceof",
    "as",
    "is",
    "add",
    "and",
    "or",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "typeof",
    "typeof ",
    "++",
    "--",
    "~",
    "!",
    "=",
    "+=",
    "-=",
    "*=",
    "/=",
    "%=",
    "&=",
    "|=",
    "^=",
    "<<=",
    ">>=",
    ">>>=",
    "delete ",
    "new ",
    "void",
];
/// Keyword words marking AS syntax in a format literal.
const KEYWORDS: &[&str] = &[
    "typeof",
    "delete",
    "instanceof",
    "void",
    "new",
    "function",
    "return",
    "var",
    "if",
    "for",
    "while",
    "do",
    "else",
    "switch",
    "case",
    "default",
    "break",
    "continue",
    "try",
    "catch",
    "finally",
    "class",
    "extends",
    "implements",
    "in",
    "as",
    "is",
    "this",
    "super",
    "true",
    "false",
    "null",
    "get",
    "set",
    "static",
    "public",
    "private",
    "protected",
    "internal",
    "final",
    "const",
    "dynamic",
    "namespace",
    "include",
    "use",
];
/// Multi-character operators marking AS syntax.
const MULTI_OPS: &[&str] = &[
    "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "??", "->", "=>", "+=", "-=", "*=", "/=", "%=",
    "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];
/// Spaced single-character operators marking AS syntax.
const SPACED_OPS: &[&str] = &[
    " + ", " - ", " * ", " / ", " % ", " & ", " | ", " ^ ", " < ", " > ", " = ", " ? ", " ! ",
    " ~ ",
];
struct Collector {
    file: String,
    violations: Vec<(String, String, usize)>,
}
use super::OUT_OF_SCOPE_PREFIXES;
fn out_of_scope(file: &str) -> bool {
    OUT_OF_SCOPE_PREFIXES.iter().any(|p| file.starts_with(p))
}
fn in_format_scope(file: &str) -> bool {
    if out_of_scope(file) {
        return false;
    }
    // `graph/ir/` (formerly top-level `ir/`) keeps its former
    // scope: only `tokens/` is format-scanned there.
    if let Some(rest) = file.strip_prefix("graph/ir/") {
        return rest.starts_with("tokens/");
    }
    FORMAT_PREFIXES.iter().any(|p| file.starts_with(p))
}

fn in_op_scope(file: &str) -> bool {
    if out_of_scope(file) {
        return false;
    }
    // `graph/ir/` (formerly top-level `ir/`) keeps its former
    // scope: only `tokens/` and `convert/` are op-scanned there.
    if let Some(rest) = file.strip_prefix("graph/ir/") {
        return rest.starts_with("tokens/") || rest.starts_with("convert/");
    }
    OP_PREFIXES.iter().any(|p| file.starts_with(p))
}
fn lit_value(lit: &proc_macro2::Literal) -> Option<String> {
    syn::parse_str::<syn::LitStr>(&lit.to_string())
        .ok()
        .map(|s| s.value())
}
fn collect_literals(tokens: proc_macro2::TokenStream, out: &mut Vec<String>) {
    for tree in tokens {
        match tree {
            TokenTree::Literal(lit) => {
                if let Some(v) = lit_value(&lit) {
                    out.push(v);
                }
            }
            TokenTree::Group(group) => collect_literals(group.stream(), out),
            _ => {}
        }
    }
}
/// Literal text with `{...}` format placeholders removed
/// (`{{`/`}}` escapes keep the literal brace).
fn strip_placeholders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut depth = 0usize;
    while let Some(ch) = chars.next() {
        match ch {
            '{' if depth == 0 && chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if depth == 0 && chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == word)
}

/// Whether literal text (placeholders already stripped
/// for `format!`) contains an AS syntax token.
fn has_as_token(text: &str) -> bool {
    if text.chars().any(|c| "()[]{};".contains(c)) {
        return true;
    }
    if MULTI_OPS.iter().any(|op| text.contains(op)) {
        return true;
    }
    if SPACED_OPS.iter().any(|op| text.contains(op)) {
        return true;
    }
    KEYWORDS.iter().any(|kw| contains_word(text, kw))
}

impl Collector {
    fn push(&mut self, pattern: &str, line: usize) {
        self.violations
            .push((pattern.to_string(), self.file.clone(), line));
    }

    fn check_op_literals(&mut self, values: &[String], line: usize) {
        if !in_op_scope(&self.file) {
            return;
        }
        for value in values {
            if OP_TOKENS.contains(&value.as_str()) {
                self.push("op-literal", line);
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_lit_str(&mut self, node: &'ast syn::LitStr) {
        self.check_op_literals(&[node.value()], node.span().start().line);
        syn::visit::visit_lit_str(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        let mut values = Vec::new();
        collect_literals(node.tokens.clone(), &mut values);
        self.check_op_literals(&values, node.span().start().line);
        syn::visit::visit_macro(self, node);
    }

    fn visit_expr_macro(&mut self, node: &'ast syn::ExprMacro) {
        let name = node
            .mac
            .path
            .segments
            .last()
            .map_or_default(|s| s.ident.to_string());
        if matches!(name.as_str(), "format" | "write" | "writeln") && in_format_scope(&self.file) {
            let mut values = Vec::new();
            collect_literals(node.mac.tokens.clone(), &mut values);
            if let Some(first) = values.first()
                && has_as_token(&strip_placeholders(first))
            {
                self.push("as-format", node.span().start().line);
            }
        }
        syn::visit::visit_expr_macro(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        if matches!(node.method.to_string().as_str(), "push_str" | "write_str")
            && in_format_scope(&self.file)
            && let Some(syn::Expr::Lit(lit)) = node.args.first()
            && let syn::Lit::Str(s) = &lit.lit
            && has_as_token(&s.value())
        {
            self.push("as-format", node.span().start().line);
        }
        syn::visit::visit_expr_method_call(self, node);
    }
}

/// Locates `crates/ffdec-lib/src` by walking ancestors of
/// the test executable / cwd looking for the package dir.
pub fn lib_src() -> PathBuf {
    if let Ok(dir) = std::env::var("FFDEC_LIB_SRC") {
        return PathBuf::from(dir);
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        let mut dir = Some(start.as_path());
        while let Some(d) = dir {
            let candidate = d.join("crates/decompiler/lib/src");
            if candidate.is_dir() {
                return candidate;
            }
            dir = d.parent();
        }
    }
    panic!("could not locate crates/ffdec-lib/src from exe/cwd ancestors");
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("file under src root")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Scan output: `(pattern, file, line)` violations plus
/// per-`pattern|file` counts.
pub type ScanOutput = (Vec<(String, String, usize)>, BTreeMap<String, usize>);

/// All decompiler crate src roots with relpath
/// prefixes (`graph` preserves the historic keys and
/// scope prefixes; other crates' files simply fall
/// outside the scoped prefixes).
pub fn lib_srcs() -> Vec<(String, PathBuf)> {
    if let Ok(dir) = std::env::var("FFDEC_LIB_SRC") {
        return vec![("graph".to_string(), PathBuf::from(dir))];
    }
    let anchor = lib_src();
    let base = anchor
        .parent()
        .and_then(|p| p.parent())
        .expect("decompiler dir")
        .to_path_buf();
    ["graph", "avm2", "avm1", "swf", "xfl", "lib"]
        .into_iter()
        .filter_map(|name| {
            let root = base.join(name).join("src");
            root.is_dir().then(|| (name.to_string(), root))
        })
        .collect()
}

pub fn scan() -> ScanOutput {
    let mut violations = Vec::new();
    for (prefix, root) in lib_srcs() {
        for path in rust_files(&root) {
            let text = std::fs::read_to_string(&path).expect("read source file");
            let ast =
                syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            let mut collector = Collector {
                file: format!("{prefix}/{}", rel(&root, &path)),
                violations: Vec::new(),
            };
            collector.visit_file(&ast);
            violations.append(&mut collector.violations);
        }
    }
    violations.sort();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (pattern, file, _) in &violations {
        *counts.entry(format!("{pattern}|{file}")).or_default() += 1;
    }
    (violations, counts)
}
