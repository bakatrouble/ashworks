// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 genco token printer dual-run over every SDT.swf
//! body: old GraphTextWriter printer vs `ir::tokens` output,
//! whitespace-normalized, plus recursive `supports` coverage.
//! Skipped silently when SDT.swf is absent.

use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::graph_target_item::append_commands;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::ir::convert::{ConvertCtx, convert_body_ctx};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::{body_tokens, supports};
use ffdec_lib::ir::{Body, Dialect, Stmt};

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

fn stmts_supported(stmts: &[Stmt]) -> bool {
    stmts.iter().all(|s| match s {
        Stmt::Expr(e) => supports(e),
        Stmt::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            value.as_ref().is_none_or(|v| supports(v))
                && compound_value.as_ref().is_none_or(|v| supports(v))
        }
        Stmt::Assign { target, value, .. } => {
            supports(target) && value.as_ref().is_none_or(|v| supports(v))
        }
        Stmt::TempDecl { value, .. } | Stmt::Return(Some(value)) | Stmt::Throw(value) => {
            supports(value)
        }
        Stmt::TempAssign { value, .. } | Stmt::Pop(value) | Stmt::TraitSlotConst { value, .. } => {
            value.as_ref().is_none_or(|v| supports(v))
        }
        Stmt::If { cond, then_, els } => {
            supports(cond) && stmts_supported(then_) && stmts_supported(els)
        }
        Stmt::While { cond, body, .. }
        | Stmt::UniversalLoop { cond, body, .. }
        | Stmt::DoWhile { cond, body, .. } => {
            cond.iter().all(|v| supports(v)) && stmts_supported(body)
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            init.iter().all(|v| supports(v))
                && supports(cond)
                && step.iter().all(|v| supports(v))
                && stmts_supported(body)
        }
        Stmt::ForIn { expr, body, .. } => supports(expr) && stmts_supported(body),
        Stmt::Switch {
            scrutinee, cases, ..
        } => {
            supports(scrutinee)
                && cases.iter().all(|case| {
                    case.values.iter().all(|v| supports(v)) && stmts_supported(&case.body)
                })
        }
        Stmt::Try {
            body,
            catches,
            finally,
        } => {
            stmts_supported(body)
                && catches.iter().all(|c| stmts_supported(&c.body))
                && finally.as_deref().is_none_or(stmts_supported)
        }
        Stmt::With { target, body }
        | Stmt::As2IfFrameLoaded {
            frame: target,
            body,
        }
        | Stmt::As2TellTarget { target, body } => supports(target) && stmts_supported(body),
        Stmt::As2ForIn {
            variable,
            obj,
            body,
            ..
        } => {
            variable.as_ref().is_none_or(|v| supports(v)) && supports(obj) && stmts_supported(body)
        }
        Stmt::Block(body) | Stmt::Package { body, .. } => stmts_supported(body),
        Stmt::Push { value, .. } => value.as_ref().is_none_or(|v| supports(v)),
        Stmt::Goto { body, .. } => body.as_deref().is_none_or(stmts_supported),
        Stmt::Return(None)
        | Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Label(_)
        | Stmt::Decl(_)
        | Stmt::Empty
        | Stmt::Comment(_)
        | Stmt::ScriptEnd(_)
        | Stmt::CapturedDecl { .. }
        | Stmt::Text(..) => true,
    })
}

#[test]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "SDT token dual-run harness kept whole"
)]
fn ir_tokens_match_old_printer_for_all_sdt_bodies() {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        "/home/user/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf".to_string()
    });
    let Ok(swf) = std::fs::read(&path) else {
        eprintln!("probe skipped: {path} not readable");
        return;
    };
    let blocks = extract_abc_blocks(&swf);
    assert!(!blocks.is_empty(), "DoABC blocks found in SDT.swf");
    let only: Option<Vec<usize>> = std::env::var("FFDEC_SDT_ONLY")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect());
    let mut total_bodies = 0usize;
    let mut matched = 0usize;
    let mut support_failures: Vec<String> = Vec::new();
    let mut mismatches: Vec<String> = Vec::new();
    let mut panics: Vec<String> = Vec::new();
    for block in &blocks {
        let Ok(abc) = abc::structured::decode_abc(block) else {
            continue;
        };
        let abc = Rc::new(abc);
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
                    "sdt-ir-tokens",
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
                let mut ctx = ConvertCtx::new(&ld, Dialect::As3);
                let stmts = convert_body_ctx(&mut ctx, &items);
                let print_ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
                let body_ir = Body {
                    stmts,
                    dialect: Dialect::As3,
                    temp_declarations: std::collections::HashSet::new(),
                };
                let supported = stmts_supported(&body_ir.stmts);
                let mut old_writer = GraphTextWriter::new();
                append_commands(None, &mut old_writer, &ld, &items, false);
                let new_tokens = body_tokens(&print_ctx, &body_ir)
                    .to_string()
                    .unwrap_or_else(|_| "<genco format error>".to_owned());
                (
                    supported,
                    normalize(old_writer.as_str()),
                    normalize(&new_tokens),
                )
            }));
            match result {
                Ok((supported, old_text, new_text)) => {
                    if !supported {
                        support_failures.push(format!("body {body_index}"));
                    }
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
    eprintln!(
        "IR token SDT dual-run: {matched}/{total_bodies} bodies matched, support_failures={}",
        support_failures.len()
    );
    for m in &mismatches {
        eprintln!("  TOKEN MISMATCH: {m}");
    }
    for p in &panics {
        eprintln!("  PANIC: {p}");
    }
    for s in support_failures.iter().take(20) {
        eprintln!("  SUPPORT FAILURE: {s}");
    }
    assert!(total_bodies > 0, "no SDT bodies compared");
    assert!(panics.is_empty(), "converter panicked: {panics:?}");
    assert!(
        support_failures.is_empty(),
        "supports() failures: {support_failures:?}"
    );
    assert_eq!(
        matched,
        total_bodies,
        "token printer mismatches (first {n}): {mismatches:?}",
        n = mismatches.len()
    );
}
