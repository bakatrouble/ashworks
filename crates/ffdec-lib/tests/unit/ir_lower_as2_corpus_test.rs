// SPDX-License-Identifier: LGPL-3.0-or-later
//! Corpus gate for AS2 lowering. The dual-render gate
//! (token printer vs AST printer, identical /
//! whitespace-only / other) ran at slices 4-5 before the
//! token printer was retired; expected texts below are
//! captured from that printer. Index entries render as a
//! smoke run (no panic, every body counted).
//!
//! The corpus test is `#[ignore]`d so the committed suite
//! stays self-contained (the fixture test below always
//! runs). Run the gate explicitly with
//! `cargo nextest run -p ffdec-lib --run-ignored all corpus`;
//! it FAILS loudly when the corpus index is missing unless
//! `FFDEC_AS2_CORPUS_SKIP=1` opts out. The index path comes
//! from `FFDEC_AS2_CORPUS` (default
//! `~/tmp/ffdec-corpus-avm1/index.tsv`, the classifier
//! manifest: `kind<TAB>size<TAB>path...`, AVM1-containing
//! rows only; the legacy numeric `id<TAB>size<TAB>path`
//! format also parses, filtered by `FFDEC_AS2_IDS`).
//! `FFDEC_AS2_OFFSET`/`FFDEC_AS2_LIMIT` shard the selection.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::types::method_body::panic_message;
use ffdec_lib::flash::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_lib::flash::action::action_graph::translate::translate_via_graph;
use ffdec_lib::flash::action::cleaners::clean_actions::actions_to_tree;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::convert::finish_action_tree;
use ffdec_lib::ir::lower_as2::body_source;
use ffdec_lib::ir::names::PrintCtx;

/// Whitespace-only-insensitive form (string spellings kept).
fn normalize_ws(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

#[derive(Default)]
struct Counts {
    total: usize,
    rendered: usize,
    panics: usize,
}

/// Corpus index rows selected for the gate: `(id, size, path)`
/// with `id = 0` for classifier-manifest rows. Returns `None`
/// only on explicit opt-out (`FFDEC_AS2_CORPUS_SKIP`); a
/// missing/unreadable index otherwise panics loudly.
pub(crate) fn corpus_paths() -> Option<Vec<(u32, u64, String)>> {
    if std::env::var("FFDEC_AS2_CORPUS_SKIP").is_ok_and(|v| v != "0") {
        eprintln!("AS2 corpus gate skipped via FFDEC_AS2_CORPUS_SKIP");
        return None;
    }
    let index_path = std::env::var("FFDEC_AS2_CORPUS").unwrap_or_else(|_| {
        format!(
            "{}/tmp/ffdec-corpus-avm1/index.tsv",
            std::env::var("HOME").unwrap_or_default()
        )
    });
    let index = std::fs::read_to_string(&index_path).unwrap_or_else(|e| {
        panic!(
            "AS2 corpus gate: index not readable at {index_path} ({e}); \
             set FFDEC_AS2_CORPUS to a classifier manifest or \
             FFDEC_AS2_CORPUS_SKIP=1 to opt out"
        )
    });
    let wanted: Option<Vec<u32>> = std::env::var("FFDEC_AS2_IDS").ok().map(|v| {
        v.split(',')
            .filter_map(|x| x.trim().parse::<u32>().ok())
            .collect()
    });
    let default_wanted: [u32; 15] = [3, 13, 14, 15, 18, 19, 20, 30, 31, 32, 33, 34, 35, 36, 39];
    // Scan-probe mode (FFDEC_AS2_SCAN_MAX) walks every index row.
    let scan_mode = std::env::var("FFDEC_AS2_SCAN_MAX").is_ok();
    let mut rows: Vec<(u32, u64, String)> = Vec::new();
    for line in index.lines() {
        let mut parts = line.split('\t');
        let Some(first) = parts.next() else { continue };
        let size: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let Some(path) = parts.next() else { continue };
        if first == "kind" && path == "path" {
            continue;
        }
        if let Ok(id) = first.parse::<u32>() {
            // Legacy numeric index: id filter (env or the
            // historical default subset).
            let keep = scan_mode
                || wanted.as_ref().is_some_and(|w| w.contains(&id))
                || (wanted.is_none() && default_wanted.contains(&id));
            if keep {
                rows.push((id, size, path.to_string()));
            }
        } else if first == "avm1-only" || first == "both" {
            rows.push((0, size, path.to_string()));
        }
    }
    let offset: usize = std::env::var("FFDEC_AS2_OFFSET")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let limit: usize = std::env::var("FFDEC_AS2_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    Some(
        rows.into_iter()
            .skip(offset)
            .take(limit)
            .collect::<Vec<_>>(),
    )
}

#[test]
#[ignore = "AS2 corpus gate: run ignored (cargo test --ignored / nextest --run-ignored all) with FFDEC_AS2_CORPUS=<index.tsv> (FFDEC_AS2_CORPUS_SKIP=1 opts out)"]
fn lower_as2_corpus_renders_without_panic() {
    let Some(paths) = corpus_paths() else {
        return;
    };
    let mut counts = Counts::default();
    for (id, _size, path) in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(swf) = Swf::from_bytes(&bytes) else {
            continue;
        };
        let version = swf.version;
        for tag in &swf.tags {
            let action_list = match tag {
                ResolvedTag::DoAction(t) => {
                    read_action_list_from_bytes(&t.action_bytes.get_range_data(), version)
                }
                ResolvedTag::DoInitAction(t) => {
                    read_action_list_from_bytes(&t.action_bytes.get_range_data(), version)
                }
                _ => continue,
            };
            if action_list.actions.is_empty() {
                continue;
            }
            counts.total += 1;
            let actions = action_list.actions;
            let charset = action_list.charset.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let params = TranslateViaGraphParams {
                    used_deobfuscations: HashSet::new(),
                    needs_uninitialized_class_fields_detection: false,
                    uninitialized_class_traits: HashMap::new(),
                    second_pass_data: None,
                    inside_do_init_action: false,
                    inside_function: false,
                    register_names: Rc::new(RefCell::new(HashMap::new())),
                    variables: Rc::new(RefCell::new(HashMap::new())),
                    functions: Rc::new(RefCell::new(HashMap::new())),
                    code: Rc::new(RefCell::new(actions)),
                    version,
                    static_operation: 0,
                    path: "-".to_string(),
                    charset,
                    start_ip: 0,
                    register_usage: None,
                    complete_code: None,
                };
                let (tree, captured) =
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        actions_to_tree(&params)
                    })) {
                        Ok(Ok(pair)) => pair,
                        Ok(Err(failure)) => {
                            let mut retry = params.clone();
                            retry.second_pass_data = Some(failure.data);
                            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                translate_via_graph(&retry)
                            })) {
                                Ok(Ok(pair)) => pair,
                                _ => return None,
                            }
                        }
                        Err(_) => return None,
                    };
                let mut local_data = LocalDataParts::new();
                local_data
                    .state
                    .used_deobfuscations
                    .clone_from(&params.used_deobfuscations);
                let body = finish_action_tree(
                    tree,
                    &local_data.shared,
                    &local_data.state,
                    captured.as_ref(),
                    version,
                );
                let print_ctx =
                    PrintCtx::from_local_data(&local_data.shared, &local_data.state, Dialect::As2);
                Some(body_source(&print_ctx, &body))
            }));
            match result {
                Ok(Some(_text)) => {
                    counts.rendered += 1;
                }
                Ok(None) => {
                    counts.total -= 1;
                }
                Err(payload) => {
                    counts.panics += 1;
                    let msg = panic_message(&payload);
                    eprintln!("PANIC swf {id} {path}: {msg}");
                }
            }
        }
    }
    eprintln!(
        "lower AS2 corpus: total={} rendered={} panics={}",
        counts.total, counts.rendered, counts.panics
    );
    assert!(counts.total > 0, "no AS2 sample bodies compared");
    assert_eq!(counts.panics, 0, "pipeline panicked");
    assert_eq!(counts.rendered, counts.total, "every body renders");
}

/// DefineFunction fixture bytes (Push name, Push "in", Return, Push "o", Trace, End).
fn define_function_bytes() -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x9B, 0x06, 0x00]);
    bytes.extend_from_slice(b"f\0");
    bytes.extend_from_slice(&[0x00, 0x00]);
    bytes.extend_from_slice(&[0x08, 0x00]);
    bytes.extend_from_slice(&[0x96, 0x04, 0x00, 0x00, b'i', b'n', 0x00]);
    bytes.push(0x3E);
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'o', 0x00]);
    bytes.push(0x26);
    bytes.push(0x00);
    bytes
}

/// Tell target fixture bytes (SetTarget "/mc", Trace "x", SetTarget "", End).
fn tell_target_bytes() -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x96, 0x05, 0x00, 0x00, b'/', b'm', b'c', 0x00]);
    bytes.push(0x40); // SetTarget2
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'x', 0x00]);
    bytes.push(0x26); // Trace
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, 0x00]);
    bytes.push(0x40); // SetTarget2
    bytes.push(0x00);
    bytes
}

/// In-repo fixture bodies (the small always-on corpus): the
/// hand-built action byte strings from `action_graph_test` /
/// `action_support_test`, driven through the full pipeline
/// (reader -> tree -> IR conversion -> both printers).
#[test]
fn lower_as2_fixture_bodies_match_captured_text() {
    let fixtures: Vec<(&[u8], i32)> = vec![
        // Push "x"; Trace; End.
        (&[0x96, 0x03, 0x00, 0x00, b'x', 0x00, 0x26, 0x00], 4),
        // Push 1; If +6; Push "a"; Pop; Trace; End.
        (
            &[
                0x96, 0x05, 0x00, 0x07, 0x01, 0x00, 0x00, 0x00, 0x9D, 0x02, 0x00, 0x06, 0x00, 0x96,
                0x03, 0x00, 0x00, b'a', 0x00, 0x17, 0x26, 0x00,
            ],
            4,
        ),
        // Push 3; WaitForFrame2 skip=2; Push "loaded"; Trace; End.
        (
            &[
                0x96, 0x05, 0x00, 0x07, 0x03, 0x00, 0x00, 0x00, 0x8D, 0x01, 0x00, 0x02, 0x96, 0x08,
                0x00, 0x00, b'l', b'o', b'a', b'd', b'e', b'd', 0x00, 0x26, 0x00,
            ],
            5,
        ),
        // WaitForFrame frame=2 skip=2; Push "loaded"; Trace; End.
        (
            &[
                0x8A, 0x03, 0x00, 0x02, 0x00, 0x02, 0x96, 0x08, 0x00, 0x00, b'l', b'o', b'a', b'd',
                b'e', b'd', 0x00, 0x26, 0x00,
            ],
            4,
        ),
    ];
    let define_function = define_function_bytes();
    let tell_target = tell_target_bytes();
    let all: Vec<(Vec<u8>, i32)> = fixtures
        .into_iter()
        .map(|(bytes, version)| (bytes.to_vec(), version))
        .chain([(define_function, 5), (tell_target, 4)])
        .collect();
    let expected_texts = [
        "trace(\"x\");",
        "if (!1) {\n    §§push(\"a\");\n}\n§§pop();\ntrace(§§pop());",
        "ifFrameLoaded (3) {\n    trace(\"loaded\");\n}\ntrace(\"loaded\");",
        "ifFrameLoaded (3) {\n    trace(\"loaded\");\n}\ntrace(\"loaded\");",
        "function f() {\n    return \"in\";\n}\ntrace(\"o\");",
        "new §/mc§();\ntrace(\"x\");\n\"\";",
    ];
    for ((bytes, version), expected) in all.iter().zip(expected_texts) {
        let list = read_action_list_from_bytes(bytes, *version);
        let params = TranslateViaGraphParams {
            used_deobfuscations: HashSet::new(),
            needs_uninitialized_class_fields_detection: false,
            uninitialized_class_traits: HashMap::new(),
            second_pass_data: None,
            inside_do_init_action: false,
            inside_function: false,
            register_names: Rc::new(RefCell::new(HashMap::new())),
            variables: Rc::new(RefCell::new(HashMap::new())),
            functions: Rc::new(RefCell::new(HashMap::new())),
            code: Rc::new(RefCell::new(list.actions)),
            version: *version,
            static_operation: 0,
            path: "-".to_string(),
            charset: list.charset.clone(),
            start_ip: 0,
            register_usage: None,
            complete_code: None,
        };
        let (tree, captured) = match actions_to_tree(&params) {
            Ok(pair) => pair,
            Err(failure) => {
                let mut retry = params.clone();
                retry.second_pass_data = Some(failure.data);
                translate_via_graph(&retry)
                    .unwrap_or_else(|_failure| panic!("fixture translates on retry"))
            }
        };
        let local_data = LocalDataParts::new();
        let body = finish_action_tree(
            tree,
            &local_data.shared,
            &local_data.state,
            captured.as_ref(),
            *version,
        );
        let print_ctx =
            PrintCtx::from_local_data(&local_data.shared, &local_data.state, Dialect::As2);
        let new_text = body_source(&print_ctx, &body);
        assert_eq!(
            normalize_ws(expected),
            normalize_ws(&new_text),
            "fixture v{version}: expected={expected:?} new={new_text:?}"
        );
    }
}
