//! `compc`-only include roots (defined once via
//! `#[derive(FlexConfig)]`): Java `-include-classes` /
//! `-include-sources` / `-include-namespaces` /
//! `-include-resource-bundles` / `-include-file`
//! (`CompcConfiguration.java`, infinite-list `ConfigurationInfo`
//! with `allowMultiple`); the covered Rust subset reads each
//! occurrence as an optional single value (`num_args = "0..=1"`,
//! bare accepts) with the `-ic`/`-is`/`-in`/`-ir`/`-if` aliases
//! (`CompcConfiguration.getAliases`). Comma lists expand at
//! conversion except `-include-file` pairs, which stay raw.

use flex_config_derive::FlexConfig;

/// SWC roots to include.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Include {
    /// Classes to include (Java `-include-classes`, alias `-ic`).
    #[flex(
        compat = "include-classes",
        gnu = "ic",
        value_name = "class",
        num_args = "0..=1"
    )]
    pub classes: Vec<String>,

    /// Source directories (Java `-include-sources`, alias `-is`).
    #[flex(
        compat = "include-sources",
        gnu = "is",
        value_name = "path",
        num_args = "0..=1"
    )]
    pub sources: Vec<String>,

    /// Namespace URIs to include (Java `-include-namespaces`, alias `-in`).
    #[flex(
        compat = "include-namespaces",
        gnu = "in",
        value_name = "uri",
        num_args = "0..=1"
    )]
    pub namespace_uris: Vec<String>,

    /// Resource bundles to include (Java `-include-resource-bundles`, alias `-ir`).
    #[flex(
        compat = "include-resource-bundles",
        gnu = "ir",
        value_name = "bundle",
        num_args = "0..=1"
    )]
    pub resource_bundles: Vec<String>,

    /// Extra files to embed (`name,path` pairs; Java `-include-file`, alias `-if`).
    #[flex(
        compat = "include-file",
        gnu = "if",
        value_name = "name,path",
        num_args = "0..=1"
    )]
    pub files: Vec<String>,
}
