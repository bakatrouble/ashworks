// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S1/S2 dual-render harness: every SDT.swf body
//! (same extraction/probe path as `avm2_sdt_probe_test`)
//! is rendered old (`appendCommands`) vs new (IR printer
//! over the converter output) under one `LocalData`, and
//! every converted expression node is eval-cross-checked
//! old `getResult` vs new `eval_const` (quirk audit).
//! Skipped silently when SDT.swf is absent.
//! `FFDEC_SDT_ONLY=3,17` restricts bodies; `FFDEC_IR_ONLY`
//! restricts print/eval assertions during development
//! (report still printed).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::graph_target_item::append_commands;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::convert::{ConvertCtx, convert_body_ctx};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::write_body;

/// Extracts DoABC payloads (test-local tag scan, same as
/// the SDT probe).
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

fn normalize(text: &str) -> String {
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

/// SDT dual-render + eval cross-check (thresholds below
/// are tightened as families land; see FLEX-275 report).
#[test]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::cast_precision_loss,
    reason = "SDT dual-render harness kept whole (single probe loop over all bodies)"
)]
fn ir_dual_render_sdt_bodies() {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        "/home/user/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf".to_string()
    });
    let Ok(swf) = std::fs::read(&path) else {
        eprintln!("probe skipped: {path} not readable");
        return;
    };
    let report_only = std::env::var("FFDEC_IR_ONLY").is_ok();
    let blocks = extract_abc_blocks(&swf);
    assert!(!blocks.is_empty(), "DoABC blocks found in SDT.swf");

    let mut total_bodies = 0usize;
    let mut matched = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    let mut panics: Vec<String> = Vec::new();
    let mut eval_checks = 0usize;
    let mut eval_mismatches = 0usize;
    let mut eval_examples: Vec<String> = Vec::new();
    let mut opaque_childless: HashMap<String, usize> = HashMap::new();
    let mut opaque_children: HashMap<String, usize> = HashMap::new();
    let mut name_captured = 0usize;

    for block in &blocks {
        let Ok(abc) = abc::structured::decode_abc(block) else {
            continue;
        };
        let abc = Rc::new(abc);
        let only: Option<Vec<usize>> = std::env::var("FFDEC_SDT_ONLY")
            .ok()
            .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect());
        for (body_index, body) in abc.bodies.iter().enumerate() {
            if let Some(only) = &only
                && !only.contains(&body_index)
            {
                continue;
            }
            total_bodies += 1;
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
                let items = code.to_graph_target_items(
                    HashSet::new(),
                    10,
                    Vec::new(),
                    None,
                    true,
                    &mut convert_data,
                    "sdt-ir-dual",
                    i32::try_from(body_ref.method).unwrap_or(0),
                    false,
                    0,
                    -1,
                    abc_ref.clone(),
                    Some(Rc::new(body_ref.clone())),
                    local_reg_names.clone(),
                    Rc::new(RefCell::new(ScopeStack::new(true))),
                    0,
                    Vec::new(),
                    None,
                    0,
                    Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
                    Vec::new(),
                );
                let ld = LocalData::create(
                    vec![Rc::new(body_ref.clone())],
                    &abc_ref,
                    local_reg_names.clone(),
                    Vec::new(),
                    HashSet::new(),
                    0,
                    HashSet::new(),
                    0,
                    -1,
                );
                // Old render (appendCommands walk).
                let mut old_writer = GraphTextWriter::new();
                append_commands(None, &mut old_writer, &ld, &items, false);
                let old_text = old_writer.as_str().to_string();
                // New render (convert + IR print).
                let mut ctx = ConvertCtx::new(&ld, Dialect::As3);
                ctx.check_eval = true;
                let stmts = convert_body_ctx(&mut ctx, &items);
                let print_ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
                let body_ir = ffdec_lib::ir::Body {
                    stmts,
                    dialect: Dialect::As3,
                    temp_declarations: std::collections::HashSet::new(),
                };
                let mut new_writer = GraphTextWriter::new();
                write_body(&mut new_writer, &print_ctx, &body_ir);
                let new_text = new_writer.as_str().to_string();
                (normalize(&old_text), normalize(&new_text), ctx.report)
            }));
            match result {
                Ok((old_text, new_text, report)) => {
                    eval_checks += report.eval_checks;
                    eval_mismatches += report.eval_mismatches;
                    for ex in report.eval_mismatch_examples {
                        if eval_examples.len() < 30 {
                            eval_examples.push(ex);
                        }
                    }
                    for (k, v) in report.opaque_childless {
                        *opaque_childless.entry(k).or_default() += v;
                    }
                    for (k, v) in report.opaque_with_children {
                        *opaque_children.entry(k).or_default() += v;
                    }
                    name_captured += report.name_captured;
                    if old_text == new_text {
                        matched += 1;
                    } else if mismatches.len() < 20 {
                        let old_chars: Vec<char> = old_text.chars().collect();
                        let new_chars: Vec<char> = new_text.chars().collect();
                        let at = old_chars
                            .iter()
                            .zip(new_chars.iter())
                            .position(|(o, n)| o != n)
                            .unwrap_or(0);
                        let lo = at.saturating_sub(60);
                        let old_ctx: String = old_chars[lo..(at + 160).min(old_chars.len())]
                            .iter()
                            .collect();
                        let new_ctx: String = new_chars
                            [lo.min(new_chars.len())..(at + 160).min(new_chars.len())]
                            .iter()
                            .collect();
                        mismatches.push(format!(
                            "body {body_index} diff@{at}: OLD={old_ctx:?}\n  NEW={new_ctx:?}"
                        ));
                    }
                }
                Err(payload) => {
                    let msg = ffdec_lib::flash::abc::types::method_body::panic_message(&payload);
                    if panics.len() < 12 {
                        panics.push(format!("body {body_index}: {msg}"));
                    }
                }
            }
        }
    }

    let total_opaque_childless: usize = opaque_childless.values().sum();
    let total_opaque_children: usize = opaque_children.values().sum();
    eprintln!(
        "IR dual-render: {matched}/{total_bodies} bodies matched ({:.1}%), \
         eval checks={eval_checks} mismatches={eval_mismatches}, \
         name_captured={name_captured}, opaque_childless={total_opaque_childless} {:?}, \
         opaque_with_children={total_opaque_children} {:?}",
        if total_bodies == 0 {
            0.0
        } else {
            100.0 * matched as f64 / total_bodies as f64
        },
        opaque_childless,
        opaque_children,
    );
    for ex in &eval_examples {
        eprintln!("  EVAL MISMATCH: {ex}");
    }
    for m in &mismatches {
        eprintln!("  PRINT MISMATCH: {m}");
    }
    for p in &panics {
        eprintln!("  PANIC: {p}");
    }
    assert!(total_bodies > 0, "no SDT bodies compared");
    if report_only {
        return;
    }
    assert!(panics.is_empty(), "converter panicked: {panics:?}");
    assert_eq!(
        eval_mismatches, 0,
        "eval cross-check mismatches: {eval_examples:?}"
    );
    assert_eq!(
        matched,
        total_bodies,
        "dual-render mismatches (first {n}): {mismatches:?}",
        n = mismatches.len()
    );
}
