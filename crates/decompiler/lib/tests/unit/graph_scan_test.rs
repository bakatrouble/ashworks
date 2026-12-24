// SPDX-License-Identifier: LGPL-3.0-or-later
//! Graph dissolution source scan: walks
//! `crates/ffdec-lib/src` with `syn` and fails on every
//! remaining use of the `Graph` god type:
//!
//! - `struct-graph`: `struct Graph`/`struct GraphState`
//!   definitions (the surviving plain-data context type
//!   is `GraphContext`)
//! - `impl-graph`: `impl Graph` / `impl<..> Graph` blocks
//!   (any generics, inherent or trait) and impl blocks on
//!   `GraphContext` (the context carries no behavior;
//!   constructors are free functions too)
//! - `graph-name`: any path segment named `Graph` or
//!   `GraphState` (type references, `Graph::` associated
//!   calls, `use` imports)
//!
//! Violations are compared against
//! `tests/graph_allowlist.txt` (per-pattern per-file
//! counts, `pattern|relpath|count` lines, sorted). The
//! allowlist may only shrink: each dissolution step
//! removes entries and lowers `EXPECTED_MAX`. Final
//! state: empty allowlist and `EXPECTED_MAX = 0`.
//!
//! Regenerate after an intentional pattern change with
//! `GRAPH_SCAN_BLESS=1` set, then lower `EXPECTED_MAX`
//! to the new total printed by the test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

/// Total violations permitted by the current step.
const EXPECTED_MAX: usize = 0;

struct Collector {
    file: String,
    violations: Vec<(String, String, usize)>,
}

fn type_last_segment(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(tp) => tp.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        if node.ident == "Graph" || node.ident == "GraphState" {
            self.violations.push((
                "struct-graph".to_string(),
                self.file.clone(),
                node.span().start().line,
            ));
        }
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if matches!(
            type_last_segment(&node.self_ty).as_deref(),
            Some("Graph" | "GraphState" | "GraphContext")
        ) {
            self.violations.push((
                "impl-graph".to_string(),
                self.file.clone(),
                node.span().start().line,
            ));
        }
        syn::visit::visit_item_impl(self, node);
    }

    fn visit_path_segment(&mut self, node: &'ast syn::PathSegment) {
        if node.ident == "Graph" || node.ident == "GraphState" {
            self.violations.push((
                "graph-name".to_string(),
                self.file.clone(),
                node.ident.span().start().line,
            ));
        }
        syn::visit::visit_path_segment(self, node);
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

type ScanOutput = (Vec<(String, String, usize)>, BTreeMap<String, usize>);

/// All decompiler crate src roots with relpath
/// prefixes (`graph` preserves the historic keys).
fn lib_srcs() -> Vec<(String, PathBuf)> {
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

fn scan() -> ScanOutput {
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

fn allowlist_path() -> PathBuf {
    lib_src()
        .parent()
        .expect("package dir")
        .join("tests/graph_allowlist.txt")
}

fn load_allowlist() -> BTreeMap<String, usize> {
    let path = allowlist_path();
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('|');
            let pattern = parts.next().expect("pattern field");
            let file = parts.next().expect("file field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            map.insert(format!("{pattern}|{file}"), count);
        }
    }
    map
}

#[test]
fn graph_source_scan_matches_allowlist() {
    let (violations, counts) = scan();
    let total: usize = counts.values().sum();

    if std::env::var_os("GRAPH_SCAN_BLESS").is_some() {
        let mut lines =
            vec!["# pattern|relpath|count (generated by graph_scan_test bless)\n".to_string()];
        for (key, n) in &counts {
            lines.push(format!("{key}|{n}\n"));
        }
        std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
        panic!(
            "blessed allowlist with {total} violations; set EXPECTED_MAX = {total} and remove GRAPH_SCAN_BLESS"
        );
    }

    let allow = load_allowlist();
    let allow_total: usize = allow.values().sum();
    assert_eq!(
        total, EXPECTED_MAX,
        "scan total {total} != EXPECTED_MAX {EXPECTED_MAX}; update both when shrinking"
    );
    assert_eq!(
        allow_total, EXPECTED_MAX,
        "allowlist total {allow_total} != EXPECTED_MAX {EXPECTED_MAX}; update both when shrinking"
    );

    if counts != allow {
        let mut lines = vec![format!(
            "graph scan drift: found {total} violations, allowlist {allow_total}\nnew/changed:\n"
        )];
        for (key, n) in &counts {
            match allow.get(key) {
                Some(&a) if a == *n => {}
                Some(&a) => lines.push(format!("  {key}: found {n}, allowlisted {a}\n")),
                None => lines.push(format!("  {key}: found {n}, not allowlisted\n")),
            }
        }
        for (key, a) in &allow {
            if !counts.contains_key(key) {
                lines.push(format!(
                    "  {key}: allowlisted {a}, no longer found (shrink EXPECTED_MAX)\n"
                ));
            }
        }
        lines.push("first violation lines:\n".to_string());
        for (pattern, file, line) in violations.iter().take(40) {
            lines.push(format!("  {pattern} {file}:{line}\n"));
        }
        panic!("{}", lines.concat());
    }
}
