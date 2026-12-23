//! Request dispatch for `flex debug --ws`:
//! breakpoint, execution-control, stack, variable, evaluate,
//! and set-variable methods over [`Handler`]'s session.
//!
//! Each method mirrors its REPL counterpart's wire sequence
//! and client-table behaviour (`halted.rs`/`inspect.rs`):
//! halted-only commands suspend a running player first
//! (`OutStopDebug` + wait, the REPL `require_halted` rule),
//! player responses are awaited through
//! [`Handler::await_response`] so interleaved events still
//! reach the client, and failures roll the client breakpoint
//! table back exactly as `do_break` does. One deliberate
//! divergence: `removeBreakpoint` by number sends
//! `OutRemoveBreakpoints` (REPL `clear` semantics) where REPL
//! `delete` only drops the client-table row.

use std::io;

use serde_json::Value;

use crate::halted::GATE_EXPRESSION;
use crate::protocol::PayloadReader;
use crate::protocol::ids;
use crate::variables;
use crate::ws_handler::{HALT_WAIT, Handler};
use crate::ws_params::{
    EvaluateParams, EvaluateResult, GetStackResult, GetVariablesParams, GetVariablesResult,
    RemoveBreakpointParams, RemoveBreakpointResult, ScopeKind, SetBreakpointParams,
    SetBreakpointResult, SetVariableParams, SetVariableResult, StepParams, UnitResult,
};
use crate::ws_types::ErrorPayload;
use crate::ws_views::VariableView;

fn io_error(error: &io::Error) -> ErrorPayload {
    ErrorPayload::new("player_error", error.to_string())
}

impl Handler {
    pub(crate) fn params<T>(value: &Value) -> Result<T, ErrorPayload>
    where
        T: serde::de::DeserializeOwned,
    {
        // A missing `params` member arrives as Null and means
        // the empty object for the all-optional params structs.
        let owned;
        let effective = if value.is_null() {
            owned = Value::Object(serde_json::Map::new());
            &owned
        } else {
            value
        };
        crate::ws_types::RequestEnvelope::decode_params(effective)
            .map_err(|error| ErrorPayload::new("invalid_params", error.to_string()))
    }

    /// Suspend a running player until halted (REPL
    /// `require_halted` mirror).
    fn ensure_halted(&mut self) -> Result<(), ErrorPayload> {
        let session = self.require_session()?;
        if session.is_halted() {
            return Ok(());
        }
        let _ = session.send_simple(ids::OUT_STOP_DEBUG);
        if self.wait_for_halt(HALT_WAIT) {
            Ok(())
        } else {
            Err(ErrorPayload::new(
                "not_halted",
                "Command cannot be issued while Player is running",
            ))
        }
    }

    fn frame_at(&self, frame: Option<usize>) -> Result<usize, ErrorPayload> {
        let index = frame.unwrap_or(self.display_frame);
        if self.frames.get(index).is_some() {
            Ok(index)
        } else {
            Err(self.no_stack())
        }
    }

    fn resolve_module(&self, module: Option<u32>, file: Option<&str>) -> Result<u32, ErrorPayload> {
        match (module, file) {
            (Some(module), None) => Ok(module),
            (None, Some(file)) => self.resolve_file(file),
            _ => Err(ErrorPayload::new(
                "invalid_location",
                "exactly one of module or file is required",
            )),
        }
    }

    /// Resolve a script filename token to a module id (REPL
    /// `resolve_file_pub` rules without the `viewswf` filter).
    fn resolve_file(&self, token: &str) -> Result<u32, ErrorPayload> {
        if let Some(number) = token.strip_prefix('#')
            && let Ok(module) = number.parse::<u32>()
        {
            return Ok(module);
        }
        let mut hits: Vec<(u32, String)> = self
            .scripts
            .values()
            .filter(|info| {
                let name = crate::halted::script_file_name(info);
                name == token || name.starts_with(token) || name.contains(token)
            })
            .map(|info| (info.module, crate::halted::script_file_name(info)))
            .collect();
        hits.sort_by_key(|(module, _)| *module);
        match hits.len() {
            1 => Ok(hits[0].0),
            0 => Err(ErrorPayload::new(
                "file_not_found",
                format!("No match for file '{token}'."),
            )),
            _ => Err(ErrorPayload::new(
                "file_ambiguous",
                format!(
                    "Ambiguous matching file names: {}",
                    hits.iter()
                        .map(|(module, name)| format!("{name}#{module}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
        }
    }

    pub(crate) fn do_set_breakpoint(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: SetBreakpointParams = Self::params(params)?;
        self.ensure_halted()?;
        let module = self.resolve_module(params.module, params.file.as_deref())?;
        let line = params.line;
        let number = self.state.next_breakpoint_number();
        let session = self.require_session()?;
        session
            .send_set_breakpoints(&[(module, line)])
            .map_err(|error| io_error(&error))?;
        if self.await_response(&[ids::IN_SET_BREAKPOINT]).is_none() {
            return Err(self.player_timeout());
        }
        let label = self.module_label(module);
        self.state.breakpoints.push(crate::state::Breakpoint {
            number,
            location: format!("{label}:{line}"),
            condition: None,
            commands: Vec::new(),
            enabled: true,
            silent: false,
        });
        self.bp_locations.insert(number, (module, line));
        Ok(crate::ws_params::ResponseResult::SetBreakpoint(
            SetBreakpointResult {
                number,
                module,
                file: label,
                line,
            },
        ))
    }

    pub(crate) fn do_remove_breakpoint(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: RemoveBreakpointParams = Self::params(params)?;
        let session = self.require_session()?;
        let (module, line, label) = if let Some(number) = params.number {
            let Some(&(module, line)) = self.bp_locations.get(&number) else {
                return Ok(crate::ws_params::ResponseResult::RemoveBreakpoint(
                    RemoveBreakpointResult {
                        removed: false,
                        number: Some(number),
                    },
                ));
            };
            let label = self.module_label(module);
            (module, line, format!("{label}:{line}"))
        } else {
            let module = self.resolve_module(params.module, params.file.as_deref())?;
            let Some(line) = params.line else {
                return Err(ErrorPayload::new(
                    "invalid_location",
                    "line is required when removing by location",
                ));
            };
            let label = format!("{}:{line}", self.module_label(module));
            (module, line, label)
        };
        session
            .send_remove_breakpoints(&[(module, line)])
            .map_err(|error| io_error(&error))?;
        let before = self.state.breakpoints.len();
        self.state.breakpoints.retain(|bp| bp.location != label);
        let removed_anywhere = self.state.breakpoints.len() != before;
        if let Some(number) = params.number {
            self.bp_locations.remove(&number);
        } else {
            let stale: Vec<usize> = self
                .bp_locations
                .iter()
                .filter(|(_, location)| **location == (module, line))
                .map(|(number, _)| *number)
                .collect();
            for number in stale {
                self.bp_locations.remove(&number);
            }
        }
        Ok(crate::ws_params::ResponseResult::RemoveBreakpoint(
            RemoveBreakpointResult {
                removed: removed_anywhere || params.number.is_some(),
                number: params.number,
            },
        ))
    }

    pub(crate) fn do_continue(&mut self) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        self.require_session()?
            .continue_execution()
            .map_err(|error| io_error(&error))?;
        Ok(crate::ws_params::ResponseResult::Unit(UnitResult {}))
    }

    pub(crate) fn step_once(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: StepParams = Self::params(params)?;
        self.require_session()?
            .step(params.direction.into())
            .map_err(|error| io_error(&error))?;
        Ok(crate::ws_params::ResponseResult::Unit(UnitResult {}))
    }

    pub(crate) fn do_halt(&mut self) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let session = self.require_session()?;
        if session.is_halted() {
            return Ok(crate::ws_params::ResponseResult::Unit(UnitResult {}));
        }
        session
            .send_simple(ids::OUT_STOP_DEBUG)
            .map_err(|error| io_error(&error))?;
        if self.wait_for_halt(HALT_WAIT) {
            Ok(crate::ws_params::ResponseResult::Unit(UnitResult {}))
        } else {
            Err(ErrorPayload::new("not_halted", "Player running"))
        }
    }

    pub(crate) fn do_get_stack(
        &mut self,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        self.ensure_halted()?;
        if self.frames.is_empty() {
            return Err(self.no_stack());
        }
        Ok(crate::ws_params::ResponseResult::GetStack(GetStackResult {
            frames: self.frame_views(),
        }))
    }

    pub(crate) fn do_get_variables(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: GetVariablesParams = Self::params(params)?;
        let scope = params.scope.unwrap_or(ScopeKind::Locals);
        if scope == ScopeKind::ScopeChain {
            return Err(ErrorPayload::new(
                "unsupported",
                "scopechain entries are not decoded by this build (REPL subset)",
            ));
        }
        self.ensure_halted()?;
        let index = self.frame_at(params.frame)?;
        if params.frame.is_some() {
            self.display_frame = index;
        }
        let depth = u32::try_from(index).unwrap_or(u32::MAX);
        let session = self.require_session()?;
        session
            .send_get_frame(depth)
            .map_err(|error| io_error(&error))?;
        let Some(message) = self.await_response(&[ids::IN_FRAME]) else {
            return Err(self.player_timeout());
        };
        let ptr_size = self
            .session
            .as_ref()
            .map_or(4, crate::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        let (arguments, locals) = variables::decode_frame_pub(&mut reader).map_err(|_| {
            ErrorPayload::new("evaluate_failed", "Expression could not be evaluated.")
        })?;
        let selected = if scope == ScopeKind::Arguments {
            arguments
        } else {
            locals
        };
        let variables: Vec<VariableView> = selected.iter().map(VariableView::from).collect();
        Ok(crate::ws_params::ResponseResult::GetVariables(
            GetVariablesResult { scope, variables },
        ))
    }

    pub(crate) fn do_evaluate(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: EvaluateParams = Self::params(params)?;
        let expression = params.expression.trim();
        if expression.is_empty() {
            return Err(ErrorPayload::new("invalid_params", "expression is empty"));
        }
        if !expression.chars().all(|c| c.is_alphanumeric() || c == '_') {
            // GATE-EXPRESSION: ECMA evaluation over OutCallFunction.
            return Err(ErrorPayload::new("unsupported_expression", GATE_EXPRESSION));
        }
        self.ensure_halted()?;
        let index = self.frame_at(params.frame)?;
        let frame = self.frames[index].clone();
        let session = self.require_session()?;
        session
            .send_get_variable(frame.this_id, expression, false)
            .map_err(|error| io_error(&error))?;
        let Some(message) = self.await_response(&[ids::IN_GET_VARIABLE]) else {
            return Err(self.player_timeout());
        };
        let ptr_size = self
            .session
            .as_ref()
            .map_or(4, crate::session::Session::ptr_size);
        let mut reader = PayloadReader::new(&message.payload, ptr_size);
        let _parent = reader.ptr();
        let variable = variables::decode_variable(&mut reader).map_err(|_| {
            ErrorPayload::new("evaluate_failed", "Expression could not be evaluated.")
        })?;
        Ok(crate::ws_params::ResponseResult::Evaluate(EvaluateResult {
            variable: VariableView::from(&variable),
        }))
    }

    pub(crate) fn do_set_variable(
        &mut self,
        params: &Value,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let params: SetVariableParams = Self::params(params)?;
        self.ensure_halted()?;
        let index = self.frame_at(params.frame)?;
        let frame = self.frames[index].clone();
        let (type_name, value) = variables::scalar_literal(&params.value);
        let session = self.require_session()?;
        session
            .send_set_variable(frame.this_id, &params.name, type_name, &value)
            .map_err(|error| io_error(&error))?;
        let want = if type_name == "string" {
            ids::IN_SET_VARIABLE
        } else {
            ids::IN_SET_VARIABLE2
        };
        if self.await_response(&[want]).is_none() {
            return Err(self.player_timeout());
        }
        Ok(crate::ws_params::ResponseResult::SetVariable(
            SetVariableResult {
                name: params.name.clone(),
                value,
            },
        ))
    }
}
