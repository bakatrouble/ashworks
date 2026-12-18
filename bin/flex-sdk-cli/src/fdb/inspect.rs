//! Inspection commands for [`crate::fdb::repl::Repl`]: breakpoints
//! (`break`/`clear` wire sends), `print`, scalar `set`, and
//! `info locals/arguments` frame decoding. See `halted.rs` for
//! the shared request/response pump and location parsing.

use crate::fdb::halted::{GATE_EXPRESSION, format_frame_line};
use crate::fdb::protocol::PayloadReader;
use crate::fdb::protocol::ids;
use crate::fdb::repl::Repl;
use crate::fdb::variables;

impl Repl<'_> {
    /// `break [loc]`.
    pub(crate) fn do_break(&mut self, args: &[&str]) {
        if !self.require_halted() {
            return;
        }
        let (module, line) = if args.is_empty() {
            let Some(location) = self.current_location() else {
                self.println("Execution halted");
                return;
            };
            location
        } else {
            let token = args.join(" ");
            let Some(location) = self.parse_location(&token, self.list_module) else {
                return;
            };
            location
        };
        let number = self.state.next_breakpoint_number();
        let location_text = format!("{}:{}", self.module_label(module), line);
        self.state.breakpoints.push(crate::fdb::state::Breakpoint {
            number,
            location: location_text.clone(),
            condition: None,
            commands: Vec::new(),
            enabled: true,
            silent: false,
        });
        let send_result = self.session.as_ref().map_or(
            Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "no session",
            )),
            |s| s.send_set_breakpoints(&[(module, line)]),
        );
        if send_result.is_ok() && self.await_response(&[ids::IN_SET_BREAKPOINT]).is_some() {
            self.println(&format!(
                "Breakpoint {number}: file {}, line {line}",
                self.module_label(module)
            ));
        } else {
            self.state.breakpoints.retain(|bp| bp.number != number);
            self.println("Player did not respond to the command as expected; command aborted.");
        }
    }

    /// `clear [loc]`: remove matching client breakpoints + wire send.
    pub(crate) fn do_clear(&mut self, args: &[&str]) {
        if !self.require_connected() {
            return;
        }
        let target = if args.is_empty() {
            self.current_location()
        } else {
            self.parse_location(&args.join(" "), self.list_module)
        };
        let Some((module, line)) = target else { return };
        let label = format!("{}:{}", self.module_label(module), line);
        self.state.breakpoints.retain(|bp| bp.location != label);
        if let Some(session) = &self.session {
            let _ = session.send_remove_breakpoints(&[(module, line)]);
        }
    }

    /// `print <name>` / `print` / `print $n` (plain names only).
    pub(crate) fn do_print(&mut self, args: &[&str]) {
        if !self.require_halted() {
            return;
        }
        self.repeat_line = Some("print ".to_string() + &args.join(" "));
        let expr = args.join(" ");
        if expr.is_empty() || expr == "$" {
            match self.print_history.last() {
                Some(value) => self.println(&format!("${} = {value}", self.print_history.len())),
                None => self.println("The history is empty"),
            }
            return;
        }
        if let Some(history) = expr.strip_prefix('$')
            && let Ok(index) = history.parse::<usize>()
        {
            return match self.print_history.get(index.wrapping_sub(1)) {
                Some(value) if index >= 1 => self.println(&format!("${index} = {value}")),
                _ => self.println(&format!("History has not yet reached ${index}")),
            };
        }
        if !expr.chars().all(|c| c.is_alphanumeric() || c == '_') {
            // GATE-EXPRESSION: ECMA evaluation over OutCallFunction.
            self.println(GATE_EXPRESSION);
            return;
        }
        let Some(frame) = self.frames.get(self.display_frame).cloned() else {
            self.println("No stack available");
            return;
        };
        let Some(session) = &self.session else { return };
        if session
            .send_get_variable(frame.this_id, &expr, false)
            .is_err()
        {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        }
        let Some(message) = self.await_response(&[ids::IN_GET_VARIABLE]) else {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        };
        let ptr_size = self
            .session
            .as_ref()
            .map_or(4, super::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        let _parent = reader.ptr();
        match variables::decode_variable(&mut reader) {
            Ok(variable) => {
                let formatted = variables::format_value(&variable.value);
                self.print_history.push(formatted.clone());
                self.println(&format!("${} = {formatted}", self.print_history.len()));
            }
            Err(_) => self.println("Expression could not be evaluated."),
        }
    }

    /// Connected scalar `set name = literal` (number/string/boolean).
    pub(crate) fn do_set_var(&mut self, lhs: &str, rhs: &str) {
        let Some(frame) = self.frames.get(self.display_frame).cloned() else {
            self.println("No stack available");
            return;
        };
        let (type_name, value) = variables::scalar_literal(rhs);
        let Some(session) = &self.session else { return };
        let sent = session.send_set_variable(frame.this_id, lhs, type_name, &value);
        if sent.is_err() {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        }
        let want = if type_name == "string" {
            ids::IN_SET_VARIABLE
        } else {
            ids::IN_SET_VARIABLE2
        };
        if self.await_response(&[want]).is_none() {
            self.println("Player did not respond to the command as expected; command aborted.");
        }
    }

    /// `info` subcommands needing the halted session.
    pub(crate) fn do_info_halted(&mut self, sub: &str, args: &[&str]) {
        match sub {
            "sources" | "files" => {
                if !self.require_connected() {
                    return;
                }
                if self.scripts.is_empty() {
                    self.println("No files found");
                    return;
                }
                let mut modules: Vec<u32> = self.scripts.keys().copied().collect();
                modules.sort_unstable();
                for module in modules {
                    let _ = args;
                    if self
                        .scripts
                        .get(&module)
                        .is_some_and(|info| !self.swf_visible(info))
                    {
                        continue;
                    }
                    self.println(&format!("{}#{}", self.module_label(module), module));
                }
            }
            "stack" => {
                if !self.require_halted() {
                    return;
                }
                if self.frames.is_empty() {
                    self.println("No stack available");
                    return;
                }
                let lines: Vec<String> = self
                    .frames
                    .iter()
                    .enumerate()
                    .map(|(index, frame)| format_frame_line(self, index, frame))
                    .collect();
                for line in lines {
                    self.println(&line);
                }
            }
            "locals" | "arguments" | "scopechain" => {
                if !self.require_halted() {
                    return;
                }
                self.do_info_frame_vars(sub);
            }
            "targets" => {
                if !self.require_connected() {
                    return;
                }
                match self.state.launch_uri.clone() {
                    Some(uri) => self.println(&uri),
                    None => self.println("No URI received from Player"),
                }
            }
            "breakpoints" => {
                if self.state.breakpoints.is_empty() {
                    self.println("No breakpoints.");
                    return;
                }
                self.println("Num Type           Disp Enb Address    What");
                for bp in self.state.breakpoints.clone() {
                    let enb = if bp.enabled { "y" } else { "n" };
                    self.println(&format!(
                        "{:3} breakpoint     keep {enb}   -        {}",
                        bp.number, bp.location
                    ));
                }
            }
            "functions" => self.do_info_functions(args),
            "workers" => self.do_info_workers(),
            "handle" => self.print_fault_table(),
            _ => self.dispatch_halted_only(),
        }
    }

    fn do_info_frame_vars(&mut self, sub: &str) {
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
            .map_or(4, super::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        let Ok((args_vars, locals)) = variables::decode_frame_pub(&mut reader) else {
            self.println("Expression could not be evaluated.");
            return;
        };
        let (selected, empty_text) = match sub {
            "arguments" => (args_vars, "no arguments"),
            // scopechain rides the same InFrame section; documented
            // subset: entries after $scopechain are not decoded.
            "scopechain" => (Vec::new(), "no scope chain"),
            _ => (locals, "no locals"),
        };
        if selected.is_empty() {
            self.println(empty_text);
            return;
        }
        for variable in &selected {
            self.println(&variables::format_variable(variable));
        }
    }

    /// `up` / `down` / `frame [n]`.
    pub(crate) fn do_frame_nav(&mut self, name: &str, args: &[&str]) {
        if !self.require_halted() {
            return;
        }
        let depth = self.frames.len();
        if depth == 0 {
            self.println("No stack available");
            return;
        }
        match name {
            "up" => self.display_frame = (self.display_frame + 1).min(depth - 1),
            "down" => self.display_frame = self.display_frame.saturating_sub(1),
            "frame" => {
                if let Some(arg) = args.first()
                    && let Ok(number) = arg.parse::<usize>()
                {
                    if number >= depth {
                        self.println(&format!("Frame number {number} is out of range"));
                        return;
                    }
                    self.display_frame = number;
                } else {
                    self.display_frame = 0;
                }
            }
            _ => {}
        }
        if let Some(frame) = self.frames.get(self.display_frame) {
            self.println(&format_frame_line(self, self.display_frame, frame));
            if let Some(location) = self.current_location() {
                self.list_module = location.0;
                self.list_line = location.1;
            }
        }
    }
    /// `show variable <id> <property>`: raw member fetch.
    pub(crate) fn do_show_variable(&mut self, args: &[&str]) {
        if !self.require_connected_pub() {
            return;
        }
        let (Some(id_text), Some(property)) = (args.first(), args.get(1)) else {
            self.println("Command expected at least one more argument.");
            return;
        };
        let Ok(id) = id_text.parse::<u64>() else {
            self.println("Command argument was string, expected integer.");
            return;
        };
        let Some(session) = &self.session else { return };
        if session.send_get_variable(id, property, false).is_err() {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        }
        let Some(message) = self.await_response(&[ids::IN_GET_VARIABLE]) else {
            self.println("Player did not respond to the command as expected; command aborted.");
            return;
        };
        let ptr_size = self
            .session
            .as_ref()
            .map_or(4, crate::fdb::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        let _parent = reader.ptr();
        match variables::decode_variable(&mut reader) {
            Ok(variable) => {
                self.println(&format!(
                    "{} = {}",
                    variable.name,
                    variables::format_value(&variable.value)
                ));
            }
            Err(_) => self.println("Expression could not be evaluated."),
        }
    }

    /// Auto-display expressions evaluated at every halt (plain
    /// names only; richer expressions are GATE-EXPRESSION).
    pub(crate) fn dump_displays(&mut self) {
        let expressions: Vec<String> = self
            .state
            .displays
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.expression.clone())
            .collect();
        if expressions.is_empty() {
            return;
        }
        let Some(frame) = self.frames.get(self.display_frame).cloned() else {
            return;
        };
        for expr in expressions {
            if !expr.chars().all(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let Some(session) = &self.session else { return };
            if session
                .send_get_variable(frame.this_id, &expr, false)
                .is_err()
            {
                continue;
            }
            let Some(message) = self.await_response(&[ids::IN_GET_VARIABLE]) else {
                continue;
            };
            let ptr_size = self
                .session
                .as_ref()
                .map_or(4, crate::fdb::session::Session::ptr_size);
            let mut reader = PayloadReader::new(&message.payload, ptr_size);
            let _parent = reader.ptr();
            if let Ok(variable) = variables::decode_variable(&mut reader) {
                self.println(&format!(
                    "{} = {}",
                    expr,
                    variables::format_value(&variable.value)
                ));
            }
        }
    }
}
