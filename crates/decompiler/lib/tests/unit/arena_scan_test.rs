// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena migration source scan: walks `crates/ffdec-lib/src`
//! with `syn` and fails on
//! every remaining pointer-tree/clone pattern:
//!
//! - `dyn-target`: any `dyn GraphTargetItem` trait object
//! - `dyn-source`: any `dyn GraphSourceItem` trait object
//! - `clone_box`: method definitions/calls named `clone_box`
//! - `item-clone`: `impl Clone` or `#[derive(Clone)]` on a type
//!   collected from `impl GraphTargetItem/GraphSourceItem for X`
//!
//! The arena store modules (`graph/item_arena/`) are exempt:
//! it is the one place trait objects may live. Violations are
//! compared against `tests/arena_allowlist.txt` (per-pattern
//! per-file counts, `pattern|relpath|count` lines, sorted). The
//! allowlist may only shrink: each migration layer removes
//! entries and lowers `EXPECTED_MAX`. Final state: empty
//! allowlist and `EXPECTED_MAX = 0`.
//!
//! Regenerate after an intentional pattern change with
//! `ARENA_SCAN_BLESS=1` set, then lower `EXPECTED_MAX` to the
//! new total printed by the test.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// Total violations permitted by the current migration layer.
const EXPECTED_MAX: usize = 0;

/// Path prefix of the arena store modules (exempt from
/// dyn patterns).
const STORE_PREFIX: &str = "graph/item_arena/";

struct Collector<'a> {
    item_types: &'a HashSet<String>,
    file: String,
    violations: Vec<(String, String, usize)>,
}

fn last_segment(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

fn type_last_segment(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(tp) => tp.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_type_trait_object(&mut self, node: &'ast syn::TypeTraitObject) {
        for bound in &node.bounds {
            if let syn::TypeParamBound::Trait(tr) = bound
                && let Some(seg) = last_segment(&tr.path)
            {
                let pattern = match seg.as_str() {
                    "GraphTargetItem" => Some("dyn-target"),
                    "GraphSourceItem" => Some("dyn-source"),
                    _ => None,
                };
                if let Some(pattern) = pattern
                    && !self.file.starts_with(STORE_PREFIX)
                {
                    self.violations.push((
                        pattern.to_string(),
                        self.file.clone(),
                        node.span().start().line,
                    ));
                }
            }
        }
        syn::visit::visit_type_trait_object(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        if node.method == "clone_box" {
            self.violations.push((
                "clone_box".to_string(),
                self.file.clone(),
                node.span().start().line,
            ));
        }
        syn::visit::visit_expr_method_call(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if node.sig.ident == "clone_box" {
            self.violations.push((
                "clone_box".to_string(),
                self.file.clone(),
                node.sig.ident.span().start().line,
            ));
        }
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if node.sig.ident == "clone_box" {
            self.violations.push((
                "clone_box".to_string(),
                self.file.clone(),
                node.sig.ident.span().start().line,
            ));
        }
        syn::visit::visit_trait_item_fn(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if let Some((_, trait_path, _)) = &node.trait_
            && last_segment(trait_path).as_deref() == Some("Clone")
            && let Some(name) = type_last_segment(&node.self_ty)
            && self.item_types.contains(&name)
        {
            self.violations.push((
                "item-clone".to_string(),
                self.file.clone(),
                node.span().start().line,
            ));
        }
        syn::visit::visit_item_impl(self, node);
    }

    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.check_derive(&node.ident, &node.attrs, node.span());
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        self.check_derive(&node.ident, &node.attrs, node.span());
        syn::visit::visit_item_enum(self, node);
    }
}

impl Collector<'_> {
    fn check_derive(&mut self, ident: &syn::Ident, attrs: &[syn::Attribute], span: Span) {
        if !self.item_types.contains(&ident.to_string()) {
            return;
        }
        for attr in attrs {
            if last_segment(attr.path()).as_deref() != Some("derive") {
                continue;
            }
            let mut derives_clone = false;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("Clone") {
                    derives_clone = true;
                }
                Ok(())
            });
            if derives_clone {
                self.violations.push((
                    "item-clone".to_string(),
                    self.file.clone(),
                    span.start().line,
                ));
            }
        }
    }
}

/// Locates `crates/ffdec-lib/src` by walking ancestors of the
/// test executable / cwd looking for the package manifest.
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

fn collect_item_types(files: &[(PathBuf, syn::File)]) -> HashSet<String> {
    struct Types(HashSet<String>);
    impl<'ast> Visit<'ast> for Types {
        fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
            if let Some((_, trait_path, _)) = &node.trait_
                && matches!(
                    last_segment(trait_path).as_deref(),
                    Some("GraphTargetItem" | "GraphSourceItem")
                )
                && let Some(name) = type_last_segment(&node.self_ty)
            {
                self.0.insert(name);
            }
            syn::visit::visit_item_impl(self, node);
        }
    }
    let mut types = Types(HashSet::new());
    for (_, file) in files {
        types.visit_file(file);
    }
    types.0
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("file under src root")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Scan output: `(pattern, file, line)` violations plus
/// per-`pattern|file` counts.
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
    let mut parsed = Vec::new();
    for (prefix, root) in lib_srcs() {
        for path in rust_files(&root) {
            let text = std::fs::read_to_string(&path).expect("read source file");
            let file =
                syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            parsed.push((format!("{prefix}/{}", rel(&root, &path)), file));
        }
    }
    let item_types = collect_item_types(
        &parsed
            .iter()
            .map(|(r, f)| (PathBuf::from(r), f.clone()))
            .collect::<Vec<_>>(),
    );
    let mut violations = Vec::new();
    for (file, ast) in &parsed {
        let mut collector = Collector {
            item_types: &item_types,
            file: file.clone(),
            violations: Vec::new(),
        };
        collector.visit_file(ast);
        violations.append(&mut collector.violations);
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
        .join("tests/arena_allowlist.txt")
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
fn arena_source_scan_matches_allowlist() {
    let (violations, counts) = scan();
    let total: usize = counts.values().sum();

    if std::env::var_os("ARENA_SCAN_BLESS").is_some() {
        let mut lines =
            vec!["# pattern|relpath|count (generated by arena_scan_test bless)\n".to_string()];
        for (key, n) in &counts {
            lines.push(format!("{key}|{n}\n"));
        }
        std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
        panic!(
            "blessed allowlist with {total} violations; set EXPECTED_MAX = {total} and remove ARENA_SCAN_BLESS"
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
            "arena scan drift: found {total} violations, allowlist {allow_total}\nnew/changed:\n"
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
