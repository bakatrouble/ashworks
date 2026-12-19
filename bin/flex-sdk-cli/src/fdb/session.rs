//! DJAPI session transport: listen/connect, `bind()` handshake, and
//! the reader-thread event pump.
//!
//! Port of `PlayerSession.bind()` + `DProtocol` threading shape
//! (SDK 4.16.1): after accepting the player socket (or connecting
//! out for `connect <port>`), the debugger sends the option block
//! (`OutSetOption`, each awaiting `InOption`), then
//! `OutSetSquelch(1)` awaiting `InSquelch` — no squelch response is
//! the version probe and fails the bind. A reader thread then pumps
//! framed messages into an event channel; `InProcessTag` is acked
//! inline with `OutProcessedTag` exactly as the reference does.
//!
//! Preference defaults mirror `PlayerSessionManager`:
//! response 750ms, get-variable 1500ms, set-variable/swf/swd 5000ms.

use std::collections::BTreeMap;
use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::fdb::protocol::ids;
use crate::fdb::protocol::{Message, PayloadWriter};
use crate::fdb::reader::{PartialFrame, spawn_reader};

/// Handshake/response timeouts (`PlayerSessionManager` defaults).
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub response: Duration,
    pub get_var: Duration,
    pub set_var: Duration,
    pub swf_swd: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            response: Duration::from_millis(750),
            get_var: Duration::from_millis(1500),
            set_var: Duration::from_millis(5000),
            swf_swd: Duration::from_millis(5000),
        }
    }
}

/// Events decoded from incoming player messages (the subset the
/// CLI pump prints or acts on; everything else arrives as
/// [`SessionEvent::Other`] for counters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// `InTrace` — `trace()` output line.
    Trace(String),
    /// `InErrorConsole` — console error line (`[Error] …`).
    ConsoleError(String),
    /// `InBreakAt` / `InBreakAtExt` halt with frame locations.
    Break(Vec<FrameInfo>),
    /// `InScript` — a source file registration.
    Script(ScriptInfo),
    /// `InRemoveScript`.
    RemoveScript(u32),
    /// `InParam` name/value (`movie` ⇒ session URI).
    Param(String, String),
    /// `InExit` — the player ended the session.
    Exit,
    /// `InContinue` — execution resumed.
    Continue,
    /// Any other incoming message, kept whole for `show net`.
    Other(Message),
    /// Reader thread ended (socket closed / IO error).
    Disconnected,
}

/// One stack frame from `InBreakAtExt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameInfo {
    pub file: u32,
    pub line: u32,
    pub this_id: u64,
    pub stack: String,
}

/// `InScript` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptInfo {
    pub module: u32,
    pub bitmap: u32,
    pub name: String,
    pub text: String,
    pub swf_index: Option<u32>,
}

/// Bind failure kinds mirroring the reference exceptions.
#[derive(Debug)]
pub enum BindError {
    /// IO failure while talking to the player.
    Io(io::Error),
    /// No `InSquelch` response — `VersionException` ("bad version").
    BadVersion,
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BindError::Io(error) => write!(f, "{error}"),
            BindError::BadVersion => write!(f, "Command not supported in this context."),
        }
    }
}

impl std::error::Error for BindError {}

/// An established debug session.
pub struct Session {
    writer: Arc<Mutex<TcpStream>>,
    events: std::sync::mpsc::Receiver<SessionEvent>,
    pub timeouts: Timeouts,
    pub messages_sent: Arc<AtomicU64>,
    pub messages_received: Arc<AtomicU64>,
    halted: Arc<AtomicBool>,
    pub options: Arc<Mutex<BTreeMap<String, String>>>,
    pub params: Arc<Mutex<BTreeMap<String, String>>>,
    ptr_size: Arc<AtomicUsize>,
}

impl Session {
    /// Bind on an already-connected socket: option block + squelch
    /// probe, then start the reader thread. Interleaved non-response
    /// messages seen during the handshake are replayed to the pump
    /// first (reference counts responses by type, never discards).
    pub fn bind(
        stream: TcpStream,
        timeouts: Timeouts,
        ptr_size: usize,
    ) -> Result<Session, BindError> {
        stream
            .set_read_timeout(Some(timeouts.response.max(Duration::from_millis(50))))
            .map_err(BindError::Io)?;
        let _ = stream.set_nodelay(true);
        let mut reader = stream.try_clone().map_err(BindError::Io)?;
        let options_block: [(&str, &str); 9] = [
            ("disable_script_stuck_dialog", "on"),
            ("disable_script_stuck", "on"),
            ("break_on_fault", "on"),
            ("enumerate_override", "on"),
            ("notify_on_failure", "on"),
            ("invoke_setters", "on"),
            ("swf_load_messages", "on"),
            ("getter_timeout", "1500"),
            ("setter_timeout", "5000"),
        ];
        let mut pending: Vec<Message> = Vec::new();
        // Incomplete-frame carry-over: a wait expiring mid-frame
        // must not discard the bytes read (see `PartialFrame`).
        let mut partial = PartialFrame::default();
        let mut writer = stream;
        for (option, value) in options_block {
            let mut message = Message::new(ids::OUT_SET_OPTION);
            let mut payload = PayloadWriter::new(ptr_size);
            payload.string(option);
            payload.string(value);
            message.payload = payload.into_bytes();
            write_and_count(&mut writer, &message)?;
            let got = wait_for(
                &mut reader,
                ids::IN_OPTION,
                timeouts.response,
                &mut pending,
                &mut partial,
            );
            if got.is_none() {
                // Reference tolerates missing InOption (options are
                // best-effort); only squelch gates the version.
            }
        }
        // Squelch probe: OutSetSquelch(1) awaiting InSquelch.
        let mut squelch = Message::new(ids::OUT_SET_SQUELCH);
        let mut payload = PayloadWriter::new(ptr_size);
        payload.dword(1);
        squelch.payload = payload.into_bytes();
        write_and_count(&mut writer, &squelch)?;
        if wait_for(
            &mut reader,
            ids::IN_SQUELCH,
            timeouts.response,
            &mut pending,
            &mut partial,
        )
        .is_none()
        {
            return Err(BindError::BadVersion);
        }
        let _ = writer.set_write_timeout(Some(timeouts.response));
        let shared_writer = Arc::new(Mutex::new(writer));
        let (tx, rx) = std::sync::mpsc::channel();
        let halted = Arc::new(AtomicBool::new(false));
        let sent = Arc::new(AtomicU64::new(0));
        let received = Arc::new(AtomicU64::new(0));
        let options = Arc::new(Mutex::new(BTreeMap::new()));
        let params = Arc::new(Mutex::new(BTreeMap::new()));
        let ptr_size_arc = Arc::new(AtomicUsize::new(ptr_size));
        spawn_reader(
            reader,
            pending,
            tx.clone(),
            Arc::clone(&shared_writer),
            Arc::clone(&halted),
            Arc::clone(&received),
            Arc::clone(&options),
            Arc::clone(&params),
            Arc::clone(&ptr_size_arc),
        );
        Ok(Session {
            writer: shared_writer,
            events: rx,
            timeouts,
            messages_sent: sent,
            messages_received: received,
            halted,
            options,
            params,
            ptr_size: ptr_size_arc,
        })
    }

    /// Listen on `port` (7935) and bind the first player that
    /// connects. Blocks until a connection arrives.
    pub fn accept_on(port: u16, timeouts: Timeouts, ptr_size: usize) -> Result<Session, BindError> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).map_err(BindError::Io)?;
        let (stream, _) = listener.accept().map_err(BindError::Io)?;
        Self::bind(stream, timeouts, ptr_size)
    }

    /// Connect out to a player listening on `port` (7936, mobile)
    /// and bind. Blocks until the connection is made.
    pub fn connect_to(
        port: u16,
        timeouts: Timeouts,
        ptr_size: usize,
    ) -> Result<Session, BindError> {
        let stream = TcpStream::connect(("127.0.0.1", port)).map_err(BindError::Io)?;
        Self::bind(stream, timeouts, ptr_size)
    }

    #[must_use]
    pub fn is_halted(&self) -> bool {
        self.halted.load(Ordering::SeqCst)
    }

    /// Send one fire-and-forget message (continue/step/exit family
    /// carry no payload in the reference).
    pub fn send_simple(&self, command: u32) -> io::Result<()> {
        self.send_message(&Message::new(command))
    }

    /// Send `OutContinue`.
    pub fn continue_execution(&self) -> io::Result<()> {
        self.send_simple(ids::OUT_CONTINUE)
    }

    /// Send `OutStepOver` / `OutStepInto` / `OutStepOut`.
    pub fn step(&self, kind: StepKind) -> io::Result<()> {
        self.send_simple(kind.command())
    }

    /// Send `OutExit` with the reference 1-byte payload
    /// (`unbind`: terminate-request byte; 0 = just disconnect, the
    /// default — only AIR players advertise terminate capability).
    pub fn exit_player(&self) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.byte(0);
        self.send_message(&Message {
            command: ids::OUT_EXIT,
            payload: payload.into_bytes(),
        })
    }

    /// Send a fully-formed message.
    pub fn send_message(&self, message: &Message) -> io::Result<()> {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::fdb::protocol::write_message(&mut *writer, message)?;
        self.messages_sent.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    /// Poll one pending event without blocking.
    #[must_use]
    pub fn poll_event(&self) -> Option<SessionEvent> {
        self.events.try_recv().ok()
    }

    /// Block until the next event or `timeout` elapses.
    #[must_use]
    pub fn next_event_timeout(&self, timeout: Duration) -> Option<SessionEvent> {
        self.events.recv_timeout(timeout).ok()
    }

    #[must_use]
    pub fn ptr_size(&self) -> usize {
        self.ptr_size.load(Ordering::SeqCst)
    }
}

/// Execution stepping modes (`OutStepOver`/`OutStepInto`/`OutStepOut`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Over,
    Into,
    Out,
}

impl StepKind {
    #[must_use]
    pub fn command(self) -> u32 {
        match self {
            StepKind::Over => ids::OUT_STEP_OVER,
            StepKind::Into => ids::OUT_STEP_INTO,
            StepKind::Out => ids::OUT_STEP_OUT,
        }
    }
}

fn write_and_count(writer: &mut TcpStream, message: &Message) -> Result<(), BindError> {
    crate::fdb::protocol::write_message(writer, message).map_err(BindError::Io)
}

/// Read until a message of `want` arrives (or the deadline passes);
/// interleaved messages are stashed in `pending` in arrival order.
/// Frame assembly goes through `partial`, so a deadline expiring
/// mid-frame keeps the partial bytes for the next wait instead of
/// desyncing the stream (FLEX-300). A fatal socket error (EOF
/// included) ends the wait immediately, as before.
fn wait_for(
    reader: &mut TcpStream,
    want: u32,
    timeout: Duration,
    pending: &mut Vec<Message>,
    partial: &mut PartialFrame,
) -> Option<Message> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(pos) = pending.iter().position(|message| message.command == want) {
            return Some(pending.remove(pos));
        }
        match partial.read_message(reader, deadline) {
            Ok(Some(message)) if message.command == want => return Some(message),
            Ok(Some(message)) => pending.push(message),
            // Deadline reached (any partial frame stays buffered in
            // `partial` for the next wait), or fatal socket error.
            Ok(None) | Err(_) => return None,
        }
    }
}
