use std::net::TcpListener;
use std::time::Duration;

use flex_sdk_cli::fdb::protocol::ids;
use flex_sdk_cli::fdb::protocol::{
    Message, PayloadReader, PayloadWriter, encode_location, read_message, write_message,
};
use flex_sdk_cli::fdb::state::CliState;
use flex_sdk_cli::fdb::variables::{K_NUMBER, K_STRING};

const SOURCE: &str = "package {\n\
  public class MyApp {\n\
    function onEnterFrame():void {\n\
      var counter:int = 41;\n\
    }\n\
    function helper():void {}\n\
  }\n\
}\n";

/// Player answering: handshake, script+halt; OutAddWatch2 →
/// InWatch2; OutSetExceptionBreakpoint → InSetExceptionBreakpoint;
/// OutPassAllExceptionsToDebugger → InPassAllExceptionsToDebugger;
/// OutStopDebug → fresh break; OutGetVariable → number atom;
/// OutGetFrame → locals(args) frame.
#[expect(
    clippy::match_same_arms,
    reason = "each arm replies with its own paired In id"
)]
fn spawn_player() -> (u16, std::thread::JoinHandle<Vec<u32>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        let mut commands: Vec<u32> = Vec::new();
        while let Ok(message) = read_message(&mut stream) {
            commands.push(message.command);
            match message.command {
                ids::OUT_SET_OPTION => reply(&mut stream, ids::IN_OPTION, |w| {
                    w.string("ok");
                    w.string("on");
                }),
                ids::OUT_SET_SQUELCH => {
                    reply(&mut stream, ids::IN_SQUELCH, |w| w.dword(1));
                    reply(&mut stream, ids::IN_SCRIPT, |w| {
                        w.dword(3);
                        w.dword(0);
                        w.string("C:\\src;app;MyApp.mxml");
                        w.string(SOURCE);
                        w.dword(0);
                    });
                    send_break(&mut stream);
                }
                ids::OUT_ADD_WATCH2 => reply(&mut stream, ids::IN_WATCH2, |_| {}),
                ids::OUT_SET_EXCEPTION_BREAKPOINT => {
                    reply(&mut stream, ids::IN_SET_EXCEPTION_BREAKPOINT, |_| {});
                }
                ids::OUT_PASS_ALL_EXCEPTIONS => {
                    reply(&mut stream, ids::IN_PASS_ALL_EXCEPTIONS, |_| {});
                }
                ids::OUT_STOP_DEBUG => send_break(&mut stream),
                ids::OUT_GET_VARIABLE => {
                    let mut reader = PayloadReader::new(&message.payload, 4);
                    let _id = reader.ptr().expect("id");
                    let name = reader.string().expect("name");
                    reply(&mut stream, ids::IN_GET_VARIABLE, |w| {
                        w.ptr(0x1234);
                        w.string(&name);
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("41");
                    });
                }
                ids::OUT_GET_FRAME => {
                    reply(&mut stream, ids::IN_FRAME, |w| {
                        w.dword(0);
                        w.dword(0);
                        w.ptr(0x1234);
                        w.string("this");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                        w.ptr(0x1234);
                        w.string("$arguments");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                        w.ptr(0x1234);
                        w.string("event");
                        w.word(K_STRING);
                        w.dword(0);
                        w.string("evt");
                        w.ptr(0x1234);
                        w.string("$scopechain");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                        w.ptr(0x1234);
                        w.string("counter");
                        w.word(K_NUMBER);
                        w.dword(0x20);
                        w.string("41");
                    });
                }
                ids::OUT_CONTINUE => send_break(&mut stream),
                ids::OUT_SET_BREAKPOINTS => reply(&mut stream, ids::IN_SET_BREAKPOINT, |_| {}),
                ids::OUT_EXIT => break,
                _ => {}
            }
        }
        commands
    });
    (port, handle)
}

fn reply<F: FnOnce(&mut PayloadWriter)>(stream: &mut std::net::TcpStream, command: u32, fill: F) {
    let mut payload = PayloadWriter::new(4);
    fill(&mut payload);
    write_message(
        stream,
        &Message {
            command,
            payload: payload.into_bytes(),
        },
    )
    .expect("reply");
}

fn send_break(stream: &mut std::net::TcpStream) {
    reply(stream, ids::IN_BREAK_AT_EXT, |w| {
        w.dword(encode_location(3, 4));
        w.dword(1);
        w.dword(encode_location(3, 4));
        w.ptr(0x1234);
        w.string("onEnterFrame");
    });
}

fn drive(lines: &[&str]) -> (String, Vec<u32>) {
    let (port, player) = spawn_player();
    let full: Vec<String> = lines
        .iter()
        .map(|line| line.replace("{PORT}", &port.to_string()))
        .collect();
    let mut out = String::new();
    let state = CliState::new("/tmp".to_string());
    let mut repl = flex_sdk_cli::fdb::repl::Repl::new(state, &mut out);
    let mut keyboard = full.into_iter();
    repl.run_lines(std::iter::empty::<String>(), &mut keyboard);
    drop(repl);
    (out, player.join().expect("player"))
}

const CONNECT: &str = "connect {PORT}";

/// Offline drive (no player spawned) for tests that never connect.
fn drive_offline(lines: &[&str]) -> String {
    let mut out = String::new();
    let state = CliState::new("/tmp".to_string());
    let mut repl = flex_sdk_cli::fdb::repl::Repl::new(state, &mut out);
    let mut keyboard = lines
        .iter()
        .map(|line| (*line).to_string())
        .collect::<Vec<_>>()
        .into_iter();
    repl.run_lines(std::iter::empty::<String>(), &mut keyboard);
    drop(repl);
    out
}

#[test]
fn awatch_is_unknown_like_reference() {
    let out = drive_offline(&["awatch foo", "quit"]);
    assert!(
        out.contains("Unknown command 'awatch', ignoring it"),
        "{out}"
    );
}

#[test]
fn handle_table_defaults_and_updates() {
    let out = drive_offline(&[
        "handle",
        "handle recursion_limit",
        "handle all stop print",
        "info handle",
        "handle bogus stop",
        "quit",
    ]);
    assert!(
        out.contains("Argument required (fault to handle)."),
        "{out}"
    );
    assert!(
        out.contains("Fault                         Stop    Print     Description"),
        "{out}"
    );
    assert!(out.contains("recursion_limit"), "{out}");
    assert!(out.contains("Unrecognized fault."), "{out}");
}

#[test]
fn watch_and_catch_send_wire() {
    let (out, commands) = drive(&[
        CONNECT,
        "watch counter",
        "catch ReferenceError",
        "catch *",
        "quit",
        "y",
    ]);
    assert!(commands.contains(&ids::OUT_ADD_WATCH2), "{commands:?}");
    assert!(
        commands.contains(&ids::OUT_SET_EXCEPTION_BREAKPOINT),
        "{commands:?}"
    );
    assert!(
        commands.contains(&ids::OUT_PASS_ALL_EXCEPTIONS),
        "{commands:?}"
    );
    assert!(!out.contains("could not be set"), "{out}");
}

#[test]
fn halt_reports_stopped() {
    let (out, _) = drive(&[CONNECT, "continue", "halt", "quit", "y"]);
    assert!(
        out.contains("Attempting to suspend Player execution..."),
        "{out}"
    );
    assert!(out.contains("Player stopped"), "{out}");
}

#[test]
fn info_functions_text_scan() {
    let (out, _) = drive(&[CONNECT, "info functions", "quit", "y"]);
    assert!(out.contains("Functions in MyApp.mxml#3"), "{out}");
    assert!(out.contains(" onEnterFrame 3"), "{out}");
    assert!(out.contains(" helper 6"), "{out}");
}

#[test]
fn what_reports_argument_and_global() {
    let (out, _) = drive(&[CONNECT, "what event", "what missing", "quit", "y"]);
    assert!(out.contains("argument"), "{out}");
    assert!(out.contains("_global"), "{out}");
}

#[test]
fn info_workers_main_thread() {
    let (out, _) = drive(&[CONNECT, "info workers", "quit", "y"]);
    assert!(out.contains("Main Thread 0 - Suspended (Active)"), "{out}");
}

#[test]
fn condition_set_and_clear() {
    let (out, _) = drive(&[
        CONNECT,
        "break MyApp.mxml:4",
        "condition 1 counter > 0",
        "condition 1",
        "condition 9 x",
        "quit",
        "y",
    ]);
    assert!(out.contains("Breakpoint 1 now unconditional."), "{out}");
    assert!(out.contains("No breakpoint number 9"), "{out}");
}

#[test]
fn commands_multiline_collection() {
    let (out, _) = drive(&[
        CONNECT,
        "break MyApp.mxml:4",
        "commands",
        "silent",
        "print counter",
        "end",
        "info breakpoints",
        "quit",
        "y",
    ]);
    assert!(
        out.contains("Type commands for when breakpoint 1 is hit"),
        "{out}"
    );
    assert!(out.contains('>'), "{out}");
    assert!(out.contains("breakpoint"), "{out}");
}

#[test]
fn viewswf_filter_hides_other_swfs() {
    let (out, _) = drive(&[
        CONNECT,
        "viewswf 7",
        "info sources",
        "viewswf",
        "info sources",
        "quit",
        "y",
    ]);
    assert_eq!(out.matches("MyApp.mxml#3").count(), 1, "{out}");
}

#[test]
fn display_evaluates_on_halt() {
    let (out, _) = drive(&[CONNECT, "display counter", "continue", "quit", "y"]);
    assert!(out.matches("counter = 41 (0x29)").count() >= 1, "{out}");
}

#[test]
fn show_variable_raw_fetch() {
    let (out, commands) = drive(&[CONNECT, "show variable 4660 counter", "quit", "y"]);
    assert!(out.contains("counter = 41 (0x29)"), "{out}");
    assert!(commands.contains(&ids::OUT_GET_VARIABLE), "{commands:?}");
}
