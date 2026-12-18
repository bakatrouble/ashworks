//! Connected-session dispatch for [`crate::fdb::repl::Repl`]: `run` /
//! `connect` entry points, event pumping, execution control,
//! `kill`/`quit` confirmations, and client-side breakpoint/display
//! table commands.
//!
//! Output strings mirror `fdb_en.properties` (SDK 4.16.1): waiting /
//! connected banners from `doRun`, `[trace] ` prefix from
//! `dumpTraceLine`, halt banner from `dumpBreakLine`
//! (`Execution halted, <func>() at <file>:<line>` /
//! `Breakpoint N, ...`), and the yes/no confirmation flow of
//! `yesNoQuery` (`y` confirms, anything else prints
//! `Not confirmed.`).
//!
//! Gated (named, slice 5): player-process launching for
//! `run <url>` / `fdb <url>` — no Flash Player launcher exists in
//! this build, so the target is recorded and the reference banner
//! printed before reporting the gate. Halted-only commands
//! (`print`, `list`, `info locals`, …) print the reference generic
//! unsupported line until DManager variable/frame decoding lands.

use crate::fdb::commands;
use crate::fdb::repl::{Confirm, Repl};
use crate::fdb::session::{
    BindError, FrameInfo, ScriptInfo, Session, SessionEvent, StepKind, Timeouts,
};
use crate::fdb::state::DEBUG_CONNECT_PORT;
use std::time::Duration;

/// How long execution commands wait for the player to halt again
/// (reference waits in `runningLoop` until the next stop event).
const HALT_WAIT: Duration = Duration::from_secs(10);

impl Repl<'_> {
    /// `doRun`: wait-for-player (7935), connect-out (`-p` port), or
    /// launch (gated — see module docs).
    pub(crate) fn do_run(&mut self, args: &[&str]) {
        if self.session.is_some() {
            self.println("Session already in progress");
            return;
        }
        if !args.is_empty() {
            self.state.launch_uri = Some(args.join(" "));
        }
        let timeouts = Timeouts::default();
        let result = if let Some(port) = self.state.connect_port {
            self.println("Trying to connect to Player");
            Session::connect_to(port, timeouts, 4)
        } else if let Some(uri) = self.state.launch_uri.clone() {
            self.println(&format!(
                "Attempting to launch and connect to Player using URL\n{uri}"
            ));
            self.println("Launching a player process is not supported by this build.");
            return;
        } else {
            self.println("Waiting for Player to connect");
            Session::accept_on(crate::fdb::state::DEBUG_PORT, timeouts, 4)
        };
        match result {
            Ok(session) => {
                self.session = Some(session);
                self.state.connected = true;
                if let Some(session) = &self.session {
                    let params = session
                        .params
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if let Some(uri) = params.get("movie") {
                        self.state.launch_uri = Some(uri.clone());
                    }
                }
                self.println("Player connected; session starting.");
                self.wait_for_halt();
                if self.session.is_some() {
                    self.println("Set breakpoints and then type 'continue' to resume the session.");
                }
            }
            Err(BindError::BadVersion) => {
                self.println("Command not supported in this context.");
            }
            Err(BindError::Io(error)) => {
                self.println(&error.to_string());
            }
        }
    }

    /// `doConnect`: record the port (default 7936) then `doRun`.
    pub(crate) fn do_connect(&mut self, args: &[&str]) {
        let port = args
            .first()
            .and_then(|arg| arg.parse::<u16>().ok())
            .unwrap_or(DEBUG_CONNECT_PORT);
        self.state.connect_port = Some(port);
        self.do_run(&[]);
    }

    /// `doKill`: confirm, then terminate the session.
    pub(crate) fn do_kill(&mut self) {
        if self.session.is_none() {
            self.println("The program is not being run.");
            return;
        }
        let _ = write!(self.out, "Kill the program being debugged? (y or n) ");
        self.pending_confirm = Some(Confirm::KillProgram);
    }

    /// Consume a yes/no answer line. Returns true when fdb should
    /// quit (confirmed `quit` with a live session).
    pub(crate) fn answer_confirm(&mut self, confirm: Confirm, line: &str) -> bool {
        let answer = line.trim();
        if answer == "escape" {
            return false;
        }
        if answer != "y" {
            self.println("Not confirmed.");
            return false;
        }
        self.exit_session();
        confirm == Confirm::QuitWithSession
    }

    /// `exitSession`: terminate the player, drop displays, keep
    /// breakpoints for a possible reconnect (reference behaviour).
    pub(crate) fn exit_session(&mut self) {
        if let Some(session) = self.session.take() {
            let _ = session.exit_player();
        }
        self.state.connected = false;
        self.state.displays.clear();
        self.frames.clear();
    }

    /// Drain pending events without blocking (prompt boundary).
    pub(crate) fn pump_events(&mut self) {
        loop {
            let event = match &self.session {
                Some(session) => session.poll_event(),
                None => None,
            };
            let Some(event) = event else { break };
            if !self.handle_event(event) {
                break;
            }
        }
    }

    /// Pump events until the player halts (or the session ends /
    /// the response window expires).
    pub(crate) fn wait_for_halt(&mut self) {
        // Drop the previous halt's frames so the loop below only
        // returns on a *new* break (the halted flag alone is stale
        // until the player echoes InContinue).
        self.frames.clear();
        let deadline = std::time::Instant::now() + HALT_WAIT;
        loop {
            if self.session.is_none() {
                return;
            }
            let halted = self.session.as_ref().is_some_and(Session::is_halted);
            if halted && !self.frames.is_empty() {
                return;
            }
            if std::time::Instant::now() >= deadline {
                self.println("Player did not respond to the command as expected; command aborted.");
                return;
            }
            let event = self
                .session
                .as_ref()
                .and_then(|session| session.next_event_timeout(Duration::from_millis(50)));
            if let Some(event) = event
                && !self.handle_event(event)
            {
                return;
            }
        }
    }

    /// Handle one session event; false when the session is gone.
    pub(crate) fn handle_event(&mut self, event: SessionEvent) -> bool {
        match event {
            SessionEvent::Trace(text) => {
                self.println(&format!("[trace] {text}"));
                true
            }
            SessionEvent::ConsoleError(text) => {
                // dumpFaultLine ConsoleErrorFault format.
                self.println(&format!("[Error] {text}"));
                true
            }
            SessionEvent::Break(frames) => {
                self.frames = frames;
                self.display_frame = 0;
                if let Some(first) = self.frames.first() {
                    // dumpBreakLine's setListingPosition.
                    self.list_module = first.file;
                    self.list_line = first.line;
                }
                self.print_halt_banner();
                self.dump_displays();
                true
            }
            SessionEvent::Script(info) => {
                self.scripts.insert(info.module, info);
                true
            }
            SessionEvent::RemoveScript(module) => {
                self.scripts.remove(&module);
                true
            }
            SessionEvent::Param(name, value) => {
                if name.starts_with("movie") {
                    self.state.launch_uri = Some(value);
                }
                true
            }
            SessionEvent::Exit | SessionEvent::Disconnected => {
                self.session = None;
                self.state.connected = false;
                self.frames.clear();
                self.println("Player session terminated");
                false
            }
            SessionEvent::Continue | SessionEvent::Other(_) => true,
        }
    }

    fn print_halt_banner(&mut self) {
        let Some(frame) = self.frames.first().cloned() else {
            self.println("Execution halted");
            return;
        };
        let hit = self.state.breakpoints.iter().find(|bp| {
            bp.enabled
                && bp
                    .location
                    .rsplit(':')
                    .next()
                    .and_then(|line| line.parse::<u32>().ok())
                    == Some(frame.line)
        });
        if hit.is_some_and(|bp| bp.silent) {
            // `commands` + `silent`: no banner on hit.
            return;
        }
        let reason = hit.map_or_else(
            || "Execution halted".to_string(),
            |bp| format!("Breakpoint {}", bp.number),
        );
        let file = file_label(&self.scripts, &frame);
        let banner = if frame.stack.is_empty() {
            format!("{reason}, {file}:{}", frame.line)
        } else {
            format!("{reason}, {}() at {file}:{}", frame.stack, frame.line)
        };
        self.println(&banner);
    }

    /// `continue` / `step` / `next` / `finish` over the wire.
    pub(crate) fn do_execution_control(&mut self, name: &str) {
        let Some(session) = &self.session else {
            self.no_session();
            return;
        };
        let result = match commands::canonical(name) {
            "continue" => session.continue_execution(),
            "step" => session.step(StepKind::Into),
            "next" => session.step(StepKind::Over),
            "finish" => session.step(StepKind::Out),
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.println(&error.to_string());
            return;
        }
        self.wait_for_halt();
    }

    /// Commands needing a halted player: offline and running-player
    /// states keep their reference messages; halted decoding is
    /// slice 5 (printed gate, never a silent stub).
    pub(crate) fn dispatch_halted_only(&mut self) {
        let Some(session) = &self.session else {
            self.no_session();
            return;
        };
        if session.is_halted() {
            self.println("Command not supported in this context.");
        } else {
            self.println("Command cannot be issued while Player is running");
        }
    }
}

impl Repl<'_> {
    pub(crate) fn do_client_tables(&mut self, name: &str, args: &[&str]) {
        // `display`/`undisplay` operate on client-side expressions
        // (values still need a session to evaluate; listing is local).
        let rest = args.join(" ");
        match name {
            "display" if !rest.is_empty() => {
                let number = self.state.displays.len() + 1;
                self.state.displays.push(crate::fdb::state::DisplayEntry {
                    number,
                    expression: rest,
                    enabled: true,
                });
            }
            "undisplay" => {
                if args.is_empty() {
                    self.state.displays.clear();
                } else {
                    let remove: Vec<usize> =
                        args.iter().filter_map(|arg| arg.parse().ok()).collect();
                    self.state
                        .displays
                        .retain(|entry| !remove.contains(&entry.number));
                }
            }
            "delete" => {
                if args.contains(&"display") {
                    self.state.displays.clear();
                } else if args.is_empty() {
                    self.state.breakpoints.clear();
                } else {
                    let remove: Vec<usize> =
                        args.iter().filter_map(|arg| arg.parse().ok()).collect();
                    self.state
                        .breakpoints
                        .retain(|entry| !remove.contains(&entry.number));
                }
            }
            "enable" | "disable" => {
                let enabled = name == "enable";
                let numbers: Vec<usize> = args.iter().filter_map(|arg| arg.parse().ok()).collect();
                for bp in &mut self.state.breakpoints {
                    if numbers.is_empty() || numbers.contains(&bp.number) {
                        bp.enabled = enabled;
                    }
                }
                for entry in &mut self.state.displays {
                    if numbers.is_empty() || numbers.contains(&entry.number) {
                        entry.enabled = enabled;
                    }
                }
            }
            _ => self.no_session(),
        }
    }
}

/// Display name for a frame's file: the filename component of the
/// `InScript` `base;package;filename` string, else `#<module>`.
fn file_label(scripts: &std::collections::BTreeMap<u32, ScriptInfo>, frame: &FrameInfo) -> String {
    match scripts.get(&frame.file) {
        Some(info) => {
            let tail = info.name.rsplit(';').next().unwrap_or(&info.name);
            let base = tail.rsplit(['/', '\\']).next().unwrap_or(tail).to_string();
            if base.is_empty() {
                format!("#{}", frame.file)
            } else {
                base
            }
        }
        None => format!("#{}", frame.file),
    }
}
