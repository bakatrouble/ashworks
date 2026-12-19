//! Hermetic merge tests (moved from `crates/abc/src/merge/tests.rs`,
//! builders in `merge_support`): merge hand-built ABCs through the public
//! `merge_abcs` entry point and assert with both our own unified model
//! round-trip (counts, pools) and the Ruffle AVM2 reader (script inits,
//! body methods, code bytes, traits, optionals).

use super::merge_support as sup;
use abc_core::constant_pool::{C_INTEGER, Multiname};
use abc_core::{MergeError, MergeOptions, UnifiedAbc, merge_abcs};
use swf::avm2::types::{DefaultValue, Index};

#[test]
fn empty_inputs_error() {
    assert_eq!(
        merge_abcs(&[], &MergeOptions::default()),
        Err(MergeError::Empty)
    );
}

/// One hermetic input: strings ["", "shared", `own`], one method, one
/// script with a method trait on QName `own`, body pushes "shared".
fn hermetic_file(own: &str) -> Vec<u8> {
    let pool = sup::pool(
        &["shared", own],
        &[(abc_core::constant_pool::C_PACKAGE_NS, 1)],
        &[],
        vec![
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
        ],
        &[],
    );
    let mut code = sup::pushstring(1);
    code.push(0x29); // pop
    code.push(0x47); // returnvoid
    sup::assemble(
        &pool,
        &[(vec![], 0, 0, 0, vec![])],
        &[],
        &[(0, vec![(2, 0x01, 0, 0, vec![])])],
        &[(0, code)],
    )
}

#[test]
fn two_files_dedup_and_shift() {
    // File A carries "A-only", file B mirrors it with "B-only".
    let abc_a = hermetic_file("A-only");
    let abc_b = hermetic_file("B-only");

    let merged = merge_abcs(&[&abc_a, &abc_b], &MergeOptions::default()).unwrap();
    // Byte-exact re-encode through our own codec.
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_pool_dedup(&file);
    // Independent cross-check: script order, body methods, code bytes and
    // trait names (raw file indices) match the internal decode exactly.
    let ruffle = sup::ruffle_read(&merged);
    assert_ruffle_shift(&ruffle);
    // Idempotent: merging the merged blob changes nothing.
    let twice = merge_abcs(&[&merged], &MergeOptions::default()).unwrap();
    assert_eq!(twice, merged);
}

/// Merged pool/count assertions for the two-file hermetic merge.
fn assert_pool_dedup(file: &UnifiedAbc) {
    assert_eq!(file.counts().methods, 2);
    assert_eq!(file.counts().scripts, 2);
    assert_eq!(file.counts().bodies, 2);
    // Dedup: "shared" interned once; reference order (A's entries first).
    let strings: Vec<&str> = file.pool.strings[1..]
        .iter()
        .map(|b| std::str::from_utf8(b).unwrap())
        .collect();
    assert_eq!(strings, vec!["shared", "A-only", "B-only"]);
    // One package namespace; only referenced QNames survive (A-only,
    // B-only — the shared::shared QName is never referenced, like the
    // reference dropping unreferenced entries).
    assert_eq!(file.pool.namespaces.len(), 2);
    assert_eq!(file.pool.multinames.len(), 3);
}

/// Ruffle cross-check assertions for the two-file hermetic merge.
fn assert_ruffle_shift(ruffle: &swf::avm2::types::AbcFile) {
    assert_eq!(ruffle.methods.len(), 2);
    assert_eq!(ruffle.scripts.len(), 2);
    assert_eq!(ruffle.method_bodies.len(), 2);
    // Script order preserved: init methods 0 then 1.
    assert_eq!(ruffle.scripts[0].init_method.0, 0);
    assert_eq!(ruffle.scripts[1].init_method.0, 1);
    assert_eq!(ruffle.method_bodies[0].method.0, 0);
    assert_eq!(ruffle.method_bodies[1].method.0, 1);
    // Both bodies still push string 1 ("shared"), then pop/returnvoid.
    for body in &ruffle.method_bodies {
        assert_eq!(body.code, vec![0x2c, 0x01, 0x29, 0x47]);
    }
    // Trait names point at the right QNames (A-only=1, B-only=2).
    assert_eq!(ruffle.scripts[0].traits[0].name.0, 1);
    assert_eq!(ruffle.scripts[1].traits[0].name.0, 2);
}

#[test]
fn branch_targets_rebased_when_code_shrinks() {
    // File A contributes nothing referenceable (forces file B's pool
    // entries to shift down when merged second).
    let pool_a = sup::pool(&["a"], &[], &[], vec![], &[]);
    let abc_a = sup::assemble(
        &pool_a,
        &[(vec![], 0, 0, 0, vec![])],
        &[],
        &[(0, vec![])],
        &[(0, vec![0x47])],
    );
    // File B: 200 strings; body pushes #200, jumps over push #199.
    let strings: Vec<String> = (0..200).map(|i| format!("s{i}")).collect();
    let pool_b = sup::pool(
        &strings.iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
        &[],
        vec![],
        &[],
    );
    // Layout: pushstring 200 | jump +3 → pop | pushstring 199 | pop | returnvoid
    //   off0: [2c C8 01]  off3: [10 03 00 00]  off7: [2c C7 01]  off10: [29]  off11: [47]
    let mut code = sup::pushstring(200);
    code.extend(sup::jump(3)); // 7 + 3 = 10 → pop
    code.extend(sup::pushstring(199));
    code.push(0x29);
    code.push(0x47);
    assert_eq!(code.len(), 12);
    let abc_b = sup::assemble(
        &pool_b,
        &[(vec![], 0, 0, 0, vec![])],
        &[],
        &[(0, vec![])],
        &[(0, code)],
    );

    let merged = merge_abcs(&[&abc_a, &abc_b], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    // Only the two referenced strings survive, in reference order
    // (push #200 = "s199" first, then push #199 = "s198").
    let strings: Vec<&str> = file.pool.strings[1..]
        .iter()
        .map(|b| std::str::from_utf8(b).unwrap())
        .collect();
    assert_eq!(strings, vec!["s199", "s198"]);
    let ruffle = sup::ruffle_read(&merged);
    assert_eq!(ruffle.methods.len(), 2);
    assert_eq!(ruffle.method_bodies.len(), 2);
    // Code shrank by 2 bytes (two 2-byte operands became 1-byte) and the
    // jump was rebased: old [2c C8 01][10 03 00 00][2c C7 01][29][47]
    // becomes [2c 01][10 02 00 00][2c 02][29][47].
    assert_eq!(
        ruffle.method_bodies[1].code,
        vec![0x2c, 0x01, 0x10, 0x02, 0x00, 0x00, 0x2c, 0x02, 0x29, 0x47]
    );
}

#[test]
fn metadata_strip_and_keep() {
    // Pool: strings ["", "Bindable", "CustomFoo", "k", "v"].
    let pool_m = sup::pool(&["Bindable", "CustomFoo", "k", "v"], &[], &[], vec![], &[]);
    let abc_m = sup::assemble(
        &pool_m,
        &[(vec![], 0, 0, 0, vec![])],
        &[
            (1, vec![], vec![]),   // 0: [Bindable]
            (2, vec![3], vec![4]), // 1: [CustomFoo(k="v")]
        ],
        &[(0, vec![(0, 0x01, 0, 0, vec![0, 1])])],
        &[(0, vec![0x47])],
    );
    // Default: only the `DefaultAS3Metadata` set survives.
    let merged = merge_abcs(&[&abc_m], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(file.counts().metadata, 1);
    assert!(
        file.pool.strings.iter().any(|s| s == b"Bindable"),
        "kept metadata name must survive"
    );
    assert!(
        !file.pool.strings.iter().any(|s| s == b"CustomFoo"),
        "stripped metadata name must go"
    );
    let ruffle = sup::ruffle_read(&merged);
    let kept: Vec<u32> = ruffle.scripts[0].traits[0]
        .metadata
        .iter()
        .map(|i| i.0)
        .collect();
    assert_eq!(kept, vec![0]);
    // Keep-all: both entries survive in order, trait refs intact.
    let keep_all = MergeOptions {
        debug: false,
        keep_metadata: ["Bindable", "CustomFoo"]
            .iter()
            .map(ToString::to_string)
            .collect(),
        peephole: true,
        jobs: 1,
    };
    let merged_all = merge_abcs(&[&abc_m], &keep_all).unwrap();
    let file_all = UnifiedAbc::round_trip(&merged_all).unwrap();
    assert_eq!(file_all.counts().metadata, 2);
    let ruffle_all = sup::ruffle_read(&merged_all);
    let kept_all: Vec<u32> = ruffle_all.scripts[0].traits[0]
        .metadata
        .iter()
        .map(|i| i.0)
        .collect();
    assert_eq!(kept_all, vec![0, 1]);
}

#[test]
fn method_call_targets_shift() {
    // File A: two methods; body of m1 calls m0 via `callstatic`.
    let pool_a = sup::pool(&[], &[], &[], vec![], &[]);
    // getlocal0, callstatic m0 argc 0, pop, returnvoid
    let code_a = vec![0x62, 0x01, 0x44, 0x00, 0x00, 0x29, 0x47];
    let abc_a = sup::assemble(
        &pool_a,
        &[(vec![], 0, 0, 0, vec![]), (vec![], 0, 0, 0, vec![])],
        &[],
        &[(1, vec![])],
        &[(1, code_a)],
    );
    // File B: one method; body calls its own m0 via `callstatic` and
    // allocates a closure over it via `newfunction`.
    let pool_b = sup::pool(&[], &[], &[], vec![], &[]);
    let code_b = vec![0x44, 0x00, 0x00, 0x29, 0x40, 0x00, 0x29, 0x47];
    let abc_b = sup::assemble(
        &pool_b,
        &[(vec![], 0, 0, 0, vec![])],
        &[],
        &[(0, vec![])],
        &[(0, code_b)],
    );
    let merged = merge_abcs(&[&abc_a, &abc_b], &MergeOptions::default()).unwrap();
    let ruffle = sup::ruffle_read(&merged);
    assert_eq!(ruffle.methods.len(), 3);
    // File A body untouched (base 0); file B refs shift by 2.
    assert_eq!(
        ruffle.method_bodies[0].code,
        vec![0x62, 0x01, 0x44, 0x00, 0x00, 0x29, 0x47]
    );
    assert_eq!(
        ruffle.method_bodies[1].code,
        vec![0x44, 0x02, 0x00, 0x29, 0x40, 0x02, 0x29, 0x47]
    );
    assert_eq!(ruffle.scripts[0].init_method.0, 1);
    assert_eq!(ruffle.scripts[1].init_method.0, 2);
    let _ = UnifiedAbc::round_trip(&merged).unwrap();
}

#[test]
fn optional_defaults_and_slot_values_remap() {
    // Ints: A has [5, 7], B has [7, 9] → merged [5, 7, 9].
    let pool_a = sup::pool(&["s"], &[], &[], vec![], &[5, 7]);
    let pool_b = sup::pool(&["s"], &[], &[], vec![], &[7, 9]);
    // Method with two int optionals; script slot trait with an int default.
    let abc_a = sup::assemble(
        &pool_a,
        &[(
            vec![0, 0],
            0,
            0,
            sup::METHOD_HAS_OPTIONAL,
            vec![(1, C_INTEGER), (2, C_INTEGER)],
        )],
        &[],
        &[(0, vec![(0, 0x01, 0, 0, vec![])])],
        &[(0, vec![0x47])],
    );
    let abc_b = sup::assemble(
        &pool_b,
        &[(
            vec![0, 0],
            0,
            0,
            sup::METHOD_HAS_OPTIONAL,
            vec![(1, C_INTEGER), (2, C_INTEGER)],
        )],
        &[],
        &[(0, vec![(0, 0x01, 0, 0, vec![])])],
        &[(0, vec![0x47])],
    );
    let merged = merge_abcs(&[&abc_a, &abc_b], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(file.pool.ints, vec![0, 5, 7, 9]);
    let ruffle = sup::ruffle_read(&merged);
    // A's optionals (1, 2) stay; B's (1, 2) become (2, 3).
    assert_eq!(ruffle.methods[0].params.len(), 2);
    assert_eq!(
        ruffle.methods[0].params[0].default_value,
        Some(DefaultValue::Int(Index::new(1)))
    );
    assert_eq!(
        ruffle.methods[0].params[1].default_value,
        Some(DefaultValue::Int(Index::new(2)))
    );
    assert_eq!(
        ruffle.methods[1].params[0].default_value,
        Some(DefaultValue::Int(Index::new(2)))
    );
    assert_eq!(
        ruffle.methods[1].params[1].default_value,
        Some(DefaultValue::Int(Index::new(3)))
    );
}

/// `ConstantPool.NS.equals`: private namespaces compare by byte-range
/// identity, so two distinct source entries with identical `(5, 0)` bytes
/// both survive the merge (measured against the reference `Optimizer`:
/// collapsing them makes merged ABCs 2 bytes short per occurrence).
#[test]
fn private_namespaces_survive_per_occurrence() {
    use abc_core::constant_pool::{C_PACKAGE_NS, C_PRIVATE_NS};
    let pool = sup::pool(
        &["a"],
        &[(C_PRIVATE_NS, 0), (C_PRIVATE_NS, 0), (C_PACKAGE_NS, 1)],
        &[],
        vec![
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 2, name: 1 },
            Multiname::QName { ns: 3, name: 1 },
        ],
        &[],
    );
    // Three class-ref traits, one per QName, so every namespace is visited.
    let abc = sup::assemble(
        &pool,
        &[(vec![], 0, 0, 0, vec![])],
        &[],
        &[(
            0,
            vec![
                (1, 0x04, 0, 0, vec![]),
                (2, 0x04, 0, 0, vec![]),
                (3, 0x04, 0, 0, vec![]),
            ],
        )],
        &[],
    );
    let merged = merge_abcs(&[&abc], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    // Dummy + both private occurrences + the package namespace.
    assert_eq!(
        file.pool.namespaces,
        vec![
            (0, 0),
            (C_PRIVATE_NS, 0),
            (C_PRIVATE_NS, 0),
            (C_PACKAGE_NS, 1)
        ]
    );
    // The QNames keep pointing at distinct private entries.
    assert_eq!(file.pool.multinames.len(), 4);
    assert_eq!(file.pool.multinames[1], Multiname::QName { ns: 1, name: 1 });
    assert_eq!(file.pool.multinames[2], Multiname::QName { ns: 2, name: 1 });
    assert_eq!(file.pool.multinames[3], Multiname::QName { ns: 3, name: 1 });
}

/// Ns-set elements pre-intern in source-index order (reference merge
/// emits namespaces in first-source order), while the merged set
/// keeps the stored element order.
#[test]
fn nsset_elements_preinterned_in_source_index_order() {
    use abc_core::constant_pool::C_PACKAGE_NS;
    let pool = sup::pool(
        &["a", "b", "c"],
        &[(C_PACKAGE_NS, 1), (C_PACKAGE_NS, 2), (C_PACKAGE_NS, 3)],
        &[vec![3, 1, 2]],
        vec![Multiname::Multiname { name: 1, ns_set: 1 }],
        &[],
    );
    let abc = sup::assemble(
        &pool,
        &[(vec![], 1, 0, 0, vec![])],
        &[],
        &[(0, vec![])],
        &[],
    );
    let merged = merge_abcs(&[&abc], &MergeOptions::default()).unwrap();
    let file = UnifiedAbc::round_trip(&merged).unwrap();
    assert_eq!(
        file.pool.namespaces,
        vec![
            (0, 0),
            (C_PACKAGE_NS, 1),
            (C_PACKAGE_NS, 2),
            (C_PACKAGE_NS, 3)
        ]
    );
    assert_eq!(file.pool.ns_sets[1], vec![3, 1, 2]);
    let _ = sup::ruffle_read(&merged);
}
