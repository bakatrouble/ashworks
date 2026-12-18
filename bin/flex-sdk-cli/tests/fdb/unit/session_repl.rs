use std::net::TcpListener;
use std::time::Duration;

use flex_sdk_cli::fdb::protocol::ids;
use flex_sdk_cli::fdb::protocol::{
    Message, PayloadWriter, encode_location, read_message, write_message,
};
use flex_sdk_cli::fdb::state::CliState;

/// What the mock player recorded: command ids and the exit payload.
type Recorded = (Vec<u32>, Vec<u8>);

/// Mock player: answers the bind handshake, registers one script,
/// halts in it, then per `OUT_CONTINUE` emits a trace + fresh halt.
/// Records every command id (+exit payload) fdb sends back.
fn spawn_player() -> (u16, std::thread::JoinHandle<Recorded>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        let mut commands: Vec<u32> = Vec::new();
        let mut exit_payload: Vec<u8> = Vec::new();
        while let Ok(message) = read_message(&mut stream) {
            commands.push(message.command);
            match message.command {
                ids::OUT_SET_OPTION => {
                    let mut payload = PayloadWriter::new(4);
                    payload.string("ok");
                    payload.string("on");
                    write_message(
                        &mut stream,
                        &Message {
                            command: ids::IN_OPTION,
                            payload: payload.into_bytes(),
                        },
                    )
                    .expect("option reply");
                }
                ids::OUT_SET_SQUELCH => {
                    let mut payload = PayloadWriter::new(4);
                    payload.dword(1);
                    write_message(
                        &mut stream,
                        &Message {
                            command: ids::IN_SQUELCH,
                            payload: payload.into_bytes(),
                        },
                    )
                    .expect("squelch reply");
                    // InScript: module, bitmap, name, text, swfIndex.
                    let mut script = PayloadWriter::new(4);
                    script.dword(3);
                    script.dword(0);
                    script.string("C:\\src;app;MyApp.mxml");
                    script.string("package { }");
                    script.dword(0);
                    write_message(
                        &mut stream,
                        &Message {
                            command: ids::IN_SCRIPT,
                            payload: script.into_bytes(),
                        },
                    )
                    .expect("script");
                    send_break(&mut stream);
                }
                ids::OUT_SET_BREAKPOINTS => {
                    write_message(
                        &mut stream,
                        &Message {
                            command: ids::IN_SET_BREAKPOINT,
                            payload: Vec::new(),
                        },
                    )
                    .expect("set breakpoint reply");
                }
                ids::OUT_CONTINUE => {
                    let mut trace = PayloadWriter::new(4);
                    trace.string("after continue");
                    write_message(
                        &mut stream,
                        &Message {
                            command: ids::IN_TRACE,
                            payload: trace.into_bytes(),
                        },
                    )
                    .expect("trace");
                    send_break(&mut stream);
                }
                ids::OUT_EXIT => {
                    exit_payload.clone_from(&message.payload);
                    break;
                }
                _ => {}
            }
        }
        (commands, exit_payload)
    });
    (port, handle)
}

fn send_break(stream: &mut std::net::TcpStream) {
    let mut payload = PayloadWriter::new(4);
    payload.dword(encode_location(3, 29));
    payload.dword(1);
    payload.dword(encode_location(3, 29));
    payload.ptr(0x1234);
    payload.string("onEnterFrame");
    write_message(
        stream,
        &Message {
            command: ids::IN_BREAK_AT_EXT,
            payload: payload.into_bytes(),
        },
    )
    .expect("break");
}

fn drive_player(lines: &[String]) -> (String, CliState, Recorded) {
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
    let state = repl.into_state();
    let record = player.join().expect("player");
    (out, state, record)
}

#[test]
fn connect_banners_halt_continue_trace_and_exit() {
    let (out, state, (commands, exit_payload)) = drive_player(&[
        "connect {PORT}".to_string(),
        "continue".to_string(),
        "quit".to_string(),
        "y".to_string(),
    ]);
    assert!(out.contains("Trying to connect to Player"), "{out}");
    assert!(out.contains("Player connected; session starting."), "{out}");
    assert!(
        out.contains("Execution halted, onEnterFrame() at MyApp.mxml:29"),
        "{out}"
    );
    assert!(
        out.contains("Set breakpoints and then type 'continue' to resume the session."),
        "{out}"
    );
    assert!(out.contains("[trace] after continue"), "{out}");
    assert_eq!(
        commands.iter().filter(|&&c| c == ids::OUT_CONTINUE).count(),
        1,
        "{commands:?}"
    );
    // OutExit carries the 1-byte terminate-request payload (0).
    assert_eq!(exit_payload, vec![0u8], "{commands:?}");
    assert!(!state.connected);
}

#[test]
fn second_run_reports_session_in_progress() {
    let (out, _, _) = drive_player(&[
        "connect {PORT}".to_string(),
        "run".to_string(),
        "quit".to_string(),
        "y".to_string(),
    ]);
    assert!(out.contains("Session already in progress"), "{out}");
}

#[test]
fn quit_confirmation_declined_keeps_session() {
    let (out, state, _) = drive_player(&[
        "connect {PORT}".to_string(),
        "quit".to_string(),
        "n".to_string(),
        "kill".to_string(),
        "n".to_string(),
        "quit".to_string(),
        "y".to_string(),
    ]);
    assert_eq!(out.matches("Not confirmed.").count(), 2, "{out}");
    assert!(!state.connected, "final y should have exited the session");
}

#[test]
fn break_command_sets_wire_breakpoint() {
    let (out, state, (commands, _)) = drive_player(&[
        "connect {PORT}".to_string(),
        "break MyApp.mxml:29".to_string(),
        "info breakpoints".to_string(),
        "quit".to_string(),
        "y".to_string(),
    ]);
    assert!(
        out.contains("Breakpoint 1: file MyApp.mxml, line 29"),
        "{out}"
    );
    assert!(out.contains("MyApp.mxml:29"), "{out}");
    assert!(commands.contains(&ids::OUT_SET_BREAKPOINTS), "{commands:?}");
    assert_eq!(state.breakpoints.len(), 1);
}
