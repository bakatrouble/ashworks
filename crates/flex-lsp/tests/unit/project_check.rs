//! Save-time project check (FLEX-304): with
//! `initializationOptions.projectCheck` + `flexlib`, `didSave`
//! publishes full-compile diagnostics; without the opt-in the
//! save stays a parse-only no-op for client-opened documents.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::harness::{did_open, run_messages, shutdown_exit};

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
fn save_stays_parse_only_without_opt_in() {
    let publishes = session(false);
    assert_eq!(
        publishes.len(),
        1,
        "didSave must not publish without projectCheck opt-in: {publishes:?}"
    );
}
