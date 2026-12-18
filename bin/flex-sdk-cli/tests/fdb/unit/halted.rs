use std::net::TcpListener;
use std::time::Duration;

use flex_sdk_cli::fdb::protocol::ids;
use flex_sdk_cli::fdb::protocol::{
    Message, PayloadReader, PayloadWriter, encode_location, read_message, write_message,
};
use flex_sdk_cli::fdb::state::CliState;
use flex_sdk_cli::fdb::variables::{AtomValue, K_NUMBER, K_STRING, format_value};

const SOURCE: &str = "package {\n  public class MyApp {\n    function onEnterFrame():void {\n      var counter:int = 41;\n    }\n  }\n}\n";

/// Player speaking the documented request/response shapes:
/// handshake, InScript(MyApp.mxml), halt at line 4; answers
/// OutGetVariable (counter=41 number atom), OutGetFrame
/// (locals+arguments sections), OutSetVariable (ack), records all.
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
                ids::OUT_GET_VARIABLE => {
                    let mut reader = PayloadReader::new(&message.payload, 4);
                    let id = reader.ptr().expect("id");
                    let name = reader.string().expect("name");
                    assert_eq!(id, 0x1234, "frame this id");
                    reply(&mut stream, ids::IN_GET_VARIABLE, |w| {
                        w.ptr(id);
                        w.string(&name);
                        w.word(K_NUMBER);
                        w.dword(0x20);
                        w.string("41");
                    });
                }
                ids::OUT_GET_FRAME => {
                    reply(&mut stream, ids::IN_FRAME, |w| {
                        w.dword(0);
                        w.dword(0); // no registers
                        // frame value (trashed by decoder)
                        w.ptr(0x1234);
                        w.string("this");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                        // local counter (IS_LOCAL)
                        w.ptr(0x1234);
                        w.string("counter");
                        w.word(K_NUMBER);
                        w.dword(0x20);
                        w.string("41");
                        // arguments marker + one argument
                        w.ptr(0x1234);
                        w.string("$arguments");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                        w.ptr(0x1234);
                        w.string("event");
                        w.word(K_STRING);
                        w.dword(0x10000);
                        w.string("evt");
                        // scopechain marker ends arguments
                        w.ptr(0x1234);
                        w.string("$scopechain");
                        w.word(K_NUMBER);
                        w.dword(0);
                        w.string("0");
                    });
                }
                ids::OUT_SET_VARIABLE => {
                    reply(&mut stream, ids::IN_SET_VARIABLE2, |_| {});
                }
                ids::OUT_SET_BREAKPOINTS => {
                    reply(&mut stream, ids::IN_SET_BREAKPOINT, |_| {});
                }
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

#[test]
fn list_around_halt_marks_current_line() {
    let (out, _) = drive(&[CONNECT, "list", "quit", "y"]);
    assert!(out.contains("=4     "), "{out}");
    assert!(out.contains("var counter:int = 41;"), "{out}");
}

#[test]
fn list_range_and_file_form() {
    let (out, _) = drive(&[CONNECT, "list 2 4", "quit", "y"]);
    assert!(out.contains("public class MyApp {"), "{out}");
    assert!(out.contains("=4     "), "{out}");
}

#[test]
fn print_plain_variable_uses_history_numbering() {
    let (out, commands) = drive(&[CONNECT, "print counter", "print", "quit", "y"]);
    assert!(out.contains("$1 = 41 (0x29)"), "{out}");
    assert!(commands.contains(&ids::OUT_GET_VARIABLE), "{commands:?}");
}

#[test]
fn print_expression_is_named_gate() {
    let (out, _) = drive(&[CONNECT, "print counter + 1", "quit", "y"]);
    assert!(
        out.contains("Command not supported in this context."),
        "{out}"
    );
}

#[test]
fn info_locals_and_arguments_from_frame() {
    let (out, commands) = drive(&[CONNECT, "info locals", "info arguments", "quit", "y"]);
    assert!(out.contains("counter = 41 (0x29)"), "{out}");
    assert!(out.contains("event = \"evt\""), "{out}");
    assert_eq!(
        commands
            .iter()
            .filter(|&&c| c == ids::OUT_GET_FRAME)
            .count(),
        2,
        "{commands:?}"
    );
}

#[test]
fn info_stack_cf_sources_targets() {
    let (out, _) = drive(&[
        CONNECT,
        "info stack",
        "cf",
        "info sources",
        "show uri",
        "quit",
        "y",
    ]);
    assert!(
        out.contains("#  0 onEnterFrame() at MyApp.mxml#3:4"),
        "{out}"
    );
    assert!(out.contains("MyApp.mxml#3:4"), "{out}");
    assert!(out.contains("No URI received from Player"), "{out}");
}

#[test]
fn frame_navigation_changes_display_frame() {
    let (out, _) = drive(&[CONNECT, "frame 5", "frame 0", "quit", "y"]);
    assert!(out.contains("out of range"), "{out}");
    assert!(out.contains("#  0 onEnterFrame()"), "{out}");
}

#[test]
fn set_scalar_variable_sends_out_set_variable() {
    let (out, commands) = drive(&[CONNECT, "set counter = 42", "quit", "y"]);
    assert!(commands.contains(&ids::OUT_SET_VARIABLE), "{commands:?}");
    assert!(!out.contains("did not respond"), "{out}");
}

#[test]
fn value_formatting_matches_reference_scalars() {
    assert_eq!(format_value(&AtomValue::Number(41.0)), "41 (0x29)");
    assert_eq!(format_value(&AtomValue::Number(1.5)), "1.5");
    assert_eq!(format_value(&AtomValue::Boolean(true)), "true");
    assert_eq!(format_value(&AtomValue::Str("a\"b".into())), "'a\"b'");
    assert_eq!(format_value(&AtomValue::Str("plain".into())), "\"plain\"");
    assert_eq!(format_value(&AtomValue::Null), "null");
    assert_eq!(format_value(&AtomValue::Undefined), "undefined");
    assert_eq!(format_value(&AtomValue::Number(f64::NAN)), "NaN");
}
