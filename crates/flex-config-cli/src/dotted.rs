//! Dotted/accepted-extras group (defined once via
//! `#[derive(FlexConfig)]`): non-bool `compiler.*` values, fonts,
//! metadata/licenses and projector flags.

use flex_config_derive::FlexConfig;

/// Accepted dotted extras (fonts, metadata, projector, ...).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct DottedExtras {
    /// Context root (Java `-compiler.context-root`).
    #[flex(compat = "compiler.context-root", value_name = "context-path")]
    pub compiler_context_root: Option<String>,

    /// Local font paths (Java `-compiler.fonts.local-font-paths`).
    #[flex(compat = "compiler.fonts.local-font-paths", value_name = "path")]
    pub compiler_fonts_local_font_paths: Vec<String>,

    /// Language range (Java `-compiler.fonts.languages.language-range`).
    #[flex(
        compat = "compiler.fonts.languages.language-range",
        value_name = "range"
    )]
    pub compiler_fonts_language_range: Option<String>,

    /// AS3 file encoding (Java `-compiler.actionscript-file-encoding`).
    #[flex(compat = "compiler.actionscript-file-encoding", value_name = "string")]
    pub compiler_actionscript_file_encoding: Option<String>,

    /// Minimum supported version (Java `-compiler.minimum-supported-version`).
    #[flex(compat = "compiler.minimum-supported-version", value_name = "string")]
    pub compiler_minimum_supported_version: Option<String>,

    /// MXML minimum supported version (Java `-compiler.mxml.minimum-supported-version`).
    #[flex(
        compat = "compiler.mxml.minimum-supported-version",
        value_name = "string"
    )]
    pub compiler_mxml_minimum_supported_version: Option<String>,

    /// Signature directory (Java `-compiler.signature-directory`).
    #[flex(compat = "compiler.signature-directory", value_name = "dir")]
    pub compiler_signature_directory: Option<String>,

    /// Preloader (Java `-compiler.preloader`).
    #[flex(compat = "compiler.preloader", value_name = "string")]
    pub compiler_preloader: Option<String>,

    /// Defaults CSS files (Java `-compiler.defaults-css-files`).
    #[flex(compat = "compiler.defaults-css-files", value_name = "filename")]
    pub compiler_defaults_css_files: Vec<String>,

    /// Tools locale (Java `-tools-locale`).
    #[flex(compat = "tools-locale", value_name = "locale")]
    pub tools_locale: Option<String>,

    /// Projector (Java `-projector`).
    #[flex(compat = "projector", value_name = "file")]
    pub projector: Option<String>,

    /// Metadata title (Java `-metadata.title`).
    #[flex(compat = "metadata.title", value_name = "text")]
    pub metadata_title: Option<String>,

    /// Metadata creator (Java `-metadata.creator`).
    #[flex(compat = "metadata.creator", value_name = "name")]
    pub metadata_creator: Option<String>,

    /// Metadata publisher (Java `-metadata.publisher`).
    #[flex(compat = "metadata.publisher", value_name = "name")]
    pub metadata_publisher: Option<String>,

    /// Metadata language (Java `-metadata.language`).
    #[flex(compat = "metadata.language", value_name = "code")]
    pub metadata_language: Vec<String>,

    /// Metadata date (Java `-metadata.date`).
    #[flex(compat = "metadata.date", value_name = "text")]
    pub metadata_date: Option<String>,

    /// Metadata description (Java `-metadata.description`).
    #[flex(compat = "metadata.description", value_name = "text")]
    pub metadata_description: Option<String>,

    /// Metadata contributor (Java `-metadata.contributor`).
    #[flex(compat = "metadata.contributor", value_name = "name")]
    pub metadata_contributor: Vec<String>,

    /// Localized title (Java `-metadata.localized-title`).
    #[flex(compat = "metadata.localized-title", value_name = "title,lang")]
    pub metadata_localized_title: Vec<String>,

    /// Localized description (Java `-metadata.localized-description`).
    #[flex(compat = "metadata.localized-description", value_name = "text,lang")]
    pub metadata_localized_description: Vec<String>,

    /// Raw metadata (Java `-raw-metadata`).
    #[flex(compat = "raw-metadata", value_name = "xml")]
    pub raw_metadata: Option<String>,

    /// Licenses (Java `-licenses.license`).
    #[flex(compat = "licenses.license", value_name = "product,serial")]
    pub licenses_license: Vec<String>,
}
