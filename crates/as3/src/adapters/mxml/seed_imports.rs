//! Parse1 census seeding for source-path imports, with the
//! transitive closure the reference's unit pull registers.
//!
//! Java counterpart: `CompilerAPI.findDefinition`
//! (`CompilerAPI.java:3230-3268`) resolves a name through the
//! `SourcePath` (`SourcePath.java:146-163`) and stages the defining
//! unit; that unit's own dependencies then pull further units, and
//! `resolveInheritance` registers every staged definition in the
//! symbol table. The port seeds the census directly at parse1
//! instead of staging through the pull, so seeding must walk the
//! same closure: a sibling class seeded here may name further
//! sibling types (member types, bases) that the document itself
//! never mentions — `holder.inner.ro` where `Inner` is reached
//! only through `Holder.as`. Those transitive definitions belong
//! in the census exactly like the directly imported ones, or
//! cross-unit trait lookups (`AbcMemberTables`) stay silent on
//! chains through them.

use std::collections::{HashSet, VecDeque};

use asc_frontend::ast::PackageItem;

/// Seed source-path import classes into the definition census
/// (the reference resolves them through `SourcePath.findFile`,
/// `SourcePath.java:146-163`): generated-Script analysis and
/// binding chain typing consult the census, so an unseeded
/// sibling class would read as undefined.
///
/// Wildcard imports (`import pkg.*;`) seed the same way over the
/// names the document actually mentions (identifier tokens in
/// the text — the same set `collect_import_views` expands):
/// `SourcePath.findFile` per `pkg.<Name>` candidate, mirroring
/// the type table's wildcard resolution (`CompilerAPI.java:3387-3410`
/// `hasPackage`/`hasDefinition`). SWC/package classes already in
/// the census keep their seeded row; only source-path hits define.
///
/// Every newly seeded sibling then seeds its own references
/// transitively ([`seed_transitive`]): the closure stops at files
/// already visited or already in the census.
pub(super) fn seed_source_path_imports(
    doc: &flex_mxml::dom::Document,
    text: &str,
    symbols: &mut flex_resolve::SymbolTable,
    source_path: Option<&flex_resolve::SourcePath>,
) {
    let Some(source_path) = source_path else {
        return;
    };
    let imports = super::super::mxml_model::script_imports(doc);
    let mut queue: VecDeque<(String, String)> = VecDeque::new();
    let mut referenced: Option<HashSet<String>> = None;
    for import in &imports {
        if flex_resolve::resolve::is_wildcard_spec(import) {
            let Some(package) = import
                .strip_suffix(".*")
                .or_else(|| import.strip_suffix(":*"))
            else {
                continue;
            };
            let names = referenced
                .get_or_insert_with(|| super::super::mxml_service_meta::referenced_idents(text));
            for short in names.iter() {
                let qname = if package.is_empty() {
                    short.clone()
                } else {
                    format!("{package}.{short}")
                };
                probe_define(symbols, source_path, &qname, &mut queue);
            }
            continue;
        }
        probe_define(symbols, source_path, import, &mut queue);
    }
    seed_transitive_closure(symbols, source_path, &mut queue);
}

/// Probe one candidate QName on the source path and define it in
/// the census on a hit; newly defined siblings queue for the
/// transitive closure.
fn probe_define(
    symbols: &mut flex_resolve::SymbolTable,
    source_path: &flex_resolve::SourcePath,
    qname: &str,
    queue: &mut VecDeque<(String, String)>,
) {
    if symbols.lookup_str(qname).is_some() {
        return;
    }
    if let Ok(Some(file)) = source_path.find_file(qname) {
        let location = file.to_string_lossy().into_owned();
        if symbols.define_str(qname, &location) {
            queue.push_back((qname.to_string(), location));
        }
    }
}

/// Drain the newly-seeded sibling queue: each file's own imports
/// (explicit, wildcard over its identifier tokens, and its own
/// package over its tokens) probe the source path the same way
/// the document's imports did, recursing into new hits. Files
/// are visited once, so import cycles terminate.
fn seed_transitive_closure(
    symbols: &mut flex_resolve::SymbolTable,
    source_path: &flex_resolve::SourcePath,
    queue: &mut VecDeque<(String, String)>,
) {
    let mut visited: HashSet<String> = HashSet::new();
    while let Some((qname, location)) = queue.pop_front() {
        if !visited.insert(location.clone()) {
            continue;
        }
        let Some(imports) = sibling_imports(&location) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&location) else {
            continue;
        };
        let idents = super::super::mxml_service_meta::referenced_idents(&text);
        // The sibling's own package: same-package types need no
        // import (`TypeResolver` in `resolve/source_class.rs`).
        let own_package = qname.rsplit_once('.').map_or("", |(pkg, _)| pkg);
        for import in &imports {
            if flex_resolve::resolve::is_wildcard_spec(import) {
                let Some(package) = import
                    .strip_suffix(".*")
                    .or_else(|| import.strip_suffix(":*"))
                else {
                    continue;
                };
                probe_package_idents(symbols, source_path, package, &idents, queue);
                continue;
            }
            probe_define(symbols, source_path, import, queue);
        }
        probe_package_idents(symbols, source_path, own_package, &idents, queue);
    }
}

/// Probe every identifier token under one package (the wildcard
/// expansion rule, shared by wildcard imports and the sibling's
/// own package).
fn probe_package_idents(
    symbols: &mut flex_resolve::SymbolTable,
    source_path: &flex_resolve::SourcePath,
    package: &str,
    idents: &HashSet<String>,
    queue: &mut VecDeque<(String, String)>,
) {
    for short in idents {
        let qname = if package.is_empty() {
            short.clone()
        } else {
            format!("{package}.{short}")
        };
        probe_define(symbols, source_path, &qname, queue);
    }
}

/// Import specs of one seeded sibling source file: `.as` units
/// through the ASC parser's package items, `.mxml` documents
/// through their Script blocks (the same extraction the document
/// seeding uses). `None` for other locations or unparseable text.
fn sibling_imports(location: &str) -> Option<Vec<String>> {
    let path = std::path::Path::new(location);
    let extension = path.extension().and_then(|ext| ext.to_str())?;
    let lower = extension.to_ascii_lowercase();
    let text = std::fs::read_to_string(location).ok()?;
    if lower == "as" {
        let program = asc_frontend::parser::parse(&text).ok()?;
        let mut imports = Vec::new();
        for package in &program.packages {
            for item in &package.items {
                if let PackageItem::Import(imp) = item {
                    let dotted = imp.path.to_string();
                    if !imports.contains(&dotted) {
                        imports.push(dotted);
                    }
                }
            }
        }
        return Some(imports);
    }
    if lower == "mxml" {
        let doc = flex_mxml::parser::parse(&text).ok()?;
        return Some(super::super::mxml_model::script_imports(&doc));
    }
    None
}
