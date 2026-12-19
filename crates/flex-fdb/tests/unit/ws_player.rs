//! Scripted loopback fake Flash Player for FLEX-312 tests:
//! answers the DJAPI `bind()` handshake, registers one script,
//! halts at a known frame, and replies to the request shapes
//! the WS dispatch sends (`InSetBreakpoint`, `InFrame`,
//! `InGetVariable`, `InSetVariable[2]`, break on
//! continue/step/stop). Records every received message for
//! wire assertions.

use std::io::Write as _;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flex_fdb::protocol::ids;
use flex_fdb::protocol::{Message, PayloadReader, PayloadWriter, read_message, write_message};
use flex_fdb::variables::{ATTR_IS_LOCAL, K_NUMBER, K_STRING};

pub const SCRIPT_MODULE: u32 = 3;
pub const FRAME_LINE: u32 = 29;
pub const THIS_ID: u64 = 0x1234;

pub struct FakePlayer {
    pub port: u16,
    pub received: Arc<Mutex<Vec<Message>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl FakePlayer {
    pub fn received_commands(&self) -> Vec<u32> {
        self.received
            .lock()
            .expect("received lock")
            .iter()
            .map(|message| message.command)
            .collect()
    }

    pub fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            handle.join().expect("fake player thread");
        }
    }
}

fn send(stream: &mut std::net::TcpStream, command: u32, payload: Vec<u8>) {
    write_message(stream, &Message { command, payload }).expect("fake player send");
    let _ = stream.flush();
}

fn script_payload() -> Vec<u8> {
    let mut payload = PayloadWriter::new(4);
    payload.dword(SCRIPT_MODULE);
    payload.dword(0);
    payload.string("base;pkg;Main.as");
    payload.string("line one\nline two\nfunction run() {\n  return;\n}\n");
    payload.dword(0);
    payload.into_bytes()
}

fn break_payload() -> Vec<u8> {
    let mut payload = PayloadWriter::new(4);
    payload.dword(flex_fdb::protocol::encode_location(
        SCRIPT_MODULE,
        FRAME_LINE,
    ));
    payload.dword(1);
    payload.dword(flex_fdb::protocol::encode_location(
        SCRIPT_MODULE,
        FRAME_LINE,
    ));
    payload.ptr(THIS_ID);
    payload.string("run()");
    payload.into_bytes()
}

fn variable_entry(payload: &mut PayloadWriter, name: &str, o_type: u16, flags: u32, text: &str) {
    payload.string(name);
    payload.word(o_type);
    payload.dword(flags);
    payload.string(text);
}

fn frame_payload() -> Vec<u8> {
    let mut payload = PayloadWriter::new(4);
    payload.dword(0); // depth 0
    payload.dword(0); // no register atoms follow
    // First entry is the trashed frame value itself.
    payload.ptr(THIS_ID);
    variable_entry(&mut payload, "this", K_NUMBER, 0, "0");
    payload.ptr(THIS_ID);
    variable_entry(&mut payload, "count", K_NUMBER, ATTR_IS_LOCAL, "42");
    payload.ptr(THIS_ID);
    variable_entry(&mut payload, "$arguments", K_STRING, 0, "");
    payload.ptr(THIS_ID);
    variable_entry(&mut payload, "who", K_STRING, 0, "bob");
    payload.into_bytes()
}

fn get_variable_payload(name: &str) -> Vec<u8> {
    let mut payload = PayloadWriter::new(4);
    payload.ptr(THIS_ID);
    if name == "who" {
        variable_entry(&mut payload, "who", K_STRING, 0, "bob");
    } else {
        variable_entry(&mut payload, "count", K_NUMBER, 0, "42");
    }
    payload.into_bytes()
}

pub fn spawn_fake_player() -> FakePlayer {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fake player listen");
    let port = listener.local_addr().expect("fake player addr").port();
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("fake player accept");
        stream.set_nodelay(true).expect("nodelay");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        while let Ok(message) = read_message(&mut stream) {
            sink.lock().expect("sink lock").push(message.clone());
            match message.command {
                ids::OUT_SET_OPTION => {
                    let mut payload = PayloadWriter::new(4);
                    payload.string("ok");
                    payload.string("on");
                    send(&mut stream, ids::IN_OPTION, payload.into_bytes());
                }
                ids::OUT_SET_SQUELCH => {
                    let mut payload = PayloadWriter::new(4);
                    payload.dword(1);
                    send(&mut stream, ids::IN_SQUELCH, payload.into_bytes());
                    send(&mut stream, ids::IN_SCRIPT, script_payload());
                    let mut trace = PayloadWriter::new(4);
                    trace.string("hello from player");
                    send(&mut stream, ids::IN_TRACE, trace.into_bytes());
                    send(&mut stream, ids::IN_BREAK_AT_EXT, break_payload());
                }
                ids::OUT_SET_BREAKPOINTS => {
                    let mut payload = PayloadWriter::new(4);
                    payload.dword(1);
                    send(&mut stream, ids::IN_SET_BREAKPOINT, payload.into_bytes());
                }
                ids::OUT_GET_FRAME => {
                    send(&mut stream, ids::IN_FRAME, frame_payload());
                }
                ids::OUT_GET_VARIABLE => {
                    let mut reader = PayloadReader::new(&message.payload, 4);
                    let _id = reader.ptr();
                    let name = reader.string().unwrap_or_default();
                    // Extra trace before the reply: exercises
                    // event-before-response ordering/replay.
                    let mut trace = PayloadWriter::new(4);
                    trace.string("second trace");
                    send(&mut stream, ids::IN_TRACE, trace.into_bytes());
                    send(
                        &mut stream,
                        ids::IN_GET_VARIABLE,
                        get_variable_payload(&name),
                    );
                }
                ids::OUT_SET_VARIABLE => {
                    let mut reader = PayloadReader::new(&message.payload, 4);
                    let _id = reader.ptr();
                    let _name = reader.string().unwrap_or_default();
                    let type_name = reader.string().unwrap_or_default();
                    let command = if type_name == "string" {
                        ids::IN_SET_VARIABLE
                    } else {
                        ids::IN_SET_VARIABLE2
                    };
                    send(&mut stream, command, Vec::new());
                }
                ids::OUT_CONTINUE | ids::OUT_STEP_INTO | ids::OUT_STEP_OVER | ids::OUT_STEP_OUT => {
                    send(&mut stream, ids::IN_CONTINUE, Vec::new());
                    send(&mut stream, ids::IN_BREAK_AT_EXT, break_payload());
                }
                ids::OUT_STOP_DEBUG => {
                    send(&mut stream, ids::IN_BREAK_AT_EXT, break_payload());
                }
                ids::OUT_EXIT => break,
                _ => {}
            }
            if received_len(&sink) > 256 {
                break;
            }
        }
    });
    FakePlayer {
        port,
        received,
        handle: Some(handle),
    }
}

fn received_len(received: &Arc<Mutex<Vec<Message>>>) -> usize {
    received.lock().expect("received lock").len()
}
