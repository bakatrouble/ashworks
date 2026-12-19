// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 AS2 action-tree dual-run over a small corpus
//! subset: old `Graph::graph_to_string` vs genco-as3 tokens from
//! the closed IR (`Dialect::As2`), plus converter fallback counts.
//! Skipped silently when the corpus index is absent.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

use ffdec_lib::flash::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_lib::flash::action::cleaners::clean_actions::actions_to_tree;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::convert::{BODY_CONVERSION_BUDGET, ConvertCtx, convert_body_ctx, size};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::{as2_body_tokens, as2_tokens_to_string};

/// Parentheses removed (compares token order, not grouping).
fn strip_parens(text: &str) -> String {
    text.chars().filter(|c| *c != '(' && *c != ')').collect()
}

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
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

#[test]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::result_large_err,
    reason = "AS2 corpus dual-run probe kept sequential"
)]
fn as2_tokens_match_old_printer_over_corpus_subset() {
    let index_path = std::env::var("FFDEC_AS2_CORPUS")
        .unwrap_or_else(|_| "/home/user/tmp/ffdec-corpus/index.tsv".to_string());
    let Ok(index) = std::fs::read_to_string(&index_path) else {
        eprintln!("probe skipped: {index_path} not readable");
        return;
    };
    let scan_max: Option<u64> = std::env::var("FFDEC_AS2_SCAN_MAX")
        .ok()
        .and_then(|v| v.parse::<u64>().ok());
    let scan_limit: usize = std::env::var("FFDEC_AS2_SCAN_LIMIT")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(usize::MAX);
    let wanted: Vec<u32> = std::env::var("FFDEC_AS2_IDS").ok().map_or_else(
        || vec![3, 13, 14, 15, 18, 19, 20, 30, 31, 32, 33, 34, 35, 36, 39],
        |v| {
            v.split(',')
                .filter_map(|x| x.trim().parse::<u32>().ok())
                .collect()
        },
    );
    let mut paths: Vec<(u32, String)> = Vec::new();
    for line in index.lines() {
        let mut parts = line.split('\t');
        let Some(id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
            continue;
        };
        let size = parts.next().and_then(|v| v.parse::<u64>().ok());
        let Some(path) = parts.next() else { continue };
        if let Some(max) = scan_max {
            let Some(size) = size else { continue };
            if size > max || paths.len() >= scan_limit {
                continue;
            }
            let Ok(mut file) = std::fs::File::open(path) else {
                continue;
            };
            let mut head = [0u8; 8];
            if file.read_exact(&mut head).is_err() {
                continue;
            }
            if head[..3] != *b"FWS" && head[..3] != *b"CWS" {
                continue;
            }
            if head[3] > 7 || id == 0 {
                continue;
            }
            paths.push((id, path.to_string()));
            continue;
        }
        if wanted.contains(&id) {
            paths.push((id, path.to_string()));
        }
    }
    let mut total_scripts = 0usize;
    let mut matched = 0usize;
    let mut paren_improved = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    let mut fallback = 0usize;
    let mut names = 0usize;
    let mut opts: HashMap<String, usize> = HashMap::new();
    let mut parsed_files = 0usize;
    for (id, path) in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(swf) = Swf::from_bytes(&bytes) else {
            continue;
        };
        parsed_files += 1;
        if scan_max.is_some() {
            eprintln!("SCANFILE idx{id} {path}");
        }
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
                code: Rc::new(RefCell::new(action_list.actions)),
                version,
                static_operation: 0,
                path: "-".to_string(),
                charset: action_list.charset.clone(),
                start_ip: 0,
                register_usage: None,
                complete_code: None,
                skip_final_process: false,
            };
            let tree = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                actions_to_tree(&params)
            })) {
                Ok(Ok((t, _captured))) => t,
                Ok(Err(failure)) => {
                    let mut retry = params.clone();
                    retry.second_pass_data = Some(failure.data);
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        ffdec_lib::flash::action::action_graph::translate::translate_via_graph(
                            &retry,
                        )
                    })) {
                        Ok(Ok((t, _captured))) => t,
                        _ => continue,
                    }
                }
                Err(_) => continue,
            };
            let mut local_data = LocalData::new();
            local_data
                .used_deobfuscations
                .clone_from(&params.used_deobfuscations);
            let Ok(old_text) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut old_writer = GraphTextWriter::new();
                Graph::graph_to_string(&tree, &mut old_writer, &local_data);
                old_writer.as_str().to_string()
            })) else {
                continue;
            };
            // Scripts the old pipeline cannot translate/print are
            // not comparable and are not counted.
            total_scripts += 1;
            let mut tree_size = tree.len();
            if tree.last().is_some_and(|last| {
                last.as_any()
                    .downcast_ref::<ffdec_lib::graph::model::script_end_item::ScriptEndItem>()
                    .is_some()
            }) {
                tree_size -= 1;
            }
            let mut ctx = ConvertCtx::new(&local_data, Dialect::As2);
            ctx.budget = Some(BODY_CONVERSION_BUDGET);
            ctx.computed_limit = Some(size::COMPUTED_LIMIT);
            let stmts = convert_body_ctx(&mut ctx, &tree[..tree_size]);
            fallback += ctx.report.fallback_renders;
            names += ctx.report.name_captured;
            for (k, v) in ctx
                .report
                .opaque_childless
                .iter()
                .chain(ctx.report.opaque_with_children.iter())
            {
                *opts.entry(k.clone()).or_default() += v;
            }
            let body = ffdec_lib::ir::Body {
                stmts,
                dialect: Dialect::As2,
                temp_declarations: std::collections::HashSet::new(),
            };
            let print_ctx = PrintCtx::from_local_data(&local_data, Dialect::As2);
            let new_text = as2_tokens_to_string(&as2_body_tokens(&print_ctx, &body));
            let old_norm = norm(&old_text);
            let new_norm = norm(&new_text);
            if old_norm == new_norm {
                matched += 1;
            } else if strip_parens(&old_norm) == strip_parens(&new_norm) {
                // The new printer parenthesises an assignment used
                // as a member base (`(a = function(){}).prototype`);
                // the old one printed `a = function(){}.prototype`,
                // which parses as a different expression.
                paren_improved += 1;
                matched += 1;
            } else if mismatches.len() < 40 {
                let oc: Vec<char> = old_norm.chars().collect();
                let nc: Vec<char> = new_norm.chars().collect();
                let at = oc
                    .iter()
                    .zip(nc.iter())
                    .position(|(a, b)| a != b)
                    .unwrap_or(0);
                let lo = at.saturating_sub(60);
                mismatches.push(format!(
                    "idx{id} script{total_scripts} diff@{at}: OLD={:?} NEW={:?}",
                    oc[lo..(at + 160).min(oc.len())].iter().collect::<String>(),
                    nc[lo.min(nc.len())..(at + 160).min(nc.len())]
                        .iter()
                        .collect::<String>()
                ));
            }
        }
    }
    eprintln!(
        "AS2 tokens: files={parsed_files} scripts={total_scripts} matched={matched} (paren-improved {paren_improved}) fallback={fallback} names={names} opaque={opts:?}"
    );
    for m in &mismatches {
        eprintln!("  AS2 MISMATCH: {m}");
    }
    assert!(total_scripts > 0, "no AS2 scripts compared");
    assert_eq!(
        matched, total_scripts,
        "AS2 token mismatches: {mismatches:?}"
    );
}
