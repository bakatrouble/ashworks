//! Path/list group (defined once via `#[derive(FlexConfig)]` in
//! `mxmlc-cli`). Each list variable is ONE field (`compat` =
//! canonical dotted spelling, `gnu` = Java leaf alias); dual
//! spellings append in argv order, as in Java
//! (`ConfigurationBuffer.java:291-315`, allow-multiple infos).
//! `-l` stays a separate recorded-but-unread field (FLEX-161 held
//! pair: folding it into `compiler_library_path` would change
//! staging-read semantics, not just parse shape; see
//! `docs/workflow/config-crate.md`).

use flex_config_derive::FlexConfig;

/// Source/library path lists and locales.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Paths {
    /// Source-path roots (repeatable, comma-separated); `{locale}` and
    /// `${flexlib}` expand. The target's directory is always first.
    /// Java `-compiler.source-path`, alias `-source-path`.
    #[flex(
        compat = "compiler.source-path",
        gnu = "source-path",
        toml = "source-path",
        value_name = "path",
        list
    )]
    pub source_path: Vec<String>,

    /// Locales (repeatable, comma-separated); expands `{locale}` in
    /// paths and loads `locale/<locale>` RB SWCs.
    /// Java `-compiler.locale`, alias `-locale`. Layer merge
    /// replaces (Java plain-layer rule, FLEX-163).
    #[flex(
        compat = "compiler.locale",
        gnu = "locale",
        toml = "locale",
        value_name = "locale",
        list,
        replace
    )]
    pub locale: Vec<String>,

    /// Theme file(s) (repeatable `-theme`); `.css` as extra roots,
    /// `.swc` linked statically; defaults to config `<theme>` entries.
    /// Java `-compiler.theme`, alias `-theme`.
    #[flex(
        compat = "compiler.theme",
        gnu = "theme",
        toml = "theme",
        value_name = "filename",
        list
    )]
    pub theme: Vec<String>,

    /// Extra namespace→manifest mappings (`-namespace+=uri,manifest`),
    /// layered over the config `<namespaces>`.
    /// Java `-compiler.namespaces.namespace`, alias `-namespace`.
    #[flex(
        compat = "compiler.namespaces.namespace",
        gnu = "namespace",
        toml = "namespace",
        value_name = "uri,manifest",
        list
    )]
    pub namespace: Vec<String>,

    /// Extra SWC library paths (Java `-compiler.library-path`, leaf
    /// alias `-library-path`), repeatable.
    #[flex(
        compat = "compiler.library-path",
        gnu = "library-path",
        value_name = "swc-or-dir",
        list
    )]
    pub compiler_library_path: Vec<String>,

    /// Library-path short alias (Java `-l`, alias for
    /// `compiler.library-path`). Recorded; staging reads the long
    /// spelling only (held FLEX-161 pair, see module doc).
    #[flex(
        short = 'l',
        gnu = "l",
        canonical = "compiler.library-path",
        toml = "l",
        value_name = "swc-or-dir",
        list
    )]
    pub l_alias: Vec<String>,

    /// Extern SWCs (type-check only, Java
    /// `-compiler.external-library-path`, leaf alias
    /// `-external-library-path`).
    #[flex(
        compat = "compiler.external-library-path",
        gnu = "external-library-path",
        value_name = "swc-or-dir",
        list
    )]
    pub compiler_external_library_path: Vec<String>,

    /// Services config (Java `-compiler.services+=…`).
    #[flex(compat = "compiler.services", value_name = "filename")]
    pub compiler_services: Vec<String>,
}

impl Paths {
    /// Effective source-path values (both spellings, argv order).
    #[must_use]
    pub fn source_path_values(&self) -> Vec<String> {
        self.source_path.clone()
    }

    /// Effective locale values via `split_multi` over both spellings
    /// (merged in argv order, as Java `cfgLocale` merges).
    #[must_use]
    pub fn locale_values(&self) -> Option<Vec<String>> {
        flex_config::normalize::split_multi(&self.locale)
    }

    /// Locale occurrences from the parsed field; `None` when unset.
    /// The driver normally overrides this fallback with the raw-argv
    /// scan (`scan_locale_occurrences`, which preserves argv
    /// interleave and `+=` flags the fields lose); see
    /// `cli_overrides`.
    #[must_use]
    pub fn locale_occurrences(&self) -> Option<Vec<flex_config::LocaleOccurrence>> {
        let occurrences = flex_config::locale_occurrences_from_raw(&self.locale);
        (!occurrences.is_empty()).then_some(occurrences)
    }
}
