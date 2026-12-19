use std::io::Read as _;
use std::io::Write as _;
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use flex_sdk_cli::fdb::protocol::ids;
use flex_sdk_cli::fdb::protocol::{
    Message, PayloadReader, PayloadWriter, read_message, write_message,
};
use flex_sdk_cli::fdb::session::{BindError, Session, SessionEvent, StepKind, Timeouts};

fn short_timeouts() -> Timeouts {
    // `response` is 2s, not milliseconds: only the bad-version test
    // ever waits it out in full. Under full-gate CPU load a mock
    // player thread can be starved well past a few hundred ms
    // between reading a handshake message and answering it, and a
    // spurious squelch timeout then fails the bind (FLEX-300).
    Timeouts {
        response: Duration::from_secs(2),
        get_var: Duration::from_millis(400),
        set_var: Duration::from_millis(400),
        swf_swd: Duration::from_millis(400),
    }
}

/// Run a mock player on an ephemeral port: answers the bind()
/// handshake (InOption per OutSetOption, InSquelch for the probe),
/// optionally never squelches (bad-version probe), then sends a
/// scripted trace + break and records what fdb sends back.
fn spawn_player(answer_squelch: bool) -> (u16, std::thread::JoinHandle<Vec<u32>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        // Mirror the client side's NODELAY (`Session::bind`): without
        // it, Nagle + delayed ACK inflate every handshake round-trip
        // by ~40ms on loopback (measured 41ms × 10 in bind; FLEX-300).
        stream.set_nodelay(true).expect("nodelay");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let mut received: Vec<u32> = Vec::new();
        while let Ok(message) = read_message(&mut stream) {
            received.push(message.command);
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
                    .expect("reply option");
                }
                ids::OUT_SET_SQUELCH => {
                    if answer_squelch {
                        let mut payload = PayloadWriter::new(4);
                        payload.dword(1);
                        write_message(
                            &mut stream,
                            &Message {
                                command: ids::IN_SQUELCH,
                                payload: payload.into_bytes(),
                            },
                        )
                        .expect("reply squelch");
                        // Scripted session traffic.
                        let mut trace = PayloadWriter::new(4);
                        trace.string("hello from player");
                        write_message(
                            &mut stream,
                            &Message {
                                command: ids::IN_TRACE,
                                payload: trace.into_bytes(),
                            },
                        )
                        .expect("trace");
                        let mut brk = PayloadWriter::new(4);
                        brk.dword(flex_sdk_cli::fdb::protocol::encode_location(3, 29));
                        brk.dword(1);
                        brk.dword(flex_sdk_cli::fdb::protocol::encode_location(3, 29));
                        brk.ptr(0x1234);
                        brk.string("main()");
                        write_message(
                            &mut stream,
                            &Message {
                                command: ids::IN_BREAK_AT_EXT,
                                payload: brk.into_bytes(),
                            },
                        )
                        .expect("break");
                    }
                }
                ids::OUT_EXIT => break,
                _ => {}
            }
            if received.len() > 64 {
                break;
            }
        }
        received
    });
    (port, handle)
}

#[test]
fn bind_handshake_then_trace_and_break_events() {
    let (port, player) = spawn_player(true);
    let session = Session::connect_to(port, short_timeouts(), 4).expect("bind");
    assert!(!session.is_halted());
    let first = session
        .next_event_timeout(Duration::from_secs(2))
        .expect("trace event");
    assert_eq!(first, SessionEvent::Trace("hello from player".to_string()));
    let second = session
        .next_event_timeout(Duration::from_secs(2))
        .expect("break event");
    match second {
        SessionEvent::Break(frames) => {
            assert_eq!(frames.len(), 1);
            assert_eq!(frames[0].file, 3);
            assert_eq!(frames[0].line, 29);
            assert_eq!(frames[0].stack, "main()");
            assert_eq!(frames[0].this_id, 0x1234);
        }
        other => panic!("expected Break, got {other:?}"),
    }
    assert!(session.is_halted());
    session.continue_execution().expect("continue");
    session.step(StepKind::Into).expect("step into");
    session.exit_player().expect("exit");
    let received = player.join().expect("player thread");
    assert!(received.contains(&ids::OUT_CONTINUE), "{received:?}");
    assert!(received.contains(&ids::OUT_STEP_INTO), "{received:?}");
    assert!(received.contains(&ids::OUT_EXIT), "{received:?}");
    // The 9-option block plus squelch precede session traffic.
    assert_eq!(
        received
            .iter()
            .filter(|&&c| c == ids::OUT_SET_OPTION)
            .count(),
        9
    );
    assert!(received.contains(&ids::OUT_SET_SQUELCH));
}

#[test]
fn missing_squelch_response_fails_bind_as_bad_version() {
    let (port, player) = spawn_player(false);
    let result = Session::connect_to(port, short_timeouts(), 4);
    match result {
        Err(BindError::BadVersion) => {}
        Err(error) => panic!("expected BadVersion, got {error:?}"),
        Ok(_) => panic!("expected BadVersion, bind succeeded"),
    }
    let _ = player.join();
}

#[test]
fn mock_player_sees_documented_option_values() {
    // Re-run the handshake while capturing option payloads.
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.set_nodelay(true).expect("nodelay");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let mut options: Vec<(String, String)> = Vec::new();
        while let Ok(message) = read_message(&mut stream) {
            match message.command {
                ids::OUT_SET_OPTION => {
                    let mut reader = PayloadReader::new(&message.payload, 4);
                    let name = reader.string().expect("option name");
                    let value = reader.string().expect("option value");
                    options.push((name, value));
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
                    .expect("reply");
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
                    .expect("squelch");
                    // Drain until the client goes away.
                    let mut sink = [0u8; 64];
                    let _ = stream.read(&mut sink);
                    break;
                }
                _ => break,
            }
        }
        options
    });
    let session = Session::connect_to(port, short_timeouts(), 4).expect("bind");
    drop(session);
    let options = handle.join().expect("thread");
    assert_eq!(options.len(), 9);
    assert_eq!(
        options[0],
        ("disable_script_stuck_dialog".to_string(), "on".to_string())
    );
    assert_eq!(options[2], ("break_on_fault".to_string(), "on".to_string()));
    assert_eq!(
        options[4],
        ("notify_on_failure".to_string(), "on".to_string())
    );
    assert_eq!(
        options[7],
        ("getter_timeout".to_string(), "1500".to_string())
    );
    assert_eq!(
        options[8],
        ("setter_timeout".to_string(), "5000".to_string())
    );
}

#[test]
fn bind_tolerates_option_reply_dripped_across_the_timeout() {
    // Regression (FLEX-300): the last InOption frame arrives in two
    // pieces straddling the 600ms response timeout below. That option
    // wait times out mid-frame; the bytes already read must survive
    // into the squelch wait, or the squelch probe reads the leftover
    // tail as a fresh header (garbage size, starved payload) and
    // fails BadVersion long after the player recovered. The mock
    // drips deterministically: size word, a pause past the timeout,
    // then the rest of the frame. Dripping the last reply leaves no
    // later option wait for the stream to self-heal in.
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.set_nodelay(true).expect("nodelay");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        let mut options_seen = 0u32;
        while let Ok(message) = read_message(&mut stream) {
            match message.command {
                ids::OUT_SET_OPTION => {
                    options_seen += 1;
                    let mut payload = PayloadWriter::new(4);
                    payload.string("ok");
                    payload.string("on");
                    let mut frame = Vec::new();
                    write_message(
                        &mut frame,
                        &Message {
                            command: ids::IN_OPTION,
                            payload: payload.into_bytes(),
                        },
                    )
                    .expect("frame");
                    if options_seen == 9 {
                        stream.write_all(&frame[..4]).expect("drip head");
                        std::thread::sleep(Duration::from_millis(800));
                        stream.write_all(&frame[4..]).expect("drip tail");
                    } else {
                        stream.write_all(&frame).expect("reply option");
                    }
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
                    .expect("squelch");
                    break;
                }
                _ => {}
            }
        }
        options_seen
    });
    let timeouts = Timeouts {
        response: Duration::from_millis(600),
        get_var: Duration::from_millis(600),
        set_var: Duration::from_millis(600),
        swf_swd: Duration::from_millis(600),
    };
    let session = Session::connect_to(port, timeouts, 4)
        .expect("bind survives a reply dripped across the response timeout");
    drop(session);
    assert_eq!(handle.join().expect("mock player thread"), 9);
}

#[test]
fn connect_refused_is_io_error() {
    // Bind then drop a listener to get a closed ephemeral port.
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let mut stream = TcpStream::connect(("127.0.0.1", port));
    assert!(stream.is_err());
    stream = TcpStream::connect(("127.0.0.1", port));
    assert!(stream.is_err());
}
