// SPDX-License-Identifier: LGPL-3.0-or-later
//! Lifetime/struct-size source scan: walks
//! `crates/ffdec-lib/src` with `syn` and fails on
//! excessive explicit lifetime parameters and on
//! oversized `*Args`/`*Walk`/`*Setup` bundle
//! structs:
//!
//! - `lifetime`: any item with more than 2 explicit
//!   lifetime parameters (merge to one `'a` where
//!   the borrow checker allows, otherwise split the
//!   bundle by concern).
//! - `bigstruct`: any struct whose name ends in
//!   `Args`, `Walk`, or `Setup` with more than 8
//!   fields.
//!
//! Violations are compared against
//! `tests/lifetime_allowlist.txt`
//! (`pattern|relpath|count|reason` lines, sorted);
//! the allowlist is shrink-only and every line
//! needs a site-specific reason. Totals are pinned
//! by `EXPECTED_LIFETIME` / `EXPECTED_BIGSTRUCT`.
//! Final state: empty allowlist, both totals 0.
//!
//! Regenerate after an intentional shrink with
//! `LIFETIME_SCAN_BLESS=1` set, then lower the
//! `EXPECTED_*` constants to the printed totals.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

/// Lifetime-parameter offenders permitted now.
const EXPECTED_LIFETIME: usize = 0;

/// Big-bundle-struct offenders permitted now.
const EXPECTED_BIGSTRUCT: usize = 10;

struct Collector {
    file: String,
    violations: Vec<(String, String, usize)>,
}

fn lifetime_count(generics: &syn::Generics) -> usize {
    generics
        .params
        .iter()
        .filter(|param| matches!(param, syn::GenericParam::Lifetime(_)))
        .count()
}

impl Collector {
    fn check_lifetimes(&mut self, generics: &syn::Generics, line: usize) {
        if lifetime_count(generics) > 2 {
            self.violations
                .push(("lifetime".to_string(), self.file.clone(), line));
        }
    }

    fn check_struct(&mut self, node: &syn::ItemStruct) {
        let name = node.ident.to_string();
        let bundled = name.ends_with("Args") || name.ends_with("Walk") || name.ends_with("Setup");
        if bundled {
            let fields = match &node.fields {
                syn::Fields::Named(named) => named.named.len(),
                syn::Fields::Unnamed(unnamed) => unnamed.unnamed.len(),
                syn::Fields::Unit => 0,
            };
            if fields > 8 {
                self.violations.push((
                    "bigstruct".to_string(),
                    self.file.clone(),
                    node.span().start().line,
                ));
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.check_lifetimes(&node.generics, node.span().start().line);
        self.check_struct(node);
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        self.check_lifetimes(&node.generics, node.span().start().line);
        syn::visit::visit_item_enum(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.check_lifetimes(&node.sig.generics, node.span().start().line);
        syn::visit::visit_item_fn(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        self.check_lifetimes(&node.generics, node.span().start().line);
        syn::visit::visit_item_impl(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        self.check_lifetimes(&node.generics, node.span().start().line);
        syn::visit::visit_item_trait(self, node);
    }

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        self.check_lifetimes(&node.generics, node.span().start().line);
        syn::visit::visit_item_type(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.check_lifetimes(&node.sig.generics, node.span().start().line);
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.check_lifetimes(&node.sig.generics, node.span().start().line);
        syn::visit::visit_trait_item_fn(self, node);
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
        .join("tests/lifetime_allowlist.txt")
}

fn load_allowlist() -> BTreeMap<String, (usize, String)> {
    let path = allowlist_path();
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(4, '|');
            let pattern = parts.next().expect("pattern field");
            let file = parts.next().expect("file field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            let reason = parts.next().expect("reason field").trim();
            assert!(!reason.is_empty(), "allowlist line without reason: {line}");
            map.insert(format!("{pattern}|{file}"), (count, reason.to_string()));
        }
    }
    map
}

fn totals(counts: &BTreeMap<String, usize>) -> (usize, usize) {
    let mut lifetime = 0;
    let mut bigstruct = 0;
    for (key, n) in counts {
        if let Some(rest) = key.strip_prefix("lifetime|") {
            let _ = rest;
            lifetime += n;
        } else if key.starts_with("bigstruct|") {
            bigstruct += n;
        }
    }
    (lifetime, bigstruct)
}

#[test]
fn lifetime_scan_matches_allowlist() {
    let (violations, counts) = scan();
    let (total_lifetime, total_bigstruct) = totals(&counts);

    if std::env::var_os("LIFETIME_SCAN_BLESS").is_some() {
        let mut lines = vec![
            "# pattern|relpath|count|reason (generated by lifetime_scan_test bless)\n".to_string(),
        ];
        for key in counts.keys() {
            let (pattern, file) = key.split_once('|').expect("key fields");
            let n = counts[key];
            lines.push(format!(
                "{pattern}|{file}|{n}|pending lifetime merge in {file}\n"
            ));
        }
        std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
        panic!(
            "blessed allowlist with lifetime={total_lifetime} bigstruct={total_bigstruct}; \
             set EXPECTED_LIFETIME = {total_lifetime} and EXPECTED_BIGSTRUCT = \
             {total_bigstruct} and remove LIFETIME_SCAN_BLESS"
        );
    }

    let allow = load_allowlist();
    let allow_counts: BTreeMap<String, usize> =
        allow.iter().map(|(k, (n, _))| (k.clone(), *n)).collect();
    let (allow_lifetime, allow_bigstruct) = totals(&allow_counts);
    assert_eq!(
        total_lifetime, EXPECTED_LIFETIME,
        "lifetime total {total_lifetime} != EXPECTED_LIFETIME {EXPECTED_LIFETIME}"
    );
    assert_eq!(
        total_bigstruct, EXPECTED_BIGSTRUCT,
        "bigstruct total {total_bigstruct} != EXPECTED_BIGSTRUCT {EXPECTED_BIGSTRUCT}"
    );
    assert_eq!(
        allow_lifetime, EXPECTED_LIFETIME,
        "allowlist lifetime drift"
    );
    assert_eq!(
        allow_bigstruct, EXPECTED_BIGSTRUCT,
        "allowlist bigstruct drift"
    );

    if counts != allow_counts {
        let mut lines = vec![format!(
            "lifetime scan drift: lifetime {total_lifetime}, bigstruct {total_bigstruct}\nnew/changed:\n"
        )];
        for (key, n) in &counts {
            match allow_counts.get(key) {
                Some(&a) if a == *n => {}
                Some(&a) => lines.push(format!("  {key}: found {n}, allowlisted {a}\n")),
                None => lines.push(format!("  {key}: found {n}, not allowlisted\n")),
            }
        }
        for (key, a) in &allow_counts {
            if !counts.contains_key(key) {
                lines.push(format!(
                    "  {key}: allowlisted {a}, no longer found (shrink EXPECTED_*)\n"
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
