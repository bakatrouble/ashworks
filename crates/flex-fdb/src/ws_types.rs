//! WebSocket wire types for `flex debug --ws` (FLEX-312):
//! request/response/event envelopes, per-method params and
//! results, and the frame/variable views clients render.
//!
//! One JSON object per text frame. Requests carry a
//! correlation `id` and a `method`; responses echo both;
//! events are `seq`-numbered by the server. The serde shapes
//! here are the AsyncAPI source of truth (see
//! `docs/workflow/debug-ws.md`); `params`/`payload` stay
//! `Value` in the envelopes so dispatch can decode the
//! method-specific struct (and report `invalid_params`
//! against the right method) instead of failing the whole
//! frame on a params mismatch.

use serde::{Deserialize, Serialize};

pub use crate::ws_views::{FrameView, ScriptView, ValueKind, ValueView, VariableView};

/// Envelope discriminator (`type` field on the wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvelopeKind {
    Request,
    Response,
    Event,
}

/// Client→server method names (`method` field, camelCase).
/// Unknown wire strings map to `None` via
/// [`Method::from_wire`] so the server can answer with a
/// correlated `unknown_method` error instead of dropping the
/// frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    Launch,
    Attach,
    SetBreakpoint,
    RemoveBreakpoint,
    Continue,
    Step,
    Halt,
    GetStack,
    GetVariables,
    Evaluate,
    SetVariable,
    Quit,
}

impl Method {
    /// Wire name (`setBreakpoint`, …).
    #[must_use]
    pub fn wire_name(self) -> &'static str {
        match self {
            Method::Launch => "launch",
            Method::Attach => "attach",
            Method::SetBreakpoint => "setBreakpoint",
            Method::RemoveBreakpoint => "removeBreakpoint",
            Method::Continue => "continue",
            Method::Step => "step",
            Method::Halt => "halt",
            Method::GetStack => "getStack",
            Method::GetVariables => "getVariables",
            Method::Evaluate => "evaluate",
            Method::SetVariable => "setVariable",
            Method::Quit => "quit",
        }
    }

    /// Parse a wire method name; `None` when unknown.
    #[must_use]
    pub fn from_wire(name: &str) -> Option<Method> {
        Some(match name {
            "launch" => Method::Launch,
            "attach" => Method::Attach,
            "setBreakpoint" => Method::SetBreakpoint,
            "removeBreakpoint" => Method::RemoveBreakpoint,
            "continue" => Method::Continue,
            "step" => Method::Step,
            "halt" => Method::Halt,
            "getStack" => Method::GetStack,
            "getVariables" => Method::GetVariables,
            "evaluate" => Method::Evaluate,
            "setVariable" => Method::SetVariable,
            "quit" => Method::Quit,
            _ => return None,
        })
    }
}

/// One client request frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestEnvelope {
    #[serde(rename = "type")]
    pub kind: EnvelopeKind,
    pub id: u64,
    pub method: Method,
    #[serde(default)]
    pub params: serde_json::Value,
}

impl RequestEnvelope {
    /// Decode `params` into the method's params struct.
    ///
    /// # Errors
    /// Serde error text when the params do not match.
    pub fn decode_params<T>(params: &serde_json::Value) -> Result<T, serde_json::Error>
    where
        T: serde::de::DeserializeOwned,
    {
        serde_json::from_value(params.clone())
    }
}

/// Machine-readable error body (`error.code` on the wire).
/// Codes: `no_session`, `unknown_method`, `invalid_request`,
/// `invalid_params`, `player_timeout`, `bind_failed`,
/// `unsupported_expression`, `file_not_found`,
/// `file_ambiguous`, `invalid_location`, `no_stack`,
/// `resync_required`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
}

impl ErrorBody {
    #[must_use]
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

/// One server response frame; exactly one of `result` /
/// `error` is present.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseEnvelope {
    #[serde(rename = "type")]
    pub kind: EnvelopeKind,
    pub id: u64,
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

impl ResponseEnvelope {
    #[must_use]
    pub fn ok(id: u64, method: Method, result: serde_json::Value) -> Self {
        Self {
            kind: EnvelopeKind::Response,
            id,
            method,
            result: Some(result),
            error: None,
        }
    }

    #[must_use]
    pub fn err(id: u64, method: Method, error: ErrorBody) -> Self {
        Self {
            kind: EnvelopeKind::Response,
            id,
            method,
            result: None,
            error: Some(error),
        }
    }
}

/// One server event frame (`seq` is server-monotonic).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventEnvelope {
    #[serde(rename = "type")]
    pub kind: EnvelopeKind,
    pub seq: u64,
    pub name: EventName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<EventPayload>,
}

/// Unsolicited event names (wire form keeps the dotted
/// `player.connected` style from the FLEX-312 proposal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventName {
    #[serde(rename = "session.started")]
    SessionStarted,
    #[serde(rename = "player.connecting")]
    PlayerConnecting,
    #[serde(rename = "player.connected")]
    PlayerConnected,
    #[serde(rename = "trace")]
    Trace,
    #[serde(rename = "console.error")]
    ConsoleError,
    #[serde(rename = "breakpoint.hit")]
    BreakpointHit,
    #[serde(rename = "execution.resumed")]
    ExecutionResumed,
    #[serde(rename = "script.loaded")]
    ScriptLoaded,
    #[serde(rename = "script.removed")]
    ScriptRemoved,
    #[serde(rename = "exception")]
    Exception,
    #[serde(rename = "player.message")]
    PlayerMessage,
    #[serde(rename = "player.exited")]
    PlayerExited,
    #[serde(rename = "error")]
    Error,
}

/// Event payloads (untagged: the frame `name` discriminates).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EventPayload {
    SessionStarted(SessionStartedPayload),
    PlayerConnecting(PlayerConnectingPayload),
    PlayerConnected(PlayerConnectedPayload),
    Trace(TracePayload),
    ConsoleError(ConsoleErrorPayload),
    BreakpointHit(BreakpointHitPayload),
    ExecutionResumed(ExecutionResumedPayload),
    ScriptLoaded(ScriptLoadedPayload),
    ScriptRemoved(ScriptRemovedPayload),
    Exception(ExceptionPayload),
    PlayerMessage(PlayerMessagePayload),
    PlayerExited(PlayerExitedPayload),
    Error(ErrorBody),
}

/// Empty payload (`session.started`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionStartedPayload {}

/// Empty payload (`execution.resumed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExecutionResumedPayload {}

/// Empty payload (`player.exited`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PlayerExitedPayload {}

/// `player.connecting` payload: a bind is in flight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerConnectingPayload {
    /// `"accept"` (waiting on 7935) or `"connect"` (dialing out).
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

/// `player.connected` payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerConnectedPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

/// `trace` payload (`InTrace` line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracePayload {
    pub message: String,
}

/// `console.error` payload (`InErrorConsole` line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleErrorPayload {
    pub message: String,
}

/// `breakpoint.hit` payload: halt reason + the full stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakpointHitPayload {
    pub reason: String,
    pub frames: Vec<FrameView>,
}

/// `script.loaded` payload (`InScript` registration).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptLoadedPayload {
    pub script: ScriptView,
}

/// `script.removed` payload (`InRemoveScript` module id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptRemovedPayload {
    pub module: u32,
}

/// `exception` payload (fault message text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExceptionPayload {
    pub message: String,
}

/// `player.message` payload (unmatched inbound DJAPI message).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerMessagePayload {
    /// DJAPI type name (`InVersion`, …).
    pub name: String,
    pub size: usize,
}
