//! Per-server debug state for `flex debug --ws`:
//! the player session, script/frame tables, client
//! breakpoint table, and the `seq`-numbered event replay
//! ring. The handler converts [`SessionEvent`]s to wire
//! events (same pump discipline as `Repl::handle_event` /
//! `Repl::await_response`) and dispatches request envelopes
//! onto `Session` calls; method implementations beyond the
//! lifecycle three live in `ws_dispatch.rs`.

use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use crate::repl::NO_SESSION;
use crate::session::{BindError, FrameInfo, ScriptInfo, Session, Timeouts};
use crate::state::{CliState, DEBUG_CONNECT_PORT, DEBUG_PORT};
use crate::ws_params::{AttachParams, LaunchParams, LaunchResult, UnitResult};
use crate::ws_types::{
    EnvelopeKind, ErrorPayload, EventEnvelope, EventName, EventPayload, PlayerConnectedPayload,
    PlayerConnectingPayload,
};
use std::sync::mpsc::channel;

/// Bounded replay ring: events kept for `?lastSeq` reconnects.
pub const EVENT_BUFFER_CAPACITY: usize = 512;
/// Halt wait for `wait_for_halt` (REPL `HALT_WAIT` mirror).
pub(crate) const HALT_WAIT: Duration = Duration::from_secs(10);

pub struct Handler {
    pub session: Option<Session>,
    pub pending_bind: Option<Receiver<Result<Session, BindError>>>,
    pub scripts: BTreeMap<u32, ScriptInfo>,
    /// Breakpoint number → (module, line) for wire removal
    /// by number (`CliState` table only keeps the text label).
    pub bp_locations: BTreeMap<usize, (u32, u32)>,
    pub frames: Vec<FrameInfo>,
    pub state: CliState,
    pub display_frame: usize,
    seq: u64,
    buffer: VecDeque<EventEnvelope>,
    outbox: Vec<EventEnvelope>,
    immediate: Vec<EventEnvelope>,
}

impl Handler {
    #[must_use]
    pub fn new(
        working_directory: String,
        default_port: Option<u16>,
        default_uri: Option<String>,
    ) -> Self {
        let mut state = CliState::new(working_directory);
        state.connect_port = default_port;
        state.launch_uri = default_uri;
        Self {
            session: None,
            pending_bind: None,
            scripts: BTreeMap::new(),
            bp_locations: BTreeMap::new(),
            frames: Vec::new(),
            state,
            display_frame: 0,
            seq: 0,
            buffer: VecDeque::new(),
            outbox: Vec::new(),
            immediate: Vec::new(),
        }
    }

    /// Current seq counter (last assigned event seq).
    #[must_use]
    pub fn current_seq(&self) -> u64 {
        self.seq
    }

    /// Earliest retained seq in the replay ring, if any.
    #[must_use]
    pub fn earliest_seq(&self) -> Option<u64> {
        self.buffer.front().map(|event| event.seq)
    }

    /// Buffered events with `seq > last_seq`, in order.
    #[must_use]
    pub fn replay_since(&self, last_seq: u64) -> Vec<EventEnvelope> {
        self.buffer
            .iter()
            .filter(|event| event.seq > last_seq)
            .cloned()
            .collect()
    }

    pub(crate) fn emit(&mut self, name: EventName, payload: EventPayload) -> EventEnvelope {
        self.seq += 1;
        let envelope = EventEnvelope {
            kind: EnvelopeKind::Event,
            seq: self.seq,
            name,
            payload: Some(payload),
        };
        self.buffer.push_back(envelope.clone());
        while self.buffer.len() > EVENT_BUFFER_CAPACITY {
            self.buffer.pop_front();
        }
        self.outbox.push(envelope.clone());
        envelope
    }

    /// Drain events produced since the last call (the server
    /// sends these before any pending response frame).
    pub fn take_outbox(&mut self) -> Vec<EventEnvelope> {
        std::mem::take(&mut self.outbox)
    }

    /// Emit the per-connection `session.started` event.
    pub fn emit_session_started(&mut self) {
        self.emit(
            EventName::SessionStarted,
            EventPayload::SessionStarted(crate::ws_types::SessionStartedPayload {}),
        );
    }

    /// Emit an event that is sent immediately during the
    /// handshake and not retained in the replay ring (the
    /// `resync_required` gap notice: its seq still advances
    /// the counter so later buffered seqs stay ordered).
    pub fn emit_immediate(&mut self, name: EventName, payload: EventPayload) -> EventEnvelope {
        self.seq += 1;
        let envelope = EventEnvelope {
            kind: EnvelopeKind::Event,
            seq: self.seq,
            name,
            payload: Some(payload),
        };
        self.immediate.push(envelope.clone());
        envelope
    }

    /// Drain handshake-immediate events.
    pub fn take_immediate(&mut self) -> Vec<EventEnvelope> {
        std::mem::take(&mut self.immediate)
    }

    /// Session/params guards mirroring the REPL error lines.
    pub fn require_session(&self) -> Result<&Session, ErrorPayload> {
        self.session
            .as_ref()
            .ok_or_else(|| ErrorPayload::new("no_session", NO_SESSION))
    }

    #[must_use]
    pub fn no_stack(&self) -> ErrorPayload {
        ErrorPayload::new("no_stack", "No stack available")
    }

    #[must_use]
    pub fn player_timeout(&self) -> ErrorPayload {
        ErrorPayload::new(
            "player_timeout",
            "Player did not respond to the command as expected; command aborted.",
        )
    }

    pub(crate) fn do_launch(
        &mut self,
        params: &LaunchParams,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        if params.uri.is_some() {
            self.state.launch_uri.clone_from(&params.uri);
        }
        if let Some(port) = params.port {
            self.state.connect_port = Some(port);
        }
        if self.busy() {
            return Err(ErrorPayload::new(
                "invalid_request",
                "Session already in progress",
            ));
        }
        if let Some(port) = self.state.connect_port {
            self.spawn_bind_connect(port);
            self.emit_connecting("connect", Some(port));
        } else {
            self.spawn_bind_accept(DEBUG_PORT);
            self.emit_connecting("accept", Some(DEBUG_PORT));
        }
        Ok(crate::ws_params::ResponseResult::Launch(LaunchResult {
            status: "connecting".to_string(),
        }))
    }

    pub(crate) fn do_attach(
        &mut self,
        params: &AttachParams,
    ) -> Result<crate::ws_params::ResponseResult, ErrorPayload> {
        let port = params
            .port
            .or(self.state.connect_port)
            .unwrap_or(DEBUG_CONNECT_PORT);
        self.state.connect_port = Some(port);
        if self.busy() {
            return Err(ErrorPayload::new(
                "invalid_request",
                "Session already in progress",
            ));
        }
        self.spawn_bind_connect(port);
        self.emit_connecting("connect", Some(port));
        Ok(crate::ws_params::ResponseResult::Launch(LaunchResult {
            status: "connecting".to_string(),
        }))
    }

    pub(crate) fn do_quit(&mut self) -> crate::ws_params::ResponseResult {
        self.pending_bind = None;
        self.end_session();
        self.emit(
            EventName::PlayerExited,
            EventPayload::PlayerExited(crate::ws_types::PlayerExitedPayload {}),
        );
        crate::ws_params::ResponseResult::Unit(UnitResult {})
    }

    pub(crate) fn busy(&self) -> bool {
        self.session.is_some() || self.pending_bind.is_some()
    }

    pub(crate) fn emit_connecting(&mut self, mode: &str, port: Option<u16>) {
        self.emit(
            EventName::PlayerConnecting,
            EventPayload::PlayerConnecting(PlayerConnectingPayload {
                mode: mode.to_string(),
                port,
                uri: self.state.launch_uri.clone(),
            }),
        );
    }

    pub(crate) fn spawn_bind_accept(&mut self, port: u16) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(Session::accept_on(port, Timeouts::default(), 4));
        });
        self.pending_bind = Some(rx);
    }

    pub(crate) fn spawn_bind_connect(&mut self, port: u16) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(Session::connect_to(port, Timeouts::default(), 4));
        });
        self.pending_bind = Some(rx);
    }

    /// Install a finished bind (if any); emits
    /// `player.connected` or an `error` event.
    pub fn poll_bind(&mut self) {
        let Some(rx) = &self.pending_bind else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(session)) => {
                self.pending_bind = None;
                if let Some(uri) = session
                    .params
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get("movie")
                    .cloned()
                {
                    self.state.launch_uri = Some(uri);
                }
                self.session = Some(session);
                self.state.connected = true;
                let payload = PlayerConnectedPayload {
                    uri: self.state.launch_uri.clone(),
                };
                self.emit(
                    EventName::PlayerConnected,
                    EventPayload::PlayerConnected(payload),
                );
            }
            Ok(Err(error)) => {
                self.pending_bind = None;
                self.emit(
                    EventName::Error,
                    EventPayload::Error(ErrorPayload::new("bind_failed", error.to_string())),
                );
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.pending_bind = None;
                self.emit(
                    EventName::Error,
                    EventPayload::Error(ErrorPayload::new(
                        "bind_failed",
                        "bind thread ended without a session",
                    )),
                );
            }
        }
    }

    /// `exitSession` mirror: terminate the player, drop
    /// frames, keep breakpoints for a reconnect.
    pub fn end_session(&mut self) {
        if let Some(session) = self.session.take() {
            let _ = session.exit_player();
        }
        self.state.connected = false;
        self.frames.clear();
        self.display_frame = 0;
    }
}
