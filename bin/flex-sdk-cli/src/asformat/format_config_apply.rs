//! Applying a parsed formatter config file onto
//! `FormatOptions` (FU18 extraction from `format_config`).

use crate::asformat::format::FormatOptions;

/// One parsed formatter config file: only the applied
/// subset is retained; validated inert options are
/// dropped after parsing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedFormatConfig {
    pub(crate) insert_spaces: Option<bool>,
    pub(crate) tab_size: Option<usize>,
    pub(crate) max_blank_lines: Option<usize>,
    pub(crate) insert_final_new_line: Option<bool>,
    pub(crate) semicolons: Option<crate::asformat::format::Semicolons>,
    pub(crate) insert_space_after_for_semicolon: Option<bool>,
    pub(crate) insert_space_after_control_flow_keywords: Option<bool>,
    pub(crate) insert_space_after_anonymous_function_keyword: Option<bool>,
    pub(crate) insert_space_after_comma: Option<bool>,
    pub(crate) mxml_indent_cdata: Option<bool>,
    pub(crate) write_files: Option<bool>,
    pub(crate) list_files: Option<bool>,
    pub(crate) skip_local: Option<bool>,
}

/// Apply one file's values: a later file replaces an
/// earlier file's value for the same option; mode booleans
/// only ever turn on (the CLI flag merge happens in the
/// caller, mirroring Royale's command-line re-merge).
pub(crate) fn apply_format_config(
    opts: &mut FormatOptions,
    cfg: &ParsedFormatConfig,
    write_files: &mut bool,
    list_files: &mut bool,
) {
    if let Some(value) = cfg.insert_spaces {
        opts.use_spaces = value;
    }
    if let Some(value) = cfg.tab_size {
        opts.tab_size = value;
    }
    if let Some(value) = cfg.max_blank_lines {
        opts.max_blank_lines = value;
    }
    if let Some(value) = cfg.insert_final_new_line {
        opts.insert_final_newline = value;
    }
    if let Some(value) = cfg.semicolons {
        opts.semicolons = value;
    }
    if let Some(value) = cfg.insert_space_after_for_semicolon {
        opts.insert_space_after_for_semicolon = value;
    }
    if let Some(value) = cfg.insert_space_after_control_flow_keywords {
        opts.insert_space_after_control_flow_keywords = value;
    }
    if let Some(value) = cfg.insert_space_after_anonymous_function_keyword {
        opts.insert_space_after_anonymous_function_keyword = value;
    }
    if let Some(value) = cfg.insert_space_after_comma {
        opts.insert_space_after_comma = value;
    }
    if let Some(value) = cfg.mxml_indent_cdata {
        opts.mxml_indent_cdata = value;
    }
    if cfg.write_files == Some(true) {
        *write_files = true;
    }
    if cfg.list_files == Some(true) {
        *list_files = true;
    }
}
