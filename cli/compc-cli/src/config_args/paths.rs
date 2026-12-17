//! `compc` library/source paths (defined once via
//! `#[derive(FlexConfig)]`). Each variable is ONE field with a
//! dotted primary spelling and its prefix-less alias (both
//! spellings append in argv order; comma lists expand at
//! conversion, namespace pairs stay raw). This diverges from
//! `mxmlc`'s `Paths`, where each spelling is a separate field
//! with single-value arity (`-library-path` alone even rejects
//! there) and resolved accessors merge them main-first /
//! short-wins — so this group stays per-consumer (see
//! `docs/workflow/config-crate.md`).

use flex_config_derive::FlexConfig;

/// Library paths, source paths, namespaces, and locales.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryPaths {
    /// SWCs forced into the output (Java `-compiler.include-libraries`).
    #[flex(
        compat = "compiler.include-libraries",
        gnu = "include-libraries",
        value_name = "library",
        num_args = "0..=1"
    )]
    pub include_libraries: Vec<String>,

    /// Extern SWCs (Java `-compiler.external-library-path`).
    #[flex(
        compat = "compiler.external-library-path",
        gnu = "external-library-path",
        value_name = "swc-or-dir",
        num_args = "0..=1"
    )]
    pub external_library_path: Vec<String>,

    /// Library paths (Java `-compiler.library-path`).
    #[flex(
        compat = "compiler.library-path",
        gnu = "library-path",
        value_name = "swc-or-dir",
        num_args = "0..=1"
    )]
    pub library_path: Vec<String>,

    /// Namespace mappings (`uri,manifest`; Java `-compiler.namespaces.namespace`).
    #[flex(
        compat = "compiler.namespaces.namespace",
        gnu = "namespace",
        value_name = "uri,manifest",
        num_args = "0..=1"
    )]
    pub namespaces: Vec<String>,

    /// Source-path roots (Java `-compiler.source-path`).
    #[flex(
        compat = "compiler.source-path",
        gnu = "source-path",
        value_name = "path",
        num_args = "0..=1"
    )]
    pub source_path: Vec<String>,

    /// Locales (Java `-compiler.locale`). Layer merge replaces
    /// (Java plain-layer rule, FLEX-163).
    #[flex(
        compat = "compiler.locale",
        gnu = "locale",
        value_name = "locale",
        num_args = "0..=1",
        replace
    )]
    pub locale: Vec<String>,

    /// Metadata to keep (Java `-compiler.keep-as3-metadata`).
    #[flex(
        compat = "compiler.keep-as3-metadata",
        gnu = "keep-as3-metadata",
        value_name = "name",
        num_args = "0..=1"
    )]
    pub keep_as3_metadata: Vec<String>,
}
