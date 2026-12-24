// SPDX-License-Identifier: LGPL-3.0-or-later
//! Census half of the lint-attribute scan: walks
//! `crates/ffdec-lib/src` with `syn`, counting every
//! `#[allow]`/`#[expect]` per lint named, per
//! justified-keep site, and per reason string (the
//! template guard lives in `super`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::visit::Visit;

/// Lints tracked in the justified-keep file instead of
/// a zero ceiling (last path segment).
pub(super) const JUSTIFIED_LINTS: &[&str] = &[
    "cast_possible_truncation",
    "cast_possible_wrap",
    "cast_sign_loss",
    "cast_precision_loss",
    "float_cmp",
];

/// Max allowed repetitions of one reason string
/// unless the template is allowlisted.
pub(super) const TEMPLATE_MAX: usize = 5;

#[derive(Default)]
struct Collector {
    file: String,
    total: usize,
    parity: usize,
    per_lint: BTreeMap<String, usize>,
    justified: BTreeMap<String, usize>,
    reasons: BTreeMap<String, usize>,
}

fn is_parity_reason(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    ["java", "ffdec", "parity", "faithful", "port"]
        .iter()
        .any(|word| lower.contains(word))
}

fn lint_key(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

fn last_segment(key: &str) -> &str {
    key.rsplit("::").next().unwrap_or(key)
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_attribute(&mut self, node: &'ast syn::Attribute) {
        let Some(kind) = node.path().segments.last().map(|s| s.ident.to_string()) else {
            return;
        };
        if kind != "allow" && kind != "expect" {
            return;
        }
        self.total += 1;
        let mut reason: Option<String> = None;
        let mut lints: Vec<String> = Vec::new();
        if let syn::Meta::List(list) = &node.meta {
            let parsed = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            );
            if let Ok(metas) = parsed {
                for meta in metas {
                    match meta {
                        syn::Meta::Path(path) => lints.push(lint_key(&path)),
                        syn::Meta::NameValue(nv) if nv.path.is_ident("reason") => {
                            if let syn::Expr::Lit(expr_lit) = &nv.value
                                && let syn::Lit::Str(lit) = &expr_lit.lit
                            {
                                reason = Some(lit.value());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if reason.as_deref().is_some_and(is_parity_reason) {
            self.parity += 1;
        }
        *self.reasons.entry(reason.unwrap_or_default()).or_default() += 1;
        for lint in lints {
            if JUSTIFIED_LINTS.contains(&last_segment(&lint)) {
                *self
                    .justified
                    .entry(format!("{lint}|{}", self.file))
                    .or_default() += 1;
            } else {
                *self.per_lint.entry(lint).or_default() += 1;
            }
        }
        syn::visit::visit_attribute(self, node);
    }
}

/// Locates `crates/ffdec-lib/src` by walking ancestors of
/// the test executable / cwd looking for the package dir.
pub(super) fn lib_src() -> PathBuf {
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

#[derive(Default)]
pub(super) struct Census {
    pub(super) total: usize,
    pub(super) parity: usize,
    pub(super) per_lint: BTreeMap<String, usize>,
    pub(super) justified: BTreeMap<String, usize>,
    pub(super) reasons: BTreeMap<String, usize>,
}

/// All decompiler crate src roots with relpath
/// prefixes (`graph` preserves the historic keys).
pub(super) fn lib_srcs() -> Vec<(String, PathBuf)> {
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

pub(super) fn census() -> Census {
    let mut out = Census::default();
    for (prefix, root) in lib_srcs() {
        for path in rust_files(&root) {
            let text = std::fs::read_to_string(&path).expect("read source file");
            let ast =
                syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            let mut collector = Collector {
                file: format!("{prefix}/{}", rel(&root, &path)),
                ..Collector::default()
            };
            collector.visit_file(&ast);
            out.total += collector.total;
            out.parity += collector.parity;
            for (k, v) in collector.per_lint {
                *out.per_lint.entry(k).or_default() += v;
            }
            for (k, v) in collector.justified {
                *out.justified.entry(k).or_default() += v;
            }
            for (k, v) in collector.reasons {
                *out.reasons.entry(k).or_default() += v;
            }
        }
    }
    out
}

/// Reason strings repeated more than `TEMPLATE_MAX`
/// times (the template-smell set the allowlist tracks).
pub(super) fn templates(found: &BTreeMap<String, usize>) -> BTreeMap<String, usize> {
    found
        .iter()
        .filter(|(_, n)| **n > TEMPLATE_MAX)
        .map(|(k, n)| (k.clone(), *n))
        .collect()
}
