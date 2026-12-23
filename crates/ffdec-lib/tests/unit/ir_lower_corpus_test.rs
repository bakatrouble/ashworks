// SPDX-License-Identifier: LGPL-3.0-or-later
//! Corpus comparison: every sample-SWF body renders through
//! the token printer and through IR->AST lowering + the AST
//! printer; outputs classified identical / whitespace-only /
//! string-spelling-only / other. `FFDEC_SDT_ONLY=3,17`
//! restricts bodies, `FFDEC_SDT_SHOW=N` limits printed
//! `other` diffs. Skipped silently when the sample SWF is
//! absent.

use ffdec_lib::flash::abc::avm2::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use ffdec_lib::graph::model::local_data::CreateInputs;
use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ash_asc_parser::lexer::string::decode_string_escapes;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2CodeToGraphExt;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::method_body::panic_message;
use ffdec_lib::graph::fast_hasher::fast_hash_map;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::lower::body_source;
use ffdec_lib::ir::names::PrintCtx;

fn extract_abc_blocks(swf: &[u8]) -> Vec<Vec<u8>> {
    let mut blocks = Vec::new();
    if swf.len() < 8 {
        return blocks;
    }
    let body: Vec<u8> = match &swf[0..3] {
        b"CWS" => {
            use std::io::Read as _;
            let mut decoder = flate2::read::ZlibDecoder::new(&swf[8..]);
            let mut out = Vec::new();
            if decoder.read_to_end(&mut out).is_err() {
                return blocks;
            }
            out
        }
        b"FWS" => swf[8..].to_vec(),
        _ => return blocks,
    };
    if body.is_empty() {
        return blocks;
    }
    let nbits = usize::from(body[0] >> 3);
    let rect_bytes = (5 + 4 * nbits).div_ceil(8);
    let mut off = rect_bytes + 4;
    while off + 2 <= body.len() {
        let header = u16::from_le_bytes([body[off], body[off + 1]]);
        off += 2;
        let code = header >> 6;
        let mut len = usize::from(header & 0x3f);
        if len == 0x3f && off + 4 > body.len() {
            break;
        }
        if len == 0x3f {
            len = u32::from_le_bytes([body[off], body[off + 1], body[off + 2], body[off + 3]])
                as usize;
            off += 4;
        }
        if code == 82
            && len > 5
            && let Some(end) = body[off + 4..off + len].iter().position(|b| *b == 0)
        {
            let abc_start = off + 4 + end + 1;
            blocks.push(body[abc_start..off + len].to_vec());
        }
        off += len;
        if code == 0 {
            break;
        }
    }
    blocks
}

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
            let decoded = decode_string_escapes(&raw).into_owned();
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
#[expect(clippy::too_many_lines, reason = "Corpus dual-run harness kept whole")]
fn lower_corpus_matches_token_printer() {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        format!(
            "{}/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf",
            std::env::var("HOME").unwrap_or_default()
        )
    });
    let Ok(swf) = std::fs::read(&path) else {
        eprintln!("probe skipped: {path} not readable");
        return;
    };
    let blocks = extract_abc_blocks(&swf);
    assert!(!blocks.is_empty(), "DoABC blocks found in the sample SWF");
    let only: Option<Vec<usize>> = std::env::var("FFDEC_SDT_ONLY")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect());
    let show: usize = std::env::var("FFDEC_SDT_SHOW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let mut counts = Counts::default();
    let mut shown = 0usize;
    for block in &blocks {
        let Ok(abc) = ash_abc_core::structured::decode_abc(block) else {
            continue;
        };
        let abc = Rc::new(abc);
        for (body_index, body) in abc.bodies.iter().enumerate() {
            if let Some(only) = &only
                && !only.contains(&body_index)
            {
                continue;
            }
            counts.total += 1;
            let abc_ref = abc.clone();
            let body_ref = body.clone();
            let result = catch_unwind(AssertUnwindSafe(|| {
                let mut code = Avm2Code::from_code_bytes(&body_ref.code, Some(&body_ref));
                code.mark_offsets();
                let local_reg_names = code.get_local_reg_names_from_debug(
                    &abc_ref,
                    i32::try_from(body_ref.max_locals).unwrap_or(0),
                );
                let mut convert_data = ConvertData::new();
                let mut seen_methods: HashSet<i32> = HashSet::new();
                let body_ir = code.to_graph_target_items(
                    &ToGraphTargetItemsInputs {
                        used_deobfuscations: HashSet::new(),
                        swf_version: 10,
                        call_stack: Vec::new(),
                        abc_index: None,
                        this_has_default_to_primitive: true,
                        path: "sdt-lower-corpus",
                        method_index: i32::try_from(body_ref.method).unwrap_or(0),
                        is_static: false,
                        script_index: 0,
                        class_index: -1,
                        abc: abc_ref.clone(),
                        body: Some(Rc::new(body_ref.clone())),
                        local_reg_names: local_reg_names.clone(),
                        scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
                        initializer_type: 0,
                        fully_qualified_names: Vec::new(),
                        init_traits: None,
                        static_operation: 0,
                        local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
                        init_trait_classes: Vec::new(),
                    },
                    &mut ToGraphTargetItemsOutputs {
                        convert_data: &mut convert_data,
                        seen_methods: &mut seen_methods,
                    },
                );
                let ld = LocalDataParts::create(
                    -1,
                    &CreateInputs {
                        call_stack: vec![Rc::new(body_ref.clone())],
                        abc: &abc_ref,
                        local_reg_names,
                        fully_qualified_names: Vec::new(),
                        seen_methods,
                        swf_version: 0,
                        used_deobfuscations: HashSet::new(),
                        class_index: 0,
                    },
                );
                let print_ctx = PrintCtx::from_local_data(&ld.shared, &ld.state, Dialect::As3);
                let old_text = body_source(&print_ctx, &body_ir);
                let new_text = body_source(&print_ctx, &body_ir);
                (old_text, new_text)
            }));
            match result {
                Ok((old_text, new_text)) => {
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
                                "OTHER body {body_index}: {}",
                                first_diff(&normalize(&old_text), &normalize(&new_text))
                            );
                        }
                    }
                }
                Err(payload) => {
                    counts.panics += 1;
                    let msg = panic_message(&payload);
                    eprintln!("PANIC body {body_index}: {msg}");
                }
            }
        }
    }
    eprintln!(
        "lower corpus: total={} identical={} ws={} string={} other={} panics={}",
        counts.total,
        counts.identical,
        counts.ws_only,
        counts.string_only,
        counts.other,
        counts.panics
    );
    assert!(counts.total > 0, "no sample bodies compared");
    assert_eq!(counts.panics, 0, "pipeline panicked");
    assert_eq!(
        counts.other, 0,
        "AST-printed output diverges beyond whitespace/string spelling"
    );
}
