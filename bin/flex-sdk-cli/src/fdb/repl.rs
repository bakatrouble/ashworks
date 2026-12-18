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

use crate::fdb::commands::{self, Match};
use crate::fdb::session::{FrameInfo, ScriptInfo, Session};
use crate::fdb::state::CliState;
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
    /// Frame selected by `up`/`down`/`frame` ($displayframenumber).
    pub(crate) display_frame: usize,
    /// Listing position ($listmodule/$listline).
    pub(crate) list_module: u32,
    pub(crate) list_line: u32,
    /// `print` result history (`$1`, `$2`, …).
    pub(crate) print_history: Vec<String>,
    /// Fault action bits (`handle`/`info handle`).
    pub(crate) faults: std::collections::BTreeMap<String, u32>,
    /// `viewswf` filter (SWF index token), if set.
    pub(crate) view_swf: Option<String>,
    /// Watchpoint transaction tag counter.
    pub(crate) watch_tag: u16,
    /// Breakpoint number collecting `commands` lines, if any.
    pub(crate) pending_commands: Option<usize>,
    /// Catchpoint class names (`*` = pass-all), in set order.
    pub(crate) catchpoints: Vec<String>,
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
            display_frame: 0,
            list_module: 0,
            list_line: 1,
            print_history: Vec::new(),
            faults: crate::fdb::faults::default_faults(),
            view_swf: None,
            watch_tag: 0,
            pending_commands: None,
            catchpoints: Vec::new(),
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
            if self.pending_commands.is_some() {
                let _ = write!(self.out, ">");
            } else {
                let _ = write!(self.out, "(fdb) ");
            }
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
        if self.feed_pending_command(raw) {
            return false;
        }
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
                self.println(&crate::fdb::help::topic("Tutorial"));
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
            _ => self.dispatch_secondary(name, args, line),
        }
    }

    fn dispatch_secondary(&mut self, name: &str, args: &[&str], line: &str) -> bool {
        match name {
            "continue" | "step" | "next" | "finish" => {
                self.repeat_line = Some(line.to_string());
                self.do_execution_control(name);
                false
            }
            "print" => {
                self.repeat_line = Some(line.to_string());
                self.do_print(args);
                false
            }
            "list" => {
                self.repeat_line = Some("list".to_string());
                self.do_list(args);
                false
            }
            "break" => {
                self.do_break(args);
                false
            }
            "clear" => {
                self.do_clear(args);
                false
            }
            "cf" => {
                self.do_cf(args);
                false
            }
            "up" | "down" | "frame" => {
                self.do_frame_nav(name, args);
                false
            }
            "info stack" => {
                self.do_info_halted("stack", args);
                false
            }
            "awatch" | "rwatch" => {
                // No switch case in the reference CLI (commented
                // out): falls through to doUnknown.
                self.println(&format!("Unknown command '{name}', ignoring it"));
                false
            }
            "watch" => {
                self.do_watch(args);
                false
            }
            "catch" => {
                self.do_catch(args);
                false
            }
            "halt" => {
                self.do_halt();
                false
            }
            "home" => {
                self.do_home();
                false
            }
            "handle" => {
                self.do_handle(args);
                false
            }
            "condition" => {
                self.do_condition(args);
                false
            }
            "commands" => {
                self.do_commands(args);
                false
            }
            "viewswf" => {
                self.do_viewswf(args);
                false
            }
            "what" => {
                self.do_what(args);
                false
            }
            "worker" => {
                self.do_worker(args);
                false
            }
            "disassemble" | "mctree" => {
                // AS2-only surfaces (help text: disassembly is
                // ActionScript 2 only; mctree walks AS2 movieclips).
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
}

pub(crate) fn sub_name(table: &[&str], input: &str) -> String {
    match commands::determine(table, input) {
        Match::Hit(index) => table[index].to_string(),
        _ => "?".to_string(),
    }
}
