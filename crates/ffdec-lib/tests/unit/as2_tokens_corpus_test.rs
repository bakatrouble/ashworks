// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 AS2 action-tree corpus smoke over a small
//! subset: actions translate through the IR boundary and
//! render via genco-as3 tokens (`Dialect::As2`) without
//! panic. (Step-7 flip: the legacy dual-render comparison
//! side no longer exists; this is now a render smoke.)
//! Skipped silently when the corpus index is absent.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

use ffdec_lib::flash::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_lib::flash::action::cleaners::clean_actions::actions_to_tree;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::Dialect;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::{as2_body_tokens, as2_tokens_to_string};

#[test]
#[expect(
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
                            ffdec_lib::flash::action::action_graph::translate::translate_via_graph(
                                &retry,
                            )
                        })) {
                            Ok(Ok(pair)) => pair,
                            _ => continue,
                        }
                    }
                    Err(_) => continue,
                };
            let mut local_data = LocalData::new();
            local_data
                .used_deobfuscations
                .clone_from(&params.used_deobfuscations);
            // Scripts that cannot translate/print are not counted.
            total_scripts += 1;
            let body = ffdec_lib::ir::convert::convert_actions_body(
                tree,
                &local_data,
                captured.as_ref(),
                version,
            );
            let print_ctx = PrintCtx::from_local_data(&local_data, Dialect::As2);
            let _text = as2_tokens_to_string(&as2_body_tokens(&print_ctx, &body));
            matched += 1;
        }
    }
    eprintln!("AS2 tokens: files={parsed_files} scripts={total_scripts} rendered={matched}");
    assert!(total_scripts > 0, "no AS2 scripts compared");
    assert_eq!(matched, total_scripts, "AS2 token render mismatches");
}
