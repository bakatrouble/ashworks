//! Player/framework member tables from SWC `library.swf` ABC traits.
//!
//! Java counterpart: the `CompilerSwcContext`/ABC side of
//! `resolveInheritance`. The port seeds only SWC *definitions* (names);
//! this table parses the defining SWC's `library.swf` traits on demand
//! so cross-file member checks answer from real traits. Unparseable,
//! off-SWC, or nameless answers `None` (conservative silence stands).
//! Reads are lazy per archive, parsed once per compile, and the cache
//! is `Sync` (slice 2; see the duplicate-parse policy on [`AbcCache`]).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, RwLock};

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
///
/// Concurrency (slice 2): `Sync` for parallel stages. No map lock is
/// held across a parse/SWC load, and the SWC lock is never taken
/// under a map lock. Duplicate-parse policy: misses parse unlocked,
/// so concurrent misses may parse twice; first insert wins and every
/// caller returns the stored value — duplicates are discarded, safe
/// because parses are pure functions of the location's bytes. A
/// poisoned lock degrades to "always miss" and never changes results.
#[derive(Debug, Default)]
pub struct AbcCache {
    swc: Mutex<flex_swc::SwcCache>,
    parsed: RwLock<HashMap<String, HashMap<String, StoredClass>>>,
    /// Package-level function QNames per SWC (see [`AbcCache::is_package_function`]).
    package_functions: RwLock<HashMap<String, HashSet<String>>>,
    /// Sibling `.as` units parsed once per compile; `None` = unparseable (not retried).
    sources: RwLock<HashMap<String, Option<SharedTables>>>,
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
        if let Ok(sources) = self.sources.read() {
            match sources.get(location) {
                Some(Some(tables)) => return read(tables),
                Some(None) => return None,
                None => {}
            }
        }
        let tables = parse_source_tables(location, canonical);
        if let Ok(mut sources) = self.sources.write() {
            sources
                .entry(location.to_string())
                .or_insert_with(|| tables.clone());
        }
        match self.sources.read() {
            Ok(sources) => sources
                .get(location)
                .and_then(|stored| stored.as_ref())
                .and_then(read),
            Err(_) => tables.as_ref().and_then(read),
        }
    }

    /// Parsed class map for the SWC at `location` (empty when unreadable).
    pub(crate) fn classes_for(&self, location: &str) -> HashMap<String, StoredClass> {
        cached_or_parse(&self.parsed, location, || self.parse_library(location))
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
        // One lock hold for load+read: concurrent loads of the same
        // archive serialize here (the second then hits the cache).
        let mut swc = self.swc.lock().ok()?;
        let archive_location = swc.load(path).ok()?;
        swc.get(&archive_location)
            .and_then(|cached| cached.archive.library_bytes(flex_swc::LIBRARY_SWF))
            .map(Vec::from)
    }

    /// Parsed class map for one archive (empty on any unreadable step).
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

    /// Package-level function QNames declared by the SWC at `location`.
    pub(crate) fn package_functions_for(&self, location: &str) -> HashSet<String> {
        cached_or_parse(&self.package_functions, location, || {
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
            out
        })
    }

    /// `true` when `qname` resolves via `symbols` to an SWC package-level
    /// function (`flash.utils.getTimer`): Java records no dep for resolved
    /// free-function calls, so the harvest drops those. Own-source (`.as`)
    /// definitions never answer `true` (dropping them could break closure).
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

/// Read-through memo behind `RwLock`: hit → clone; miss → parse
/// unlocked, first insert wins, stored value returned (see the
/// duplicate-parse policy on [`AbcCache`]).
fn cached_or_parse<T: Clone>(
    map: &RwLock<HashMap<String, T>>,
    location: &str,
    parse: impl FnOnce() -> T,
) -> T {
    if let Ok(g) = map.read()
        && let Some(v) = g.get(location)
    {
        return v.clone();
    }
    let value = parse();
    if let Ok(mut w) = map.write() {
        w.entry(location.to_string())
            .or_insert_with(|| value.clone());
    }
    match map.read() {
        Ok(g) => g.get(location).cloned().unwrap_or(value),
        Err(_) => value,
    }
}

/// Player-generic fold: `playerglobal`'s `__AS3__.vec.Vector` carries no
/// traits — members live on the `Vector$int/$uint/$double/$object`
/// specializations (32 each, verified by ABC dump). Merge them into the
/// generic entry (the only `$`-split generic) or every `Vector.<T>` call
/// in generated code errors as possibly-undefined.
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

/// `ClassCatalog` over SWC ABC traits, located through the driver symbol table.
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
