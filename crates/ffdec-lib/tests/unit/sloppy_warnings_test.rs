// SPDX-License-Identifier: LGPL-3.0-or-later
//!  scan tests: auto-assigned slot
//! traits, mixed explicit/auto slot linkage,
//! duplicate namespace-set entries, and numeric
//! slot operands resolving to auto slots.

use std::collections::HashMap;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Trait};
use ffdec_lib::flash::abc::sloppy_warnings::{SloppyWarningKind, scan_abc};

/// Strings: 1=pack 2=Widget 3=Object 4=void
/// 5=field 6=other 7=run 8=amount.
/// Multinames: 1=pack::Widget 2=field
/// 3=other 4=run 5=Object 6=amount 7=void,
/// 8=Multiname(ns_set=1, amount).
/// `field_id`/`other_id`/`amount_id` are the
/// slot ids (0 = auto); `dup_ns` repeats ns 1
/// in set 1 three times.
fn fixture(field_id: u32, other_id: u32, amount_id: u32, dup_ns: bool, code: Vec<u8>) -> Abc {
    let trait_of = |name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32| Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let plain = |return_type: u32| Method {
        return_type,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"pack".to_vec(),
                b"Widget".to_vec(),
                b"Object".to_vec(),
                b"void".to_vec(),
                b"field".to_vec(),
                b"other".to_vec(),
                b"run".to_vec(),
                b"amount".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1)],
            ns_sets: vec![vec![0], if dup_ns { vec![1, 1, 1] } else { vec![1] }],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 1, name: 5 },
                Multiname::QName { ns: 1, name: 6 },
                Multiname::QName { ns: 1, name: 7 },
                Multiname::QName { ns: 1, name: 3 },
                Multiname::QName { ns: 1, name: 8 },
                Multiname::QName { ns: 1, name: 4 },
                Multiname::Multiname { ns_set: 1, name: 8 },
            ],
        },
        methods: vec![plain(7), plain(7)],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 5,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![
                trait_of(2, 0, field_id, 5),
                trait_of(3, 0, other_id, 5),
                trait_of(4, 1, 0, 1),
            ],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![],
        bodies: vec![MethodBody {
            method: 1,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code,
            exceptions: vec![],
            traits: vec![trait_of(6, 0, amount_id, 5)],
        }],
    }
}

fn counts(abc: &Abc) -> HashMap<&'static str, usize> {
    let mut out: HashMap<&'static str, usize> = HashMap::new();
    for warning in scan_abc(abc, 0) {
        *out.entry(warning.kind.as_str()).or_insert(0) += 1;
    }
    out
}

#[test]
fn clean_explicit_fixture_is_silent() {
    // All slot ids explicit; setslot 1 hits the
    // explicit body slot; namespace set clean.
    let abc = fixture(1, 2, 1, false, vec![0x6D, 1, 0x47]);
    assert!(scan_abc(&abc, 0).is_empty(), "{:?}", scan_abc(&abc, 0));
}

#[test]
fn auto_slots_and_setslot_warn() {
    let abc = fixture(0, 0, 0, false, vec![0x6D, 1, 0x47]);
    let warnings = scan_abc(&abc, 0);
    let seen = counts(&abc);
    assert_eq!(seen.get("auto-slot"), Some(&3), "{warnings:?}");
    assert_eq!(seen.get("slot-operand-to-auto"), Some(&1), "{warnings:?}");
    let operand = warnings
        .iter()
        .find(|w| w.kind == SloppyWarningKind::SlotOperandToAuto)
        .expect("operand warning");
    assert_eq!(operand.class_name.as_deref(), Some("Widget"));
    let line = operand.format_line();
    assert!(
        line.starts_with("warning[slot-operand-to-auto]: abc=0 class=Widget "),
        "{line}"
    );
    assert!(line.contains("operand=setslot:1"), "{line}");
    assert!(line.contains("trait=amount"), "{line}");
}

#[test]
fn mixed_explicit_auto_linkage_flagged() {
    let abc = fixture(5, 0, 1, false, vec![0x47]);
    let seen = counts(&abc);
    assert_eq!(seen.get("mixed-slot-linkage"), Some(&1), "{seen:?}");
    assert_eq!(seen.get("auto-slot"), Some(&1), "{seen:?}");
}

#[test]
fn duplicate_ns_set_entry_warns() {
    let abc = fixture(1, 2, 1, true, vec![0x47]);
    let warnings = scan_abc(&abc, 0);
    let dup: Vec<_> = warnings
        .iter()
        .filter(|w| w.kind == SloppyWarningKind::DuplicateNsSet)
        .collect();
    assert_eq!(dup.len(), 1, "{warnings:?}");
    assert!(dup[0].context.contains("ns_set=1"), "{}", dup[0].context);
    assert!(dup[0].context.contains("namespace=1"), "{}", dup[0].context);
    assert!(dup[0].context.contains("count=3"), "{}", dup[0].context);
    assert!(
        dup[0].context.contains("multinames=8"),
        "{}",
        dup[0].context
    );
}
