//! Per-method params and results for `flex debug --ws`
//! (FLEX-312). Dispatch decodes the params struct named by
//! the request `method`; the untagged [`RequestParams`]
//! union exists so the generated AsyncAPI carries the full
//! oneOf params schema. `UnitParams`/`UnitResult` (empty
//! objects) serve the fire-and-forget methods (`continue`,
//! `halt`, `getStack` is `UnitParams` in / frames out,
//! `quit`).

use serde::{Deserialize, Serialize};

use crate::session::StepKind;
use crate::ws_views::{FrameView, VariableView};

/// Empty params object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UnitParams {}

/// Empty result object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UnitResult {}

/// All request params shapes (untagged union for schemas;
/// dispatch decodes per-method instead of relying on
/// untagged matching).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestParams {
    Launch(LaunchParams),
    Attach(AttachParams),
    SetBreakpoint(SetBreakpointParams),
    RemoveBreakpoint(RemoveBreakpointParams),
    GetVariables(GetVariablesParams),
    Evaluate(EvaluateParams),
    SetVariable(SetVariableParams),
    Step(StepParams),
    Unit(UnitParams),
}

/// `launch` params: connect out when `port` is set, else
/// accept-wait for the player; `uri` is recorded only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LaunchParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// `attach` params: player listening port (default 7936,
/// the DJAPI connect port).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AttachParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// `launch`/`attach` result, sent once the bind thread has
/// been spawned (the bind itself completes asynchronously
/// via `player.connected`/`error` events).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchResult {
    /// Always `"connecting"` in this build.
    pub status: String,
}

/// `setBreakpoint` params: exactly one of `module` (DJAPI
/// file id) or `file` (script filename) plus `line`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetBreakpointParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub line: u32,
}

/// `removeBreakpoint` params: by client breakpoint `number`
/// (preferred) or by location (`module`/`file` + `line`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RemoveBreakpointParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// `step` direction (`in`/`over`/`out` = REPL
/// `step`/`next`/`finish`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepDirection {
    In,
    Over,
    Out,
}

impl From<StepDirection> for StepKind {
    fn from(direction: StepDirection) -> Self {
        match direction {
            StepDirection::In => StepKind::Into,
            StepDirection::Over => StepKind::Over,
            StepDirection::Out => StepKind::Out,
        }
    }
}

/// `step` params.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepParams {
    pub direction: StepDirection,
}

/// `getVariables` scope selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScopeKind {
    Locals,
    Arguments,
    ScopeChain,
}

/// `getVariables` params: stack depth (default: the
/// displayed frame, REPL `$displayframenumber`) and scope
/// (default locals).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GetVariablesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeKind>,
}

/// `getVariables` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetVariablesResult {
    pub scope: ScopeKind,
    pub variables: Vec<VariableView>,
}

/// `evaluate` params: plain variable name in the selected
/// frame (REPL `print` subset; complex expressions are a
/// named gate, not a silent stub).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluateParams {
    pub expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<usize>,
}

/// `evaluate` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvaluateResult {
    pub variable: VariableView,
}

/// `setVariable` params: scalar literal assignment (REPL
/// `set name = literal` subset).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetVariableParams {
    pub name: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<usize>,
}

/// `setVariable` result (echoes the assigned literal).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetVariableResult {
    pub name: String,
    pub value: String,
}

/// `setBreakpoint` result: client breakpoint number (the
/// REPL `$bpnum` sequence) and the resolved location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetBreakpointResult {
    pub number: usize,
    pub module: u32,
    pub file: String,
    pub line: u32,
}

/// `removeBreakpoint` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveBreakpointResult {
    pub removed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<usize>,
}

/// `getStack` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetStackResult {
    pub frames: Vec<FrameView>,
}
