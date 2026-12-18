//! Halted-player commands: `list`, `cf`, `break`/`clear`, `print`,
//! `set` (scalar subset), `info locals/arguments/sources/files/
//! stack/targets`, `show uri/net/break`, frame navigation.
//!
//! Wire shapes ported from `PlayerSession` (SDK 4.16.1):
//! `OutSetBreakpoints` (count + packed locations, awaits
//! `InSetBreakpoint`), `OutRemoveBreakpoints` (fire-and-forget),
//! `OutGetVariable` (ptr, name, flags → `InGetVariable` atoms),
//! `OutGetFrame` (depth → `InFrame`), `OutSetVariable`
//! (ptr, name, typeName, value). Display formats ported from
//! `DebugCLI`/`ExpressionCache` (`appendSource` markers,
//! `createdBreakpoint`, `$n = value` print history).
//!
//! Named gates (never silent stubs):
//! - `GATE-SWD`: function tables (`info functions`, `list <func>`,
//!   breakpoint offsets) come from fetching SWF/SWD
//!   (`OutGetSwf`/`OutGetSwd` + `DSwfInfo.parseSwfSwd`). We scan
//!   `InScript` text for function lines as a documented subset and
//!   print `<unknown>` offsets.
//! - `GATE-EXPRESSION`: full ECMA expression evaluation (`print
//!   a.b.c`, arithmetic, ...) is the Java `expression/` subsystem
//!   over `OutCallFunction`; plain variable names and `$n` history
//!   are implemented, richer expressions print the gate line.

use crate::fdb::protocol::Message;
use crate::fdb::repl::Repl;
use crate::fdb::session::{ScriptInfo, SessionEvent};
use std::time::Duration;

pub(crate) const GATE_EXPRESSION: &str = "Command not supported in this context.";

impl Repl<'_> {
    /// Pump events until a raw player message with one of `wants`
    /// arrives as `Other` (request/response correlation, reference
    /// `simpleRequestResponseMessage` counter pattern).
    pub(crate) fn await_response(&mut self, wants: &[u32]) -> Option<Message> {
        let timeout = self
            .session
            .as_ref()
            .map_or(Duration::from_millis(1500), |s| s.timeouts.get_var);
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if self.session.is_none() || std::time::Instant::now() >= deadline {
                return None;
            }
            let event = self
                .session
                .as_ref()
                .and_then(|s| s.next_event_timeout(Duration::from_millis(50)));
            if let Some(event) = event {
                if let SessionEvent::Other(message) = &event
                    && wants.contains(&message.command)
                {
                    return Some(message.clone());
                }
                if !self.handle_event(event) {
                    return None;
                }
            }
        }
    }

    fn halted_check(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(crate::fdb::session::Session::is_halted)
    }

    /// Current frame's (file, line), if halted with frames.
    pub(crate) fn current_location(&self) -> Option<(u32, u32)> {
        self.frames
            .get(self.display_frame)
            .map(|frame| (frame.file, frame.line))
    }

    /// Filename label for a module (shared with the halt banner).
    pub(crate) fn module_label(&self, module: u32) -> String {
        match self.scripts.get(&module) {
            Some(info) => script_file_name(info),
            None => format!("#{module}"),
        }
    }

    /// Resolve a file token (`#n`, filename, unambiguous abbreviation).
    pub(crate) fn resolve_file_pub(&mut self, token: &str) -> Option<u32> {
        if let Some(number) = token.strip_prefix('#')
            && let Ok(module) = number.parse::<u32>()
        {
            return Some(module);
        }
        let mut hits: Vec<(u32, String)> = self
            .scripts
            .values()
            .filter(|info| {
                if !self.swf_visible(info) {
                    return false;
                }
                let name = script_file_name(info);
                name == token || name.starts_with(token) || name.contains(token)
            })
            .map(|info| (info.module, script_file_name(info)))
            .collect();
        hits.sort_by_key(|(module, _)| *module);
        match hits.len() {
            0 => {
                self.println(&format!("No match for file '{token}'."));
                None
            }
            1 => Some(hits[0].0),
            _ => {
                self.println("Ambiguous matching file names:");
                for (module, name) in hits {
                    self.println(&format!("  {name}#{module}"));
                }
                None
            }
        }
    }

    /// Line of `function <name>` in a script's text (GATE-SWD subset).
    fn function_line(&self, module: u32, func: &str) -> Option<u32> {
        let info = self.scripts.get(&module)?;
        for (index, line) in info.text.lines().enumerate() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("function ")
                && rest.starts_with(func)
            {
                return Some(u32::try_from(index + 1).unwrap_or(u32::MAX));
            }
        }
        None
    }

    /// Parse a location token: `line | func | file | file:line |
    /// file:func | #n[:line|func]`. `None` after printing the error.
    pub(crate) fn parse_location(
        &mut self,
        token: &str,
        default_module: u32,
    ) -> Option<(u32, u32)> {
        if let Ok(line) = token.parse::<u32>() {
            return Some((default_module, line));
        }
        let (file_part, tail) = match token.split_once(':') {
            Some((file, tail)) => (file, Some(tail)),
            None => (token, None),
        };
        let module = if file_part == token && !token.starts_with('#') && !looks_like_file(token) {
            default_module
        } else {
            self.resolve_file_pub(file_part)?
        };
        let line = if let Some(tail) = tail {
            if let Ok(line) = tail.parse::<u32>() {
                line
            } else {
                self.function_line(module, tail)?
            }
        } else if module == default_module && !looks_like_file(token) {
            // Bare function name in the current file.
            self.function_line(module, token).unwrap_or(1)
        } else {
            1
        };
        Some((module, line))
    }

    /// `list [loc] [line2]`: windowed source dump (doList math).
    pub(crate) fn do_list(&mut self, args: &[&str]) {
        if !self.require_halted() {
            return;
        }
        self.repeat_line = Some("list".to_string());
        let listsize: i64 = self
            .state
            .properties
            .get("$listsize")
            .and_then(|v| v.parse().ok())
            .unwrap_or(10)
            .max(1);
        let mut module = self.list_module;
        let mut line1 = i64::from(self.list_line);
        let mut line2 = line1;
        let mut has_range = false;
        if let Some(first) = args.first() {
            if *first == "-" {
                line1 -= 2 * listsize;
                line2 = line1;
            } else {
                let Some((found_module, found_line)) = self.parse_location(first, module) else {
                    return;
                };
                module = found_module;
                line1 = i64::from(found_line);
                line2 = line1;
                if let Some(second) = args.get(1)
                    && let Ok(end) = second.parse::<u32>()
                {
                    line2 = i64::from(end);
                    has_range = true;
                }
            }
        }
        let Some(info) = self.scripts.get(&module).cloned() else {
            self.println("No files found");
            return;
        };
        let source_lines: Vec<&str> = info.text.lines().collect();
        let total = i64::try_from(source_lines.len()).unwrap_or(i64::MAX);
        if total == 0 {
            self.println(
                "Source file not found.  Use the \"directory\" command to specify its location.",
            );
            return;
        }
        if !has_range {
            let half = listsize / 2;
            line2 = line1 + half - 1;
            line1 -= listsize - half;
        }
        if line1 < 1 {
            line2 += 1 - line1;
            line1 = 1;
        }
        if line2 > total {
            line2 = total;
        }
        if line1 > line2 {
            self.println(&format!(
                "Line number {line1} is out of range.  File #{module} has only {total} lines."
            ));
            return;
        }
        let (cur_file, cur_line) = self.current_location().unwrap_or((module, 0));
        for number in line1..=line2 {
            let text = source_lines[usize::try_from(number - 1).unwrap_or(0)];
            let mark = if module == cur_file && number == i64::from(cur_line) {
                '='
            } else {
                ' '
            };
            let number_text = number.to_string();
            let padding = 6usize.saturating_sub(number_text.len());
            self.println(&format!("{mark}{number_text}{:padding$}{text}", ""));
        }
        let odd_adjust: i64 = if listsize.rem_euclid(2) == 0 { 1 } else { 2 };
        let half = listsize / 2;
        self.list_module = module;
        self.list_line = u32::try_from((line2 + half + odd_adjust).max(1)).unwrap_or(u32::MAX);
    }

    /// `cf [file]`.
    pub(crate) fn do_cf(&mut self, args: &[&str]) {
        if !self.require_connected() {
            return;
        }
        if let Some(token) = args.first() {
            match self.resolve_file_pub(token) {
                Some(module) => {
                    self.list_module = module;
                    self.list_line = 1;
                }
                None => return,
            }
        }
        if self.scripts.is_empty() {
            self.println("No files found");
            return;
        }
        let name = self.module_label(self.list_module);
        self.println(&format!("{name}:{}", self.list_line));
    }

    /// `show` subcommands needing the session.
    pub(crate) fn do_show_halted(&mut self, sub: &str, args: &[&str]) {
        match sub {
            "uri" => {
                if !self.require_connected() {
                    return;
                }
                match self.state.launch_uri.clone() {
                    Some(uri) => self.println(&uri),
                    None => self.println("No URI received from Player"),
                }
            }
            "net" => match &self.session {
                Some(session) => {
                    self.println(&format!(
                        "Messages sent: {}, received: {}",
                        session
                            .messages_sent
                            .load(std::sync::atomic::Ordering::SeqCst),
                        session
                            .messages_received
                            .load(std::sync::atomic::Ordering::SeqCst)
                    ));
                }
                None => self.no_session(),
            },
            "break" | "locations" => {
                self.do_info_halted("breakpoints", &[]);
            }
            "variable" => self.do_show_variable(args),
            "functions" => self.do_info_functions(args),
            _ => {
                if self.session.is_none() {
                    self.no_session();
                } else {
                    self.println(GATE_EXPRESSION);
                }
            }
        }
    }

    pub(crate) fn require_connected(&mut self) -> bool {
        if self.session.is_none() {
            self.no_session();
            false
        } else {
            true
        }
    }

    pub(crate) fn require_halted(&mut self) -> bool {
        if self.session.is_none() {
            self.no_session();
            return false;
        }
        if self.halted_check() {
            return true;
        }
        // Reference `waitTilHalted`: halted-only commands suspend a
        // running player (`OutStopDebug` loop) instead of erroring.
        if let Some(session) = &self.session {
            let _ = session.send_simple(crate::fdb::protocol::ids::OUT_STOP_DEBUG);
        }
        self.wait_for_halt();
        if self.halted_check() {
            true
        } else {
            self.println("Command cannot be issued while Player is running");
            false
        }
    }
}

/// Filename component of an `InScript` name (`base;package;file`).
pub(crate) fn script_file_name(info: &ScriptInfo) -> String {
    let tail = info.name.rsplit(';').next().unwrap_or(&info.name);
    tail.rsplit(['/', '\\']).next().unwrap_or(tail).to_string()
}

fn looks_like_file(token: &str) -> bool {
    token.contains('.') || token.contains('/') || token.contains('\\') || token.starts_with('#')
}

/// `#<n> func() at file#id:line` frame line (appendFrameInfo subset:
/// no this/args rendering — see `info arguments`).
pub(crate) fn format_frame_line(
    repl: &Repl<'_>,
    index: usize,
    frame: &crate::fdb::session::FrameInfo,
) -> String {
    let func = extract_function_name(&frame.stack);
    let file = repl.module_label(frame.file);
    match func {
        Some(func) if !func.is_empty() => {
            format!(
                "#{index:3} {func}() at {file}#{}:{}",
                frame.file, frame.line
            )
        }
        _ => format!("#{index:3} {file}#{}:{}", frame.file, frame.line),
    }
}

/// Strip `(args)` and leading `pkg::` from a call signature.
fn extract_function_name(sig: &str) -> Option<String> {
    if sig.is_empty() {
        return None;
    }
    let before_paren = sig.split('(').next().unwrap_or(sig);
    let name = before_paren
        .rsplit("::")
        .next()
        .unwrap_or(before_paren)
        .trim()
        .to_string();
    Some(name)
}
