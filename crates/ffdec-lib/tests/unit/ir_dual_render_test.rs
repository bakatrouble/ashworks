// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S1/S2 dual-render harness, updated for the
//! FLEX-282 Plan D flip: every SDT.swf body runs the
//! end-to-end pipeline (`toGraphTargetItems` returns
//! the structured body with final passes + post-
//! processing applied inside) and renders through the
//! IR printer without panicking. Legacy-printer byte
//! identity is proven by the external master-baseline
//! SDT export compare. Skipped silently when SDT.swf
//! is absent. `FFDEC_SDT_ONLY=3,17` restricts bodies.

use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::ir::Dialect;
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

/// SDT end-to-end pipeline render (Plan D form).
#[test]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "SDT pipeline harness kept whole (single probe loop over all bodies)"
)]
fn ir_dual_render_sdt_bodies() {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        "/home/user/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf".to_string()
    });
    let Ok(swf) = std::fs::read(&path) else {
        eprintln!("probe skipped: {path} not readable");
        return;
    };
    let blocks = extract_abc_blocks(&swf);
    assert!(!blocks.is_empty(), "DoABC blocks found in SDT.swf");

    let mut total_bodies = 0usize;
    let mut rendered = 0usize;
    let mut panics: Vec<String> = Vec::new();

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
                let mut seen_methods: HashSet<i32> = HashSet::new();
                let body_ir = code.to_graph_target_items(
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
                    &mut seen_methods,
                );
                let ld = LocalData::create(
                    vec![Rc::new(body_ref.clone())],
                    &abc_ref,
                    local_reg_names,
                    Vec::new(),
                    seen_methods,
                    0,
                    HashSet::new(),
                    0,
                    -1,
                );
                let print_ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
                let mut writer = GraphTextWriter::new();
                write_body(&mut writer, &print_ctx, &body_ir);
                writer.as_str().to_string()
            }));
            match result {
                Ok(_text) => rendered += 1,
                Err(payload) => {
                    let msg = ffdec_lib::flash::abc::types::method_body::panic_message(&payload);
                    if panics.len() < 12 {
                        panics.push(format!("body {body_index}: {msg}"));
                    }
                }
            }
        }
    }
    eprintln!("SDT pipeline render: {rendered}/{total_bodies} bodies rendered");
    for p in &panics {
        eprintln!("  PANIC: {p}");
    }
    assert!(total_bodies > 0, "no SDT bodies compared");
    assert!(panics.is_empty(), "pipeline panicked: {panics:?}");
    assert_eq!(rendered, total_bodies, "all bodies must render");
}
