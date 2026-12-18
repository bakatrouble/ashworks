// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-157 lane=thread batch equivalence tests:
//! parallel batch decompile == sequential, byte
//! for byte (counts + rendered text + failures),
//! for method bodies and for script packs.
//! Synthetic multi-body fixture always runs;
//! SDT.swf cases skip silently when absent
//! (path override via `FFDEC_SDT_SWF`, body subset
//! via `FFDEC_SDT_ONLY`, same pattern as the
//! sequential probe in `avm2_sdt_probe_test`
//! which stays the untouched oracle).

use std::rc::Rc;
use std::time::Instant;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::types::method_body::{
    BatchBodyOutcome, all_body_indices, decompile_bodies_parallel, decompile_bodies_sequential,
    panic_message,
};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::{
    BatchPackOutcome, BatchPackSettings, to_source_packs_parallel,
    to_source_packs_parallel_indexed, to_source_packs_parallel_with_settings,
    to_source_packs_sequential, to_source_packs_sequential_indexed,
    to_source_packs_sequential_with_settings,
};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;

/// Multi-body ABC: 8 bodies cycling straight-line
/// code shapes over one pool; methods 0..8.
fn synthetic_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"void".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (5, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    };
    let methods: Vec<Method> = (0..8)
        .map(|i| Method {
            return_type: 2,
            params: vec![],
            name: i,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        })
        .collect();
    // pushbyte/returnvoid, pushbyte/pop/returnvoid, returnvoid
    let shapes: [Vec<u8>; 3] = [vec![0x24, 5, 0x47], vec![0x24, 9, 0x29, 0x47], vec![0x47]];
    let bodies: Vec<MethodBody> = (0..8u32)
        .map(|i| MethodBody {
            method: i,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: shapes[usize::try_from(i).unwrap_or(0) % 3].clone(),
            exceptions: vec![],
            traits: vec![],
        })
        .collect();
    let method_trait = |name: u32, method: u32| Trait {
        name,
        kind: 1,
        slot_or_disp: 0,
        type_or_target: method,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![method_trait(1, 1), method_trait(2, 0)],
        }],
        bodies,
    }
}

#[test]
fn synthetic_bodies_parallel_equals_sequential() {
    let abc = synthetic_abc();
    let mut indices = all_body_indices(&abc);
    indices.push(999); // out-of-range failure entry, both paths
    let seq = decompile_bodies_sequential(&abc, &indices);
    let par = decompile_bodies_parallel(&abc, &indices, 4);
    assert_eq!(seq, par, "parallel batch must equal sequential batch");
    assert_eq!(seq.len(), 9);
    assert!(
        seq[..8].iter().all(BatchBodyOutcome::is_ok),
        "valid bodies succeed: {seq:?}"
    );
    assert!(!seq[8].is_ok(), "out-of-range index is a failure entry");
    // Return-void-only bodies trim to an empty list.
    assert!(seq[..8].iter().any(|o| o.item_count > 0), "items produced");
    assert!(
        seq[0].item_count > 0 && !seq[0].text.is_empty(),
        "push body renders"
    );
}

/// FLEX-239: `getscopeobject` in one if-branch and after
/// the join, `popscope` in the other branch. Java prints
/// each branch with `prepareBranchLocalData(localData)`
/// (Graph.java:5528,5533), whose AVM2 override copies the
/// local scope stack (AVM2Graph.java prepareBranchLocalData),
/// so one branch's `popscope` must not drain the scope the
/// sibling branch (and the join) still reads via
/// `localScopeStack.get(index)` (GetScopeObjectIns.java:45).
/// Bytecode: getlocal0; pushscope; pushbyte 1; pushbyte 0;
/// ifeq +5 (to getscopeobject); popscope; jump +3 (to join);
/// getscopeobject 0; pop; join: getscopeobject 0; pop;
/// popscope; returnvoid.
#[test]
fn scope_branch_body_decompiles() {
    let mut abc = synthetic_abc();
    abc.bodies[0].code = vec![
        0xD0, 0x30, 0x24, 1, 0x24, 0, 0x13, 5, 0, 0, 0x1D, 0x10, 3, 0, 0, 0x65, 0, 0x29, 0x65, 0,
        0x29, 0x1D, 0x47,
    ];
    abc.bodies[0].max_stack = 4;
    let seq = decompile_bodies_sequential(&abc, &[0]);
    assert_eq!(seq.len(), 1);
    assert!(
        seq[0].is_ok(),
        "scope-branch body must decompile, got: {:?}",
        seq[0].failure
    );
    assert!(seq[0].item_count > 0, "items produced");
}

#[test]
fn synthetic_packs_parallel_equals_sequential() {
    let abc = Rc::new(synthetic_abc());
    let mut packs = script_packs(&abc, 0, None);
    assert!(!packs.is_empty(), "packs built");
    // Duplicate the pack list so the parallel path
    // has independent identical work items.
    let first = packs[0].clone();
    packs.push(first);
    let seq = to_source_packs_sequential(&packs, 10);
    let par = to_source_packs_parallel(&packs, 10, 4);
    assert_eq!(seq, par, "parallel pack batch must equal sequential");
    assert!(
        seq.iter().all(BatchPackOutcome::is_ok),
        "packs succeed: {seq:?}"
    );
    assert!(seq.iter().all(|o| !o.text.is_empty()), "pack text produced");
}

/// Settings-carrying batch (exporter shape, XFL
/// settings): parallel == sequential, and the
/// include-all-classes tail actually fires for
/// the document-class pack (settings exercised,
/// not just threaded through).
#[test]
fn synthetic_packs_with_settings_parallel_equals_sequential() {
    let abc = Rc::new(synthetic_abc());
    let mut packs = script_packs(&abc, 0, None);
    assert!(!packs.is_empty(), "packs built");
    let first = packs[0].clone();
    packs.push(first);
    let document_class = packs[0].class_path_raw();
    let settings = BatchPackSettings {
        ignore_frame_scripts: true,
        ignore_accessibility: true,
        export_embed: false,
        export_embed_fla_mode: true,
        assets_dir: Some("/_assets/".to_string()),
        include_all_classes: true,
        document_class: Some(document_class),
        embed_lines: std::collections::HashMap::new(),
    };
    let seq = to_source_packs_sequential_with_settings(&packs, 10, &settings);
    let par = to_source_packs_parallel_with_settings(&packs, 10, 4, &settings);
    assert_eq!(seq, par, "parallel settings batch must equal sequential");
    assert!(
        seq.iter().all(BatchPackOutcome::is_ok),
        "packs succeed: {seq:?}"
    );
    assert!(
        seq[0]
            .text
            .contains("function __ffdec_include_classes():void"),
        "include-all-classes tail fires for document pack: {}",
        seq[0].text
    );
    let defaults = to_source_packs_sequential(&packs, 10);
    assert_ne!(
        seq[0].text, defaults[0].text,
        "settings visibly change the document pack (tail)"
    );
}

/// Indexed batch (exporter shape, SWF-wide
/// index): parallel == sequential with a
/// leading unrelated ABC shifting positions,
/// and results match the non-indexed
/// settings entry (the extra ABC contributes
/// no classes, so resolution is unchanged).
#[test]
fn synthetic_packs_indexed_parallel_equals_sequential() {
    let abc = Rc::new(synthetic_abc());
    let mut packs = script_packs(&abc, 0, None);
    assert!(!packs.is_empty(), "packs built");
    let first = packs[0].clone();
    packs.push(first);
    let settings = BatchPackSettings {
        ignore_frame_scripts: true,
        ignore_accessibility: true,
        export_embed: false,
        export_embed_fla_mode: true,
        assets_dir: Some("/_assets/".to_string()),
        include_all_classes: false,
        document_class: None,
        embed_lines: std::collections::HashMap::new(),
    };
    // Leading unrelated ABC (position shift) +
    // a content-equal clone under a fresh Rc
    // (exercises the equality resolution path).
    let mut extra_abc = synthetic_abc();
    extra_abc.minor = 15;
    let extra = Rc::new(extra_abc);
    let clone_rc = Rc::new(abc.as_ref().clone());
    let index_abcs = vec![extra, clone_rc];
    let seq = to_source_packs_sequential_indexed(&packs, 10, &settings, &index_abcs);
    let par = to_source_packs_parallel_indexed(&packs, 10, 4, &settings, &index_abcs);
    assert_eq!(seq, par, "parallel indexed batch must equal sequential");
    assert!(
        seq.iter().all(BatchPackOutcome::is_ok),
        "packs succeed: {seq:?}"
    );
    let plain = to_source_packs_sequential_with_settings(&packs, 10, &settings);
    assert_eq!(seq, plain, "indexed renders match non-indexed renders");
}

/// DoABC payloads from SWF bytes (test-local scan,
/// same helper shape as the probe test).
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
    let mut off = (5 + 4 * nbits).div_ceil(8) + 4;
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
        if code == 82
            && len > 5
            && let Some(end) = body[off + 4..off + len].iter().position(|b| *b == 0)
        {
            blocks.push(body[off + 4 + end + 1..off + len].to_vec());
        }
        off += len;
        if code == 0 {
            break;
        }
    }
    blocks
}

fn sdt_abcs() -> Option<Vec<Abc>> {
    let path = std::env::var("FFDEC_SDT_SWF").unwrap_or_else(|_| {
        "/home/user/tmp/sdtl2_revival_source/sby_loader_pack_17_545d/Loader5.45/SDT.swf".to_string()
    });
    let swf = std::fs::read(&path).ok()?;
    let blocks = extract_abc_blocks(&swf);
    if blocks.is_empty() {
        return None;
    }
    let mut abcs = Vec::new();
    for block in &blocks {
        match abc::structured::decode_abc(block) {
            Ok(abc) => abcs.push(abc),
            Err(e) => eprintln!("decode_abc failed: {e}"),
        }
    }
    Some(abcs)
}

#[test]
fn sdt_bodies_parallel_equals_sequential() {
    let Some(abcs) = sdt_abcs() else {
        eprintln!("batch SDT bodies test skipped: SDT.swf absent");
        return;
    };
    let only: Option<Vec<usize>> = std::env::var("FFDEC_SDT_ONLY")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect());
    let mut total = 0usize;
    for abc in &abcs {
        let indices: Vec<usize> = all_body_indices(abc)
            .into_iter()
            .filter(|index| only.as_ref().is_none_or(|only| only.contains(index)))
            .collect();
        let t0 = Instant::now();
        let seq = decompile_bodies_sequential(abc, &indices);
        let seq_elapsed = t0.elapsed();
        let t0 = Instant::now();
        let par = decompile_bodies_parallel(abc, &indices, 8);
        eprintln!(
            "SDT bodies (n={}): sequential {:?}, parallel(8) {:?}",
            indices.len(),
            seq_elapsed,
            t0.elapsed()
        );
        assert_eq!(seq, par, "SDT parallel bodies must equal sequential");
        assert!(
            seq.iter().all(BatchBodyOutcome::is_ok),
            "SDT bodies clean like the probe"
        );
        total += indices.len();
    }
    assert!(total > 0, "SDT bodies exercised");
}

#[test]
fn sdt_packs_parallel_equals_sequential() {
    let Some(abcs) = sdt_abcs() else {
        eprintln!("batch SDT packs test skipped: SDT.swf absent");
        return;
    };
    let mut all_packs = Vec::new();
    for abc in &abcs {
        let abc_rc = Rc::new(abc.clone());
        for si in 0..abc.scripts.len() {
            all_packs.extend(script_packs(&abc_rc, i32::try_from(si).unwrap_or(0), None));
        }
    }
    assert!(!all_packs.is_empty(), "SDT packs found");
    let t0 = Instant::now();
    let seq = to_source_packs_sequential(&all_packs, 10);
    let seq_elapsed = t0.elapsed();
    let t0 = Instant::now();
    let par = to_source_packs_parallel(&all_packs, 10, 8);
    eprintln!(
        "SDT packs (n={}): sequential {:?}, parallel(8) {:?}",
        all_packs.len(),
        seq_elapsed,
        t0.elapsed()
    );
    assert_eq!(seq, par, "SDT parallel packs must equal sequential");
    assert!(seq.iter().all(BatchPackOutcome::is_ok), "SDT packs clean");
}

/// FLEX-239: non-string panic payloads must stay diagnostic
/// (boxed errors by display, anything else by payload type),
/// never a bare "unknown panic".
#[test]
fn panic_message_describes_non_string_payloads() {
    struct CustomPayload;

    use std::panic::{AssertUnwindSafe, catch_unwind};

    struct CustomPayload;

    // Formatted/literal panic messages only exist via the
    // panic hook on current toolchains (opaque catch payloads).
    ffdec_lib::flash::abc::types::method_body::install_panic_message_hook();

    let payload = catch_unwind(AssertUnwindSafe(|| std::panic::panic_any(CustomPayload)))
        .expect_err("must panic");
    let msg = panic_message(&payload);
    assert!(
        msg.starts_with("unknown panic (payload type:"),
        "got: {msg}"
    );

    let payload =
        catch_unwind(AssertUnwindSafe(|| panic!("boom {n}", n = 7))).expect_err("must panic");
    assert_eq!(panic_message(&payload), "boom 7");

    let payload =
        catch_unwind(AssertUnwindSafe(|| panic!("literal boom"))).expect_err("must panic");
    assert_eq!(panic_message(&payload), "literal boom");
}
