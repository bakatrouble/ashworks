// SPDX-License-Identifier: LGPL-3.0-or-later
//! Lint-attribute census for `crates/ffdec-lib/src`:
//! walks the tree with `syn` and counts every
//! `#[allow]`/`#[expect]` attribute (inner-file forms
//! included), per lint named, plus the parity-worded
//! subset (reason text mentioning Java/FFDec/parity/
//! port/faithful).
//!
//! Ceilings live in `tests/lint_allowlist.txt`:
//! `lint|<name>|<count>` per non-justified lint, plus
//! `total|<count>` (all attributes) and `parity|<count>`
//! (parity-worded attributes). The test requires exact
//! equality with the ceilings, so any change must
//! ratchet the file in the same commit; ceilings only
//! go down. Final parity state: `parity|0`.
//!
//! The cast lints and `float_cmp` are exempt from the
//! zero target: their sites may be intentional (bounded
//! values, exact-equality semantics). They are tracked
//! per file in `tests/lint_justified_keep.txt`
//! (`lint|relpath|count|invariant`); the test requires
//! exact equality there too, so a site moves to that
//! file only with a stated non-parity invariant in
//! its reason, and leaves it only by refactoring the
//! lint away. New cast/float sites fail the test until
//! classified.
//!
//! Regenerate with `LINT_SCAN_BLESS=1` set (rewrites
//! both files at current counts, then panics), then
//! remove the env var.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use syn::visit::Visit;

/// Lints tracked in the justified-keep file instead of
/// a zero ceiling (last path segment).
const JUSTIFIED_LINTS: &[&str] = &[
    "cast_possible_truncation",
    "cast_possible_wrap",
    "cast_sign_loss",
    "cast_precision_loss",
    "float_cmp",
];

struct Collector {
    file: String,
    total: usize,
    parity: usize,
    per_lint: BTreeMap<String, usize>,
    justified: BTreeMap<String, usize>,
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
fn lib_src() -> PathBuf {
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
            let candidate = d.join("crates/ffdec-lib/src");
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

struct Census {
    total: usize,
    parity: usize,
    per_lint: BTreeMap<String, usize>,
    justified: BTreeMap<String, usize>,
}

fn census() -> Census {
    let root = lib_src();
    let mut out = Census {
        total: 0,
        parity: 0,
        per_lint: BTreeMap::new(),
        justified: BTreeMap::new(),
    };
    for path in rust_files(&root) {
        let text = std::fs::read_to_string(&path).expect("read source file");
        let ast =
            syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let mut collector = Collector {
            file: rel(&root, &path),
            total: 0,
            parity: 0,
            per_lint: BTreeMap::new(),
            justified: BTreeMap::new(),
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
    }
    out
}

fn package_dir() -> PathBuf {
    lib_src().parent().expect("package dir").to_path_buf()
}

fn load_ceilings() -> BTreeMap<String, usize> {
    let path = package_dir().join("tests/lint_allowlist.txt");
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split('|');
            let kind = parts.next().expect("kind field");
            let name = parts.next().expect("name field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            map.insert(format!("{kind}|{name}"), count);
        }
    }
    map
}

fn load_justified() -> BTreeMap<String, usize> {
    let path = package_dir().join("tests/lint_justified_keep.txt");
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split('|');
            let lint = parts.next().expect("lint field");
            let file = parts.next().expect("file field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            map.insert(format!("{lint}|{file}"), count);
        }
    }
    map
}

fn diff_report(
    label: &str,
    found: &BTreeMap<String, usize>,
    allowed: &BTreeMap<String, usize>,
) -> String {
    let mut out = format!("{label} drift:\n");
    let keys: BTreeSet<&String> = found.keys().chain(allowed.keys()).collect();
    for key in keys {
        let f = found.get(key).copied().unwrap_or(0);
        let a = allowed.get(key).copied().unwrap_or(0);
        if f != a {
            let _ = writeln!(out, "  {key}: found {f}, ceiling {a}");
        }
    }
    out
}

#[test]
fn lint_attribute_census_matches_ceilings() {
    let found = census();

    if std::env::var_os("LINT_SCAN_BLESS").is_some() {
        let mut lines = vec![
            "# lint|name|count ceilings (generated by lint_scan_test bless); shrink-only\n"
                .to_string(),
        ];
        for (lint, n) in &found.per_lint {
            lines.push(format!("lint|{lint}|{n}\n"));
        }
        lines.push(format!("parity|all|{}\n", found.parity));
        lines.push(format!("total|all|{}\n", found.total));
        std::fs::write(
            package_dir().join("tests/lint_allowlist.txt"),
            lines.concat(),
        )
        .expect("write ceilings");
        let mut just = vec![
            "# lint|relpath|count|invariant (generated by lint_scan_test bless)\n".to_string(),
        ];
        for (key, n) in &found.justified {
            just.push(format!(
                "{key}|{n}|invariant stated in the src attribute reason\n"
            ));
        }
        std::fs::write(
            package_dir().join("tests/lint_justified_keep.txt"),
            just.concat(),
        )
        .expect("write justified file");
        panic!(
            "blessed ceilings: total {}, parity {}; remove LINT_SCAN_BLESS",
            found.total, found.parity
        );
    }

    let ceilings = load_ceilings();
    let mut want_lint: BTreeMap<String, usize> = BTreeMap::new();
    for (key, n) in &ceilings {
        if let Some(lint) = key.strip_prefix("lint|") {
            want_lint.insert(lint.to_string(), *n);
        }
    }
    let mut problems = String::new();
    if found.per_lint != want_lint {
        problems.push_str(&diff_report(
            "per-lint ceilings",
            &found.per_lint,
            &want_lint,
        ));
    }
    let want_parity = ceilings.get("parity|all").copied().unwrap_or(0);
    let want_total = ceilings.get("total|all").copied().unwrap_or(0);
    if found.parity != want_parity {
        let _ = writeln!(
            problems,
            "parity-worded attributes: found {}, ceiling {want_parity}",
            found.parity
        );
    }
    if found.total != want_total {
        let _ = writeln!(
            problems,
            "total attributes: found {}, ceiling {want_total}",
            found.total
        );
    }
    let justified = load_justified();
    if found.justified != justified {
        problems.push_str(&diff_report(
            "justified-keep (cast/float) sites",
            &found.justified,
            &justified,
        ));
    }
    assert!(
        problems.is_empty(),
        "lint census drift (ratchet ceilings down in the same commit):\n{problems}"
    );
}
