//! Help-text assembly: the `Mxmlc.processHelp` +
//! `CommandLineConfigurator.usage` engine over a per-tool
//! data table ([`HelpTable`] of [`HelpEntry`] rows), plus
//! the `ConfigurationBuffer.formatText` wrapping port and a
//! simple option-row renderer for getopt-style tools
//! (`fontswf`). The engine is the shared implementation
//! behind the `digest` and `swcdepends` help surfaces
//! (FLEX-302); per-tool variation (variable schema, alias
//! resolution, ordering, syntax texts) is table data plus
//! the two closures on [`HelpTable`], never forked loops.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt::Write as _;

const NO_KEYWORDS_MATCHED: &str = "no keywords matched.";
const HELP_KEYWORDS: &str =
    "keywords are 'syntax', 'list', 'advanced', 'aliases', 'details', or a search term";

/// One configuration variable's help-table row. Tools build
/// these from their own schema records (arg names already
/// resolved per index by the tool's own rule).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per ConfigurationInfo predicate, mirroring the Java info classes"
)]
pub struct HelpEntry {
    /// Canonical variable name (`digest.rsl-file`).
    pub name: String,
    /// `getVarArgCount`: setter parameter count (`-1` greedy).
    pub arg_count: i32,
    /// Argument names by index (last repeats; see `arg_name`).
    pub arg_names: Vec<String>,
    /// Boolean variable (no `<arg>` rendering).
    pub is_bool: bool,
    /// Hidden variables never match a keyword search.
    pub is_hidden: bool,
    /// Advanced variables require the `advanced` keyword.
    pub is_advanced: bool,
    /// Repeatable variables carry the `(repeatable)` tag.
    pub allow_multiple: bool,
    /// The en-bundle description text.
    pub description: String,
    /// Reverse alias for `-help aliases` display/matching
    /// (the schema's reverse-map winner), when one exists.
    pub reverse_alias: Option<String>,
}

impl HelpEntry {
    /// Argument name at `index`: the tool-resolved name, the
    /// last one past the end, or `""` for nameless variables.
    #[must_use]
    pub fn arg_name(&self, index: usize) -> &str {
        self.arg_names
            .get(index)
            .or_else(|| self.arg_names.last())
            .map_or("", String::as_str)
    }
}

/// A tool's help table plus its two behavioral closures.
pub struct HelpTable<'a> {
    /// Variable rows.
    pub vars: &'a [HelpEntry],
    /// Plain syntax text (`-help syntax`).
    pub syntax: &'a str,
    /// Advanced syntax text (`-help syntax advanced`).
    pub advanced_syntax: &'a str,
    /// The default variable (details get the
    /// `(default variable)` tag), if the schema has one.
    pub default_var: Option<&'a str>,
    /// Entry rendered for aliases that resolve to no known
    /// variable (digest's hidden `signed`; other schemas
    /// render nothing for those).
    pub fallback_entry: Option<&'a HelpEntry>,
    /// Alias resolution: printed name -> canonical name.
    pub resolve: &'a dyn Fn(&str) -> String,
    /// Print ordering over the matched set (lexicographic,
    /// or Java `String.compareTo` where the reference used
    /// its TreeSet).
    pub compare: &'a dyn Fn(&str, &str) -> Ordering,
}

/// Keyword flag resolution for `usage`
/// (`CommandLineConfigurator.java:408-440`).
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

/// `keyword.matches(var)`: the keyword must fully match the
/// variable name read as a regex — variable names contain
/// only `[a-z0-9.-]`, so only `.` is live syntax (any char
/// except a line terminator).
#[must_use]
pub fn keyword_matches(keyword: &str, pattern: &str) -> bool {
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

fn entry_for<'a>(table: &'a HelpTable<'_>, var: &str) -> Option<&'a HelpEntry> {
    table
        .vars
        .iter()
        .find(|entry| entry.name == var)
        .or(table.fallback_entry)
}

fn collect_print_set(
    table: &HelpTable<'_>,
    flags: &UsageFlags,
    new_set: &[String],
) -> BTreeSet<String> {
    let mut print_set: BTreeSet<String> = BTreeSet::new();
    for keyword in new_set {
        let keyword = keyword.to_lowercase();
        for entry in table.vars {
            let var = &entry.name;
            let matched = flags.all
                || var.contains(&keyword)
                || entry.description.to_lowercase().contains(&keyword)
                || keyword_matches(&keyword, var)
                || entry
                    .reverse_alias
                    .as_ref()
                    .is_some_and(|alias| alias.contains(&keyword));
            if matched && !entry.is_hidden && (flags.advanced || !entry.is_advanced) {
                if flags.print_aliases
                    && let Some(alias) = &entry.reverse_alias
                {
                    print_set.insert(alias.clone());
                } else {
                    print_set.insert(var.clone());
                }
            }
        }
    }
    print_set
}

fn render_entry_details(
    out: &mut String,
    table: &HelpTable<'_>,
    avar: &str,
    var: &str,
    entry: &HelpEntry,
    flags: &UsageFlags,
    print_set_len: usize,
) {
    let mut desc = String::new();
    if flags.print_aliases {
        if (table.resolve)(avar) != avar {
            desc.push_str("full name -");
            desc.push_str(var);
            desc.push('\n');
        }
    } else if let Some(alias) = &entry.reverse_alias {
        desc.push_str("alias -");
        desc.push_str(alias);
        desc.push('\n');
    }
    if var == "help" && print_set_len > 2 {
        desc.push_str(HELP_KEYWORDS);
    } else {
        desc.push_str(&entry.description);
    }
    let mut flag_strs: Vec<&str> = Vec::new();
    if entry.is_advanced {
        flag_strs.push("advanced");
    }
    if entry.allow_multiple {
        flag_strs.push("repeatable");
    }
    if !flag_strs.is_empty() {
        let _ = write!(desc, " ({})", flag_strs.join(", "));
    }
    if table.default_var == Some(var) {
        desc.push_str(" (default variable)");
    }
    for line in format_text(&desc, 70) {
        out.push_str("    ");
        out.push_str(&line);
        out.push('\n');
    }
}

fn render_entry(
    out: &mut String,
    table: &HelpTable<'_>,
    avar: &str,
    flags: &UsageFlags,
    print_set_len: usize,
) {
    let resolved = (table.resolve)(avar);
    let var = resolved.as_str();
    let Some(entry) = entry_for(table, var) else {
        return;
    };
    out.push('-');
    out.push_str(avar);
    if entry.arg_count >= 1 && !entry.is_bool {
        for i in 0..usize::try_from(entry.arg_count).unwrap_or(0) {
            let _ = write!(out, " <{}>", entry.arg_name(i));
        }
    } else if entry.arg_count == -1 {
        let mut last = "";
        for i in 0..5 {
            let argname = entry.arg_name(i);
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
        render_entry_details(out, table, avar, var, entry, flags, print_set_len);
    }
}

/// `CommandLineConfigurator.usage` over `keywords` (already
/// dash-stripped by `processHelp`, see
/// [`crate::flags::help_keywords`]).
#[must_use]
pub fn usage(keywords: &[String], table: &HelpTable<'_>) -> String {
    let (flags, new_set) = usage_flags(keywords);
    if flags.syntax {
        let text = if flags.advanced {
            table.advanced_syntax
        } else {
            table.syntax
        };
        let mut out = String::new();
        for line in format_text(text, 78) {
            out.push_str(&line);
            out.push('\n');
        }
        return out;
    }
    let print_set = collect_print_set(table, &flags, &new_set);
    if print_set.is_empty() {
        return format!("{NO_KEYWORDS_MATCHED}\n");
    }
    let mut ordered: Vec<&String> = print_set.iter().collect();
    ordered.sort_by(|a, b| (table.compare)(a, b));
    let mut out = String::new();
    for avar in ordered {
        render_entry(&mut out, table, avar, &flags, print_set.len());
    }
    out
}

/// The full `processHelp` output: start banner, blank line,
/// usage body, trailing newline (`logInfo(start) + println()
/// + println(usage)`).
#[must_use]
pub fn render_help(start_message: &str, keywords: &[String], table: &HelpTable<'_>) -> String {
    format!("{start_message}\n\n{}\n", usage(keywords, table))
}

/// One getopt-style option row for [`render_option_rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionRow {
    /// The option spellings (`-a, -alias`).
    pub spec: &'static str,
    /// The value placeholder (`<name>`), if the option takes one.
    pub metavar: Option<&'static str>,
    /// The description.
    pub help: &'static str,
}

/// Render option rows as the reference getopt help does:
/// two-space indent, the spec (plus metavar) padded to
/// `spec_width`, then `- `. Specs wider than the width get
/// exactly one space (the padding is a minimum).
#[must_use]
pub fn render_option_rows(rows: &[OptionRow], spec_width: usize) -> String {
    let mut out = String::new();
    for row in rows {
        let spec = match row.metavar {
            Some(metavar) => format!("{} {metavar}", row.spec),
            None => row.spec.to_string(),
        };
        let _ = writeln!(out, "  {spec:<spec_width$} - {}", row.help);
    }
    out
}

pub use crate::format_text::format_text;
