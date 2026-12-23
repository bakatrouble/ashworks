// SPDX-License-Identifier: LGPL-3.0-or-later
//! Probe: decompile every AVM2 method body in the
//! sample SWF (decode -> toGraphTargetItems -> print)
//! and report failures. The acceptance bar is zero
//! failures. Skipped silently when the SWF is absent
//! (override path via `FFDEC_SDT_SWF`).

use ffdec_lib::flash::abc::avm2::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2CodeToGraphExt;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::method_body::panic_message;
use ffdec_lib::graph::fast_hasher::fast_hash_map;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::ir::lower::body_source;
use ffdec_lib::ir::names::PrintCtx;

/// Extracts DoABC payloads (flags + name + ABC bytes)
/// from SWF bytes (test-local tag scan).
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
        if len == 0x3f {
            if off + 4 > body.len() {
                break;
            }
            len = u32::from_le_bytes([body[off], body[off + 1], body[off + 2], body[off + 3]])
                as usize;
            off += 4;
        }
        if off + len > body.len() {
            break;
        }
        if code == 82 && len > 5 {
            // flags(4) + name(cstring) + abc
            if let Some(end) = body[off + 4..off + len].iter().position(|b| *b == 0) {
                let abc_start = off + 4 + end + 1;
                blocks.push(body[abc_start..off + len].to_vec());
            }
        }
        off += len;
        if code == 0 {
            break;
        }
    }
    blocks
}

#[test]
fn sample_swf_decompiles_cleanly() {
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
    let mut failures: Vec<String> = Vec::new();
    let mut total_bodies = 0usize;
    let mut total_items = 0usize;
    for block in &blocks {
        let abc = match ash_abc_core::structured::decode_abc(block) {
            Ok(abc) => Rc::new(abc),
            Err(e) => {
                failures.push(format!("decode_abc failed: {e}"));
                continue;
            }
        };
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
                    &ToGraphTargetItemsInputs {
                        used_deobfuscations: HashSet::new(),
                        swf_version: 10,
                        call_stack: Vec::new(),
                        abc_index: None,
                        this_has_default_to_primitive: true,
                        path: "sdt-probe",
                        method_index: i32::try_from(body_ref.method).unwrap_or(0),
                        is_static: false,
                        script_index: 0,
                        class_index: -1,
                        abc: abc_ref.clone(),
                        body: Some(Rc::new(body_ref.clone())),
                        local_reg_names,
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
                let count = body_ir.stmts.len();
                let local_data = LocalDataParts::new();
                let print_ctx = PrintCtx::from_local_data(
                    &local_data.shared,
                    &local_data.state,
                    ffdec_lib::ir::Dialect::As3,
                );
                let _text = body_source(&print_ctx, &body_ir);
                count
            }));
            match result {
                Ok(count) => total_items += count,
                Err(payload) => {
                    let msg = panic_message(&payload);
                    failures.push(format!("body {body_index} (method {}): {msg}", body.method));
                }
            }
        }
    }
    eprintln!(
        "Sample probe: {total_bodies} bodies, {total_items} items, {} failures",
        failures.len()
    );
    for failure in &failures {
        eprintln!("  FAIL: {failure}");
    }
    assert!(failures.is_empty(), "sample SWF decompiles cleanly");
}
