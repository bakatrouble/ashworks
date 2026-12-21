// SPDX-License-Identifier: LGPL-3.0-or-later
//! Corpus comparison: AS2 sample-SWF action bodies render
//! through the AS2 token printer and through IR->AS2 AST
//! lowering + the AS2 AST printer; outputs classified
//! identical / whitespace-only / string-spelling-only /
//! other. `FFDEC_AS2_IDS=3,13` restricts corpus entries,
//! `FFDEC_AS2_SHOW=N` limits printed `other` diffs.
//! Skipped silently when the corpus index is absent.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_lib::flash::action::cleaners::clean_actions::actions_to_tree;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::lower_as2::body_source;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::{as2_body_tokens, as2_tokens_to_string};

/// Whitespace-insensitive form with string literals replaced
/// by their decoded contents (quote/escape spelling ignored).
fn normalize(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            let quote = c;
            let mut raw = String::new();
            i += 1;
            while i < chars.len() {
                let d = chars[i];
                if d == '\\' && i + 1 < chars.len() {
                    raw.push(d);
                    raw.push(chars[i + 1]);
                    i += 2;
                } else if d == quote {
                    break;
                } else {
                    raw.push(d);
                    i += 1;
                }
            }
            i += 1;
            let decoded = ash_asc_parser::lexer::string::decode_string_escapes(&raw).into_owned();
            out.push('§');
            out.push_str(&decoded);
            out.push('§');
        } else if !c.is_whitespace() {
            out.push(c);
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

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

/// First difference window between two normalized texts.
fn first_diff(a: &str, b: &str) -> String {
    let ab: Vec<char> = a.chars().collect();
    let bb: Vec<char> = b.chars().collect();
    let mut i = 0usize;
    while i < ab.len().min(bb.len()) && ab[i] == bb[i] {
        i += 1;
    }
    let lo = i.saturating_sub(40);
    let hi = (i + 80).min(ab.len());
    let hi_b = (i + 80).min(bb.len());
    format!(
        "at {i}: old=...{}... new=...{}...",
        ab[lo..hi].iter().collect::<String>(),
        bb[lo..hi_b].iter().collect::<String>()
    )
}

#[derive(Default)]
struct Counts {
    total: usize,
    identical: usize,
    ws_only: usize,
    string_only: usize,
    other: usize,
    panics: usize,
}

#[test]
#[expect(
    clippy::too_many_lines,
    clippy::result_large_err,
    reason = "AS2 corpus dual-run harness kept sequential"
)]
fn lower_as2_corpus_matches_token_printer() {
    let index_path = std::env::var("FFDEC_AS2_CORPUS").unwrap_or_else(|_| {
        format!(
            "{}/tmp/ffdec-corpus/index.tsv",
            std::env::var("HOME").unwrap_or_default()
        )
    });
    let Ok(index) = std::fs::read_to_string(&index_path) else {
        eprintln!("probe skipped: {index_path} not readable");
        return;
    };
    let wanted: Vec<u32> = std::env::var("FFDEC_AS2_IDS").ok().map_or_else(
        || vec![3, 13, 14, 15, 18, 19, 20, 30, 31, 32, 33, 34, 35, 36, 39],
        |v| {
            v.split(',')
                .filter_map(|x| x.trim().parse::<u32>().ok())
                .collect()
        },
    );
    let show: usize = std::env::var("FFDEC_AS2_SHOW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let mut paths: Vec<(u32, String)> = Vec::new();
    for line in index.lines() {
        let mut parts = line.split('\t');
        let Some(id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
            continue;
        };
        let _size = parts.next();
        let Some(path) = parts.next() else { continue };
        if wanted.contains(&id) {
            paths.push((id, path.to_string()));
        }
    }
    let mut counts = Counts::default();
    let mut shown = 0usize;
    for (id, path) in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(swf) = Swf::from_bytes(&bytes) else {
            continue;
        };
        let version = swf.version;
        for tag in &swf.tags {
            let action_list = match tag {
                ResolvedTag::DoAction(t) => t.actions(version),
                ResolvedTag::DoInitAction(t) => t.actions(version),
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
                let (tree, captured) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || actions_to_tree(&params),
                )) {
                    Ok(Ok(pair)) => pair,
                    Ok(Err(failure)) => {
                        let mut retry = params.clone();
                        retry.second_pass_data = Some(failure.data);
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            ffdec_lib::flash::action::action_graph::translate::translate_via_graph(
                                &retry,
                            )
                        })) {
                            Ok(Ok(pair)) => pair,
                            _ => return None,
                        }
                    }
                    Err(_) => return None,
                };
                let mut local_data = LocalData::new();
                local_data
                    .used_deobfuscations
                    .clone_from(&params.used_deobfuscations);
                let body = ffdec_lib::ir::convert::convert_actions_body(
                    tree,
                    &local_data,
                    captured.as_ref(),
                    version,
                );
                let print_ctx = PrintCtx::from_local_data(&local_data, Dialect::As2);
                let old_text = as2_tokens_to_string(&as2_body_tokens(&print_ctx, &body));
                let new_text = body_source(&print_ctx, &body);
                Some((old_text, new_text))
            }));
            match result {
                Ok(Some((old_text, new_text))) => {
                    if old_text == new_text {
                        counts.identical += 1;
                    } else if normalize_ws(&old_text) == normalize_ws(&new_text) {
                        counts.ws_only += 1;
                    } else if normalize(&old_text) == normalize(&new_text) {
                        counts.string_only += 1;
                    } else {
                        counts.other += 1;
                        if shown < show {
                            shown += 1;
                            eprintln!(
                                "OTHER swf {id} {path}: {}",
                                first_diff(&normalize(&old_text), &normalize(&new_text))
                            );
                        }
                    }
                }
                Ok(None) => {
                    counts.total -= 1;
                }
                Err(payload) => {
                    counts.panics += 1;
                    let msg = ffdec_lib::flash::abc::types::method_body::panic_message(&payload);
                    eprintln!("PANIC swf {id} {path}: {msg}");
                }
            }
        }
    }
    eprintln!(
        "lower AS2 corpus: total={} identical={} ws={} string={} other={} panics={}",
        counts.total,
        counts.identical,
        counts.ws_only,
        counts.string_only,
        counts.other,
        counts.panics
    );
    assert!(counts.total > 0, "no AS2 sample bodies compared");
    assert_eq!(counts.panics, 0, "pipeline panicked");
    assert_eq!(
        counts.other, 0,
        "AST-printed AS2 output diverges beyond whitespace/string spelling"
    );
}

/// In-repo fixture bodies (the small always-on corpus): the
/// hand-built action byte strings from `action_graph_test` /
/// `action_support_test`, driven through the full pipeline
/// (reader -> tree -> IR conversion -> both printers).
#[test]
fn lower_as2_fixture_bodies_match_token_printer() {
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
    let mut define_function: Vec<u8> = Vec::new();
    define_function.extend_from_slice(&[0x9B, 0x06, 0x00]);
    define_function.extend_from_slice(b"f\0");
    define_function.extend_from_slice(&[0x00, 0x00]);
    define_function.extend_from_slice(&[0x08, 0x00]);
    define_function.extend_from_slice(&[0x96, 0x04, 0x00, 0x00, b'i', b'n', 0x00]);
    define_function.push(0x3E);
    define_function.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'o', 0x00]);
    define_function.push(0x26);
    define_function.push(0x00);
    let mut tell_target: Vec<u8> = Vec::new();
    tell_target.extend_from_slice(&[0x96, 0x05, 0x00, 0x00, b'/', b'm', b'c', 0x00]);
    tell_target.push(0x40); // SetTarget2
    tell_target.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'x', 0x00]);
    tell_target.push(0x26); // Trace
    tell_target.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, 0x00]);
    tell_target.push(0x40); // SetTarget2
    tell_target.push(0x00);
    let all: Vec<(Vec<u8>, i32)> = fixtures
        .into_iter()
        .map(|(bytes, version)| (bytes.to_vec(), version))
        .chain([(define_function, 5), (tell_target, 4)])
        .collect();
    for (bytes, version) in &all {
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
                ffdec_lib::flash::action::action_graph::translate::translate_via_graph(&retry)
                    .unwrap_or_else(|_failure| panic!("fixture translates on retry"))
            }
        };
        let local_data = LocalData::new();
        let body = ffdec_lib::ir::convert::convert_actions_body(
            tree,
            &local_data,
            captured.as_ref(),
            *version,
        );
        let print_ctx = PrintCtx::from_local_data(&local_data, Dialect::As2);
        let old_text = as2_tokens_to_string(&as2_body_tokens(&print_ctx, &body));
        let new_text = body_source(&print_ctx, &body);
        assert_eq!(
            normalize_ws(&old_text),
            normalize_ws(&new_text),
            "fixture v{version}: old={old_text:?} new={new_text:?}"
        );
    }
}
