//! fdb command tables and abbreviation resolution.
//!
//! Port of the `g_commandArray` / `g_infoCommandArray` /
//! `g_showCommandArray` tables and `determineCommand` semantics in
//! `DebugCLI.java` (SDK 4.16.1 `modules/debugger`): prefix match over
//! the table; zero hits ⇒ unknown; exactly one hit, a single-character
//! input, or an exact first hit ⇒ that command (table order breaks
//! ties); otherwise ambiguous, listing every candidate.

/// Result of resolving one input token against a command table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    /// Resolved to the entry at this table index.
    Hit(usize),
    /// No entry starts with the input.
    Unknown,
    /// More than one candidate and no tie-break applies.
    Ambiguous(Vec<String>),
}

/// Resolve `input` against `table` following `determineCommand`:
/// the first entry wins when there is one hit, the input is a single
/// character, or the first hit is an exact match.
#[must_use]
pub fn determine(table: &[&str], input: &str) -> Match {
    if input.is_empty() {
        return Match::Unknown;
    }
    let hits: Vec<usize> = table
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with(input))
        .map(|(index, _)| index)
        .collect();
    match hits.len() {
        0 => Match::Unknown,
        1 => Match::Hit(hits[0]),
        _ if input.chars().count() == 1 || table[hits[0]] == input => Match::Hit(hits[0]),
        _ => Match::Ambiguous(
            hits.iter()
                .map(|&index| (*table[index]).to_string())
                .collect(),
        ),
    }
}

/// Top-level command names, in `g_commandArray` order (order matters:
/// it breaks single-character and exact-first-hit ties).
pub const COMMANDS: &[&str] = &[
    "awatch",
    "break",
    "bt",
    "continue",
    "catch",
    "cf",
    "clear",
    "commands",
    "condition",
    "connect",
    "delete",
    "disable",
    "disassemble",
    "display",
    "directory",
    "down",
    "enable",
    "finish",
    "file",
    "frame",
    "help",
    "halt",
    "handle",
    "home",
    "info",
    "kill",
    "list",
    "next",
    "nexti",
    "mctree",
    "print",
    "pwd",
    "quit",
    "run",
    "rwatch",
    "step",
    "stepi",
    "set",
    "show",
    "source",
    "tutorial",
    "undisplay",
    "up",
    "where",
    "watch",
    "what",
    "viewswf",
    "worker",
];

/// Canonical command name for alias entries: `nexti`/`stepi` alias
/// `next`/`step`, `bt`/`where` alias `info stack`.
#[must_use]
pub fn canonical(name: &str) -> &str {
    match name {
        "nexti" => "next",
        "stepi" => "step",
        "bt" | "where" => "info stack",
        other => other,
    }
}

/// `info` subcommand names (`g_infoCommandArray` order).
pub const INFO_COMMANDS: &[&str] = &[
    "arguments",
    "breakpoints",
    "display",
    "files",
    "functions",
    "handle",
    "locals",
    "stack",
    "scopechain",
    "sources",
    "swfs",
    "targets",
    "variables",
    "workers",
];

/// `show` subcommand names (`g_showCommandArray` order).
pub const SHOW_COMMANDS: &[&str] = &[
    "break",
    "directories",
    "files",
    "functions",
    "locations",
    "memory",
    "net",
    "properties",
    "uri",
    "variable",
];

/// Keywords accepted by `enable` (`g_enableCommandArray`).
pub const ENABLE_KEYWORDS: &[&str] = &["breakpoints", "display", "delete", "once"];

/// Keywords accepted by `disable` (`g_disableCommandArray`).
pub const DISABLE_KEYWORDS: &[&str] = &["display", "breakpoints"];

// DebugCLI.java command ids (CMD_*), kept for traceability with the
// reference table; the Rust dispatch matches on names instead.
pub const CMD_QUIT: u32 = 1;
pub const CMD_CONTINUE: u32 = 2;
pub const CMD_STEP: u32 = 3;
pub const CMD_NEXT: u32 = 4;
pub const CMD_FINISH: u32 = 5;
pub const CMD_BREAK: u32 = 6;
pub const CMD_SET: u32 = 7;
pub const CMD_LIST: u32 = 8;
pub const CMD_PRINT: u32 = 9;
pub const CMD_TUTORIAL: u32 = 10;
pub const CMD_INFO: u32 = 11;
pub const CMD_HOME: u32 = 12;
pub const CMD_RUN: u32 = 13;
pub const CMD_FILE: u32 = 14;
pub const CMD_DELETE: u32 = 15;
pub const CMD_SOURCE: u32 = 16;
pub const CMD_COMMENT: u32 = 17;
pub const CMD_CLEAR: u32 = 18;
pub const CMD_HELP: u32 = 19;
pub const CMD_SHOW: u32 = 20;
pub const CMD_KILL: u32 = 21;
pub const CMD_HANDLE: u32 = 22;
pub const CMD_ENABLE: u32 = 23;
pub const CMD_DISABLE: u32 = 24;
pub const CMD_DISPLAY: u32 = 25;
pub const CMD_UNDISPLAY: u32 = 26;
pub const CMD_COMMANDS: u32 = 27;
pub const CMD_PWD: u32 = 28;
pub const CMD_CF: u32 = 29;
pub const CMD_CONDITION: u32 = 30;
pub const CMD_AWATCH: u32 = 31;
pub const CMD_WATCH: u32 = 32;
pub const CMD_RWATCH: u32 = 33;
pub const CMD_WHAT: u32 = 34;
pub const CMD_DISASSEMBLE: u32 = 35;
pub const CMD_HALT: u32 = 36;
pub const CMD_MCTREE: u32 = 37;
pub const CMD_VIEW_SWF: u32 = 38;
pub const CMD_DOWN: u32 = 39;
pub const CMD_UP: u32 = 40;
pub const CMD_FRAME: u32 = 41;
pub const CMD_DIRECTORY: u32 = 42;
pub const CMD_CATCH: u32 = 43;
pub const CMD_CONNECT: u32 = 44;
pub const CMD_WORKER: u32 = 45;
