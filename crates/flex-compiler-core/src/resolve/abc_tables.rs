//! Player/framework member tables from SWC `library.swf` ABC traits.
//!
//! Java counterpart: the `CompilerSwcContext`/ABC side of
//! `resolveInheritance` — the reference resolves inherited player members
//! (`message` on an `Error` subclass, `dispatchEvent` on an
//! `EventDispatcher` subclass) through the real player/framework class
//! tables, while the port only seeds SWC *definitions* (names). This table
//! parses the defining SWC's `library.swf` on demand (Ruffle ABC read over
//! `Instance`/`Class` traits) and answers member/base queries from real
//! traits, so cross-file member checks match instead of erroring on valid
//! inputs or silencing invalid ones. Anything unparseable, off-SWC, or
//! nameless answers `None` (today's conservative silence stands).
//!
//! Reads are lazy per defining archive and cached in the owning adapter:
//! only archives that actually define a queried base are opened, and each
//! archive's scripts parse once per compile.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use asc_frontend::typed::{ClassCatalog, ClassView, SharedTables};

use crate::SymbolTable;

/// Class table for one source unit: parse the file, resolve it alone, and
/// view its classes and interfaces (names and bases as written). An
/// interface's `extends` list answers as its `interfaces`, the same slot
/// the member walk follows for `implements`. `None` when the file cannot be
/// read or does not parse.
fn parse_source_tables(location: &str) -> Option<SharedTables> {
    let text = std::fs::read_to_string(location).ok()?;
    let program = asc_frontend::parser::parse(&text).ok()?;
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.add_source(location, &program);
    let resolution = resolver.finish();
    let mut tables = SharedTables::new();
    for symbols in resolution.packages.values() {
        for info in symbols.classes.values() {
            tables.insert(ClassView {
                qname: info.fqname.clone(),
                base: info.base.clone(),
                interfaces: info.interfaces.clone(),
                members: info.members.keys().cloned().collect(),
            });
        }
        for info in symbols.interfaces.values() {
            tables.insert(ClassView {
                qname: info.fqname.clone(),
                base: None,
                interfaces: info.bases.clone(),
                members: info.members.keys().cloned().collect(),
            });
        }
    }
    Some(tables)
}

/// One ABC class: direct members plus direct base/interfaces (dotted).
#[derive(Debug, Clone, Default)]
struct StoredClass {
    members: Vec<String>,
    base: Option<String>,
    interfaces: Vec<String>,
}

/// Per-compile ABC cache: the SWC reader plus one parsed class map per
/// defining archive. Lives in the ASC adapter; tables borrow it per pass.
#[derive(Debug, Default)]
pub struct AbcCache {
    swc: RefCell<flex_swc::SwcCache>,
    parsed: RefCell<HashMap<String, HashMap<String, StoredClass>>>,
    /// Source-defined sibling units (`.as` files on the source path), parsed
    /// and resolved once per compile. `None` marks an unreadable or
    /// unparseable file so it is not retried.
    sources: RefCell<HashMap<String, Option<SharedTables>>>,
}

impl AbcCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply `read` to the resolved table of the source unit at `location`,
    /// parsing and resolving that file on first use.
    fn with_source<T>(
        &self,
        location: &str,
        read: impl FnOnce(&SharedTables) -> Option<T>,
    ) -> Option<T> {
        if !self.sources.borrow().contains_key(location) {
            let tables = parse_source_tables(location);
            self.sources
                .borrow_mut()
                .insert(location.to_string(), tables);
        }
        let sources = self.sources.borrow();
        sources.get(location)?.as_ref().and_then(read)
    }

    /// Parsed class map for the SWC at `location` (empty when the archive
    /// cannot be read or carries no parseable ABC). Parses once; later
    /// touches reuse the map.
    fn classes_for(&self, location: &str) -> HashMap<String, StoredClass> {
        if let Some(cached) = self.parsed.borrow().get(location) {
            return cached.clone();
        }
        let classes = self.parse_library(location);
        self.parsed
            .borrow_mut()
            .insert(location.to_string(), classes.clone());
        classes
    }

    /// Parsed class map for one archive: every `Instance` (+ paired `Class`
    /// statics) in every script's ABC, keyed by dotted QName. Any
    /// unreadable step yields an empty map (callers fall back to the
    /// strict unknown-name diagnostics).
    fn parse_library(&self, location: &str) -> HashMap<String, StoredClass> {
        let mut out = HashMap::new();
        let path = Path::new(location);
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("swc"))
        {
            return out;
        }
        let Ok(archive_location) = self.swc.borrow_mut().load(path) else {
            return out;
        };
        let Some(bytes) = self
            .swc
            .borrow()
            .get(&archive_location)
            .and_then(|cached| cached.archive.library_bytes(flex_swc::LIBRARY_SWF))
            .map(Vec::from)
        else {
            return out;
        };
        let Ok(index) = flex_swc::LibrarySwfIndex::parse(&bytes) else {
            return out;
        };
        for abc in index
            .abc_by_script
            .values()
            .chain(index.unnamed_abcs.iter())
        {
            parse_abc_into(abc, &mut out);
        }
        fold_vector_specializations(&mut out);
        out
    }
}

/// Player-generic fold: `playerglobal` declares `__AS3__.vec.Vector` with
/// no traits — every real member (`push`, `length`, …) lives on the
/// `Vector$int`/`$uint`/`$double`/`$object` specializations (verified by
/// dumping the player ABC trait tables: the generic instance carries 0
/// traits, each specialization 32). The reference resolves `Vector.<T>`
/// calls against the full member set, so merge the specialization members
/// into the generic entry. Without this, every `Vector`-typed call in
/// generated code (SystemManager, loader) is a false `possibly undefined
/// method` error. `Vector` is the only `$`-split player generic, so the
/// fold is scoped to it.
fn fold_vector_specializations(out: &mut HashMap<String, StoredClass>) {
    const GENERIC: &str = "__AS3__.vec.Vector";
    let mut extra = Vec::new();
    for suffix in ["$int", "$uint", "$double", "$object"] {
        let key = format!("{GENERIC}{suffix}");
        if let Some(spec) = out.get(&key) {
            for member in &spec.members {
                if !extra.contains(member) {
                    extra.push(member.clone());
                }
            }
        }
    }
    if let Some(generic) = out.get_mut(GENERIC) {
        for member in extra {
            if !generic.members.contains(&member) {
                generic.members.push(member);
            }
        }
    }
}

/// `ClassCatalog` over SWC ABC traits, located through the driver symbol
/// table (which already holds every SWC definition plus every unit
/// definition after `resolveInheritance`).
#[derive(Debug)]
pub struct AbcMemberTables<'a> {
    symbols: &'a SymbolTable,
    cache: &'a AbcCache,
}

impl<'a> AbcMemberTables<'a> {
    #[must_use]
    pub fn new(symbols: &'a SymbolTable, cache: &'a AbcCache) -> Self {
        Self { symbols, cache }
    }

    /// Defining SWC location plus the canonical dotted definition for
    /// `qname`: exact folds first, then the first any-package suffix hit
    /// (deterministic: smallest location).
    fn owner_def(&self, qname: &str) -> Option<(String, String)> {
        let dotted = qname.replace(':', ".");
        for fold in [qname.to_string(), dotted.clone(), Self::colon_fold(&dotted)] {
            if self.symbols.lookup(&fold).is_some() {
                let location = self.symbols.lookup(&fold).map(str::to_string)?;
                return Some((location, fold.replace(':', ".")));
            }
        }
        let (dot_suffix, colon_suffix) = (format!(".{dotted}"), format!(":{dotted}"));
        let mut hits: Vec<(&str, &str)> = self
            .symbols
            .definitions
            .iter()
            .filter(|(def, _)| {
                def.as_str() == dotted || def.ends_with(&dot_suffix) || def.ends_with(&colon_suffix)
            })
            .map(|(def, location)| (def.as_str(), location.as_str()))
            .collect();
        hits.sort_unstable();
        hits.first()
            .map(|(def, location)| ((*location).to_string(), def.replace(':', ".")))
    }

    /// `a.b.C` → `a.b:C` when dotted (unchanged otherwise).
    fn colon_fold(dotted: &str) -> String {
        match dotted.rfind('.') {
            Some(i) => {
                let mut colon = dotted.to_string();
                colon.replace_range(i..=i, ":");
                colon
            }
            None => dotted.to_string(),
        }
    }
}

impl ClassCatalog for AbcMemberTables<'_> {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        let dotted = qname.replace(':', ".");
        let (location, canonical) = self.owner_def(&dotted)?;
        let path = Path::new(&location);
        if !path.is_file() {
            return None;
        }
        // Sibling source units (`extends S3` with `S3.as` on the source
        // path) carry their own members, bases and interfaces: resolve the
        // file once and answer from its class table.
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("as"))
        {
            return self
                .cache
                .with_source(&location, |tables| tables.class_view(&canonical));
        }
        let is_swc = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"));
        if !is_swc {
            return None;
        }
        let classes = self.cache.classes_for(&location);
        let stored = classes.get(&canonical)?;
        Some(ClassView {
            qname: canonical,
            base: stored.base.clone(),
            interfaces: stored.interfaces.clone(),
            members: stored.members.clone(),
        })
    }

    fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
        // Hint-qualified first (the chain head may already be qualified),
        // then the bare short name (the any-package scan in `class_view`
        // covers top-level player classes like `Error`).
        if let Some(package) = package_hint.filter(|package| !package.is_empty()) {
            if let Some(view) = self.class_view(&format!("{package}.{short}")) {
                return Some(view);
            }
        }
        self.class_view(short)
    }
}

/// Record every class in one ABC image: instance traits plus the paired
/// class-statics traits, with base and interface QNames.
fn parse_abc_into(bytes: &[u8], out: &mut HashMap<String, StoredClass>) {
    use swf::avm2::read::Reader;
    let Ok(abc) = Reader::new(bytes).read() else {
        return;
    };
    let pool = &abc.constant_pool;
    for (instance, class) in abc.instances.iter().zip(abc.classes.iter()) {
        let Some(qname) = multiname_qname(pool, instance.name) else {
            continue;
        };
        let mut members = Vec::new();
        for trait_ref in instance.traits.iter().chain(class.traits.iter()) {
            if let Some(name) = multiname_name(pool, trait_ref.name) {
                if !members.contains(&name) {
                    members.push(name);
                }
            }
        }
        let base = multiname_qname(pool, instance.super_name);
        let interfaces = instance
            .interfaces
            .iter()
            .filter_map(|name| multiname_qname(pool, *name))
            .collect();
        out.insert(
            qname,
            StoredClass {
                members,
                base,
                interfaces,
            },
        );
    }
}

type Pool = swf::avm2::types::ConstantPool;
type Name = swf::avm2::types::Index<swf::avm2::types::Multiname>;
type Text = swf::avm2::types::Index<String>;

/// 1-based pool string (index 0 is absent in ABC), lossy like the reader.
fn pool_str(pool: &Pool, index: Text) -> Option<String> {
    let raw = pool.strings.get(index.0.checked_sub(1)? as usize)?;
    Some(String::from_utf8_lossy(raw).into_owned())
}

/// Package string of a namespace index (any non-private flavor), or `None`.
fn namespace_package(pool: &Pool, index: u32) -> Option<String> {
    use swf::avm2::types::Namespace;
    let namespace = pool.namespaces.get(index.checked_sub(1)? as usize)?;
    let text = match namespace {
        Namespace::Namespace(name)
        | Namespace::Package(name)
        | Namespace::PackageInternal(name)
        | Namespace::Protected(name)
        | Namespace::Explicit(name)
        | Namespace::StaticProtected(name) => pool_str(pool, *name)?,
        Namespace::Private(_) => return None,
    };
    Some(text)
}

/// Dotted QName of a multiname index (`flash.events.EventDispatcher`,
/// top-level `Error` for an empty package). Index 0 and non-qualified
/// shapes yield `None`.
fn multiname_qname(pool: &Pool, index: Name) -> Option<String> {
    use swf::avm2::types::Multiname;
    let (namespace, name) = match pool.multinames.get(index.0.checked_sub(1)? as usize)? {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            (*namespace, *name)
        }
        _ => return None,
    };
    let package = namespace_package(pool, namespace.0)?;
    let name = pool_str(pool, name)?;
    if package.is_empty() {
        Some(name)
    } else {
        Some(format!("{package}.{name}"))
    }
}

/// Bare member name of a multiname index (qualifier ignored).
fn multiname_name(pool: &Pool, index: Name) -> Option<String> {
    use swf::avm2::types::Multiname;
    match pool.multinames.get(index.0.checked_sub(1)? as usize)? {
        Multiname::QName { name, .. } | Multiname::QNameA { name, .. } => pool_str(pool, *name),
        _ => None,
    }
}
