//! `Mxmlc.processHelp` + `CommandLineConfigurator.usage` for
//! the swcdepends schema: keyword flags (`list`/`advanced`/
//! `details`/`syntax`/`aliases`), TreeSet-sorted listing,
//! `formatText` wrapping (`ConfigurationBuffer.java:1302-1432`),
//! and the en bundle texts (`configuration_en.properties`).
//!
//! The usage engine itself lives in `flex-cli-kit`
//! (`flex_cli_kit::help`); this module is the swcdepends data
//! table (schema rows converted from `config::VarInfo`,
//! reverse aliases, syntax texts) plus the alias
//! resolution / Java-string ordering closures (FLEX-302).

use flex_cli_kit::help::{HelpEntry, HelpTable};

use crate::config::{VarInfo, leaf_alias, resolve_alias, var_info, var_infos};
use crate::javahash::java_string_cmp;

pub use flex_cli_kit::help::format_text;

pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";
/// `Mxmlc.StartMessage(program=swcdepends)`.
pub const START_MESSAGE: &str = "Apache Flex Compiler (swcdepends)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n";
/// `compiler.CommandLineHelp` suffix on config errors.
pub const HELP_SUFFIX: &str =
    "Use 'swcdepends -help' for information about using the command line.\n";
pub const LOADING_PREFIX: &str = "Loading configuration file ";

const SYNTAX: &str = "Usage: swcdepends [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'no-default-arg' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases that make them easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'swcdepends -help list' to list available configuration variables.";

const ADVANCED_SYNTAX: &str = "Usage: swcdepends [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value' or '-variable value value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'no-default-arg' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases to be easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nIf a sequence formatted as ${token} is found in a configuration value, it will be expanded to the value of the token. All Java properties are treated as tokens, but tokens may also be set using '+token=value' on the command line.  Token replacement is limited to simple strings, but may be recursively defined.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'swcdepends -help list' to list available configuration variables.";

/// Reverse alias (`sesaila`): leaf alias preferred, then the
/// static alias (`l`, `o`, ...) — the reference's reverse-map
/// winner for every multi-alias var in this schema.
fn reverse_alias(var: &str) -> Option<String> {
    let info = var_info(var)?;
    // The reference reverse map is a HashMap built by
    // iteration, so for vars with both a static and a leaf
    // alias the winner is hash-bucket dependent: the leaf
    // wins everywhere except compiler.keep-generated-actionscript,
    // where the static `keep` alias wins (verified against
    // `-help advanced aliases list`).
    if var == "compiler.keep-generated-actionscript" {
        return Some("keep".to_string());
    }
    if let Some(leaf) = leaf_alias(info.name) {
        return Some(leaf.to_string());
    }
    crate::config::STATIC_ALIASES
        .iter()
        .find(|&&(_, v)| v == var)
        .map(|&(a, _)| a.to_string())
}

fn entry(info: &VarInfo) -> HelpEntry {
    // Resolve the per-index arg names by the schema's own
    // rule (including the alternating-names special case in
    // `VarInfo::arg_name`) for every index rendering can ask.
    let names = if info.arg_count >= 1 {
        usize::try_from(info.arg_count).unwrap_or(0)
    } else {
        5
    };
    HelpEntry {
        name: info.name.to_string(),
        arg_count: info.arg_count,
        arg_names: (0..names).map(|i| info.arg_name(i).to_string()).collect(),
        is_bool: info.is_bool(),
        is_hidden: info.is_hidden(),
        is_advanced: info.is_advanced(),
        allow_multiple: info.allow_multiple(),
        description: info.description.to_string(),
        reverse_alias: reverse_alias(info.name),
    }
}

fn table(entries: &[HelpEntry]) -> HelpTable<'_> {
    HelpTable {
        vars: entries,
        syntax: SYNTAX,
        advanced_syntax: ADVANCED_SYNTAX,
        default_var: None,
        fallback_entry: None,
        resolve: &|avar: &str| resolve_alias(avar),
        compare: &java_string_cmp,
    }
}

/// `CommandLineConfigurator.usage` over `keywords` (already
/// dash-stripped by `processHelp`).
#[must_use]
pub fn usage(keywords: &[String]) -> String {
    let entries: Vec<HelpEntry> = var_infos().iter().map(entry).collect();
    flex_cli_kit::help::usage(keywords, &table(&entries))
}

/// The full `processHelp` output (`START_MESSAGE` + blank
/// line + usage + trailing newline).
#[must_use]
pub fn render(keywords: &[String]) -> String {
    let entries: Vec<HelpEntry> = var_infos().iter().map(entry).collect();
    flex_cli_kit::help::render_help(START_MESSAGE, keywords, &table(&entries))
}
