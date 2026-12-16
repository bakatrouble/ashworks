//! Path/list group (defined once via `#[derive(FlexConfig)]` in
//! `mxmlc-cli`). Both source-path spellings stay separate fields
//! (resolved by `source_path_values`); `-l` is separate and
//! recorded-but-unread by staging, as before (see config-crate doc).

use flex_config_derive::FlexConfig;

/// Source/library path lists and locales.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Paths {
    /// Source-path roots (repeatable, comma-separated); `{locale}` and
    /// `${flexlib}` expand. The target's directory is always first.
    #[flex(
        compat = "source-path",
        canonical = "compiler.source-path",
        value_name = "path",
        list
    )]
    pub source_path: Vec<String>,

    /// Locales (repeatable, comma-separated); expands `{locale}` in
    /// paths and loads `locale/<locale>` RB SWCs. Layer merge
    /// replaces (Java plain-layer rule, FLEX-163).
    #[flex(
        compat = "locale",
        canonical = "compiler.locale",
        value_name = "locale",
        list,
        replace
    )]
    pub locale: Vec<String>,

    /// Theme file(s) (repeatable `-theme`); `.css` as extra roots,
    /// `.swc` linked statically; defaults to config `<theme>` entries.
    #[flex(
        compat = "theme",
        canonical = "compiler.theme",
        value_name = "filename",
        list
    )]
    pub theme: Vec<String>,

    /// Extra namespace→manifest mappings (`-namespace+=uri,manifest`),
    /// layered over the config `<namespaces>`.
    #[flex(
        compat = "namespace",
        canonical = "compiler.namespaces.namespace",
        value_name = "uri,manifest",
        list
    )]
    pub namespace: Vec<String>,

    /// Extra SWC library paths (Java `-compiler.library-path+=…`), repeatable.
    #[flex(compat = "compiler.library-path", value_name = "swc-or-dir", list)]
    pub compiler_library_path: Vec<String>,

    /// Library-path short alias (Java `-l`, alias for
    /// `compiler.library-path`). Recorded; staging reads the long
    /// spelling only (current `mxmlc-cli` behavior, kept in slice 1).
    #[flex(
        short = 'l',
        gnu = "l",
        canonical = "compiler.library-path",
        toml = "l",
        value_name = "swc-or-dir",
        list
    )]
    pub l_alias: Vec<String>,

    /// Extern SWCs (type-check only, Java `-compiler.external-library-path`).
    #[flex(
        compat = "compiler.external-library-path",
        value_name = "swc-or-dir",
        list
    )]
    pub compiler_external_library_path: Vec<String>,

    /// Extra source-path entries (Java `-compiler.source-path+=…`).
    #[flex(compat = "compiler.source-path", value_name = "path", list)]
    pub compiler_source_path: Vec<String>,

    /// Services config (Java `-compiler.services+=…`).
    #[flex(compat = "compiler.services", value_name = "filename")]
    pub compiler_services: Vec<String>,

    /// Extra namespace→manifest mappings
    /// (Java `-compiler.namespaces.namespace+=uri,manifest`).
    #[flex(
        compat = "compiler.namespaces.namespace",
        value_name = "uri,manifest",
        list
    )]
    pub compiler_namespaces_namespace: Vec<String>,

    /// Compiler locales via the dotted spelling (Java `-compiler.locale`).
    #[flex(compat = "compiler.locale", value_name = "locale", list, replace)]
    pub compiler_locale: Vec<String>,
}

impl Paths {
    /// Effective source-path values (both spellings, main first);
    /// mirrors `stage_roots::build_source_path` concatenation.
    #[must_use]
    pub fn source_path_values(&self) -> Vec<String> {
        let mut out = self.source_path.clone();
        out.extend(self.compiler_source_path.iter().cloned());
        out
    }

    /// Locale occurrences from the parsed fields (dotted field
    /// first, then the short field, so the short spelling's values
    /// lead under the Java prepend fold); `None` when neither was
    /// given. The driver normally overrides this fallback with the
    /// raw-argv scan (`scan_locale_occurrences`, which preserves
    /// argv interleave and `+=` flags the fields lose); see
    /// `cli_overrides`.
    #[must_use]
    pub fn locale_occurrences(&self) -> Option<Vec<flex_config::LocaleOccurrence>> {
        let mut occurrences = flex_config::locale_occurrences_from_raw(&self.compiler_locale);
        occurrences.extend(flex_config::locale_occurrences_from_raw(&self.locale));
        (!occurrences.is_empty()).then_some(occurrences)
    }
}
