//! Pool-cleanup tests: live-site enumeration, removal + remap,
//! whole-file hazard skips, and resolved-value equivalence between
//! optimized and unoptimized decode-backs (see
//!  § Pool cleanup).

use ash_abc_core::constant_pool::{
    C_DOUBLE, C_INTEGER, C_PACKAGE_NS, C_PRIVATE_NS, C_PROTECTED_NS, C_UTF8, ConstantPool,
    Multiname,
};
use ash_abc_core::optimizer::file::{OptimizeStats, optimize_abc_with};
use ash_abc_core::structured::{Abc, Exception, Method, MethodBody, Trait, decode_abc, encode_abc};
use ash_abc_core::verify::verify_abc;

use crate::optimizer_pool_resolved::resolved;
use ash_abc_core::{OptimizeConfig, OptimizePass, PassSelection};

pub(crate) fn emit(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

pub(crate) fn cleanup(bytes: &[u8]) -> (Vec<u8>, OptimizeStats) {
    optimize_abc_with(bytes, PassSelection::only(OptimizePass::PoolCleanup)).expect("cleanup")
}

pub(crate) fn assert_verifies(bytes: &[u8]) {
    let report = verify_abc(bytes).expect("decodes");
    assert!(report.is_ok(), "failures: {:?}", report.failures);
}

fn s(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

fn trait_(name: u32, kind: u8, slot: u32, target: u32, value: u32, vk: u8) -> Trait {
    Trait {
        name,
        kind,
        slot_or_disp: slot,
        type_or_target: target,
        value,
        value_kind: vk,
        metadata: None,
    }
}

/// Hand-built file whose pool carries unreferenced entries in every
/// family (see test for the live/dead map) plus referenced
/// duplicates that must stay distinct (no value merging).
fn fixture_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, 42, 999, 7, 7],
        uints: vec![0, 7, 123],
        doubles: vec![0, f64::to_bits(1.5), f64::to_bits(2.5), f64::to_bits(3.5)],
        decimals: None,
        strings: vec![
            s(""),
            s("void"),
            s("hello"),
            s("Object"),
            s("Iface"),
            s("field"),
            s("method-name"),
            s("param-name"),
            s("default-text"),
            s("meta-name"),
            s("meta-key"),
            s("meta-val"),
            s("file.as"),
            s("dup"),
            s("dup"),
            s("orphan-string"),
            s("orphan-uri"),
            s("C"),
            s("Base"),
            s("VarName"),
            s("pkg"),
            s("orphan2"),
            s("Unused"),
        ],
        namespaces: vec![
            (0, 0),
            (C_PACKAGE_NS, 0),
            (C_PACKAGE_NS, 20),
            (C_PRIVATE_NS, 14),
            (C_PACKAGE_NS, 16),
            (C_PROTECTED_NS, 20),
        ],
        ns_sets: vec![vec![], vec![2, 1], vec![4], vec![1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 2, name: 17 },
            Multiname::QName { ns: 1, name: 18 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 14 },
            Multiname::QName { ns: 1, name: 6 },
            Multiname::Multiname {
                name: 17,
                ns_set: 1,
            },
            Multiname::QName { ns: 3, name: 19 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::TypeName {
                name: 2,
                params: vec![3, 12],
            },
            Multiname::QName { ns: 2, name: 3 },
            Multiname::MultinameL { ns_set: 3 },
            Multiname::RTQName { name: 5 },
            Multiname::QName { ns: 4, name: 15 },
            Multiname::Multiname {
                name: 22,
                ns_set: 2,
            },
            Multiname::RTQNameL,
            Multiname::MultinameA { name: 4, ns_set: 1 },
        ],
    }
}

pub(crate) fn fixture() -> Abc {
    let pool = fixture_pool();
    // pushstring "hello"; throw; handler{newcatch 0; pop} pushint; pop
    // pushuint; pop pushdouble; pop pushnamespace 2; pop debugfile;
    // debug(1,"hello",0,7); returnvoid
    let code = vec![
        0x2c, 2, 0x03, 0x5a, 0, 0x29, 0x2d, 1, 0x29, 0x2e, 1, 0x29, 0x2f, 1, 0x29, 0x31, 2, 0x29,
        0xf1, 12, 0xef, 1, 2, 0, 7, 0x47,
    ];
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 1,
            params: vec![8],
            name: 6,
            flags: 0x88,
            optional: vec![(8, C_UTF8)],
            param_names: vec![7],
        }],
        metadata: vec![ash_abc_core::structured::Metadata {
            name: 9,
            keys: vec![10],
            values: vec![11],
        }],
        instances: vec![ash_abc_core::structured::Instance {
            name: 2,
            super_name: 3,
            flags: 0x08,
            protected_ns: 5,
            has_protected_ns: true,
            interfaces: vec![4],
            init_method: 0,
            traits: vec![trait_(5, 0, 1, 11, 3, C_INTEGER), trait_(7, 1, 0, 0, 0, 0)],
        }],
        classes: vec![ash_abc_core::structured::Class {
            init_method: 0,
            traits: vec![trait_(6, 6, 1, 13, 8, C_UTF8)],
        }],
        scripts: vec![ash_abc_core::structured::Script {
            init_method: 0,
            traits: vec![trait_(14, 0, 1, 1, 0, 0), trait_(18, 5, 0, 0, 0, 0)],
        }],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 9,
            max_locals: 9,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code,
            exceptions: vec![Exception {
                from_offset: 0,
                to_offset: 3,
                target_offset: 3,
                type_name: 10,
                variable_name: 9,
            }],
            traits: vec![trait_(5, 0, 2, 10, 3, C_DOUBLE)],
        }],
    }
}

pub(crate) fn pool_lens(bytes: &[u8]) -> Vec<usize> {
    let abc = decode_abc(bytes).expect("structured");
    let p = &abc.pool;
    vec![
        p.ints.len(),
        p.uints.len(),
        p.doubles.len(),
        p.strings.len(),
        p.namespaces.len(),
        p.ns_sets.len(),
        p.multinames.len(),
    ]
}

#[test]
fn selection_parses_pool_cleanup_but_all_excludes_it() {
    let sel = PassSelection::from_names(&["pool-cleanup"]).expect("parses");
    assert!(sel.contains(OptimizePass::PoolCleanup));
    assert_eq!(sel.names(), vec!["pool-cleanup"]);
    assert!(!PassSelection::ALL.contains(OptimizePass::PoolCleanup));
    assert_eq!(
        PassSelection::ALL.names(),
        vec!["nop-removal", "jump-simplification", "dead-code"]
    );
    assert!(OptimizePass::parse("pool-cleanup").is_ok());
    let err = OptimizePass::parse("bogus").expect_err("unknown");
    assert!(err.to_string().contains("pool-cleanup"), "{err}");
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one whole-file scenario: removal counts, lens, idempotence and config checks"
)]
fn positive_removal_and_remap_all_families() {
    // Dead: strings{13,15,16,21,22} ints{2,4} uints{2} doubles{2}
    // namespaces{4} ns_sets{2} multinames{15,16,17} = 14 entries.
    let input = encode_abc(&fixture()).expect("encode fixture");
    assert_verifies(&input);
    let (out, stats) = cleanup(&input);
    eprintln!(
        "METRIC pool-cleanup hand fixture: in={} out={} saved={} removed={}",
        input.len(),
        out.len(),
        input.len().saturating_sub(out.len()),
        stats.pool_entries_removed
    );
    assert_eq!(stats.pool_entries_removed, 14, "stats: {stats:?}");
    assert!(stats.ran_passes.contains(OptimizePass::PoolCleanup));
    assert!(stats.any_change());
    assert!(out.len() < input.len());
    assert_verifies(&out);
    assert_eq!(
        resolved(&out),
        resolved(&input),
        "resolved values must be identical"
    );
    let abc = decode_abc(&out).expect("structured");
    assert_eq!(abc.pool.strings.len(), 18, "17 live strings + dummy");
    assert_eq!(
        abc.pool.ints,
        vec![0, 42, 7],
        "duplicate 7 kept once (referenced), dead dup gone"
    );
    assert_eq!(abc.pool.uints, vec![0, 7]);
    assert_eq!(abc.pool.doubles.len(), 3);
    assert_eq!(abc.pool.namespaces.len(), 5);
    assert_eq!(abc.pool.ns_sets.len(), 3);
    assert_eq!(abc.pool.multinames.len(), 16);
    assert_eq!(
        abc.pool
            .strings
            .iter()
            .filter(|x| x.as_slice() == b"dup")
            .count(),
        1,
        "no value merging: only the referenced dup remains"
    );
    // Idempotent: second run removes nothing, bytes stable.
    let (out2, stats2) = cleanup(&out);
    assert_eq!(stats2.pool_entries_removed, 0, "{stats2:?}");
    assert!(stats2.ran_passes.contains(OptimizePass::PoolCleanup));
    assert_eq!(out2, out);
    // Config surface: reported truthfully, plain form agrees.
    let cfg = OptimizeConfig::only(OptimizePass::PoolCleanup);
    let (bytes, report) = cfg.optimize_reported(&input).expect("reported");
    assert_eq!(report.pool_entries_removed, 14);
    assert_eq!(report.applied_pass_names(), &["pool-cleanup"]);
    assert_eq!(report.selected_passes, vec!["pool-cleanup"]);
    assert_eq!(report.outcome, ash_abc_core::OptimizeOutcome::Applied);
    assert_eq!(bytes, out);
    assert_eq!(cfg.optimize(&input).expect("plain"), out);
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one whole-file scenario: lens, entry-0 handling and config surface checks"
)]
fn no_orphans_entry0_and_empty_pools_preserved() {
    let abc = Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![],
            doubles: vec![0],
            decimals: None,
            strings: vec![s(""), s("void"), s("C"), s("m")],
            namespaces: vec![(0, 0), (C_PACKAGE_NS, 0)],
            ns_sets: vec![vec![]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 1 },
                Multiname::QName { ns: 1, name: 2 },
            ],
        },
        methods: vec![Method {
            return_type: 1,
            params: vec![],
            name: 3,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![ash_abc_core::structured::Instance {
            name: 2,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![],
        }],
        classes: vec![ash_abc_core::structured::Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![ash_abc_core::structured::Script {
            init_method: 0,
            traits: vec![],
        }],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 1,
            max_locals: 1,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x20, 0x47],
            exceptions: vec![],
            traits: vec![],
        }],
    };
    let input = encode_abc(&abc).expect("encode");
    let (out, stats) = cleanup(&input);
    assert_eq!(stats.pool_entries_removed, 0, "{stats:?}");
    assert!(
        stats.ran_passes.contains(OptimizePass::PoolCleanup),
        "pass ran: {stats:?}"
    );
    assert!(!stats.any_change());
    assert_verifies(&out);
    let decoded = decode_abc(&out).expect("structured");
    assert!(
        decoded.pool.uints.is_empty(),
        "count-0 pool stays count-0 (len 0)"
    );
    assert_eq!(
        decoded.pool.ints.len(),
        0,
        "dummy-only int pool canonically re-encodes as count 0 (len 0)"
    );
    assert_eq!(decoded.pool.strings.len(), 4);
    assert_eq!(resolved(&out), resolved(&input));
    // Config surface: ran-but-unchanged returns the original bytes;
    // default (not selected) is a byte pass-through; ALL excludes it.
    let cfg = OptimizeConfig::only(OptimizePass::PoolCleanup);
    let (bytes, report) = cfg.optimize_reported(&input).expect("reported");
    assert_eq!(bytes, input);
    assert_eq!(report.outcome, ash_abc_core::OptimizeOutcome::RanUnchanged);
    assert_eq!(report.executed_passes, vec!["pool-cleanup"]);
    assert_eq!(report.pool_entries_removed, 0);
    let (bytes, report) = OptimizeConfig::default()
        .optimize_reported(&input)
        .expect("off");
    assert_eq!(bytes, input);
    assert_eq!(report.outcome, ash_abc_core::OptimizeOutcome::NotRequested);
    assert_eq!(report.pool_entries_removed, 0);
    let (_, report) = OptimizeConfig::new(true)
        .optimize_reported(&input)
        .expect("all");
    assert_eq!(report.pool_entries_removed, 0);
    assert!(!report.selected_passes.contains(&"pool-cleanup"));
}
