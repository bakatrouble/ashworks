//! Help topics, ported from `flex/tools/debugger/cli/DebugCLI.java`
//! (`getHelpTopic`/`doHelp`/`doTutorial`) over the reference
//! `fdbhelp_en.txt` topic file (Apache-2.0, same license; bundled at
//! `assets/fdbhelp_en.txt`).
//!
//! Topic syntax mirrors the reference: sections headed by a `[topic]`
//! line, first/last blank lines of each section stripped. Unknown
//! topics fall back to the `[?]` section.

/// Reference help text (`fdbhelp_en.txt`), bundled verbatim.
const HELP_TEXT: &str = include_str!("../assets/fdbhelp_en.txt");

/// Startup banner lines from `fdb_en.properties` (`about` /
/// `copyright`), with the default build name `development`.
pub const BANNER: &str = "Apache fdb (Flash Player Debugger) [build development]\n\
Copyright 2017 The Apache Software Foundation. All rights reserved.\n";

/// Extract one `[topic]` section from the help text, stripping the
/// section's leading and trailing blank lines (reference behaviour).
/// Falls back to the `[?]` section for unknown topics.
#[must_use]
pub fn topic(name: &str) -> String {
    match section(name) {
        Some(text) => text,
        None => section("?").unwrap_or_default(),
    }
}

fn section(name: &str) -> Option<String> {
    let header = format!("[{name}]");
    let mut lines = HELP_TEXT.lines();
    for line in &mut lines {
        if line.trim() == header {
            break;
        }
    }
    let mut body: Vec<&str> = Vec::new();
    for line in &mut lines {
        if line.trim_start().starts_with('[') && line.trim_end().ends_with(']') {
            break;
        }
        body.push(line);
    }
    if body.is_empty() {
        return None;
    }
    // Strip first and last blank lines (they only delimit sections).
    let start = usize::from(body.first().is_some_and(|line| line.is_empty()));
    let end = if body.last().is_some_and(|line| line.is_empty()) {
        body.len() - 1
    } else {
        body.len()
    };
    if start >= end {
        return Some(String::new());
    }
    Some(body[start..end].join("\n"))
}
