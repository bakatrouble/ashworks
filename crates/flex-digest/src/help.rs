//! `Mxmlc.processHelp` + `CommandLineConfigurator.usage` for the
//! digest schema: keyword flag handling (`list`/`advanced`/
//! `details`/`syntax`/`aliases`), TreeSet-sorted variable
//! listing, description wrapping via the `formatText` port
//! (`ConfigurationBuffer.java:1302-1432`), and the en bundle
//! texts (`configuration_en.properties`). The `signed` variable
//! is hidden and never matches; `help`'s own long description is
//! replaced by the short keyword list when more than two
//! entries print.
//!
//! The usage engine itself lives in `flex-cli-kit`
//! (`flex_cli_kit::help`); this module is the digest data
//! table (schema rows, descriptions, syntax texts) plus the
//! alias resolution/comparison closures (FLEX-302).

use flex_cli_kit::help::{HelpEntry, HelpTable};

use crate::config::{DEFAULT_VAR, HELP, VARS, VarInfo, leaf_alias, unalias};

pub use flex_cli_kit::help::format_text;

pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";

/// `DigestTool.StartMessage` + `println` (config-error banner).
pub const DIGEST_START_MESSAGE: &str = "Apache Flex digest \nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";

/// `Mxmlc.StartMessage(program=digest)` (help banner, before the
/// blank line `processHelp` prints).
pub const HELP_START_MESSAGE: &str = "Apache Flex Compiler (digest)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n";

/// `compiler.CommandLineHelp` suffix line (printed after the
/// logger's own trailing blank line).
pub const HELP_SUFFIX: &str = "Use 'digest -help' for information about using the command line.\n";

fn description(var: &str) -> &'static str {
    if var == HELP.name {
        return "For information on command line syntax and descriptions of configuration variables, specify a search string, or one of the following special keywords:\n   syntax   - describe the general syntax of the command line\n   list     - show a list of all basic configuration variables\n   advanced - also match advanced configuration variables\n   aliases  - sort using the short alias for the variable\n   details  - always display the full details for each item\nAny other help keyword provided is used to match a full or partial configuration variable, alias, or text to search for in the description of the configuration variable.\n\nFor example, '-help advanced aliases foo' would show all configuration options (both basic and advanced) containing the text 'foo', sorted by alias name.\n\nIn the description of individual configuration variables, required values are marked with angle brackets, and optional values are marked with square brackets.  The notation [...] is used to indicate that the values are a list of arbitrary length.";
    }
    match var {
        "version" => "display the build version of the program",
        "digest.rsl-file" => "location of the RSL to compute the digest of",
        "digest.swc-path" => "path of the swc file or directory where the digest will be updated",
        _ => "",
    }
}

const SYNTAX: &str = "Usage: digest [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'digest.rsl-file' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases that make them easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'digest -help list' to list available configuration variables.";

const ADVANCED_SYNTAX: &str = "Usage: digest [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value' or '-variable value value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'digest.rsl-file' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases to be easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nIf a sequence formatted as ${token} is found in a configuration value, it will be expanded to the value of the token. All Java properties are treated as tokens, but tokens may also be set using '+token=value' on the command line.  Token replacement is limited to simple strings, but may be recursively defined.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'digest -help list' to list available configuration variables.";

fn entry(info: &VarInfo) -> HelpEntry {
    HelpEntry {
        name: info.name.to_string(),
        arg_count: info.arg_count,
        arg_names: info.arg_names.iter().copied().map(str::to_string).collect(),
        is_bool: info.is_bool,
        is_hidden: info.is_hidden,
        // No digest variable is advanced, so the
        // (advanced || !isAdvanced) gate always passes.
        is_advanced: false,
        allow_multiple: false,
        description: description(info.name).to_string(),
        reverse_alias: leaf_alias(info.name).map(str::to_string),
    }
}

fn table(entries: &[HelpEntry]) -> HelpTable<'_> {
    HelpTable {
        vars: entries,
        syntax: SYNTAX,
        advanced_syntax: ADVANCED_SYNTAX,
        default_var: Some(DEFAULT_VAR),
        // Aliases resolving to no listed variable render
        // with the hidden `signed` row's shape (the
        // pre-kit `unwrap_or(&SIGNED)` fallback).
        fallback_entry: entries.iter().find(|entry| entry.name == "digest.signed"),
        resolve: &|avar: &str| unalias(avar).to_string(),
        compare: &std::cmp::Ord::cmp,
    }
}

/// `CommandLineConfigurator.usage` over `keywords` (already
/// dash-stripped by `processHelp`).
#[must_use]
pub fn usage(keywords: &[String]) -> String {
    let entries: Vec<HelpEntry> = VARS.iter().map(entry).collect();
    flex_cli_kit::help::usage(keywords, &table(&entries))
}

/// The full `processHelp` output (`HELP_START_MESSAGE` +
/// blank line + usage + trailing newline).
#[must_use]
pub fn render(keywords: &[String]) -> String {
    let entries: Vec<HelpEntry> = VARS.iter().map(entry).collect();
    flex_cli_kit::help::render_help(HELP_START_MESSAGE, keywords, &table(&entries))
}
