//! Save-time project check (FLEX-304): with
//! `initializationOptions.projectCheck` + `flexlib`, `didSave`
//! publishes full-compile diagnostics; without the opt-in the
//! save stays a parse-only no-op for client-opened documents.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::harness::{did_change_full, did_open, run_messages, shutdown_exit};

const MAIN_SRC: &str = "package {\nimport a.B;\npublic class Main {}\n}\n";

const MINIMAL_CONFIG: &str = r#"<?xml version="1.0"?>
<flex-config>
   <target-player>27.0</target-player>
   <swf-version>38</swf-version>
   <compiler>
      <strict>true</strict>
      <locale>
         <locale-element>en_US</locale-element>
      </locale>
      <library-path>
         <path-element>${flexlib}/libs/playerglobal.swc</path-element>
      </library-path>
   </compiler>
</flex-config>
"#;

fn fixture() -> (PathBuf, String, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-lsp-check-{}-{n}", std::process::id()));
    let frameworks = dir.join("frameworks");
    std::fs::create_dir_all(&frameworks).expect("create frameworks dir");
    std::fs::write(frameworks.join("flex-config.xml"), MINIMAL_CONFIG)
        .expect("write minimal config");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("create src dir");
    std::fs::write(src.join("Main.as"), MAIN_SRC).expect("write Main.as");
    let uri = format!("file://{}", src.join("Main.as").display());
    (dir, uri, frameworks.to_string_lossy().into_owned())
}

fn initialize_with(dir: &std::path::Path, frameworks: &str, project_check: bool) -> Value {
    let mut options = json!({
        "flexlib": frameworks,
        "sourcePaths": [format!("{}/src", dir.display())],
    });
    if project_check {
        options["projectCheck"] = json!(true);
    }
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": null,
            "rootUri": format!("file://{}", dir.display()),
            "capabilities": {},
            "initializationOptions": options,
        },
    })
}

fn publishes_for(messages: &[Value], uri: &str) -> Vec<Value> {
    messages
        .iter()
        .filter(|message| {
            message.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
                && message["params"]["uri"].as_str() == Some(uri)
        })
        .map(|message| message["params"]["diagnostics"].clone())
        .collect()
}

fn session(project_check: bool) -> Vec<Value> {
    let (dir, uri, frameworks) = fixture();
    let mut messages = vec![
        initialize_with(&dir, &frameworks, project_check),
        json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        did_open(&uri, "actionscript3", MAIN_SRC, 1),
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {"textDocument": {"uri": uri}},
        }),
    ];
    messages.extend(shutdown_exit());
    let (_, decoded) = run_messages(&messages);
    publishes_for(&decoded, &uri)
}

#[test]
fn save_runs_project_check_when_opted_in() {
    let publishes = session(true);
    assert!(
        publishes.len() >= 2,
        "expected parse publish on open plus compile publish on save: {publishes:?}"
    );
    let on_save = publishes.last().expect("save publish exists");
    let diagnostics = on_save.as_array().expect("diagnostics array");
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["severity"].as_u64() == Some(1)
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("could not be found"))
        }),
        "expected compile error on save: {on_save:?}"
    );
}

#[test]
fn change_runs_project_check_against_unsaved_overlay() {
    // Disk text is clean; the unsaved buffer (didChange, no save)
    // carries an unresolved import. Only the overlay seam can
    // surface the compile error.
    let (dir, uri, frameworks) = fixture();
    std::fs::write(
        dir.join("src/Main.as"),
        "package { public class Main {} }\n",
    )
    .expect("write clean disk Main.as");
    let broken = "package {\nimport a.B;\npublic class Main {}\n}\n";
    let mut messages = vec![
        initialize_with(&dir, &frameworks, true),
        json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        did_open(
            &uri,
            "actionscript3",
            "package { public class Main {} }\n",
            1,
        ),
        did_change_full(&uri, broken, 2),
    ];
    messages.extend(shutdown_exit());
    let (_, decoded) = run_messages(&messages);
    let publishes = publishes_for(&decoded, &uri);
    let on_change = publishes.last().expect("change publish exists");
    let diagnostics = on_change.as_array().expect("diagnostics array");
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["severity"].as_u64() == Some(1)
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("could not be found"))
        }),
        "expected overlay compile error on change (no save): {on_change:?}"
    );
}

#[test]
fn change_overlay_supersedes_broken_disk_content() {
    // Disk text is broken; the unsaved buffer fixes it. The
    // project-check publish (last for the uri) must be clean —
    // a disk-reading compile would keep the disk error.
    let (dir, uri, frameworks) = fixture();
    let clean = "package { public class Main {} }\n";
    let mut messages = vec![
        initialize_with(&dir, &frameworks, true),
        json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        did_open(&uri, "actionscript3", MAIN_SRC, 1),
        did_change_full(&uri, clean, 2),
    ];
    messages.extend(shutdown_exit());
    let (_, decoded) = run_messages(&messages);
    let publishes = publishes_for(&decoded, &uri);
    let on_change = publishes.last().expect("change publish exists");
    let diagnostics = on_change.as_array().expect("diagnostics array");
    assert!(
        diagnostics.is_empty(),
        "overlay compile of the fixed buffer must be clean: {on_change:?}"
    );
}

#[test]
fn save_stays_parse_only_without_opt_in() {
    let publishes = session(false);
    assert_eq!(
        publishes.len(),
        1,
        "didSave must not publish without projectCheck opt-in: {publishes:?}"
    );
}
