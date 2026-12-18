// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 declaration tokens dual-run over every SDT
//! script pack: old GraphTextWriter script pack output vs
//! genco-as3 `decl_tokens` output, whitespace-normalized
//! (string literal contents preserved).

use std::collections::HashSet;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::GeneratedNamespaces;
use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::pack::script_pack_tokens;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::ir::tokens::tokens_to_string;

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

#[allow(clippy::needless_continue, reason = "string-aware whitespace scanner")]
fn norm(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
        } else if c.is_whitespace() {
            continue;
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "SDT declaration dual-run harness kept whole"
)]
fn decl_tokens_match_old_printer_for_all_sdt_packs() {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        "/home/user/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf".to_string()
    });
    let Ok(swf) = std::fs::read(&path) else {
        eprintln!("probe skipped: {path} not readable");
        return;
    };
    let blocks = extract_abc_blocks(&swf);
    assert!(!blocks.is_empty(), "DoABC blocks found in SDT.swf");
    let mut total_packs = 0usize;
    let mut matched = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    let mut decoded = Vec::new();
    for block in &blocks {
        if let Ok(abc) = abc::structured::decode_abc(block) {
            decoded.push(Rc::new(abc));
        }
    }
    let indexing = AbcIndexing::with_abcs(None, &decoded);
    for abc in &decoded {
        for script_idx in 0..abc.scripts.len() {
            let packs = script_packs(abc, i32::try_from(script_idx).unwrap_or(0), None);
            for pack in packs {
                total_packs += 1;
                let used: HashSet<String> = HashSet::new();
                let mut old_cd = ConvertData::new();
                let old_empty = pack.convert_pack(&indexing, &mut old_cd, 10, &used);
                let mut writer = GraphTextWriter::new();
                pack.to_source_pack(&mut writer, &indexing, &mut old_cd, 10, old_empty, &used);
                let old_text = writer.as_str().to_string();
                let mut new_cd = ConvertData::new();
                let new_empty = pack.convert_pack(&indexing, &mut new_cd, 10, &used);
                let mut generated = GeneratedNamespaces::new();
                let tokens = script_pack_tokens(
                    &pack,
                    &indexing,
                    &mut new_cd,
                    10,
                    new_empty,
                    &used,
                    &mut generated,
                );
                let new_text = tokens_to_string(&tokens);
                let a = norm(&old_text);
                let b = norm(&new_text);
                if a == b {
                    matched += 1;
                } else if mismatches.len() < 10 {
                    let ac: Vec<char> = a.chars().collect();
                    let bc: Vec<char> = b.chars().collect();
                    let at = ac
                        .iter()
                        .zip(bc.iter())
                        .position(|(x, y)| x != y)
                        .unwrap_or(0);
                    let lo = at.saturating_sub(80);
                    let old_ctx: String = ac[lo..(at + 200).min(ac.len())].iter().collect();
                    let new_ctx: String = bc[lo.min(bc.len())..(at + 200).min(bc.len())]
                        .iter()
                        .collect();
                    mismatches.push(format!(
                        "pack {} / {} diff@{at}: OLD={old_ctx:?}\n  NEW={new_ctx:?}",
                        pack.package_name, pack.script_name
                    ));
                }
            }
        }
    }
    eprintln!("decl tokens SDT: {matched}/{total_packs} packs matched");
    for m in &mismatches {
        eprintln!("  DECL MISMATCH: {m}");
    }
    assert!(total_packs > 0, "no SDT packs compared");
    assert_eq!(
        matched,
        total_packs,
        "declaration token mismatches (first {n}): {mismatches:?}",
        n = mismatches.len()
    );
}
