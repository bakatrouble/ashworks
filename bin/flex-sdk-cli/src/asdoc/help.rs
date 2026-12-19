//! Reference text for `asdoc` (`ASDoc_en.properties`,
//! `configuration_en.properties`): start banners, version line,
//! help suffix, and a shape-faithful `CommandLineConfigurator
//! .usage` over the covered variable set.
//!
//! The usage renderer follows the reference keyword model
//! (`list`/`advanced`/`details`/`syntax`/`aliases` flags plus
//! search terms, hidden variables never match), but descriptions
//! are not wrapped with the `formatText` port and the covered set
//! is the subset this tool models — documented divergence from
//! byte parity (the full Java usage spans every inherited
//! compiler variable).

use std::collections::BTreeSet;

use crate::asdoc::help_vars::{ADVANCED_SYNTAX, SYNTAX, VARS, VarHelp};

/// `VersionInfo.buildMessage` for 4.16.1 (`build 20171115`).
pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";

/// `ASDoc.StartMessage` (`ASDoc_en.properties:21`): banner with a
/// trailing blank line, as on the reference config-error path.
pub const START_MESSAGE: &str = "Apache Flex ASDoc \nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";

/// `Mxmlc.StartMessage(program=asdoc)` for the `-help` path
/// (`Mxmlc.java:751-781` prints this, a blank line, then usage).
pub const HELP_START_MESSAGE: &str = "Apache Flex Compiler (asdoc)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n";

/// `compiler.CommandLineHelp` suffix on config/CLI errors
/// (`compiler_en.properties:22`).
pub const HELP_SUFFIX: &str = "\nUse 'asdoc -help' for information about using the command line.\n";

const NO_KEYWORDS_MATCHED: &str = "no keywords matched.";
const HELP_KEYWORDS: &str =
    "keywords are 'syntax', 'list', 'advanced', 'aliases', 'details', or a search term";

/// `-version` output.
#[must_use]
pub fn version_string() -> String {
    VERSION_LINE.to_string()
}

/// Start message printed to stdout on config errors.
#[must_use]
pub fn start_message() -> String {
    START_MESSAGE.to_string()
}

fn var_help(name: &str) -> Option<&'static VarHelp> {
    VARS.iter().find(|v| v.name == name)
}

/// Keyword flag resolution for `usage` (`CommandLineConfigurator
/// .java:408-440` behavior loop, simplified: no advanced set).
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per usage() mode flag in the reference"
)]
struct UsageFlags {
    all: bool,
    advanced: bool,
    details: bool,
    syntax: bool,
    print_aliases: bool,
}

fn usage_flags(keywords: &[String]) -> (UsageFlags, Vec<String>) {
    let mut flags = UsageFlags::default();
    let mut search: Vec<String> = Vec::new();
    for keyword in keywords {
        match keyword.as_str() {
            "list" => {
                flags.all = true;
                search.push("*".to_string());
            }
            "advanced" => {
                flags.advanced = true;
                if keywords.len() == 1 {
                    flags.all = true;
                    search.push("*".to_string());
                }
            }
            "details" => flags.details = true,
            "syntax" => flags.syntax = true,
            "aliases" => flags.print_aliases = true,
            other => {
                flags.details = true;
                search.push(other.to_string());
            }
        }
    }
    (flags, search)
}

/// `keyword.matches(var)`: the keyword string must fully match
/// the variable name read as a regex (only `.` is live syntax).
fn keyword_regex_matches(keyword: &str, pattern: &str) -> bool {
    let k: Vec<char> = keyword.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    if k.len() != p.len() {
        return false;
    }
    k.iter().zip(&p).all(|(kc, pc)| {
        if *pc == '.' {
            !matches!(kc, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
        } else {
            kc == pc
        }
    })
}

fn collect_print_set(flags: &UsageFlags, search: &[String]) -> BTreeSet<String> {
    let mut print_set: BTreeSet<String> = BTreeSet::new();
    for keyword in search {
        let keyword = keyword.to_lowercase();
        for info in VARS {
            if info.hidden {
                continue;
            }
            let alias_hit = info.leaf.is_some_and(|a| a.contains(&keyword));
            let matched = flags.all
                || info.name.contains(&keyword)
                || info.description.to_lowercase().contains(&keyword)
                || keyword_regex_matches(&keyword, info.name)
                || alias_hit;
            if matched {
                if flags.print_aliases {
                    print_set.insert(info.leaf.unwrap_or(info.name).to_string());
                } else {
                    print_set.insert(info.name.to_string());
                }
            }
        }
    }
    print_set
}

fn display_name(avar: &str) -> (String, Option<&'static VarHelp>) {
    // In aliases mode the set holds leaf names; map back.
    if let Some(info) = var_help(avar) {
        return (avar.to_string(), Some(info));
    }
    if let Some(info) = VARS.iter().find(|v| v.leaf == Some(avar)) {
        return (avar.to_string(), Some(info));
    }
    (avar.to_string(), None)
}

fn render_entry(out: &mut String, avar: &str, flags: &UsageFlags, print_set_len: usize) {
    use std::fmt::Write as _;
    let (display, info) = display_name(avar);
    out.push('-');
    out.push_str(&display);
    let info = info.unwrap_or(&VARS[0]);
    if info.arg_count >= 1 {
        for i in 0..usize::try_from(info.arg_count).unwrap_or(0) {
            let arg = info
                .arg_names
                .get(i)
                .copied()
                .unwrap_or_else(|| info.arg_names.last().copied().unwrap_or_default());
            let _ = write!(out, " <{arg}>");
        }
    } else if info.arg_count == -1 {
        let first = info.arg_names.first().copied().unwrap_or_default();
        let _ = write!(out, " [{first}] [...]");
    }
    out.push('\n');
    if flags.details {
        render_details(out, avar, info, flags, print_set_len);
    }
}

fn render_details(
    out: &mut String,
    avar: &str,
    info: &VarHelp,
    flags: &UsageFlags,
    print_set_len: usize,
) {
    let mut desc = String::new();
    if flags.print_aliases {
        if info.name != avar {
            desc.push_str("full name -");
            desc.push_str(info.name);
            desc.push('\n');
        }
    } else if let Some(alias) = info.leaf {
        desc.push_str("alias -");
        desc.push_str(alias);
        desc.push('\n');
    }
    if info.name == "help" && print_set_len > 2 {
        desc.push_str(HELP_KEYWORDS);
    } else {
        desc.push_str(info.description);
    }
    for line in desc.lines() {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
}

/// `CommandLineConfigurator.usage` over `keywords` (already
/// dash-stripped, deduped; empty becomes `{"help"}` by the caller,
/// mirroring `Mxmlc.processHelp`).
#[must_use]
pub fn usage(keywords: &[String]) -> String {
    let (flags, search) = usage_flags(keywords);
    if flags.syntax {
        return format!(
            "{}\n",
            if flags.advanced {
                ADVANCED_SYNTAX
            } else {
                SYNTAX
            }
        );
    }
    let print_set = collect_print_set(&flags, &search);
    if print_set.is_empty() {
        return format!("{NO_KEYWORDS_MATCHED}\n");
    }
    let mut out = String::new();
    for avar in &print_set {
        render_entry(&mut out, avar, &flags, print_set.len());
    }
    out
}

/// `-help` keyword collection: dash-stripped help values; the
/// empty set becomes `{"help"}` (`Mxmlc.processHelp`,
/// `Mxmlc.java:754-775`).
#[must_use]
pub fn help_keywords(args: &crate::asdoc::args::AsdocArgs) -> Vec<String> {
    let mut keywords: Vec<String> = Vec::new();
    for arg in &args.help_keywords {
        let stripped = arg.trim_start_matches('-').to_string();
        if !stripped.is_empty() && !keywords.contains(&stripped) {
            keywords.push(stripped);
        }
    }
    if keywords.is_empty() {
        keywords.push("help".to_string());
    }
    keywords
}
