//! On-disk project context (`initializationOptions.sourcePaths`):
//! definition/hover/diagnostics/workspace symbols resolving
//! into `.as` files that were never opened, loaded from a
//! temp-dir fixture project; explicit empty `sourcePaths`
//! disables loading.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::harness::{
    decode, did_open, frame_value, initialized, last_diagnostics, position_at, result_for,
    run_messages, shutdown_exit, text_position_request, token_range,
};

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function run():void {}\n",
    "    }\n",
    "}\n",
);

const SIBLING_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Sibling {\n",
    "        public function siblingMethod():void {}\n",
    "    }\n",
    "}\n",
);

/// A temp-dir project: `<root>/src/helpers/{Util,Sibling}.as`.
/// Caller removes the returned root when done.
fn fixture_project() -> PathBuf {
    let root = std::env::temp_dir().join(format!("flex_lsp_project_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("src").join("helpers");
    std::fs::create_dir_all(&dir).expect("fixture dir");
    std::fs::write(dir.join("Util.as"), UTIL_SRC).expect("Util.as");
    std::fs::write(dir.join("Sibling.as"), SIBLING_SRC).expect("Sibling.as");
    root
}

fn uri_for(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// `initialize` (id 1) with `rootUri` and optional `sourcePaths`.
fn initialize(root: &Path, source_paths: Option<&[&str]>) -> Value {
    let mut params = json!({
        "processId": null,
        "rootUri": uri_for(root),
        "capabilities": {},
    });
    if let Some(paths) = source_paths {
        params["initializationOptions"] = json!({"sourcePaths": paths});
    }
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": params,
    })
}

/// Position (line, UTF-16 character) of the `nth` occurrence
/// of `needle` in `src`.
fn pos_of(src: &str, needle: &str, nth: usize) -> (u32, u32) {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    let (line, character) = position_at(src, at);
    (
        u32::try_from(line).expect("small line"),
        u32::try_from(character).expect("small col"),
    )
}

/// Session: initialize against `root`, open Main (written by the
/// caller into the returned messages' URI), then run `extra`.
fn session(root: &Path, main_uri: &str, main_text: &str, extra: &[Value]) -> Vec<Value> {
    session_with_paths(root, Some(&["src"]), main_uri, main_text, extra)
}

fn session_with_paths(
    root: &Path,
    source_paths: Option<&[&str]>,
    main_uri: &str,
    main_text: &str,
    extra: &[Value],
) -> Vec<Value> {
    let mut messages = vec![initialize(root, source_paths), initialized()];
    messages.push(did_open(main_uri, "actionscript3", main_text, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

const MAIN_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        public function m():void {\n",
    "            var u: Util;\n",
    "            u.run();\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn definition_and_hover_resolve_into_unopened_disk_file() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let util_uri = uri_for(&root.join("src").join("helpers").join("Util.as"));
    let (type_line, type_char) = pos_of(MAIN_SRC, "Util", 1);
    let (run_line, run_char) = pos_of(MAIN_SRC, "run", 0);
    let output = session(
        &root,
        &main_uri,
        MAIN_SRC,
        &[
            text_position_request(
                10,
                "textDocument/definition",
                &main_uri,
                type_line,
                type_char,
            ),
            text_position_request(11, "textDocument/hover", &main_uri, run_line, run_char),
        ],
    );
    let _ = std::fs::remove_dir_all(&root);

    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(
        location["uri"],
        json!(util_uri),
        "definition lands in the disk file"
    );
    let ((sl, sc), (el, ec)) = token_range(UTIL_SRC, "Util", 0);
    assert_eq!(
        location["range"],
        json!({
            "start": {"line": sl, "character": sc},
            "end": {"line": el, "character": ec},
        })
    );
    assert_eq!(
        result_for(&output, 11).expect("hover result")["contents"]["value"],
        json!("```actionscript\npublic function run(): void\n```"),
        "hover signatures the disk declaration"
    );
}

#[test]
fn same_package_sibling_appears_in_workspace_symbols() {
    // No import: Sibling is found through Main's package directory.
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let sibling_uri = uri_for(&root.join("src").join("helpers").join("Sibling.as"));
    let main_src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function m(s: Sibling):void {}\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        &root,
        &main_uri,
        main_src,
        &[json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "workspace/symbol",
            "params": {"query": "Sibling"},
        })],
    );
    let _ = std::fs::remove_dir_all(&root);
    let symbols = result_for(&output, 10)
        .expect("workspace result")
        .as_array()
        .expect("symbol array")
        .clone();
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol["name"] == "Sibling" && symbol["location"]["uri"] == sibling_uri),
        "disk sibling in workspace symbols: {symbols:?}"
    );
}

#[test]
fn diagnostics_check_against_disk_siblings() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let bad_src = concat!(
        "package helpers {\n",
        "    import helpers.Util;\n",
        "    public class Main {\n",
        "        public function m(u: Util):void { u.run(1); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(&root, &main_uri, bad_src, &[]);
    let _ = std::fs::remove_dir_all(&root);
    let diags = last_diagnostics(&output, &main_uri);
    assert_eq!(
        diags.len(),
        1,
        "arity checked against the disk Util: {diags:?}"
    );
    assert!(
        diags[0]["message"]
            .as_str()
            .expect("message")
            .contains("Incorrect number of arguments"),
        "got: {}",
        diags[0]["message"]
    );
}

#[test]
fn explicit_empty_source_paths_disables_loading() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let (line, character) = pos_of(MAIN_SRC, "Util", 1);
    let output = session_with_paths(
        &root,
        Some(&[]),
        &main_uri,
        MAIN_SRC,
        &[text_position_request(
            10,
            "textDocument/definition",
            &main_uri,
            line,
            character,
        )],
    );
    let _ = std::fs::remove_dir_all(&root);
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(
        location["uri"],
        json!(main_uri),
        "loading disabled: definition stays at the import in Main"
    );
}

#[test]
fn absent_source_paths_defaults_to_root() {
    let root = fixture_project();
    let main_uri = uri_for(&root.join("src").join("Main.as"));
    let util_uri = uri_for(&root.join("src").join("helpers").join("Util.as"));
    let (line, character) = pos_of(MAIN_SRC, "Util", 1);
    // Root is the src directory itself: the absent-key default
    // (root as the single source path) finds helpers/Util.as.
    let output = session_with_paths(
        &root.join("src"),
        None,
        &main_uri,
        MAIN_SRC,
        &[text_position_request(
            10,
            "textDocument/definition",
            &main_uri,
            line,
            character,
        )],
    );
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        result_for(&output, 10).expect("definition result")["uri"],
        json!(util_uri),
        "root-as-source-path still finds src/helpers/Util.as via the import walk"
    );
}

/// Buffered reader fed by a channel, so a test can mutate
/// fixture files between framed batches mid-session.
struct ChanReader {
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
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

    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let server_shared = std::sync::Arc::clone(&shared);
    let server = std::thread::spawn(move || {
        let mut reader = ChanReader {
            rx,
            buf: Vec::new(),
            pos: 0,
        };
        let mut writer = SharedWriter(server_shared);
        flex_lsp::server::run(&mut reader, &mut writer)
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
