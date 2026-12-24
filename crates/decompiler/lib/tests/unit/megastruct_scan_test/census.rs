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

use super::{common_dir_prefix, count_fields, is_mechanical_name};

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
            syn::Fields::Named(named) => count_fields(named.named.iter()),
            syn::Fields::Unnamed(unnamed) => count_fields(unnamed.unnamed.iter()),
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

pub(super) struct Survey {
    pub(super) counts: BTreeMap<String, usize>,
    /// Stats bucketed by `(type name, defining file)`;
    /// unattributed impls (no struct def) use `""`.
    pub(super) types: BTreeMap<(String, String), TypeStats>,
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

/// Raw per-file collection before bucketing.
#[derive(Default)]
struct Raw {
    def_records: Vec<(String, TypeStats)>,
    impl_records: Vec<(String, String, usize, usize, usize)>,
    borrowed: Vec<(String, String, usize)>,
    mech_names: Vec<(String, String)>,
    mech_counts: BTreeMap<String, usize>,
    borrowed_counts: BTreeMap<String, usize>,
}

impl Raw {
    fn add_file(&mut self, file: &str, path: &Path) {
        let text = std::fs::read_to_string(path).expect("read source file");
        let ast =
            syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let mut collector = Collector {
            file: file.to_string(),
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
            if !stats.defs.is_empty() {
                self.def_records.push((name.clone(), stats.clone()));
            }
            if stats.inherent_methods > 0 || stats.trait_impls > 0 || stats.impl_lines > 0 {
                self.impl_records.push((
                    name,
                    file.to_string(),
                    stats.inherent_methods,
                    stats.trait_impls,
                    stats.impl_lines,
                ));
            }
        }
        for (label, line) in &collector.borrowed {
            *self.borrowed_counts.entry(file.to_string()).or_default() += 1;
            self.borrowed.push((file.to_string(), label.clone(), *line));
        }
        if collector.mech > 0 {
            *self.mech_counts.entry(file.to_string()).or_default() += collector.mech;
        }
        self.mech_names.extend(
            collector
                .mech_names
                .iter()
                .map(|n| (file.to_string(), n.clone())),
        );
    }
}

/// Buckets impls onto struct defs by longest common
/// directory prefix (same-named types in different
/// modules stay separate).
fn bucket_types(raw: &Raw) -> BTreeMap<(String, String), TypeStats> {
    let mut types: BTreeMap<(String, String), TypeStats> = BTreeMap::new();
    for (name, stats) in &raw.def_records {
        let def_file = stats
            .defs
            .first()
            .map_or_else(String::new, |(f, _, _)| f.clone());
        let mut stats = stats.clone();
        stats.inherent_methods = 0;
        stats.trait_impls = 0;
        stats.impl_lines = 0;
        types.insert((name.clone(), def_file), stats);
    }
    for (name, file, methods, trait_impls, impl_lines) in &raw.impl_records {
        let mut best: Option<(&(String, String), usize)> = None;
        for key in types.keys() {
            if key.0 != *name {
                continue;
            }
            let score = common_dir_prefix(file, &key.1);
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((key, score));
            }
        }
        let key = match best {
            Some((key, _)) if types.keys().filter(|k| k.0 == *name).count() == 1 => key.clone(),
            Some((key, score)) if score > 0 => key.clone(),
            _ => (name.clone(), String::new()),
        };
        let agg = types.entry(key).or_default();
        agg.inherent_methods += *methods;
        agg.trait_impls += *trait_impls;
        agg.impl_lines += *impl_lines;
    }
    types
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

pub(super) fn survey() -> Survey {
    let mut raw = Raw::default();
    for (prefix, root) in lib_srcs() {
        for path in rust_files(&root) {
            let file = format!("{prefix}/{}", rel(&root, &path));
            raw.add_file(&file, &path);
        }
    }
    let types = bucket_types(&raw);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for ((name, file), stats) in &types {
        let flagged = !file.is_empty()
            && (stats.fields > MAX_FIELDS
                || stats.inherent_methods > MAX_METHODS
                || stats.impl_lines > MAX_IMPL_LINES);
        if flagged {
            *counts.entry(format!("mega:{name}|{file}")).or_default() += 1;
        }
    }
    for (file, n) in &raw.borrowed_counts {
        *counts.entry(format!("borrowed-bundle|{file}")).or_default() += *n;
    }
    for (file, n) in &raw.mech_counts {
        *counts.entry(format!("mech-name|{file}")).or_default() += *n;
    }
    Survey {
        counts,
        types,
        borrowed: raw.borrowed,
        mech_names: raw.mech_names,
    }
}
