// SPDX-License-Identifier: LGPL-3.0-or-later
//! Usages-detector, collision-fixer, and
//! flash/abc root-type tests. Split from
//! `abc_indexing_seam_test` to keep the file under the
//! layout limit.

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;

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

/// Two classes both named `Foo` in the same package
/// via distinct multiname indices (1 and 3).
fn colliding_classes_abc() -> Abc {
    let instance = |name: u32| Instance {
        name,
        super_name: 2,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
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
                b"com.example".to_vec(),
                b"Foo".to_vec(),
                b"Object".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1), (22, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 2, name: 3 },
                Multiname::QName { ns: 1, name: 2 },
            ],
        },
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![instance(1), instance(3)],
        classes: vec![
            Class {
                init_method: 0,
                traits: vec![],
            },
            Class {
                init_method: 0,
                traits: vec![],
            },
        ],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 4, 0, 0), trait_(3, 4, 0, 1)],
        }],
        bodies: vec![],
    }
}

#[test]
fn multiname_usage_detector_and_collision_fixer() {
    use ffdec_lib::flash::abc::avm2::deobfuscation::collision_fixer::fix_collisions_abc;
    use ffdec_lib::flash::abc::usages::multiname_usage_detector::{
        find_all_usage, find_multiname_usage,
    };
    use ffdec_lib::flash::abc::usages::multinames::MultinameUsage;

    let abc = colliding_classes_abc();
    let all = find_all_usage(&abc);
    assert!(
        all[1]
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 0, .. })),
        "{:?}",
        all[1]
    );
    assert!(
        all[3]
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 1, .. }))
    );
    let found = find_multiname_usage(&abc, 3, true);
    assert!(
        found
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 1, .. })),
        "{found:?}"
    );

    let mut owned = abc;
    let fixed = fix_collisions_abc(&mut owned);
    assert_eq!(fixed, 2);
    let name_of = |index: usize| match owned.pool.multinames.get(index) {
        Some(Multiname::QName { name, .. }) => *name,
        other => panic!("unexpected multiname {other:?}"),
    };
    let first = name_of(1);
    assert_eq!(name_of(3), first);
    assert_eq!(
        owned
            .pool
            .strings
            .get(usize::try_from(first).unwrap())
            .map(Vec::as_slice),
        Some(b"Foo_1".as_slice())
    );
}

/// Lexical fixture: script slot `hello` in package
/// `com.example`; multiname 2 references it through
/// a generic (kind 8) namespace of the same name.
fn lexical_fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![b"".to_vec(), b"com.example".to_vec(), b"hello".to_vec()],
        namespaces: vec![(0, 0), (22, 1), (8, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 2 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 0, 1, 0)],
        }],
        bodies: vec![],
    })
}

#[test]
fn namespace_item_resolution_deferreds() {
    use ffdec_lib::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;

    let abc = lexical_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));

    // forceResolve finds the package namespace (id 1).
    let mut item = NamespaceItem::from_name("com.example", 22, 7);
    assert!(!item.is_resolved());
    item.force_resolve(&index);
    assert!(item.is_resolved());
    assert_eq!(item.ns_index(), 1);
    assert_eq!(item.get_cpool_index(&index).unwrap(), 1);

    // Kind-8 namespaces must be set manually (Java error).
    let mut manual = NamespaceItem::from_name("com.example", 8, 3);
    let err = manual.get_cpool_index(&index).unwrap_err();
    assert_eq!(err.line, 3);
    assert_eq!(err.text, "Namespace \"com.example\" unresolved");

    // toString (Java kindToStr + raw name; null kind renders "null").
    assert_eq!(
        format!("{}", NamespaceItem::from_name("com.example", 8, 0)),
        "Namespace com.example"
    );
    assert_eq!(
        format!("{}", NamespaceItem::from_name("com.example", 999, 0)),
        "null com.example"
    );

    // Namespace-set lookup: add set [1] to a pool copy.
    let mut owned = (*abc).clone();
    owned.pool.ns_sets.push(vec![1]);
    let index2 = AbcIndexing::with_abcs(None, &[Rc::new(owned)]);
    let mut items = vec![NamespaceItem::from_name("com.example", 22, 0)];
    assert_eq!(
        NamespaceItem::get_cpool_set_index(&index2, &mut items).unwrap(),
        1
    );
    assert!(items[0].is_resolved());
}

#[test]
fn abc_root_small_types() {
    use ffdec_lib::flash::abc::{AbcVersion, ClassPath, NotSameException, RenameType};
    use ffdec_lib::graph::dotted_chain::DottedChain;

    // ABCVersion: defaults, compareTo, hashCode, and
    // the upstream always-true equals quirk.
    assert_eq!(AbcVersion::default().to_string(), "46.16");
    assert_eq!(
        AbcVersion::new(47, 16).compare_to(&AbcVersion::default()),
        1
    );
    assert_eq!(
        AbcVersion::new(46, 15).compare_to(&AbcVersion::default()),
        -1
    );
    assert_eq!(AbcVersion::default().java_hash_code(), 22117);
    assert_eq!(AbcVersion::new(1, 2), AbcVersion::new(46, 16));

    // ClassPath.
    let plain = ClassPath::new(None, "Foo".to_string(), None);
    assert_eq!(plain.to_raw_string(), "Foo");
    let packaged = ClassPath::new(
        Some(DottedChain::parse_with_suffix(Some("com.example"))),
        "Foo".to_string(),
        None,
    );
    assert_eq!(packaged.to_raw_string(), "com.example.Foo");
    assert_eq!(packaged.to_string(), "com.example.Foo");
    assert_ne!(plain, packaged);
    assert_eq!(packaged.java_hash_code(), packaged.java_hash_code());

    // RenameType names.
    assert_eq!(RenameType::TypeNumber.name(), "TYPENUMBER");
    assert_eq!(RenameType::RandomWord.name(), "RANDOMWORD");

    // NotSameException hex padding (Helper.formatHex).
    assert_eq!(
        NotSameException::new(255).message,
        "Streams are not the same at pos 000000ff"
    );
    assert_eq!(
        NotSameException::new(-1).message,
        "Streams are not the same at pos ffffffff"
    );
}

#[test]
fn copy_output_stream_port() {
    use std::io::Cursor;

    use ffdec_lib::flash::abc::{AbcOpenException, CopyOutputStream, CopyOutputStreamError};

    // CopyOutputStream pass-through, mismatch, ignoreFirst.
    let mut out: Vec<u8> = Vec::new();
    let mut input = Cursor::new(vec![1_u8, 2, 3]);
    {
        let mut stream = CopyOutputStream::new(&mut out, &mut input);
        stream.write(1).unwrap();
        stream.write(2).unwrap();
        let err = stream.write(9).unwrap_err();
        assert!(matches!(err, CopyOutputStreamError::NotSame(ref e) if e.pos == 3));
    }
    assert_eq!(out, vec![1, 2]);

    let mut out2: Vec<u8> = Vec::new();
    let mut input2 = Cursor::new(vec![7_u8]);
    {
        let mut stream = CopyOutputStream::new(&mut out2, &mut input2);
        stream.ignore_first = 1;
        stream.write(9).unwrap();
        assert_eq!(stream.ignore_first, 0);
    }
    assert_eq!(out2, vec![9]);

    // AbcOpenException message + cause.
    let open = AbcOpenException::new("cannot open");
    assert_eq!(open.to_string(), "cannot open");
    let caused = AbcOpenException::with_cause(
        "outer",
        Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "missing")),
    );
    assert_eq!(caused.to_string(), "outer");
    assert!(std::error::Error::source(&caused).is_some());
}
