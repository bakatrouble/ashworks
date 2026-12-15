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
use std::collections::{HashMap, HashSet};
use std::path::Path;

use asc_frontend::typed::{ClassCatalog, ClassView, SharedTables};

use super::abc_parse::{StoredClass, package_functions_into, parse_abc_into};
use crate::SymbolTable;

/// Class table for one source unit: parse the file, resolve it alone, and
/// view its classes and interfaces (names and bases as written). An
/// interface's `extends` list answers as its `interfaces`. `None` when the
/// file cannot be read or does not parse. `.mxml` documents resolve from
/// their synthesized generated-class text; `.as` files parse as written.
fn parse_source_tables(location: &str, canonical: &str) -> Option<SharedTables> {
    let text = if location.to_ascii_lowercase().ends_with(".mxml") {
        super::mxml_class::mxml_superclass(location, canonical)?.text
    } else {
        std::fs::read_to_string(location).ok()?
    };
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
                member_details: info.member_details.clone(),
                is_interface: false,
                is_final: info.is_final,
            });
        }
        for info in symbols.interfaces.values() {
            tables.insert(ClassView {
                qname: info.fqname.clone(),
                base: None,
                interfaces: info.bases.clone(),
                members: info.members.keys().cloned().collect(),
                member_details: info.member_details.clone(),
                is_interface: true,
                is_final: info.is_final,
            });
        }
    }
    Some(tables)
}

/// Per-compile ABC cache: the SWC reader plus one parsed class map per
/// defining archive. Lives in the ASC adapter; tables borrow it per pass.
#[derive(Debug, Default)]
pub struct AbcCache {
    swc: RefCell<flex_swc::SwcCache>,
    parsed: RefCell<HashMap<String, HashMap<String, StoredClass>>>,
    /// Package-level function QNames (dotted) per SWC location, lazily
    /// scanned from script-init traits. Decides the free-function
    /// expression-dep filter (see [`AbcCache::is_package_function`]).
    package_functions: RefCell<HashMap<String, HashSet<String>>>,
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
        canonical: &str,
        read: impl FnOnce(&SharedTables) -> Option<T>,
    ) -> Option<T> {
        if !self.sources.borrow().contains_key(location) {
            let tables = parse_source_tables(location, canonical);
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
    pub(crate) fn classes_for(&self, location: &str) -> HashMap<String, StoredClass> {
        if let Some(cached) = self.parsed.borrow().get(location) {
            return cached.clone();
        }
        let classes = self.parse_library(location);
        self.parsed
            .borrow_mut()
            .insert(location.to_string(), classes.clone());
        classes
    }

    /// `library.swf` bytes for the SWC at `location` (`None` for non-SWC
    /// locations and any unreadable step).
    fn library_bytes(&self, location: &str) -> Option<Vec<u8>> {
        let path = Path::new(location);
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("swc"))
        {
            return None;
        }
        let archive_location = self.swc.borrow_mut().load(path).ok()?;
        self.swc
            .borrow()
            .get(&archive_location)
            .and_then(|cached| cached.archive.library_bytes(flex_swc::LIBRARY_SWF))
            .map(Vec::from)
    }

    /// Parsed class map for one archive: every `Instance` (+ paired `Class`
    /// statics) in every script's ABC, keyed by dotted QName. Any
    /// unreadable step yields an empty map (callers fall back to the
    /// strict unknown-name diagnostics).
    fn parse_library(&self, location: &str) -> HashMap<String, StoredClass> {
        let mut out = HashMap::new();
        let Some(bytes) = self.library_bytes(location) else {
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

    /// Package-level function QNames (dotted) declared by the SWC at
    /// `location` (empty for non-SWC locations and any unreadable step).
    /// Parses once; later touches reuse the set.
    pub(crate) fn package_functions_for(&self, location: &str) -> HashSet<String> {
        if let Some(cached) = self.package_functions.borrow().get(location) {
            return cached.clone();
        }
        let mut out = HashSet::new();
        if let Some(bytes) = self.library_bytes(location)
            && let Ok(index) = flex_swc::LibrarySwfIndex::parse(&bytes)
        {
            for abc in index
                .abc_by_script
                .values()
                .chain(index.unnamed_abcs.iter())
            {
                package_functions_into(abc, &mut out);
            }
        }
        self.package_functions
            .borrow_mut()
            .insert(location.to_string(), out.clone());
        out
    }

    /// `true` when `qname` (either fold) resolves through `symbols` to a
    /// definition in an SWC whose script-init traits declare it as a
    /// package-level function (`flash.utils.getTimer` in playerglobal).
    /// Java records no dependency for resolved free-function calls, so
    /// the harvest drops expression deps answering `true` here. Own-source
    /// definitions (`.as` locations) never answer `true`: the port's
    /// strictness on unresolved user functions diverges separately, and
    /// dropping those edges could break link closure.
    #[must_use]
    pub fn is_package_function(&self, symbols: &SymbolTable, qname: &str) -> bool {
        let dotted = qname.replace(':', ".");
        let Some((location, canonical)) = AbcMemberTables::new(symbols, self).owner_def(&dotted)
        else {
            return false;
        };
        let path = Path::new(&location);
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("swc"))
        {
            return false;
        }
        self.package_functions_for(&location).contains(&canonical)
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
    use super::abc_parse::MemberInfo;
    const GENERIC: &str = "__AS3__.vec.Vector";
    let mut extra = Vec::new();
    for suffix in ["$int", "$uint", "$double", "$object"] {
        let key = format!("{GENERIC}{suffix}");
        if let Some(spec) = out.get(&key) {
            for member in &spec.members {
                if !extra
                    .iter()
                    .any(|known: &MemberInfo| known.name == member.name)
                {
                    extra.push(member.clone());
                }
            }
        }
    }
    let mut extra_details = Vec::new();
    for suffix in ["$int", "$uint", "$double", "$object"] {
        let key = format!("{GENERIC}{suffix}");
        if let Some(spec) = out.get(&key) {
            for detail in &spec.member_details {
                if !extra_details
                    .iter()
                    .any(|known: &asc_frontend::typed::MemberDetail| {
                        known.name == detail.name && known.is_static == detail.is_static
                    })
                {
                    extra_details.push(detail.clone());
                }
            }
        }
    }
    if let Some(generic) = out.get_mut(GENERIC) {
        for member in extra {
            if !generic
                .members
                .iter()
                .any(|known| known.name == member.name)
            {
                generic.members.push(member);
            }
        }
        for detail in extra_details {
            if !generic
                .member_details
                .iter()
                .any(|known| known.name == detail.name && known.is_static == detail.is_static)
            {
                generic.member_details.push(detail);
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
    pub(crate) fn owner_def(&self, qname: &str) -> Option<(String, String)> {
        let dotted = qname.replace(':', ".");
        for fold in [qname.to_string(), dotted.clone(), Self::colon_fold(&dotted)] {
            if self.symbols.lookup(&fold).is_some() {
                let location = self.symbols.lookup(&fold).map(str::to_string)?;
                // Empty-package definitions (`:String`) canonicalize
                // without the leading dot the ABC class keys omit.
                return Some((
                    location,
                    fold.replace(':', ".").trim_start_matches('.').to_string(),
                ));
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
        hits.first().map(|(def, location)| {
            (
                (*location).to_string(),
                def.replace(':', ".").trim_start_matches('.').to_string(),
            )
        })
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
        // Sibling source units (`.as` or `.mxml` document classes)
        // carry their own members/bases/interfaces from their tables.
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase);
        if matches!(extension.as_deref(), Some("as" | "mxml")) {
            return self.cache.with_source(&location, &canonical, |tables| {
                tables.class_view(&canonical)
            });
        }
        if extension.as_deref() != Some("swc") {
            return None;
        }
        let classes = self.cache.classes_for(&location);
        let stored = classes.get(&canonical)?;
        Some(ClassView {
            qname: canonical,
            base: stored.base.clone(),
            interfaces: stored.interfaces.clone(),
            members: stored
                .members
                .iter()
                .map(|member| member.name.clone())
                .collect(),
            member_details: stored.member_details.clone(),
            is_interface: stored.is_interface,
            is_final: stored.is_final,
        })
    }

    fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
        // Hint-qualified first (the chain head may already be qualified),
        // then the bare short name (the any-package scan in `class_view`
        // covers top-level player classes like `Error`).
        if let Some(package) = package_hint.filter(|package| !package.is_empty())
            && let Some(view) = self.class_view(&format!("{package}.{short}"))
        {
            return Some(view);
        }
        self.class_view(short)
    }
}
