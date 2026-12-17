// SPDX-License-Identifier: LGPL-3.0-or-later
//! ABCWalker / ABCSimpleUsageDetector / ABCCleaner
//! tests (abcresiduals lane slice 1-3).

use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::usages::simple::walker::{AbcWalker, WalkType, walk_abc};
use ffdec_lib::flash::abc::usages::simple::{AbcCleaner, AbcSimpleUsageDetector, ItemKind};

fn trait_(name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32) -> Trait {
    Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

fn method(name: u32, flags: u8, optional: Vec<(u32, u8)>) -> Method {
    Method {
        return_type: 0,
        params: vec![],
        name,
        flags,
        optional,
        param_names: vec![],
    }
}

fn body(method_index: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: method_index,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

/// One used class `com.example.Foo`, an unreferenced
/// multiname 3 (name string 3), an unreferenced
/// method 2, and an unreferenced int 2. Bodies:
/// script init returns; instance init pushes string
/// 5 ("unused2"); class init returns.
fn fixture_abc() -> Abc {
    Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0, 7, 9],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"com.example".to_vec(),
                b"Foo".to_vec(),
                b"unused".to_vec(),
                b"Object".to_vec(),
                b"unused2".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1), (22, 0)],
            ns_sets: vec![vec![]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 2, name: 4 },
                Multiname::QName { ns: 1, name: 3 },
            ],
        },
        // m0 script init (optional int 1), m1 iinit,
        // m2 unused, m3 cinit.
        methods: vec![
            method(0, 8, vec![(1, 3)]),
            method(0, 0, vec![]),
            method(3, 0, vec![]),
            method(0, 0, vec![]),
        ],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 1,
            traits: vec![trait_(1, 0, 1, 2)],
        }],
        classes: vec![Class {
            init_method: 3,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 4, 0, 0)],
        }],
        bodies: vec![
            body(0, vec![0x47]),
            body(1, vec![0x2C, 5, 0x47]),
            body(3, vec![0x47]),
        ],
    }
}

#[derive(Default)]
struct RecordingWalker {
    scripts: Vec<i32>,
    classes: Vec<i32>,
    method_infos: Vec<(i32, WalkType, bool)>,
    method_bodies: Vec<i32>,
}

impl AbcWalker for RecordingWalker {
    fn handle_script(&mut self, _abc: &Abc, index: i32) {
        self.scripts.push(index);
    }

    fn handle_class(
        &mut self,
        _abc: &Abc,
        index: i32,
        _script_index: i32,
        _trait_index: i32,
        walk_type: WalkType,
    ) {
        let _ = walk_type;
        self.classes.push(index);
    }

    fn handle_method_info(
        &mut self,
        _abc: &Abc,
        index: i32,
        _script_index: i32,
        _script_trait_index: i32,
        _class_index: i32,
        _trait_index: i32,
        walk_type: WalkType,
        initializer: bool,
        _call_stack: &[i32],
    ) {
        self.method_infos.push((index, walk_type, initializer));
    }

    fn handle_method_body(
        &mut self,
        _abc: &Abc,
        index: i32,
        _script_index: i32,
        _class_index: i32,
        _trait_index: i32,
        _walk_type: WalkType,
        _initializer: bool,
    ) {
        self.method_bodies.push(index);
    }
}

#[test]
fn walker_hooks_and_orphan_quirk() {
    let abc = fixture_abc();
    let mut walker = RecordingWalker::default();
    walk_abc(&mut walker, &abc, false);
    assert_eq!(walker.scripts, vec![0]);
    assert_eq!(walker.classes, vec![0]);
    assert_eq!(
        walker.method_infos,
        vec![
            (0, WalkType::Script, true),
            (1, WalkType::Instance, true),
            (3, WalkType::Class, true),
        ]
    );
    assert_eq!(walker.method_bodies, vec![0, 1, 2]);

    // Orphan pass: only the unreferenced method 2 is
    // new, but the class hook fires again because
    // upstream never inserts into handledClasses
    // (ABCWalker.java:76,116-119).
    let mut orphan_walker = RecordingWalker::default();
    walk_abc(&mut orphan_walker, &abc, true);
    assert_eq!(orphan_walker.classes, vec![0, 0]);
    assert!(
        orphan_walker
            .method_infos
            .contains(&(2, WalkType::Orphan, false)),
        "{:?}",
        orphan_walker.method_infos
    );
    assert_eq!(orphan_walker.method_bodies, vec![0, 1, 2]);
}

#[test]
fn simple_detector_usages_and_zero_usages() {
    let abc = Rc::new(fixture_abc());
    let mut detector = AbcSimpleUsageDetector::new(abc);
    detector.detect();

    // String 3 ("unused") is referenced only by the
    // unreferenced multiname 3.
    assert_eq!(detector.zero_usages_of(ItemKind::String), Some(&[3][..]));
    assert_eq!(detector.zero_usages_of(ItemKind::Multiname), Some(&[3][..]));
    assert_eq!(
        detector.zero_usages_of(ItemKind::MethodInfo),
        Some(&[2][..])
    );
    assert_eq!(detector.zero_usages_of(ItemKind::Int), Some(&[2][..]));
    assert_eq!(detector.zero_usages_count(), 4);

    // The script-init body records the script init
    // method usage (ABCSimpleUsageDetector.java:495-497).
    let method0 = detector
        .usages_of(ItemKind::MethodInfo, 0)
        .expect("method 0 usages");
    assert!(method0.iter().any(|d| d == "si0/init"), "{method0:?}");
    // pushstring 5 in the instance-init body.
    let string5 = detector
        .usages_of(ItemKind::String, 5)
        .expect("string 5 usages");
    assert!(
        string5.iter().any(|d| d.ends_with("/code/ins0/op0")),
        "{string5:?}"
    );
    // Missing-kind access is None in the port (Java
    // throws); FLOAT is initialized (major 46 < 47?
    // no — float support needs >= 47.16, so absent).
    assert_eq!(detector.usages_of_kind(ItemKind::Float), None);
    assert_eq!(detector.usages_of_kind(ItemKind::Decimal), None);
}

fn assert_cleaned_pool(abc: &Abc) {
    assert_eq!(abc.pool.ints, vec![0, 7]);
    assert_eq!(abc.pool.strings.len(), 5);
    assert_eq!(
        abc.pool.strings[3].as_slice(),
        b"Object".as_slice(),
        "old string 4 shifts to 3"
    );
    assert_eq!(abc.pool.multinames.len(), 3);
    match &abc.pool.multinames[2] {
        Multiname::QName { ns, name } => {
            assert_eq!((*ns, *name), (2, 3), "multiname 2 name remapped 4 -> 3");
        }
        other => panic!("unexpected multiname {other:?}"),
    }
}

fn assert_cleaned_structure(abc: &Abc) {
    assert_eq!(abc.methods.len(), 3, "unused method removed");
    assert_eq!(abc.scripts[0].init_method, 0);
    assert_eq!(abc.instances[0].init_method, 1);
    assert_eq!(abc.classes[0].init_method, 2, "old method 3 shifts to 2");
    assert_eq!(abc.bodies.len(), 3);
    assert_eq!(abc.bodies[1].method, 1);
    assert_eq!(abc.bodies[2].method, 2);
    assert_eq!(
        abc.bodies[1].code,
        vec![0x2C, 4, 0x47],
        "pushstring operand remapped 5 -> 4"
    );
    assert_eq!(abc.scripts[0].traits[0].type_or_target, 0);
}

#[test]
fn cleaner_removes_and_remaps() {
    let mut abc = fixture_abc();
    AbcCleaner::clean(&mut abc);
    assert_cleaned_pool(&abc);
    assert_cleaned_structure(&abc);

    // A second clean is a no-op (stable fixpoint).
    let before = abc.clone();
    AbcCleaner::clean(&mut abc);
    assert_eq!(abc, before);
}

#[test]
fn cleaner_u30_boundary_operand_shrinks() {
    // Referenced string sits at index 128 (2-byte
    // U30); removing one unused earlier string moves
    // it to 127 (1-byte U30), exercising the byte
    // delta path (ABCCleaner.java:228-235).
    let mut strings: Vec<Vec<u8>> = (0..=128).map(|i| format!("s{i}").into_bytes()).collect();
    strings[0] = Vec::new();
    let abc = Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings,
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![]],
            multinames: vec![Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![method(0, 0, vec![])],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![],
        }],
        // pushstring 128 (U30 0x80 0x01); returnvoid.
        bodies: vec![body(0, vec![0x2C, 0x80, 0x01, 0x47])],
    };
    let mut detector = AbcSimpleUsageDetector::new(Rc::new(abc.clone()));
    detector.detect();
    assert_eq!(
        detector.zero_usages_of(ItemKind::String).map(<[i32]>::len),
        Some(127)
    );

    let mut cleaned = abc;
    AbcCleaner::clean(&mut cleaned);
    assert_eq!(
        cleaned.pool.strings.len(),
        2,
        "only the used string survives"
    );
    assert_eq!(cleaned.bodies[0].code, vec![0x2C, 1, 0x47]);
}
