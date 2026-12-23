//! Session-event handling for `flex debug --ws`:
//! converting DJAPI [`SessionEvent`]s to wire events and the
//! request/response pump (`await_response`, `wait_for_halt`)
//! mirroring the REPL discipline.

use std::time::{Duration, Instant};

use crate::protocol::Message;
use crate::protocol::ids;
use crate::session::{Session, SessionEvent};
use crate::ws_handler::Handler;
use serde_json::Value;

use crate::ws_params::{AttachParams, LaunchParams};
use crate::ws_types::{ErrorPayload, EventName, EventPayload, Method, RequestEnvelope};

impl Handler {
    /// Handle one inbound text frame; returns the response
    /// frame text when one is owed (events accumulate in the
    /// outbox for the server to flush first).
    ///
    /// Debug session channel: requests in, responses and
    /// events out, one session per connection.
    /// @channel debug /
    /// @receive Request: $RequestEnvelope "One debug request (launch/attach, breakpoints, continue/step/halt, stack, variables, evaluate, setVariable, quit)"
    /// @send Response: $ResponseEnvelope "Correlated request result or error"
    /// @send Event: $EventEnvelope "Unsolicited session event (trace, breakpoint.hit, player.connected, ...)"
    /// @ws-query token: String optional "Optional auth token (required when the server is started with one)"
    /// @ws-query lastSeq: u64 optional "Replay buffered events with seq greater than this after reconnect"
    /// @ws-header authorization: String optional "Bearer token alternative to the token query parameter"
    pub fn handle_text(&mut self, text: &str) -> Option<String> {
        let value: Value = match serde_json::from_str(text) {
            Ok(value) => value,
            Err(error) => {
                self.emit(
                    EventName::Error,
                    EventPayload::Error(ErrorPayload::new(
                        "invalid_request",
                        format!("malformed JSON: {error}"),
                    )),
                );
                return None;
            }
        };
        if value.get("type").and_then(Value::as_str) != Some("request") {
            self.emit(
                EventName::Error,
                EventPayload::Error(ErrorPayload::new(
                    "invalid_request",
                    "frame type must be \"request\"",
                )),
            );
            return None;
        }
        let Some(id) = value.get("id").and_then(Value::as_u64) else {
            self.emit(
                EventName::Error,
                EventPayload::Error(ErrorPayload::new(
                    "invalid_request",
                    "request id must be an unsigned integer",
                )),
            );
            return None;
        };
        let Some(method_name) = value.get("method").and_then(Value::as_str) else {
            self.emit(
                EventName::Error,
                EventPayload::Error(ErrorPayload::new(
                    "invalid_request",
                    "request method must be a string",
                )),
            );
            return None;
        };
        let Some(method) = Method::from_wire(method_name) else {
            return Some(
                serde_json::json!({
                    "type": "response",
                    "id": id,
                    "method": method_name,
                    "error": {
                        "code": "unknown_method",
                        "message": format!("unknown method '{method_name}'"),
                    },
                })
                .to_string(),
            );
        };
        let params_value = value.get("params").cloned().unwrap_or(Value::Null);
        let _envelope: RequestEnvelope = match serde_json::from_value(value) {
            Ok(envelope) => envelope,
            Err(error) => {
                let response = crate::ws_types::ResponseEnvelope::err(
                    id,
                    method,
                    ErrorPayload::new("invalid_params", error.to_string()),
                );
                return serde_json::to_string(&response).ok();
            }
        };
        let response = match self.dispatch(method, &params_value) {
            Ok(result) => crate::ws_types::ResponseEnvelope::ok(id, method, result),
            Err(error) => crate::ws_types::ResponseEnvelope::err(id, method, error),
        };
        serde_json::to_string(&response).ok()
    }

    fn dispatch(
        &mut self,
        method: Method,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        match method {
            Method::Launch => {
                let params: LaunchParams = Self::params(params)?;
                self.do_launch(&params)
            }
            Method::Attach => {
                let params: AttachParams = Self::params(params)?;
                self.do_attach(&params)
            }
            Method::Quit => Ok(self.do_quit()),
            Method::SetBreakpoint => self.do_set_breakpoint(params),
            Method::RemoveBreakpoint => self.do_remove_breakpoint(params),
            Method::Continue => self.do_continue(),
            Method::Step => self.step_once(params),
            Method::Halt => self.do_halt(),
            Method::GetStack => self.do_get_stack(),
            Method::GetVariables => self.do_get_variables(params),
            Method::Evaluate => self.do_evaluate(params),
            Method::SetVariable => self.do_set_variable(params),
        }
    }

    /// Drain pending session events without blocking.
    pub fn pump_events(&mut self) {
        loop {
            let event = self.session.as_ref().and_then(Session::poll_event);
            let Some(event) = event else { break };
            if !self.handle_event(event) {
                break;
            }
        }
    }

    /// Pump events until a raw player message with one of
    /// `wants` arrives (`Repl::await_response` discipline).
    pub fn await_response(&mut self, wants: &[u32]) -> Option<Message> {
        let timeout = self
            .session
            .as_ref()
            .map_or(Duration::from_millis(1500), |s| s.timeouts.get_var);
        let deadline = Instant::now() + timeout;
        loop {
            if self.session.is_none() || Instant::now() >= deadline {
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

    /// Pump until the player halts with frames (REPL
    /// `wait_for_halt` mirror).
    pub fn wait_for_halt(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self.session.is_none() {
                return false;
            }
            let halted = self.session.as_ref().is_some_and(Session::is_halted);
            if halted && !self.frames.is_empty() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            let event = self
                .session
                .as_ref()
                .and_then(|s| s.next_event_timeout(Duration::from_millis(50)));
            if let Some(event) = event
                && !self.handle_event(event)
            {
                return false;
            }
        }
    }

    /// Handle one session event; false when the session ended.
    pub fn handle_event(&mut self, event: SessionEvent) -> bool {
        match event {
            SessionEvent::Trace(text) => {
                self.emit(
                    EventName::Trace,
                    EventPayload::Trace(crate::ws_types::TracePayload { message: text }),
                );
                true
            }
            SessionEvent::ConsoleError(text) => {
                self.emit(
                    EventName::ConsoleError,
                    EventPayload::ConsoleError(crate::ws_types::ConsoleErrorPayload {
                        message: text,
                    }),
                );
                true
            }
            SessionEvent::Break(frames) => {
                self.frames = frames;
                self.display_frame = 0;
                let reason = self.halt_reason();
                let views: Vec<crate::ws_views::FrameView> = self.frame_views();
                self.emit(
                    EventName::BreakpointHit,
                    EventPayload::BreakpointHit(crate::ws_types::BreakpointHitPayload {
                        reason,
                        frames: views,
                    }),
                );
                true
            }
            SessionEvent::Script(info) => {
                self.scripts.insert(info.module, info.clone());
                self.emit(
                    EventName::ScriptLoaded,
                    EventPayload::ScriptLoaded(crate::ws_types::ScriptLoadedPayload {
                        script: crate::ws_views::ScriptView::from(&info),
                    }),
                );
                true
            }
            SessionEvent::RemoveScript(module) => {
                self.scripts.remove(&module);
                self.emit(
                    EventName::ScriptRemoved,
                    EventPayload::ScriptRemoved(crate::ws_types::ScriptRemovedPayload { module }),
                );
                true
            }
            SessionEvent::Param(name, value) => {
                if name.starts_with("movie") {
                    self.state.launch_uri = Some(value);
                }
                true
            }
            SessionEvent::Exit | SessionEvent::Disconnected => {
                self.end_session();
                self.emit(
                    EventName::PlayerExited,
                    EventPayload::PlayerExited(crate::ws_types::PlayerExitedPayload {}),
                );
                false
            }
            SessionEvent::Continue => {
                self.emit(
                    EventName::ExecutionResumed,
                    EventPayload::ExecutionResumed(crate::ws_types::ExecutionResumedPayload {}),
                );
                true
            }
            SessionEvent::Other(message) => {
                self.emit_other(&message);
                true
            }
        }
    }

    fn emit_other(&mut self, message: &Message) {
        if is_fault(message.command) {
            self.emit(
                EventName::Exception,
                EventPayload::Exception(crate::ws_types::ExceptionPayload {
                    message: message.describe(true),
                }),
            );
        } else {
            self.emit(
                EventName::PlayerMessage,
                EventPayload::PlayerMessage(crate::ws_types::PlayerMessagePayload {
                    name: crate::protocol::in_type_name(message.command),
                    size: message.payload.len(),
                }),
            );
        }
    }

    /// Halt reason mirroring the REPL banner rule: an enabled
    /// client breakpoint at the top frame's line wins.
    fn halt_reason(&self) -> String {
        let Some(frame) = self.frames.first() else {
            return "halted".to_string();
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
        hit.map_or_else(
            || "halted".to_string(),
            |bp| format!("Breakpoint {}", bp.number),
        )
    }

    /// Script filename label for a module (REPL `module_label`).
    #[must_use]
    pub fn module_label(&self, module: u32) -> String {
        match self.scripts.get(&module) {
            Some(info) => crate::halted::script_file_name(info),
            None => format!("#{module}"),
        }
    }

    /// Current frames as wire views.
    #[must_use]
    pub fn frame_views(&self) -> Vec<crate::ws_views::FrameView> {
        self.frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                crate::ws_views::FrameView::new(index, frame, &self.module_label(frame.file))
            })
            .collect()
    }
}

/// DJAPI fault message ids (`InError*` except console, which
/// the reader maps to `ConsoleError`).
fn is_fault(command: u32) -> bool {
    matches!(
        command,
        ids::IN_ERROR_TARGET
            | ids::IN_ERROR_EXEC_LIMIT
            | ids::IN_ERROR_WITH
            | ids::IN_ERROR_PROTO_LIMIT
            | ids::IN_ERROR_URL_OPEN
            | ids::IN_ERROR_EXCEPTION
            | ids::IN_ERROR_STACK_UNDERFLOW
            | ids::IN_ERROR_ZERO_DIVIDE
            | ids::IN_ERROR_SCRIPT_STUCK
    )
}
