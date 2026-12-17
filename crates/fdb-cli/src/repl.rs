//! The `(fdb)` prompt loop and command dispatch.
//!
//! Port of `DebugCLI.process`/`processLine` (SDK 4.16.1): banner
//! already printed by the caller; prompt `(fdb) ` before each
//! keyboard line (never for queued `source`/`.fdbinit`/argv lines);
//! empty keyboard line repeats the last repeatable line
//! (`continue`/`step`/`next`/`finish`/`print`, or `list` itself);
//! `#` lines are comments; all diagnostics go to stdout (the
//! reference `err()` writes to `m_out` deliberately).
//!
//! Commands that need a player session print
//! `Command not valid without a session.` while disconnected —
//! `illegalStateException` in the reference, where the same commands
//! throw `IllegalStateException` before any session exists.
//! Connected-session dispatch lives in `session_repl.rs` (run/
//! connect entry points, event pumping, execution commands).
//! Deviation: the reference keyboard thread prints `[trace]` lines
//! the moment they arrive; this synchronous seam pumps events at
//! prompt/command boundaries instead.

use crate::commands::{self, Match};
use crate::session::{FrameInfo, ScriptInfo, Session};
use crate::state::CliState;
use std::collections::BTreeMap;

/// `illegalStateException` (`fdb_en.properties`).
pub(crate) const NO_SESSION: &str = "Command not valid without a session.";

/// Pending yes/no confirmation (`yesNoQuery`): which question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirm {
    QuitWithSession,
    KillProgram,
}

pub struct Repl<'w> {
    pub(crate) state: CliState,
    pub(crate) out: &'w mut dyn std::fmt::Write,
    pub(crate) repeat_line: Option<String>,
    pub(crate) extra_lines: Vec<String>,
    pub(crate) session: Option<Session>,
    pub(crate) scripts: BTreeMap<u32, ScriptInfo>,
    pub(crate) frames: Vec<FrameInfo>,
    pub(crate) pending_confirm: Option<Confirm>,
}

impl<'w> Repl<'w> {
    pub fn new(state: CliState, out: &'w mut dyn std::fmt::Write) -> Self {
        Self {
            state,
            out,
            repeat_line: None,
            extra_lines: Vec::new(),
            session: None,
            scripts: BTreeMap::new(),
            frames: Vec::new(),
            pending_confirm: None,
        }
    }

    /// Consume the state after the loop (tests / embedding).
    #[must_use]
    pub fn into_state(self) -> CliState {
        self.state
    }

    /// Run queued lines (no prompts), then keyboard lines from
    /// `input` (prompt before each). Stops on `quit` or EOF.
    /// `source`d lines always run next, prompt-free.
    pub fn run_lines(
        &mut self,
        queued: impl Iterator<Item = String>,
        input: &mut dyn Iterator<Item = String>,
    ) {
        let mut queued = queued.peekable();
        loop {
            if !self.extra_lines.is_empty() {
                let line = self.extra_lines.remove(0);
                if self.process_line(&line) {
                    return;
                }
                continue;
            }
            if let Some(line) = queued.next() {
                if self.process_line(&line) {
                    return;
                }
                continue;
            }
            self.pump_events();
            let _ = write!(self.out, "(fdb) ");
            let Some(mut line) = input.next() else { break };
            if let Some(confirm) = self.pending_confirm.take() {
                if self.answer_confirm(confirm, &line) {
                    return;
                }
                continue;
            }
            if line.trim().is_empty()
                && let Some(repeat) = self.repeat_line.clone()
            {
                line = repeat;
            }
            if self.process_line(&line) {
                return;
            }
        }
    }

    /// Process one input line; returns true when `quit` was hit.
    pub fn process_line(&mut self, raw: &str) -> bool {
        if let Some(confirm) = self.pending_confirm.take() {
            return self.answer_confirm(confirm, raw);
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            return false;
        }
        let mut tokens = line.split_whitespace();
        let Some(first) = tokens.next() else {
            return false;
        };
        let args: Vec<&str> = tokens.collect();
        self.repeat_line = None;
        let name = match commands::determine(commands::COMMANDS, first) {
            Match::Hit(index) => commands::COMMANDS[index],
            Match::Unknown => {
                self.println(&format!("Unknown command '{first}', ignoring it"));
                return false;
            }
            Match::Ambiguous(candidates) => {
                // Reference prints the localized prefix (which already
                // embeds the input), a space, the input again, then
                // the candidate list — preserved verbatim.
                self.println(&format!(
                    "Ambiguous command '{first}': {first}{}",
                    candidates.join(", ")
                ));
                return false;
            }
        };
        self.dispatch(commands::canonical(name), &args, line)
    }

    fn dispatch(&mut self, name: &str, args: &[&str], line: &str) -> bool {
        match name {
            "quit" => {
                if self.session.is_some() {
                    // doQuit asks before abandoning a live session.
                    let _ = write!(self.out, "The program is running.  Exit anyway? (y or n) ");
                    self.pending_confirm = Some(Confirm::QuitWithSession);
                    false
                } else {
                    true
                }
            }
            "help" => {
                self.do_help(args);
                false
            }
            "tutorial" => {
                self.println(&crate::help::topic("Tutorial"));
                false
            }
            "pwd" => {
                self.println(&self.state.working_directory.clone());
                false
            }
            "directory" => {
                self.do_directory(args, line);
                false
            }
            "show" => {
                self.do_show(args);
                false
            }
            "set" => {
                self.do_set(line);
                false
            }
            "source" => {
                self.do_source(args);
                false
            }
            "file" => {
                self.state.launch_uri = if args.is_empty() {
                    None
                } else {
                    Some(args.join(" "))
                };
                false
            }
            "run" => {
                self.do_run(args);
                false
            }
            "connect" => {
                self.do_connect(args);
                false
            }
            "kill" => {
                self.do_kill();
                false
            }
            "info" => {
                self.do_info(args);
                false
            }
            "display" | "undisplay" | "delete" | "enable" | "disable" => {
                self.do_client_tables(name, args);
                false
            }
            "continue" | "step" | "next" | "finish" => {
                self.repeat_line = Some(line.to_string());
                self.do_execution_control(name);
                false
            }
            "print" | "list" => {
                if name == "print" {
                    self.repeat_line = Some(line.to_string());
                } else {
                    self.repeat_line = Some("list".to_string());
                }
                self.dispatch_halted_only();
                false
            }
            _ => {
                self.dispatch_halted_only();
                false
            }
        }
    }

    pub(crate) fn println(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }

    pub(crate) fn no_session(&mut self) {
        self.println(NO_SESSION);
    }

    fn do_help(&mut self, args: &[&str]) {
        let mut topic = "help".to_string();
        if let Some(first) = args.first() {
            match commands::determine(commands::COMMANDS, first) {
                Match::Hit(index) => {
                    let name = commands::COMMANDS[index];
                    topic = name.to_string();
                    if name == "info"
                        && let Some(second) = args.get(1)
                    {
                        topic = format!("info {}", sub_name(commands::INFO_COMMANDS, second));
                    } else if name == "show"
                        && let Some(second) = args.get(1)
                    {
                        topic = format!("show {}", sub_name(commands::SHOW_COMMANDS, second));
                    }
                }
                _ => topic = "?".to_string(),
            }
        }
        self.println(&crate::help::topic(&topic));
    }

    fn do_directory(&mut self, args: &[&str], line: &str) {
        if args.is_empty() {
            // Restore defaults: compiled-in dir, then cwd. Offline we
            // only know the cwd half.
            self.state.source_directories.clear();
            let cwd = self.state.working_directory.clone();
            if !cwd.is_empty() {
                self.state.source_directories.push(cwd);
            }
            return;
        }
        let rest = line
            .split_once(char::is_whitespace)
            .map_or("", |(_, rest)| rest)
            .trim();
        let mut position = 0;
        for chunk in rest.split(':') {
            let dir = chunk.trim().trim_matches('"');
            if !dir.is_empty() {
                self.state
                    .source_directories
                    .insert(position, dir.to_string());
                position += 1;
            }
        }
    }

    fn do_show(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println(&crate::help::topic("show"));
            return;
        };
        match commands::determine(commands::SHOW_COMMANDS, first) {
            Match::Hit(index) => match commands::SHOW_COMMANDS[index] {
                "directories" => {
                    self.println("Source directories searched:");
                    for dir in self.state.source_directories.clone() {
                        self.println(&format!("  {dir}"));
                    }
                }
                "properties" => {
                    let lines: Vec<String> = self
                        .state
                        .properties
                        .iter()
                        .map(|(name, value)| format!("{name} = {value}"))
                        .collect();
                    for line in lines {
                        self.println(&line);
                    }
                }
                "memory" => self.println("Used 0 - free 0 - total 0"),
                _ => self.no_session(),
            },
            Match::Unknown | Match::Ambiguous(_) => {
                self.println(&crate::help::topic("show"));
            }
        }
    }

    fn do_set(&mut self, line: &str) {
        let rest = line[3..].trim_start();
        if rest.is_empty() {
            self.println("Set command requires a variable followed by an expression");
            return;
        }
        let Some((lhs, rhs)) = rest.split_once('=') else {
            self.println("Expression must contain '=' operator.");
            return;
        };
        let name = lhs.trim();
        if name.starts_with('$') {
            self.state
                .properties
                .insert(name.to_string(), rhs.trim().to_string());
        }
        // Plain variables evaluate against the player (slice 5); the
        // reference surfaces NotConnectedException silently offline.
    }

    fn do_source(&mut self, args: &[&str]) {
        let Some(name) = args.first() else {
            self.println("'source' command requires pathname of file to source.");
            return;
        };
        match std::fs::read_to_string(name) {
            Ok(text) => {
                let lines: Vec<String> = text.lines().map(ToString::to_string).collect();
                let mut all = lines;
                all.append(&mut self.extra_lines);
                self.extra_lines = all;
            }
            Err(_) => self.println(&format!("{name}: No such file or directory.")),
        }
    }

    fn do_info(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println(&crate::help::topic("info"));
            return;
        };
        match commands::determine(commands::INFO_COMMANDS, first) {
            Match::Hit(index) if commands::INFO_COMMANDS[index] == "display" => {
                if self.state.displays.is_empty() {
                    self.println("No display expressions.");
                } else {
                    for entry in self.state.displays.clone() {
                        self.println(&format!("{}: {}", entry.number, entry.expression));
                    }
                }
            }
            Match::Hit(_) => self.no_session(),
            Match::Unknown | Match::Ambiguous(_) => {
                self.println(&crate::help::topic("info"));
            }
        }
    }
}
fn sub_name(table: &[&str], input: &str) -> String {
    match commands::determine(table, input) {
        Match::Hit(index) => table[index].to_string(),
        _ => "?".to_string(),
    }
}
