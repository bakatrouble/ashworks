// SPDX-License-Identifier: LGPL-3.0-or-later
//! Census half of the workspace name scan: walks
//! every `crates/*/src` and `bin/*/src` tree with
//! `syn`, collecting mechanical-split names,
//! excessive-lifetime items, and oversized
//! `*Args`/`*Walk`/`*Setup` bundles (the gate
//! lives in `super`). Test-tree file stems are
//! listed without parsing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

use super::is_mechanical_name;

#[derive(Default)]
struct Collector {
    file: String,
    violations: Vec<(String, String, usize, String)>,
}

fn lifetime_count(generics: &syn::Generics) -> usize {
    generics
        .params
        .iter()
        .filter(|param| matches!(param, syn::GenericParam::Lifetime(_)))
        .count()
}

impl Collector {
    fn note_mech(&mut self, name: &str, line: usize) {
        if is_mechanical_name(name) {
            self.violations.push((
                "mech-name".to_string(),
                self.file.clone(),
                line,
                name.to_string(),
            ));
        }
    }

    fn check_lifetimes(&mut self, generics: &syn::Generics, line: usize, name: &str) {
        let n = lifetime_count(generics);
        if n > 2 {
            self.violations.push((
                "lifetime".to_string(),
                self.file.clone(),
                line,
                format!("{name}:{n}lifetimes"),
            ));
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
                    format!("{name}:{fields}fields"),
                ));
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.note_mech(&node.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.generics,
            node.span().start().line,
            &node.ident.to_string(),
        );
        self.check_struct(node);
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        self.note_mech(&node.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.generics,
            node.span().start().line,
            &node.ident.to_string(),
        );
        syn::visit::visit_item_enum(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        self.note_mech(&node.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.generics,
            node.span().start().line,
            &node.ident.to_string(),
        );
        syn::visit::visit_item_trait(self, node);
    }

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        self.note_mech(&node.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.generics,
            node.span().start().line,
            &node.ident.to_string(),
        );
        syn::visit::visit_item_type(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.note_mech(&node.sig.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.sig.generics,
            node.span().start().line,
            &node.sig.ident.to_string(),
        );
        syn::visit::visit_item_fn(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        self.note_mech(&node.ident.to_string(), node.span().start().line);
        syn::visit::visit_item_mod(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.note_mech(&node.sig.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.sig.generics,
            node.span().start().line,
            &node.sig.ident.to_string(),
        );
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.note_mech(&node.sig.ident.to_string(), node.span().start().line);
        self.check_lifetimes(
            &node.sig.generics,
            node.span().start().line,
            &node.sig.ident.to_string(),
        );
        syn::visit::visit_trait_item_fn(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        self.check_lifetimes(&node.generics, node.span().start().line, "impl");
        syn::visit::visit_item_impl(self, node);
    }
}

/// Locates the workspace root by walking ancestors
/// of the test executable / cwd looking for
/// `crates/ffdec-lib/src`.
pub(super) fn workspace_root() -> PathBuf {
    if let Ok(dir) = std::env::var("FLEX_WORKSPACE_ROOT") {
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
            if d.join("crates/decompiler/lib/src").is_dir() {
                return d.to_path_buf();
            }
            dir = d.parent();
        }
    }
    panic!("could not locate workspace root from exe/cwd ancestors");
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
        .expect("file under workspace root")
        .to_string_lossy()
        .replace('\\', "/")
}

/// `src` trees to parse (crates + bin packages).
fn src_roots(ws: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for base in ["crates", "bin"] {
        let dir = ws.join(base);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                roots.push(src);
            }
        }
    }
    roots.sort();
    roots
}

/// File stems under `tests` trees (no parse): the
/// gate flags mechanical test file names only.
fn test_stem_violations(ws: &Path) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    for base in ["crates", "bin"] {
        let dir = ws.join(base);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let tests = entry.path().join("tests");
            if !tests.is_dir() {
                continue;
            }
            for path in rust_files(&tests) {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem != "mod" && stem != "lib" && stem != "main" && is_mechanical_name(stem) {
                    out.push(("mech-name".to_string(), rel(ws, &path), 1, stem.to_string()));
                }
            }
        }
    }
    out
}

pub(super) struct Survey {
    pub(super) counts: BTreeMap<String, usize>,
    pub(super) violations: Vec<(String, String, usize, String)>,
}

/// Per-pattern totals `(mech, lifetime, bigstruct)`.
pub(super) fn totals(counts: &BTreeMap<String, usize>) -> (usize, usize, usize) {
    let (mut mech, mut lifetime, mut bigstruct) = (0, 0, 0);
    for (key, n) in counts {
        if key.starts_with("mech-name|") {
            mech += n;
        } else if key.starts_with("lifetime|") {
            lifetime += n;
        } else if key.starts_with("bigstruct|") {
            bigstruct += n;
        }
    }
    (mech, lifetime, bigstruct)
}

pub(super) fn survey() -> Survey {
    let ws = workspace_root();
    let mut violations: Vec<(String, String, usize, String)> = Vec::new();
    for root in src_roots(&ws) {
        for path in rust_files(&root) {
            let file = rel(&ws, &path);
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && stem != "mod"
                && stem != "lib"
                && stem != "main"
                && is_mechanical_name(stem)
            {
                violations.push(("mech-name".to_string(), file.clone(), 1, stem.to_string()));
            }
            let text = std::fs::read_to_string(&path).expect("read source file");
            let ast =
                syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            let mut collector = Collector {
                file,
                violations: Vec::new(),
            };
            collector.visit_file(&ast);
            violations.append(&mut collector.violations);
        }
    }
    violations.extend(test_stem_violations(&ws));
    violations.sort();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (pattern, file, _, _) in &violations {
        *counts.entry(format!("{pattern}|{file}")).or_default() += 1;
    }
    Survey { counts, violations }
}
