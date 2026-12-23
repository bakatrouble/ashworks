// SPDX-License-Identifier: LGPL-3.0-or-later
//! Census half of the megastruct scan: walks
//! `crates/ffdec-lib/src` with `syn`, aggregating
//! per-type field/method/impl-line stats, borrowed
//! argument bundles, and mechanical-split names
//! (the gate lives in `super`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

pub(super) const MAX_FIELDS: usize = 12;
pub(super) const MAX_METHODS: usize = 25;
pub(super) const MAX_IMPL_LINES: usize = 800;

#[derive(Default, Clone)]
pub(super) struct TypeStats {
    pub(super) fields: usize,
    pub(super) ref_fields: usize,
    pub(super) owner_fields: usize,
    pub(super) defs: Vec<(String, usize, usize)>,
    pub(super) inherent_methods: usize,
    pub(super) trait_impls: usize,
    pub(super) impl_lines: usize,
}

#[derive(Default)]
struct Collector {
    file: String,
    types: BTreeMap<String, TypeStats>,
    borrowed: Vec<(String, usize)>,
    mech: usize,
    mech_names: Vec<String>,
}

fn type_last_segment(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(tp) => tp.path.segments.last().map(|s| s.ident.to_string()),
        syn::Type::Reference(r) => type_last_segment(&r.elem),
        _ => None,
    }
}

fn type_is_reference(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Reference(_))
}

fn type_has_owner(ty: &syn::Type) -> bool {
    fn walk(ty: &syn::Type, out: &mut bool) {
        if *out {
            return;
        }
        match ty {
            syn::Type::Path(tp) => {
                for seg in &tp.path.segments {
                    let name = seg.ident.to_string();
                    if name == "Rc" || name == "RefCell" || name == "Cell" {
                        *out = true;
                        return;
                    }
                    if let syn::PathArguments::AngleBracketed(args) = &seg.arguments {
                        for arg in &args.args {
                            if let syn::GenericArgument::Type(inner) = arg {
                                walk(inner, out);
                            }
                        }
                    }
                }
            }
            syn::Type::Reference(r) => walk(&r.elem, out),
            syn::Type::Paren(p) => walk(&p.elem, out),
            syn::Type::Group(g) => walk(&g.elem, out),
            syn::Type::Slice(s) => walk(&s.elem, out),
            syn::Type::Array(a) => walk(&a.elem, out),
            syn::Type::Tuple(t) => {
                for e in &t.elems {
                    walk(e, out);
                }
            }
            _ => {}
        }
    }
    let mut out = false;
    walk(ty, &mut out);
    out
}

use super::is_mechanical_name;

impl Collector {
    fn note_mech(&mut self, name: &str) {
        if is_mechanical_name(name) {
            self.mech += 1;
            self.mech_names.push(name.to_string());
        }
    }

    fn note_struct(&mut self, node: &syn::ItemStruct) {
        let name = node.ident.to_string();
        self.note_mech(&name);
        let span = node.span();
        let lines = span.end().line.saturating_sub(span.start().line) + 1;
        let stats = self.types.entry(name.clone()).or_default();
        let (fields, refs, owners) = match &node.fields {
            syn::Fields::Named(named) => (
                named.named.len(),
                named
                    .named
                    .iter()
                    .filter(|f| type_is_reference(&f.ty))
                    .count(),
                named.named.iter().filter(|f| type_has_owner(&f.ty)).count(),
            ),
            syn::Fields::Unnamed(unnamed) => (
                unnamed.unnamed.len(),
                unnamed
                    .unnamed
                    .iter()
                    .filter(|f| type_is_reference(&f.ty))
                    .count(),
                unnamed
                    .unnamed
                    .iter()
                    .filter(|f| type_has_owner(&f.ty))
                    .count(),
            ),
            syn::Fields::Unit => (0, 0, 0),
        };
        stats.fields += fields;
        stats.ref_fields += refs;
        stats.owner_fields += owners;
        stats
            .defs
            .push((self.file.clone(), span.start().line, lines));
        if fields > 8 && refs >= 4 && refs * 2 >= fields {
            self.borrowed
                .push((format!("{name}:{fields}f/{refs}r"), span.start().line));
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.note_struct(node);
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        self.note_mech(&node.ident.to_string());
        syn::visit::visit_item_enum(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        self.note_mech(&node.ident.to_string());
        syn::visit::visit_item_trait(self, node);
    }

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        self.note_mech(&node.ident.to_string());
        syn::visit::visit_item_type(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.note_mech(&node.sig.ident.to_string());
        syn::visit::visit_item_fn(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        self.note_mech(&node.ident.to_string());
        syn::visit::visit_item_mod(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.note_mech(&node.sig.ident.to_string());
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.note_mech(&node.sig.ident.to_string());
        syn::visit::visit_trait_item_fn(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if let Some(name) = type_last_segment(&node.self_ty) {
            let span = node.span();
            let lines = span.end().line.saturating_sub(span.start().line) + 1;
            let stats = self.types.entry(name).or_default();
            stats.impl_lines += lines;
            if node.trait_.is_some() {
                stats.trait_impls += 1;
            } else {
                stats.inherent_methods += node
                    .items
                    .iter()
                    .filter(|item| matches!(item, syn::ImplItem::Fn(_)))
                    .count();
            }
        }
        syn::visit::visit_item_impl(self, node);
    }
}

/// Locates `crates/ffdec-lib/src` by walking ancestors
/// of the test executable / cwd.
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

pub(super) struct Survey {
    pub(super) counts: BTreeMap<String, usize>,
    pub(super) types: BTreeMap<String, TypeStats>,
    pub(super) borrowed: Vec<(String, String, usize)>,
    pub(super) mech_names: Vec<(String, String)>,
}

/// Per-pattern totals `(mega, borrowed, mech)`.
pub(super) fn totals(counts: &BTreeMap<String, usize>) -> (usize, usize, usize) {
    let (mut mega, mut borrowed, mut mech) = (0, 0, 0);
    for (key, n) in counts {
        if key.starts_with("mega:") {
            mega += n;
        } else if key.starts_with("borrowed-bundle|") {
            borrowed += n;
        } else if key.starts_with("mech-name|") {
            mech += n;
        }
    }
    (mega, borrowed, mech)
}

pub(super) fn survey() -> Survey {
    let root = lib_src();
    let mut types: BTreeMap<String, TypeStats> = BTreeMap::new();
    let mut borrowed: Vec<(String, String, usize)> = Vec::new();
    let mut mech_names: Vec<(String, String)> = Vec::new();
    let mut mech_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut borrowed_counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in rust_files(&root) {
        let file = rel(&root, &path);
        let text = std::fs::read_to_string(&path).expect("read source file");
        let ast =
            syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let mut collector = Collector {
            file: file.clone(),
            ..Collector::default()
        };
        collector.visit_file(&ast);
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && stem != "mod"
            && is_mechanical_name(stem)
        {
            collector.mech += 1;
            collector.mech_names.push(stem.to_string());
        }
        for (name, stats) in collector.types {
            let agg = types.entry(name).or_default();
            agg.fields += stats.fields;
            agg.ref_fields += stats.ref_fields;
            agg.owner_fields += stats.owner_fields;
            agg.defs.extend(stats.defs);
            agg.inherent_methods += stats.inherent_methods;
            agg.trait_impls += stats.trait_impls;
            agg.impl_lines += stats.impl_lines;
        }
        for (label, line) in &collector.borrowed {
            *borrowed_counts.entry(file.clone()).or_default() += 1;
            borrowed.push((file.clone(), label.clone(), *line));
        }
        if collector.mech > 0 {
            *mech_counts.entry(file.clone()).or_default() += collector.mech;
        }
        mech_names.extend(
            collector
                .mech_names
                .iter()
                .map(|n| (file.clone(), n.clone())),
        );
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (name, stats) in &types {
        let flagged = !stats.defs.is_empty()
            && (stats.fields > MAX_FIELDS
                || stats.inherent_methods > MAX_METHODS
                || stats.impl_lines > MAX_IMPL_LINES);
        if flagged {
            for (file, _, _) in &stats.defs {
                *counts.entry(format!("mega:{name}|{file}")).or_default() += 1;
            }
        }
    }
    for (file, n) in borrowed_counts {
        *counts.entry(format!("borrowed-bundle|{file}")).or_default() += n;
    }
    for (file, n) in mech_counts {
        *counts.entry(format!("mech-name|{file}")).or_default() += n;
    }
    Survey {
        counts,
        types,
        borrowed,
        mech_names,
    }
}
