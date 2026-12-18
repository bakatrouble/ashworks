//! Extended command surface: `watch`, `catch`, `halt`, `home`,
//! `handle`/`info handle`, `condition`, `commands`, `viewswf`,
//! `what`, `worker`, `info functions`/`show functions` (text-scan
//! subset, GATE-SWD), `info workers`, `show variable`, plus
//! auto-display evaluation on every halt.
//!
//! Wire shapes: `OutAddWatch2` (ptr, name, word kind, word tag →
//! `InWatch2`), `OutSetExceptionBreakpoint` (string → response),
//! `OutPassAllExceptionsToDebugger` (byte → response),
//! `OutStopDebug` (suspend loop awaiting `InBreakAtExt`).
//! `awatch`/`rwatch` have no switch case in the reference CLI
//! (commented out) and fall through to `doUnknown` — preserved.

use crate::fdb::halted::script_file_name;
use crate::fdb::protocol::PayloadReader;
use crate::fdb::protocol::ids;
use crate::fdb::repl::Repl;

impl Repl<'_> {
    /// `watch <name>` (break-on-write only in the reference).
    pub(crate) fn do_watch(&mut self, args: &[&str]) {
        if !self.require_halted_pub() {
            return;
        }
        let expr = args.join(" ");
        if expr.is_empty() || !expr.chars().all(|c| c.is_alphanumeric() || c == '_') {
            self.println("Command not supported in this context.");
            return;
        }
        let Some(frame) = self.frames.get(self.display_frame).cloned() else {
            self.println("No stack available");
            return;
        };
        self.watch_tag += 1;
        let Some(session) = &self.session else { return };
        let sent = session.send_add_watch2(frame.this_id, &expr, 2, self.watch_tag);
        if sent.is_err() || self.await_response(&[ids::IN_WATCH2]).is_none() {
            self.println(&format!("A watchpoint for '{expr}' could not be set"));
        }
    }

    /// `catch [*|<Class>]`: pass-all or exception breakpoint.
    pub(crate) fn do_catch(&mut self, args: &[&str]) {
        if !self.require_connected_pub() {
            return;
        }
        let Some(target) = args.first() else {
            self.println(GATE);
            return;
        };
        let Some(session) = &self.session else { return };
        if *target == "*" {
            if session.send_pass_all_exceptions(true).is_ok()
                && self
                    .await_response(&[ids::IN_PASS_ALL_EXCEPTIONS])
                    .is_some()
            {
                self.catchpoints.push("*".to_string());
            } else {
                self.println("Player did not respond to the command as expected; command aborted.");
            }
        } else if session.send_set_exception_breakpoint(target).is_ok()
            && self
                .await_response(&[ids::IN_SET_EXCEPTION_BREAKPOINT])
                .is_some()
        {
            self.catchpoints.push((*target).to_string());
        } else {
            self.println("Player did not respond to the command as expected; command aborted.");
        }
    }

    /// `halt`: suspend a running player (`OutStopDebug` loop).
    pub(crate) fn do_halt(&mut self) {
        if self.session.is_none() {
            self.no_session();
            return;
        }
        // Reference prints the attempting line unconditionally.
        self.println("Attempting to suspend Player execution...");
        if self
            .session
            .as_ref()
            .is_some_and(super::session::Session::is_halted)
        {
            self.println("Player stopped");
            return;
        }
        if let Some(session) = &self.session {
            let _ = session.send_simple(ids::OUT_STOP_DEBUG);
        }
        self.wait_for_halt();
        if self
            .session
            .as_ref()
            .is_some_and(super::session::Session::is_halted)
        {
            self.println("Player stopped");
        } else {
            self.println("Player running");
        }
    }

    /// `home`: listing position goes to the halt location (silent).
    pub(crate) fn do_home(&mut self) {
        if !self.require_connected_pub() {
            return;
        }
        match self.current_location_pub() {
            Some((module, line)) => {
                self.list_module = module;
                self.list_line = line;
            }
            None => self.println("current location unknown"),
        }
    }

    /// `condition N [expr]`.
    pub(crate) fn do_condition(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println("Command argument was string, expected integer.");
            return;
        };
        let Ok(number) = first.parse::<usize>() else {
            self.println("Command argument was string, expected integer.");
            return;
        };
        let Some(bp) = self
            .state
            .breakpoints
            .iter_mut()
            .find(|bp| bp.number == number)
        else {
            self.println(&format!("No breakpoint number {number}"));
            return;
        };
        if args.len() > 1 {
            // Stored verbatim; hit-time evaluation is GATE-EXPRESSION.
            bp.condition = Some(args[1..].join(" "));
        } else {
            bp.condition = None;
            self.println(&format!("Breakpoint {number} now unconditional."));
        }
    }

    /// `commands [N]`: begin collecting breakpoint commands.
    pub(crate) fn do_commands(&mut self, args: &[&str]) {
        let number = if let Some(first) = args.first() {
            if let Ok(n) = first.parse::<usize>() {
                n
            } else {
                self.println("Command argument was string, expected integer.");
                return;
            }
        } else {
            self.state
                .properties
                .get("$bpnum")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        };
        let Some(bp) = self
            .state
            .breakpoints
            .iter_mut()
            .find(|bp| bp.number == number)
        else {
            self.println(&format!("No breakpoint number {number}"));
            return;
        };
        bp.commands.clear();
        bp.silent = false;
        self.pending_commands = Some(number);
        self.println(&format!(
            "Type commands for when breakpoint {number} is hit, one per line.\nEnd with a line saying just 'end'."
        ));
    }

    /// Feed one line into a pending `commands` collection.
    /// Returns true when the line was consumed as command data.
    pub(crate) fn feed_pending_command(&mut self, raw: &str) -> bool {
        let Some(number) = self.pending_commands else {
            return false;
        };
        let line = raw.trim();
        if line.eq_ignore_ascii_case("end") {
            self.pending_commands = None;
            return true;
        }
        let Some(bp) = self
            .state
            .breakpoints
            .iter_mut()
            .find(|bp| bp.number == number)
        else {
            self.pending_commands = None;
            return true;
        };
        if bp.commands.is_empty() && !bp.silent && line.eq_ignore_ascii_case("silent") {
            bp.silent = true;
        } else {
            bp.commands.push(line.to_string());
        }
        true
    }

    /// `viewswf [index]`: filter file listings by SWF index.
    pub(crate) fn do_viewswf(&mut self, args: &[&str]) {
        self.view_swf = args.first().map(ToString::to_string);
    }

    /// Whether a script passes the `viewswf` filter.
    pub(crate) fn swf_visible(&self, info: &crate::fdb::session::ScriptInfo) -> bool {
        match &self.view_swf {
            None => true,
            Some(want) => info
                .swf_index
                .is_some_and(|index| index.to_string() == *want),
        }
    }

    /// `what <name>`: local / argument / _global resolution context.
    pub(crate) fn do_what(&mut self, args: &[&str]) {
        if !self.require_halted_pub() {
            return;
        }
        let expr = args.join(" ");
        if expr.is_empty() || !expr.chars().all(|c| c.is_alphanumeric() || c == '_') {
            self.println("Expression could not be evaluated.");
            return;
        }
        let Some(session) = &self.session else { return };
        let depth = u32::try_from(self.display_frame).unwrap_or(u32::MAX);
        if session.send_get_frame(depth).is_err() {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        }
        let Some(message) = self.await_response(&[ids::IN_FRAME]) else {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        };
        let ptr_size = self
            .session
            .as_ref()
            .map_or(4, crate::fdb::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        match crate::fdb::variables::decode_frame_pub(&mut reader) {
            Ok((arguments, locals)) => {
                if locals.iter().any(|v| v.name == expr) {
                    self.println("local");
                } else if arguments.iter().any(|v| v.name == expr) {
                    self.println("argument");
                } else {
                    self.println("_global");
                }
            }
            Err(_) => self.println("Expression could not be evaluated."),
        }
    }

    /// `worker <n>`: only the main thread exists in this build's
    /// session model (isolate decode is GATE-LIVE-PLAYER).
    pub(crate) fn do_worker(&mut self, args: &[&str]) {
        if !self.require_connected_pub() {
            return;
        }
        match args.first().and_then(|arg| arg.parse::<u32>().ok()) {
            Some(0) | None => {}
            Some(_) => self.println(GATE),
        }
    }

    /// `info workers`: main thread line (reference format).
    pub(crate) fn do_info_workers(&mut self) {
        if !self.require_connected_pub() {
            return;
        }
        let suspended = self
            .session
            .as_ref()
            .is_some_and(crate::fdb::session::Session::is_halted);
        let status = if suspended {
            "Suspended (Active)"
        } else {
            "Running (Active)"
        };
        self.println(&format!("Main Thread 0 - {status}"));
    }

    /// `info functions` / `show functions` (GATE-SWD text scan).
    pub(crate) fn do_info_functions(&mut self, args: &[&str]) {
        if !self.require_connected_pub() {
            return;
        }
        let modules: Vec<u32> = if let Some(token) = args.first() {
            if *token == "." {
                vec![self.list_module]
            } else {
                match self.resolve_file_pub(token) {
                    Some(module) => vec![module],
                    None => return,
                }
            }
        } else {
            let mut modules: Vec<u32> = self.scripts.keys().copied().collect();
            modules.sort_unstable();
            modules
        };
        let mut printed = false;
        for module in modules {
            let Some(info) = self.scripts.get(&module) else {
                continue;
            };
            if !self.swf_visible(info) {
                continue;
            }
            let mut functions: Vec<(String, u32)> = Vec::new();
            for (index, line) in info.text.lines().enumerate() {
                let trimmed = line.trim_start();
                if let Some(rest) = trimmed.strip_prefix("function ")
                    && let Some(name) = rest
                        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .next()
                    && !name.is_empty()
                {
                    functions.push((
                        name.to_string(),
                        u32::try_from(index + 1).unwrap_or(u32::MAX),
                    ));
                }
            }
            if functions.is_empty() {
                continue;
            }
            printed = true;
            functions.sort();
            self.println(&format!(
                "Functions in {}#{}",
                script_file_name(info),
                module
            ));
            for (name, line) in functions {
                self.println(&format!(" {name} {line}"));
            }
        }
        if !printed {
            self.println("No functions found");
        }
    }

    pub(crate) fn require_connected_pub(&mut self) -> bool {
        if self.session.is_none() {
            self.no_session();
            false
        } else {
            true
        }
    }

    pub(crate) fn require_halted_pub(&mut self) -> bool {
        if self.session.is_none() {
            self.no_session();
            false
        } else if self
            .session
            .as_ref()
            .is_some_and(super::session::Session::is_halted)
        {
            true
        } else {
            self.println("Command cannot be issued while Player is running");
            false
        }
    }

    pub(crate) fn current_location_pub(&self) -> Option<(u32, u32)> {
        self.frames
            .get(self.display_frame)
            .map(|frame| (frame.file, frame.line))
    }
}

const GATE: &str = "Command not supported in this context.";
