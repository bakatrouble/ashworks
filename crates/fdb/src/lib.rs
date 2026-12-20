//! `flex-fdb`: the Flash Player Debugger (DJAPI) client
//! library — port of SDK 4.16.1 `modules/debugger`
//! (`flex.tools.debugger.cli.DebugCLI`, protocol version
//! "82"), extracted from `ashworks-compat`'s `fdb` module.
//!
//! The library owns the debugger behaviour:
//! [`protocol`] (wire framing, message ids, payload
//! encode/decode), [`session::Session`] (listen/connect,
//! the `bind()` handshake, the reader-thread event pump),
//! [`commands`] (the command tables and name resolution),
//! and the command execution layers behind them
//! ([`state`], [`variables`], and the halted/extended/
//! offline/inspect/faults dispatch modules). It has no
//! CLI surface of its own: no argv parsing, no stdin, no
//! process exit codes.
//!
//! [`repl::Repl`] is one front end over a [`session::Session`]:
//! it turns input lines into session calls and writes the
//! `(fdb)` prompt loop to a caller-supplied writer. The
//! legacy `fdb` binary stays in `ashworks-compat` as a thin
//! adapter (argv grammar, startup banner, `.fdbinit`
//! queueing, stdin wiring) driving the REPL. The WebSocket
//! front end (`flex debug --ws`; `ws_server` /
//! `ws_handler` / `ws_dispatch`) drives the same
//! [`session::Session`] event API directly, with the
//! AsyncAPI document generated from the `ws_*` doc comments
//! by `oas-forge` at build time ([`ASYNCAPI_JSON`]). See
//!  for the wire protocol;
//!  for the WebSocket design. The
//! `GATE-LIVE-PLAYER` gate stands for live-player proof.

/// Generated AsyncAPI 3 document for `flex debug --ws`
///, produced at build time by `oas-forge` from
/// the `ws_*` doc comments (`build.rs`). The published copy
/// is checked in at `asyncapi.json`; the drift test in
/// `tests/unit/ws_asyncapi.rs` keeps the two in sync.
pub const ASYNCAPI_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/asyncapi.json"));

pub mod commands;
pub(crate) mod extended;
pub(crate) mod faults;
pub(crate) mod halted;
pub mod help;
pub mod ids;
pub(crate) mod inspect;
pub(crate) mod offline;
pub mod protocol;
pub(crate) mod reader;
pub mod repl;
pub(crate) mod requests;
pub mod session;
pub(crate) mod session_repl;
pub mod state;
pub mod variables;
pub mod ws_dispatch;
pub mod ws_events;
pub mod ws_frame;
pub mod ws_handler;
pub mod ws_handshake;
pub mod ws_params;
pub mod ws_server;
pub mod ws_types;
pub mod ws_views;
