//! Watched-file/save invalidation of loader-owned disk
//! copies (threaded mid-session fixture edits) and the
//! opened-document immunity guarantee. Helpers are shared
//! with `project_context`.

use serde_json::{Value, json};

use crate::harness::{
    decode, did_open, frame_value, initialized, result_for, shutdown_exit, text_position_request,
};
use crate::project_context::{
    MAIN_SRC, UTIL_SRC, fixture_project, initialize, pos_of, session, uri_for,
};
use std::sync::mpsc::Receiver;
use std::sync::mpsc::channel;

/// Buffered reader fed by a channel, so a test can mutate
/// fixture files between framed batches mid-session.
struct ChanReader {
    rx: Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

impl std::io::Read for ChanReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.buf.len() {
            match self.rx.recv() {
                Ok(chunk) if !chunk.is_empty() => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                Ok(_) => return self.read(out),
                Err(_) => return Ok(0),
            }
        }
        let count = out.len().min(self.buf.len() - self.pos);
        out[..count].copy_from_slice(&self.buf[self.pos..self.pos + count]);
        self.pos += count;
        Ok(count)
    }
}

impl std::io::BufRead for ChanReader {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.pos >= self.buf.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                Err(_) => return Ok(&[]),
            }
        }
        Ok(&self.buf[self.pos..])
    }

    fn consume(&mut self, amount: usize) {
        self.pos = (self.pos + amount).min(self.buf.len());
    }
}

/// Writer appending into shared memory for the server thread.
struct SharedWriter(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for SharedWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("writer lock").extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn watched_change_and_save_reload_loaded_disk_file() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let util_path = root.join("src").join("helpers").join("Util.as");
    let util_uri = uri_for(&util_path);
    let (line, character) = pos_of(MAIN_SRC, "run", 0);

    let (tx, rx) = channel::<Vec<u8>>();
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let server_shared = std::sync::Arc::clone(&shared);
    let server = std::thread::spawn(move || {
        let mut reader = ChanReader {
            rx,
            buf: Vec::new(),
            pos: 0,
        };
        let mut writer = SharedWriter(server_shared);
        ash_lsp::server::run(&mut reader, &mut writer)
    });
    let send = |messages: &[Value]| {
        let payload: String = messages.iter().map(frame_value).collect();
        tx.send(payload.into_bytes()).expect("send batch");
    };
    let hover =
        |id: i64| text_position_request(id, "textDocument/hover", &main_uri, line, character);

    // Synchronize on server output so each external edit lands
    // only after the previous hover was answered from the
    // previous file contents (channel order alone does not
    // bound when the server thread reads).
    let wait_for = |marker: &str| {
        for _ in 0..2000 {
            {
                let data = shared.lock().expect("writer lock");
                if String::from_utf8_lossy(&data).contains(marker) {
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("server output never contained {marker}");
    };
    send(&[
        initialize(&root, Some(&["src"])),
        initialized(),
        did_open(&main_uri, "actionscript3", MAIN_SRC, 1),
        hover(10),
    ]);
    wait_for("\"id\":10");
    // External edit + watched-files notification: the loaded
    // copy is invalidated and re-read before the next hover.
    std::fs::write(
        &util_path,
        UTIL_SRC.replace("run():void", "run(a: int):void"),
    )
    .expect("rewrite Util.as");
    send(&[
        json!({
            "jsonrpc": "2.0",
            "method": "workspace/didChangeWatchedFiles",
            "params": {"changes": [{"uri": util_uri, "type": 2}]},
        }),
        hover(11),
    ]);
    wait_for("\"id\":11");
    // Another external edit surfaced by didSave.
    std::fs::write(
        &util_path,
        UTIL_SRC.replace("run():void", "run(a: int, b: int):void"),
    )
    .expect("rewrite Util.as again");
    send(&[
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {"textDocument": {"uri": util_uri}},
        }),
        hover(12),
    ]);
    send(&shutdown_exit());
    drop(tx);
    let code = server.join().expect("server thread");
    let output = decode(&shared.lock().expect("writer lock").clone());
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(code, 0);
    assert_eq!(
        result_for(&output, 10).expect("hover 10")["contents"]["value"],
        json!("```actionscript\npublic function run(): void\n```")
    );
    assert_eq!(
        result_for(&output, 11).expect("hover 11")["contents"]["value"],
        json!("```actionscript\npublic function run(a: int): void\n```"),
        "watched-file invalidation re-reads the edited file"
    );
    assert_eq!(
        result_for(&output, 12).expect("hover 12")["contents"]["value"],
        json!("```actionscript\npublic function run(a: int, b: int): void\n```"),
        "didSave invalidates the loader-owned copy too"
    );
}

#[test]
fn watched_files_never_invalidates_opened_documents() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let (line, character) = pos_of(MAIN_SRC, "Util", 1);
    let output = session(
        &root,
        &main_uri,
        MAIN_SRC,
        &[
            json!({
                "jsonrpc": "2.0",
                "method": "workspace/didChangeWatchedFiles",
                "params": {"changes": [{"uri": main_uri, "type": 2}]},
            }),
            text_position_request(10, "textDocument/definition", &main_uri, line, character),
        ],
    );
    let util_uri = uri_for(&root.join("src").join("helpers").join("Util.as"));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        result_for(&output, 10).expect("definition result")["uri"],
        json!(util_uri),
        "the opened Main survived the watched notification"
    );
}
