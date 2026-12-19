//! Loopback WebSocket server for `flex debug --ws`
//! (FLEX-312): HTTP upgrade handshake with optional token
//! auth, a single-active-connection slot, `?lastSeq` replay
//! on reconnect, and the serve loop that polls the socket,
//! the bind channel, and the player session events.
//!
//! The listener binds loopback only (`WsConfig::validate`
//! rejects non-loopback addresses before any socket opens).
//! One connection at a time: a second upgrade attempt while a
//! client is attached is refused with HTTP 409. The debug
//! session itself is server-owned (`ws_handler::Handler`) and
//! survives WS disconnects; only a `quit` request ends it.

use std::io::{self, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::ws_frame::{WsMessage, WsStream, accept_key};
use crate::ws_handler::Handler;
use crate::ws_handshake::{HandshakeRequest, parse_handshake, read_handshake_head};
use crate::ws_types::EventName;

/// Serve-loop poll cadence while no client is attached.
const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Per-read socket timeout while a client is attached: bounds
/// how long one loop iteration can miss session events.
const READ_TIMEOUT: Duration = Duration::from_millis(25);

/// Server configuration. `bind` must be a loopback address.
#[derive(Debug, Clone)]
pub struct WsConfig {
    pub bind: SocketAddr,
    /// Optional bearer/query token; `None` = open to local
    /// processes (loopback bind still enforced).
    pub token: Option<String>,
    pub working_directory: String,
    /// DJAPI connect port seeded from the CLI (`-p`).
    pub default_port: Option<u16>,
    /// Recorded launch URI seeded from the CLI (bare URI arg).
    pub default_uri: Option<String>,
}

impl WsConfig {
    /// Loopback config on `port` (0 = ephemeral).
    #[must_use]
    pub fn loopback(port: u16, token: Option<String>, working_directory: String) -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], port)),
            token,
            working_directory,
            default_port: None,
            default_uri: None,
        }
    }

    /// Reject non-loopback binds before any socket opens.
    pub fn validate(&self) -> io::Result<()> {
        if self.bind.ip().is_loopback() {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("websocket bind address {} is not loopback", self.bind),
            ))
        }
    }
}

/// A bound WebSocket debug server. Call [`WsServer::serve`]
/// to run the loop (blocking until shutdown is requested).
pub struct WsServer {
    listener: TcpListener,
    config: WsConfig,
    shutdown: Arc<AtomicBool>,
    handler: Handler,
}

impl WsServer {
    /// Validate config and bind the listener.
    pub fn bind(config: WsConfig) -> io::Result<Self> {
        config.validate()?;
        let listener = TcpListener::bind(config.bind)?;
        listener.set_nonblocking(true)?;
        let handler = Handler::new(
            config.working_directory.clone(),
            config.default_port,
            config.default_uri.clone(),
        );
        Ok(Self {
            listener,
            config,
            shutdown: Arc::new(AtomicBool::new(false)),
            handler,
        })
    }

    /// Actual bound address (resolves an ephemeral port).
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Shared shutdown flag; set it to end [`WsServer::serve`].
    #[must_use]
    pub fn shutdown_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.shutdown)
    }

    /// Run the serve loop until shutdown is requested.
    pub fn serve(mut self) {
        let mut conn: Option<WsStream> = None;
        while !self.shutdown.load(Ordering::SeqCst) {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if conn.is_some() {
                        Self::reject_busy(stream);
                    } else if let Some(ws) = self.handshake(stream) {
                        conn = Some(ws);
                        self.on_connect();
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => {}
            }
            self.handler.poll_bind();
            self.handler.pump_events();
            let mut conn_alive = true;
            if let Some(ws) = conn.as_mut() {
                conn_alive = self.flush_outbox(ws);
                if conn_alive {
                    conn_alive = self.service_conn(ws);
                }
            }
            if !conn_alive {
                conn = None;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// Send all pending handler events; false when the
    /// socket is gone (caller drops the connection).
    fn flush_outbox(&mut self, ws: &mut WsStream) -> bool {
        for event in self.handler.take_outbox() {
            if let Ok(text) = serde_json::to_string(&event)
                && ws.send_text(&text).is_err()
            {
                return false;
            }
        }
        true
    }

    /// Read and dispatch at most one inbound message.
    /// Returns false when the connection should be dropped.
    fn service_conn(&mut self, ws: &mut WsStream) -> bool {
        match ws.read_message() {
            Ok(Some(WsMessage::Text(text))) => {
                let response = self.handler.handle_text(&text);
                if !self.flush_outbox(ws) {
                    return false;
                }
                match response {
                    Some(frame) => ws.send_text(&frame).is_ok(),
                    None => true,
                }
            }
            Ok(Some(WsMessage::Ping(payload))) => {
                let _ = ws.send_pong(&payload);
                true
            }
            Ok(Some(WsMessage::Pong(_)) | None) => true,
            Ok(Some(WsMessage::Close(_))) => {
                let _ = ws.send_close(1000, "");
                false
            }
            Ok(Some(WsMessage::Binary(_))) => {
                let _ = ws.send_close(1003, "text frames only");
                false
            }
            Err(_) => false,
        }
    }

    /// Post-upgrade: replay buffered events past `lastSeq`
    /// (handled by the caller via the returned seq plan is
    /// split across handshake/connect) then `session.started`.
    fn on_connect(&mut self) {
        // `session.started` is emitted here; replay frames were
        // already sent by `handshake` through the pending
        // replay queue below.
        self.handler.emit_session_started();
    }

    /// Refuse a second connection while one is attached.
    fn reject_busy(mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
        let _ = read_handshake_head(&mut stream);
        let _ = stream
            .write_all(b"HTTP/1.1 409 Conflict\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let _ = stream.flush();
    }

    /// Perform the upgrade handshake. Auth is checked before
    /// the upgrade headers; on success the 101 response is
    /// written, buffered events past `lastSeq` are replayed,
    /// and the connected stream is returned.
    fn handshake(&mut self, mut stream: TcpStream) -> Option<WsStream> {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let head = read_handshake_head(&mut stream)?;
        let request = parse_handshake(&head)?;
        if !self.authorized(&request) {
            let _ = stream.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = stream.flush();
            return None;
        }
        if !request.upgrade_ok {
            let _ = stream.write_all(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = stream.flush();
            return None;
        }
        let accept = accept_key(&request.key);
        let response = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        if stream.write_all(response.as_bytes()).is_err() {
            return None;
        }
        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
        let mut ws = WsStream::new(stream);
        if let Some(last_seq) = request.last_seq {
            let earliest = self.handler.earliest_seq();
            match earliest {
                Some(first) if last_seq + 1 < first => {
                    self.handler.emit_immediate(
                        EventName::Error,
                        crate::ws_types::EventPayload::Error(crate::ws_types::ErrorBody::new(
                            "resync_required",
                            format!(
                                "events before seq {first} are no longer buffered; resync from the live stream"
                            ),
                        )),
                    );
                    for event in self.handler.take_immediate() {
                        if let Ok(text) = serde_json::to_string(&event) {
                            let _ = ws.send_text(&text);
                        }
                    }
                }
                _ => {
                    for event in self.handler.replay_since(last_seq) {
                        if let Ok(text) = serde_json::to_string(&event) {
                            let _ = ws.send_text(&text);
                        }
                    }
                }
            }
        }
        Some(ws)
    }

    fn authorized(&self, request: &HandshakeRequest) -> bool {
        let Some(token) = &self.config.token else {
            return true;
        };
        if let Some(header) = request.headers.get("authorization")
            && let Some(provided) = header.strip_prefix("Bearer ")
            && token_matches(provided, token)
        {
            return true;
        }
        request
            .query
            .get("token")
            .is_some_and(|provided| token_matches(provided, token))
    }
}

/// Constant-time-ish token equality (length still leaks via
/// timing of the fold bounds; acceptable for a loopback-only
/// optional token, and it avoids an early-exit compare).
#[must_use]
pub fn token_matches(provided: &str, expected: &str) -> bool {
    let (a, b) = (provided.as_bytes(), expected.as_bytes());
    let mut diff = a.len() ^ b.len();
    let max = a.len().max(b.len());
    for index in 0..max {
        let x = a.get(index).copied().unwrap_or(0);
        let y = b.get(index).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}
