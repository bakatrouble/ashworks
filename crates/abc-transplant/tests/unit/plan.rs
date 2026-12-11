// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plan routing policy on small synthetic ABCs.
//!
//! [`route`] sends an expected class to its defining tag (default
//! otherwise); [`select_target`] picks the fresh ABC defining the
//! expected class (last ABC otherwise).

use crate::common::{idx_method, idx_mn, idx_ns, idx_string, method};
use abc_transplant::plan::{expect_key, route, select_target};
use swf::avm2::types::{AbcFile, ConstantPool, Multiname, Namespace, Script, Trait, TraitKind};

/// One-script ABC whose only top-level trait is `pkg.name`.
fn keyed_abc(pkg: &str, name: &str) -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![pkg.as_bytes().to_vec(), name.as_bytes().to_vec()],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(1)],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![Trait {
                name: idx_mn(1),
                kind: TraitKind::Method {
                    disp_id: 0,
                    method: idx_method(0),
                },
                metadata: vec![],
                is_final: false,
                is_override: false,
            }],
        }],
        method_bodies: vec![],
    }
}

#[test]
fn expect_key_splits_namespace() {
    assert_eq!(
        expect_key("com.foo.Bar"),
        (b"com.foo".to_vec(), b"Bar".to_vec())
    );
    assert_eq!(expect_key("Bar"), (Vec::new(), b"Bar".to_vec()));
}

#[test]
fn select_target_matches_expected_class() {
    let a = keyed_abc("pkg", "A");
    let b = keyed_abc("pkg", "B");
    let abcs = vec![&a, &b];
    let picked = select_target(&abcs, Some("pkg.B"), "fresh.swf").expect("select");
    assert!(std::ptr::eq(picked, &raw const b));
}

#[test]
fn select_target_without_class_takes_last() {
    let a = keyed_abc("pkg", "A");
    let b = keyed_abc("pkg", "B");
    let abcs = vec![&a, &b];
    let picked = select_target(&abcs, None, "fresh.swf").expect("select");
    assert!(std::ptr::eq(picked, &raw const b));
}

#[test]
fn select_target_missing_class_errors() {
    let a = keyed_abc("pkg", "A");
    let abcs = vec![&a];
    assert!(select_target(&abcs, Some("pkg.Z"), "fresh.swf").is_err());
}

#[test]
fn route_sends_expected_class_to_its_tag() {
    let a = keyed_abc("pkg", "A");
    let b = keyed_abc("pkg", "B");
    let names = vec![b"frame1".to_vec(), b"frame2".to_vec()];
    let abcs = vec![&a, &b];
    // frame2 (index 1) is the default; pkg.A lives in frame1.
    assert_eq!(route(&names, &abcs, Some("pkg.A"), 1), 0);
    assert_eq!(route(&names, &abcs, Some("pkg.B"), 1), 1);
    assert_eq!(route(&names, &abcs, None, 1), 1);
    assert_eq!(route(&names, &abcs, Some("pkg.Missing"), 1), 1);
}
