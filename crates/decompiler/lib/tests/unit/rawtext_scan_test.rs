// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text-leaf source scan: walks `crates/ffdec-lib/src`
//! with `syn` and fails on every remaining raw-text
//! leaf or string-text helper in the decompiled-AST
//! construction paths:
//!
//! - `rawtext-ctor`: a `RawText` node kind construction
//!   (`ExprKind::RawText`, `StatementKind::RawText`,
//!   `StmtKind::RawText`, in expressions or patterns)
//!   or a `raw_text` constructor/method call, anywhere
//!   in `crates/ffdec-lib/src`. Decompiled trees carry
//!   typed children; only the explicit `Placeholder`,
//!   `Comment`, and Pcode/Asm node kinds may carry
//!   opaque payloads.
//! - `text-helper`: a function definition whose name
//!   ends in `_text` under `graph/`, `ir/`,
//!   `flash/action/model/`, or `flash/abc/avm2/model/`.
//!   Helpers outside those paths (SWF tag/text
//!   exporters, importers) are not decompiled-AST
//!   leaves and are out of scope.
//!
//! Violations are compared against
//! `tests/rawtext_allowlist.txt` (per-pattern per-file
//! counts, `pattern|relpath|count` lines, sorted). The
//! allowlist may only shrink. Regenerate with
//! `RAWTEXT_SCAN_BLESS=1`, then lower `EXPECTED_MAX`
//! to the new total printed by the test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

/// Total violations permitted by the current step.
const EXPECTED_MAX: usize = 0;

/// Directory prefixes (relative to `crates/ffdec-lib/src`)
/// scanned for `text-helper` definitions.
const HELPER_PREFIXES: &[&str] = &["graph/", "graph/action_model/", "graph/avm2_model/"];

struct Collector {
    file: String,
    violations: Vec<(String, String, usize)>,
}

/// `graph/` subtrees/files that moved in from locations
/// outside the former scan scope (see the string scan
/// census): they keep their former out-of-scope status.
const OUT_OF_SCOPE_PREFIXES: &[&str] = &[
    "graph/action.rs",
    "graph/action_base.rs",
    "graph/action_execute/",
    "graph/action_graph_source.rs",
    "graph/action_list.rs",
    "graph/action_local_data.rs",
    "graph/action_parse_exception.rs",
    "graph/action_script_array.rs",
    "graph/action_script_function.rs",
    "graph/action_script_object.rs",
    "graph/action_script_with.rs",
    "graph/action_second_pass.rs",
    "graph/action_special.rs",
    "graph/action_wire/",
    "graph/abc_indexing/",
    "graph/abc_namespaces.rs",
    "graph/as2_method.rs",
    "graph/as2_trait.rs",
    "graph/as2_variable.rs",
    "graph/asm_parsed_symbol.rs",
    "graph/assigned_value.rs",
    "graph/avm2_code/",
    "graph/avm2_constant_pool/",
    "graph/avm2_instructions/",
    "graph/avm2_model/avm2_graph_target_dialect.rs",
    "graph/convert_data.rs",
    "graph/convert_exception.rs",
    "graph/decl_tokens/",
    "graph/deobfuscation_level.rs",
    "graph/display_object.rs",
    "graph/flasm_lexer/",
    "graph/identifiers/",
    "graph/identifiers_print.rs",
    "graph/local_data_area.rs",
    "graph/method_cache.rs",
    "graph/method_render/",
    "graph/namespace_item.rs",
    "graph/namespaces.rs",
    "graph/script_model/",
    "graph/script_value.rs",
    "graph/value_kind.rs",
];

fn in_scope(file: &str) -> bool {
    if OUT_OF_SCOPE_PREFIXES.iter().any(|p| file.starts_with(p)) {
        return false;
    }
    HELPER_PREFIXES.iter().any(|p| file.starts_with(p))
}

impl Collector {
    fn push(&mut self, pattern: &str, line: usize) {
        self.violations
            .push((pattern.to_string(), self.file.clone(), line));
    }

    fn check_fn_name(&mut self, ident: &syn::Ident) {
        if in_scope(&self.file) && ident.to_string().ends_with("_text") {
            self.push("text-helper", ident.span().start().line);
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_path(&mut self, node: &'ast syn::Path) {
        let segs: Vec<String> = node.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() >= 2
            && segs[segs.len() - 1] == "RawText"
            && segs[segs.len() - 2].ends_with("Kind")
        {
            self.push("rawtext-ctor", node.span().start().line);
        }
        syn::visit::visit_path(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        if node.method == "raw_text" {
            self.push("rawtext-ctor", node.span().start().line);
        }
        syn::visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        // Associated `Expr::raw_text(...)` calls: the
        // function path of the call is visited here.
        if node.path.segments.len() >= 2
            && node
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "raw_text")
        {
            self.push("rawtext-ctor", node.span().start().line);
        }
        syn::visit::visit_expr_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        // Macro token trees are not descended into by
        // `syn::visit`; scan the flattened stream for
        // `Kind::RawText` / `Type::raw_text` windows.
        fn flatten(stream: proc_macro2::TokenStream, out: &mut Vec<proc_macro2::TokenTree>) {
            for tree in stream {
                match tree {
                    proc_macro2::TokenTree::Group(group) => {
                        flatten(group.stream(), out);
                    }
                    other => out.push(other),
                }
            }
        }
        fn ident_text(tree: &proc_macro2::TokenTree) -> Option<String> {
            match tree {
                proc_macro2::TokenTree::Ident(ident) => Some(ident.to_string()),
                _ => None,
            }
        }
        fn is_colon(tree: &proc_macro2::TokenTree) -> bool {
            matches!(tree, proc_macro2::TokenTree::Punct(p) if p.as_char() == ':')
        }
        let mut flat = Vec::new();
        flatten(node.tokens.clone(), &mut flat);
        for window in flat.windows(4) {
            let (Some(head), Some(tail)) = (ident_text(&window[0]), ident_text(&window[3])) else {
                continue;
            };
            if !is_colon(&window[1]) || !is_colon(&window[2]) {
                continue;
            }
            if (tail == "RawText" && head.ends_with("Kind")) || tail == "raw_text" {
                self.push("rawtext-ctor", node.span().start().line);
            }
        }
        syn::visit::visit_macro(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.check_fn_name(&node.sig.ident);
        syn::visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.check_fn_name(&node.sig.ident);
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.check_fn_name(&node.sig.ident);
        syn::visit::visit_trait_item_fn(self, node);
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
        .join("tests/rawtext_allowlist.txt")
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
fn rawtext_source_scan_matches_allowlist() {
    let (violations, counts) = scan();
    let total: usize = counts.values().sum();

    if std::env::var_os("RAWTEXT_SCAN_BLESS").is_some() {
        let mut lines =
            vec!["# pattern|relpath|count (generated by rawtext_scan_test bless)\n".to_string()];
        for (key, n) in &counts {
            lines.push(format!("{key}|{n}\n"));
        }
        std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
        panic!(
            "blessed allowlist with {total} violations; set EXPECTED_MAX = {total} and remove RAWTEXT_SCAN_BLESS"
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
            "rawtext scan drift: found {total} violations, allowlist {allow_total}\nnew/changed:\n"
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
