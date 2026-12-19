//! Reader-thread pump for [`crate::fdb::session::Session`]: decodes
//! framed player messages into [`SessionEvent`]s, acks
//! `InProcessTag` inline, and tracks halted/option/param state
//! (port of the `DProtocol` RX loop + `PlayerSession`/
//! `DManager` message dispatch subset).

use std::collections::BTreeMap;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::fdb::protocol::ids;
use crate::fdb::protocol::{Message, PayloadReader, decode_file, decode_line};
use crate::fdb::session::{FrameInfo, ScriptInfo, SessionEvent};

#[expect(
    clippy::too_many_arguments,
    reason = "reader thread captures the whole session bundle"
)]
pub(crate) fn spawn_reader(
    mut reader: TcpStream,
    pending: Vec<Message>,
    tx: std::sync::mpsc::Sender<SessionEvent>,
    writer: Arc<Mutex<TcpStream>>,
    halted: Arc<AtomicBool>,
    received: Arc<AtomicU64>,
    options: Arc<Mutex<BTreeMap<String, String>>>,
    params: Arc<Mutex<BTreeMap<String, String>>>,
    ptr_size: Arc<AtomicUsize>,
) {
    let _ = reader.set_read_timeout(None);
    std::thread::spawn(move || {
        let dispatch = |message: &Message, tx: &std::sync::mpsc::Sender<SessionEvent>| {
            received.fetch_add(1, Ordering::SeqCst);
            let mut input = PayloadReader::new(&message.payload, ptr_size.load(Ordering::SeqCst));
            match message.command {
                ids::IN_VERSION => {
                    // DManager: dword version + optional ptr-size byte
                    // (default 4); negotiated here for later decodes.
                    let _version = input.dword().unwrap_or(0);
                    let size = if input.remaining() >= 1 {
                        usize::from(input.byte().unwrap_or(4))
                    } else {
                        4
                    };
                    ptr_size.store(size, Ordering::SeqCst);
                    let _ = tx.send(SessionEvent::Other(message.clone()));
                }
                ids::IN_ERROR_CONSOLE => {
                    if let Ok(text) = input.string() {
                        let _ = tx.send(SessionEvent::ConsoleError(text));
                    }
                }
                ids::IN_TRACE => {
                    if let Ok(text) = input.string() {
                        let _ = tx.send(SessionEvent::Trace(text));
                    }
                }
                ids::IN_BREAK_AT | ids::IN_BREAK_AT_EXT => {
                    halted.store(true, Ordering::SeqCst);
                    let _ = tx.send(SessionEvent::Break(decode_break(
                        &mut input,
                        message.command == ids::IN_BREAK_AT_EXT,
                    )));
                }
                ids::IN_SCRIPT => {
                    let _ = tx.send(SessionEvent::Script(ScriptInfo {
                        module: input.dword().unwrap_or(0),
                        bitmap: input.dword().unwrap_or(0),
                        name: input.string().unwrap_or_default(),
                        text: input.string().unwrap_or_default(),
                        swf_index: if input.remaining() >= 4 {
                            input.dword().ok()
                        } else {
                            None
                        },
                    }));
                }
                ids::IN_REMOVE_SCRIPT => {
                    let _ = tx.send(SessionEvent::RemoveScript(input.dword().unwrap_or(0)));
                }
                ids::IN_PARAM => {
                    let name = input.string().unwrap_or_default();
                    let value = input.string().unwrap_or_default();
                    params
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(name.clone(), value.clone());
                    let _ = tx.send(SessionEvent::Param(name, value));
                }
                ids::IN_OPTION => {
                    let name = input.string().unwrap_or_default();
                    let value = input.string().unwrap_or_default();
                    options
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(name, value);
                }
                ids::IN_PROCESS_TAG => {
                    let ack = Message::new(ids::OUT_PROCESSED_TAG);
                    if let Ok(mut locked) = writer.lock() {
                        let _ = crate::fdb::protocol::write_message(&mut *locked, &ack);
                    }
                }
                ids::IN_CONTINUE => {
                    halted.store(false, Ordering::SeqCst);
                    let _ = tx.send(SessionEvent::Continue);
                }
                ids::IN_EXIT => {
                    halted.store(false, Ordering::SeqCst);
                    let _ = tx.send(SessionEvent::Exit);
                }
                _ => {
                    let _ = tx.send(SessionEvent::Other(message.clone()));
                }
            }
        };
        for message in &pending {
            dispatch(message, &tx);
        }
        loop {
            if let Ok(message) = crate::fdb::protocol::read_message(&mut reader) {
                dispatch(&message, &tx);
            } else {
                let _ = tx.send(SessionEvent::Disconnected);
                break;
            }
        }
    });
}

fn decode_break(input: &mut PayloadReader<'_>, extended: bool) -> Vec<FrameInfo> {
    // Reference layout (DManager InBreakAt/InBreakAtExt): packed
    // breakpoint dword; Ext adds a frame-count dword followed by
    // that many (bp, ptr, stack) triples. Plain InBreakAt is one
    // (ptr, stack) pair under the already-read packed dword.
    let bp = input.dword().unwrap_or(0);
    if !extended {
        return vec![FrameInfo {
            file: decode_file(bp),
            line: decode_line(bp),
            this_id: input.ptr().unwrap_or(0),
            stack: input.string().unwrap_or_default(),
        }];
    }
    let count = input.dword().unwrap_or(0);
    let mut frames = Vec::new();
    for _ in 0..count {
        frames.push(read_frame(input));
    }
    frames
}

fn read_frame(input: &mut PayloadReader<'_>) -> FrameInfo {
    let bp = input.dword().unwrap_or(0);
    FrameInfo {
        file: decode_file(bp),
        line: decode_line(bp),
        this_id: input.ptr().unwrap_or(0),
        stack: input.string().unwrap_or_default(),
    }
}
