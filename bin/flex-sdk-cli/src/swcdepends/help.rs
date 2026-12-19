//! `Mxmlc.processHelp` + `CommandLineConfigurator.usage` for
//! the swcdepends schema: keyword flags (`list`/`advanced`/
//! `details`/`syntax`/`aliases`), TreeSet-sorted listing,
//! `formatText` wrapping (`ConfigurationBuffer.java:1302-1432`),
//! and the en bundle texts (`configuration_en.properties`).

use std::collections::BTreeSet;

use crate::swcdepends::config::{VarInfo, leaf_alias, resolve_alias, var_info, var_infos};
use crate::swcdepends::javahash::java_string_cmp;

pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";
/// `Mxmlc.StartMessage(program=swcdepends)`.
pub const START_MESSAGE: &str = "Apache Flex Compiler (swcdepends)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n";
/// `compiler.CommandLineHelp` suffix on config errors.
pub const HELP_SUFFIX: &str =
    "Use 'swcdepends -help' for information about using the command line.\n";
pub const LOADING_PREFIX: &str = "Loading configuration file ";

const NO_KEYWORDS_MATCHED: &str = "no keywords matched.";
const HELP_KEYWORDS: &str =
    "keywords are 'syntax', 'list', 'advanced', 'aliases', 'details', or a search term";

const SYNTAX: &str = "Usage: swcdepends [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'no-default-arg' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases that make them easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'swcdepends -help list' to list available configuration variables.";

const ADVANCED_SYNTAX: &str = "Usage: swcdepends [configuration options] [default arguments]\n\nConfiguration options may be set on the command line as '-variable=value,value,value' or '-variable value value'. (The number of values required depends on the particular variable.) Boolean options may be enabled with '-variable=true' and disabled with '-variable=false', with '-variable' being shorthand for '-variable=true'. Variables may be cleared by setting '-variable=' with no value following the equals sign.\n\nThe default argument list is equivalent to setting the 'no-default-arg' variable. The special string '--' may be used to terminate processing of named configuration options and to force any remaining values on the command line to be interpreted as default arguments.\n\nIn general, a given variable may only be set once, but a few variables may be set multiple times if noted as 'repeatable' in their description; i.e. '-a=x,y,z' may also be set as '-a=x -a=y -a=z' if 'a' is repeatable. A more useful trait of repeatable variables is that by using the special syntax '-variable+=value,value', the new values set will be appended to the current value, rather than replacing the current value list.\n\nConfiguration variables sometimes have shortened aliases to be easier to type. Hierarchical dotted variable names will automatically have an alias generated for their 'leaf' name, if it is unique.\n\nIf a sequence formatted as ${token} is found in a configuration value, it will be expanded to the value of the token. All Java properties are treated as tokens, but tokens may also be set using '+token=value' on the command line.  Token replacement is limited to simple strings, but may be recursively defined.\n\nFilenames specified on the command line must either be an absolute path or relative to the current directory.\n\nUse 'swcdepends -help list' to list available configuration variables.";

/// `keyword.matches(var)`: the keyword (subject) must fully
/// match the variable name read as a regex — var names contain
/// only `[a-z0-9.-]`, so only `.` is live syntax (any char
/// except a line terminator).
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
    crate::swcdepends::config::STATIC_ALIASES
        .iter()
        .find(|&&(_, v)| v == var)
        .map(|&(a, _)| a.to_string())
}

/// Keyword flag resolution for `usage`
/// (`CommandLineConfigurator.java:400-437`).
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
    let mut new_set: Vec<String> = Vec::new();
    for keyword in keywords {
        match keyword.as_str() {
            "list" => {
                flags.all = true;
                new_set.push("*".to_string());
            }
            "advanced" => {
                flags.advanced = true;
                if keywords.len() == 1 {
                    flags.all = true;
                    new_set.push("*".to_string());
                }
            }
            "details" => flags.details = true,
            "syntax" => flags.syntax = true,
            "aliases" => flags.print_aliases = true,
            other => {
                flags.details = true;
                new_set.push(other.to_string());
            }
        }
    }
    (flags, new_set)
}

fn collect_print_set(flags: &UsageFlags, new_set: &[String]) -> BTreeSet<String> {
    let mut print_set: BTreeSet<String> = BTreeSet::new();
    let infos = var_infos();
    for keyword in new_set {
        let keyword = keyword.to_lowercase();
        for info in &infos {
            let var = info.name;
            let matched = flags.all
                || var.contains(&keyword)
                || info.description.to_lowercase().contains(&keyword)
                || keyword_regex_matches(&keyword, var)
                || reverse_alias(var).is_some_and(|a| a.contains(&keyword));
            if matched && !info.is_hidden() && (flags.advanced || !info.is_advanced()) {
                if flags.print_aliases
                    && let Some(alias) = reverse_alias(var)
                {
                    print_set.insert(alias);
                } else {
                    print_set.insert(var.to_string());
                }
            }
        }
    }
    print_set
}

fn render_entry(out: &mut String, avar: &str, flags: &UsageFlags, print_set_len: usize) {
    use std::fmt::Write as _;
    let resolved = resolve_alias(avar);
    let var = resolved.as_str();
    let Some(info) = var_info(var) else {
        return;
    };
    out.push('-');
    out.push_str(avar);
    if info.arg_count >= 1 && !info.is_bool() {
        for i in 0..usize::try_from(info.arg_count).unwrap_or(0) {
            let _ = write!(out, " <{}>", info.arg_name(i));
        }
    } else if info.arg_count == -1 {
        let mut last = "";
        for i in 0..5 {
            let argname = info.arg_name(i);
            if argname == last {
                out.push_str(" [...]");
                break;
            }
            let _ = write!(out, " [{argname}]");
            last = argname;
        }
    }
    out.push('\n');
    if flags.details {
        render_entry_details(out, avar, var, &info, flags, print_set_len);
    }
}

fn render_entry_details(
    out: &mut String,
    avar: &str,
    var: &str,
    info: &VarInfo,
    flags: &UsageFlags,
    print_set_len: usize,
) {
    let mut desc = String::new();
    if flags.print_aliases {
        if resolve_alias(avar) != avar {
            desc.push_str("full name -");
            desc.push_str(var);
            desc.push('\n');
        }
    } else if let Some(alias) = reverse_alias(var) {
        desc.push_str("alias -");
        desc.push_str(&alias);
        desc.push('\n');
    }
    if var == "help" && print_set_len > 2 {
        desc.push_str(HELP_KEYWORDS);
    } else {
        desc.push_str(info.description);
    }
    let mut flag_strs: Vec<&str> = Vec::new();
    if info.is_advanced() {
        flag_strs.push("advanced");
    }
    if info.allow_multiple() {
        flag_strs.push("repeatable");
    }
    if !flag_strs.is_empty() {
        {
            use std::fmt::Write as _;
            let _ = write!(desc, " ({})", flag_strs.join(", "));
        }
    }
    for line in format_text(&desc, 70) {
        out.push_str("    ");
        out.push_str(&line);
        out.push('\n');
    }
}

/// `CommandLineConfigurator.usage` over `keywords` (already
/// dash-stripped by `processHelp`).
#[must_use]
pub fn usage(keywords: &[String]) -> String {
    let (flags, new_set) = usage_flags(keywords);
    if flags.syntax {
        let text = if flags.advanced {
            ADVANCED_SYNTAX
        } else {
            SYNTAX
        };
        let mut out = String::new();
        for line in format_text(text, 78) {
            out.push_str(&line);
            out.push('\n');
        }
        return out;
    }
    let print_set = collect_print_set(&flags, &new_set);
    if print_set.is_empty() {
        return format!("{NO_KEYWORDS_MATCHED}\n");
    }
    let mut ordered: Vec<&String> = print_set.iter().collect();
    ordered.sort_by(|a, b| java_string_cmp(a, b));
    let mut out = String::new();
    for avar in ordered {
        render_entry(&mut out, avar, &flags, print_set.len());
    }
    out
}

/// `ConfigurationBuffer.formatText` ported literally (the
/// reference wrapping loop).
#[expect(
    clippy::cognitive_complexity,
    reason = "literal port of the reference wrapping loop (ConfigurationBuffer.java:1302-1432)"
)]
#[must_use]
pub fn format_text(input: &str, columns: usize) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let substr = |from: i64, to: i64| -> String {
        chars[usize::try_from(from).unwrap_or(0)..usize::try_from(to).unwrap_or(0)]
            .iter()
            .collect()
    };
    let mut lines: Vec<String> = Vec::new();
    if chars.is_empty() {
        return lines;
    }
    let cols = i64::try_from(columns).unwrap_or(i64::MAX);
    let mut current: i64 = 0;
    let mut line_start: i64 = -1;
    let mut line_end: i64 = -1;
    let mut word_start: i64 = -1;
    let mut start = true;
    let mut preserve = true;
    let len = i64::try_from(chars.len()).unwrap_or(0);
    loop {
        if current < len {
            let ch = chars[usize::try_from(current).unwrap_or(0)];
            let newline = ch == '\n';
            let printable = (preserve && !newline) || !ch.is_whitespace();
            if start {
                if printable {
                    if line_start == -1 {
                        line_start = current;
                    }
                    word_start = current;
                    start = false;
                } else {
                    if newline && line_start != -1 {
                        lines.push(substr(line_start, current));
                        line_start = -1;
                    } else if newline {
                        lines.push(String::new());
                    }
                    current += 1;
                }
            } else {
                preserve = false;
                if printable {
                    current += 1;
                } else {
                    let word_end = current;
                    if line_end == -1 {
                        line_end = current;
                    }
                    if word_end - line_start < cols {
                        if newline {
                            lines.push(substr(line_start, current));
                            line_start = -1;
                            line_end = -1;
                            word_start = -1;
                            start = true;
                            preserve = true;
                            current += 1;
                        } else {
                            start = true;
                            line_end = current;
                        }
                    } else {
                        lines.push(substr(line_start, line_end));
                        line_start = word_start;
                        line_end = -1;
                        word_start = -1;
                        start = true;
                        if newline {
                            preserve = true;
                        }
                    }
                }
            }
        } else {
            if line_start != -1 {
                let word_end = current;
                let effective_end = if line_end == -1 { current } else { line_end };
                if word_end - line_start < cols || word_end == effective_end {
                    lines.push(substr(line_start, word_end));
                } else {
                    lines.push(substr(line_start, effective_end));
                    lines.push(substr(word_start, word_end));
                }
            }
            break;
        }
    }
    lines
}
