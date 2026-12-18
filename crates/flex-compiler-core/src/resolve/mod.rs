//! Symbol-table seeding + dependency discovery over `SourcePath` and SWC libpath.
//!
//! Java counterparts: `flex2.compiler.SourcePath` (directory search,
//! `calculatePathRoot`, overlap warnings, app-cache), `flex2.compiler.SymbolTable`
//! (class/style lookup), `flex2.compiler.swc.SwcGroup` / `SwcCache`
//! (definition → owning-SWC index fed from `CompilerSwcContext`).
//!
//! Thin boundaries (missing sibling APIs, noted not hidden):
//!
//! * `SwcGroup` exposes only point lookup, no def iteration —
//!   [`SwcLibpath::seed_symbols`] walks `CachedSwc.catalog.libraries`
//!   directly (same fields `SwcGroup::add_swc` reads).
//! * `SwcCache` exposes no entry iteration — `SwcLibpath` keeps its own
//!   `locations` list returned by the load calls.
//! * `SourcePath` overlap warnings ported (`resolve/sourcepath_overlap.rs`);
//!   app-cache still absent.
//! * `ResourceBundlePath` (`.properties` bundles per locale) is ported
//!   ([`ResourceBundlePath`]) over caller-built per-locale directory
//!   lists, but `CompilerConfiguration.getResourceBundlePathForLocale`
//!   has no Rust config seam yet, and `.properties` files are never
//!   staged as roots — the `I18n` compiler slot is sibling-owned and
//!   unimplemented (see gaps).
//! * `{playerglobalHome}` / `{targetPlayerMajorVersion}` / `{airHome}`
//!   tokens are library-path-only concerns and stay unexpanded here;
//!   [`expand_path_element`] covers `${flexlib}` + `{locale}`, the two
//!   tokens that appear on source-path entries.

use crate::SymbolTable;

mod abc_meta;
mod abc_parse;
mod abc_sig;
mod abc_tables;
mod component_info;
mod hints;
mod manifests;
mod mxml_class;
pub(crate) mod probe;
mod resource_bundle;
mod source_class;
mod source_class_meta;
mod source_type;
mod sourcepath;
mod sourcepath_overlap;
mod sources;
mod vector_fold;

pub(crate) use abc_parse::package_functions_into;
pub use abc_tables::{AbcCache, AbcMemberTables};
pub use component_info::{
    component_info, component_info_with_sources, source_class_extent, source_class_info,
};
pub use hints::{SourceHints, as_source_hints};
pub use manifests::{NamespaceManifests, component_qname};
pub use probe::{ProbeOutcome, ProbeRecord, ProbeSession};
pub use resource_bundle::{ResourceBundleHit, ResourceBundlePath};
pub use sourcepath::{
    MoreThanOneComponent, is_subdirectory_of_index, is_subdirectory_of_str_index, mime_extension,
};
pub use sourcepath_overlap::ClasspathOverlap;
pub use sources::{SwcLibpath, discover_missing_sources, mime_for_path, qname_to_relpath};
/// Import prefixes that never resolve through the source path (playerglobal,
/// framework, AIR). Mirrors `is_external` in `asc-frontend`'s resolver plus
/// the framework packages `CompilerAPI` fills from the SWC context.
const EXTERNAL_PREFIXES: &[&str] = &[
    "flash.", "__AS3__", "mx.", "spark.", "fl.", "air.", "adobe.", "flash:", "mx:", "spark:",
];

/// `true` when `qname` can never name a source-path file (player / framework
/// builtin). Callers skip file discovery for these; SWC seeding may still
/// define them.
#[must_use]
pub fn is_external_qname(qname: &str) -> bool {
    EXTERNAL_PREFIXES
        .iter()
        .any(|prefix| qname.starts_with(prefix))
}

/// The `TypeTable` primitive type names (`TypeTable.java:87-103`:
/// `Object`, `String`, `Boolean`, `Class`, `Function`, `Number`,
/// `int`, `uint`, `Array`, `XML`, `XMLList`, `RegExp`, `Vector`).
/// Metadata type expressions naming one resolve in Java through the
/// type table (e.g. `[Style(type="uint")]`,
/// `StyleEvaluator.java:75-78` → `CompilerAPI.resolveExpression`,
/// `CompilerAPI.java:3740-3756`) even though `int`/`uint` have no
/// catalog definition, so scraped metadata deps keep them.
#[must_use]
pub fn is_primitive_type_name(qname: &str) -> bool {
    matches!(
        qname,
        "Object"
            | "String"
            | "Boolean"
            | "Class"
            | "Function"
            | "Number"
            | "int"
            | "uint"
            | "Array"
            | "XML"
            | "XMLList"
            | "RegExp"
            | "Vector"
    )
}

/// `true` for wildcard import specs (`a.b.*`, `a.b:*`, bare `*`). These are
/// never per-use dependencies: the adapter path records only
/// actually-referenced QNames (see `asc-frontend`'s `referenced_definitions`
/// and `flex-as3`'s `program_dependencies`), so a spec here is stale input
/// and both discovery and linkage skip it instead of expanding it to the
/// whole package (the 4-11x script over-link).
#[must_use]
pub fn is_wildcard_spec(qname: &str) -> bool {
    qname.ends_with(".*") || qname.ends_with(":*") || qname == "*"
}

/// [`asc_frontend::semantics::DefinitionCatalog`] over the driver
/// [`SymbolTable`] — the trait boundary the resolvers use for the SWC /
/// sibling half of name resolution. The table is seeded with every SWC
/// definition (both `a.b:C` and `a.b.C` folds) before the driver runs, plus
/// every unit definition after `resolveInheritance`, so per-use resolution
/// sees the same world as `CompilerAPI` without depending on `flex-swc`.
pub struct SymbolCatalog<'a> {
    symbols: &'a SymbolTable,
    source_path: Option<&'a crate::SourcePath>,
}

impl<'a> SymbolCatalog<'a> {
    #[must_use]
    pub fn new(symbols: &'a SymbolTable) -> Self {
        Self {
            symbols,
            source_path: None,
        }
    }

    /// Fuse the filesystem half: `CompilerAPI.hasPackage`/`hasDefinition`
    /// (`CompilerAPI.java:3387-3410`) OR the `SourcePath` answer with the
    /// SWC-context answer this catalog models.
    #[must_use]
    pub fn with_source_path(
        symbols: &'a SymbolTable,
        source_path: Option<&'a crate::SourcePath>,
    ) -> Self {
        Self {
            symbols,
            source_path,
        }
    }
}

impl asc_frontend::semantics::DefinitionCatalog for SymbolCatalog<'_> {
    fn has_definition(&self, qname: &str) -> bool {
        if self.symbols.lookup(qname).is_some() {
            return true;
        }
        let dotted = qname.replace(':', ".");
        if self.symbols.lookup(&dotted).is_some() {
            return true;
        }
        if let Some(i) = dotted.rfind('.') {
            let mut colon = dotted.clone();
            colon.replace_range(i..=i, ":");
            if self.symbols.lookup(&colon).is_some() {
                return true;
            }
        }
        // `SourcePath.hasDefinition` half (`CompilerAPI.java:3401-3410`).
        self.source_path
            .is_some_and(|path| path.has_definition(qname))
    }

    /// `true` when any seeded definition lives directly under `package`
    /// (either QName fold: `a.b.C` or the `a.b:C` form the SWC catalog
    /// uses). Mirrors the `SourcePath`/`SwcGroup` half of wildcard-import
    /// resolution: `import helpers.*;` in one unit resolves once a staged
    /// sibling (or an SWC definition) registers `helpers.<name>`, and a
    /// bare package head (`helpers` in `helpers.Util.run(…)`) counts as
    /// known for the same reason. The empty package never counts.
    fn has_package(&self, package: &str) -> bool {
        // `SourcePath.hasPackage` half (`CompilerAPI.java:3387-3398`):
        // the filesystem answer (empty package counts there) ORs with
        // the definition-prefix answer below.
        if self
            .source_path
            .is_some_and(|path| path.has_package(package))
        {
            return true;
        }
        if package.is_empty() {
            return false;
        }
        let dot_prefix = format!("{package}.");
        let colon_prefix = format!("{package}:");
        self.symbols
            .definitions
            .keys()
            .any(|defn| defn.starts_with(&dot_prefix) || defn.starts_with(&colon_prefix))
    }
}

// ---------------------------------------------------------------------------
// Blocker 7: `{locale}` expansion + namespace manifest mappings.
// Java counterparts: `CompilerConfiguration.expandLocaleToken`
// (+ `expandTokens`), `CompilerAPI.getNameMappings` over
// `NamespacesConfiguration.getManifestMappings` (`ManifestParser`), and the
// `foo.bar.*` package-form namespace URIs `SourcePath` resolves directly.
// ---------------------------------------------------------------------------

/// Expand one `{locale}`-carrying path element over `locales`, in place.
///
/// Mirrors `CompilerConfiguration.expandLocaleToken` exactly:
/// `-source-path=foo,bar/{locale},baz -locale=en_US` → `foo,bar/en_US,baz`;
/// two locales → `foo,bar/en_US,bar/ja_JP,baz`; empty locales → `foo,baz`
/// (the token entry is dropped). Entries without the token pass through.
#[must_use]
pub fn expand_locale_token(path_element: &str, locales: &[String]) -> Vec<String> {
    const TOKEN: &str = "{locale}";
    if !path_element.contains(TOKEN) {
        return vec![path_element.to_string()];
    }
    locales
        .iter()
        .map(|locale| path_element.replace(TOKEN, locale))
        .collect()
}

/// Expand `${flexlib}` then `{locale}` on one raw path element.
///
/// Covers the two tokens that appear on source-path entries; the
/// library-path-only tokens (`{playerglobalHome}`, `{airHome}`,
/// `{targetPlayerMajorVersion/MinorVersion}`) stay verbatim (noted gap —
/// the CLI resolves those entries by probing the flexlib tree instead).
#[must_use]
pub fn expand_path_element(path_element: &str, flexlib: &str, locales: &[String]) -> Vec<String> {
    let flexed = path_element.replace("${flexlib}", flexlib);
    expand_locale_token(&flexed, locales)
}

/// Expand a whole raw entry list (`-source-path` / config `<source-path>`),
/// preserving order (locale variants splice in place, as in Java).
#[must_use]
pub fn expand_path_list(entries: &[String], flexlib: &str, locales: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        out.extend(expand_path_element(entry, flexlib, locales));
    }
    out
}

/// A namespace URI in package form (`graphics.views.comps.*`,
/// `fxg.views.*`) names the ActionScript package directly (the `.*` suffix
/// is the marker; a trailing bare `*` is tolerated). Real URIs
/// (`library://…`, `http://…`, `*`) return `None` — those go through
/// [`NamespaceManifests`].
#[must_use]
pub fn package_of_namespace_uri(uri: &str) -> Option<String> {
    let package = uri.strip_suffix(".*").or_else(|| uri.strip_suffix('*'))?;
    if package.is_empty()
        || package.contains("://")
        || package.contains('/')
        || package.contains(' ')
    {
        return None;
    }
    Some(package.to_string())
}
