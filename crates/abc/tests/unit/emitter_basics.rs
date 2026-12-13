//! Basic `abc` emitter shapes: classes, control flow, exceptions.

use super::emitter_helpers::{emit_src, ruffle_abc};

#[test]
fn tiny_class_structure() {
    let (bytes, stats) = emit_src(
        r"package {
            public class Tiny {
                public var x:int = 42;
                public function Tiny() { x = 1; }
                public function get it():int { return x; }
            }
        }",
    );
    assert_eq!(stats.scripts, 1);
    assert_eq!(stats.classes, 1);
    // script init + iinit (ctor) + cinit + 1 getter.
    assert_eq!(stats.methods, 4, "methods: {stats:?}");
    assert_eq!(stats.bodies, 4, "bodies: {stats:?}");
    let r = ruffle_abc(&bytes);
    assert_eq!(r.scripts.len(), 1);
    assert_eq!(r.instances.len(), 1);
    assert_eq!(r.classes.len(), 1);
    assert!(r.instances[0].is_sealed);
    // Instance traits: x slot + getter (the ctor is iinit, not a trait).
    assert_eq!(r.instances[0].traits.len(), 2);
    assert!(!r.constant_pool.strings.is_empty());
    let _ = stats;
}

/// Reference build order: cinit, statics, then instance members with
/// the explicit iinit at the ctor's declaration position (indices
/// reserve in the same order); bodies stored in method order.
#[test]
fn iinit_builds_at_ctor_declaration_position() {
    let (bytes, _) = emit_src(
        r#"package {
            public class Main {
                private var doc:XML = <r>FLD</r>;
                public function f():String { return "BEFORE"; }
                public function Main() {}
            }
        }"#,
    );
    let r = ruffle_abc(&bytes);
    // cinit=0, f=1, iinit=2, script=3.
    assert_eq!(r.instances[0].init_method.0, 2);
    let f_method = r.instances[0]
        .traits
        .iter()
        .find_map(|t| match t.kind {
            swf::avm2::types::TraitKind::Method { method, .. } => Some(method.0),
            _ => None,
        })
        .expect("f trait");
    assert_eq!(f_method, 1);
    let body_order: Vec<u32> = r.method_bodies.iter().map(|b| b.method.0).collect();
    assert_eq!(body_order, vec![0, 1, 2, 3]);
    let pos = |s: &str| {
        r.constant_pool
            .strings
            .iter()
            .position(|b| b.as_slice() == s.as_bytes())
            .expect(s)
    };
    assert!(
        pos("BEFORE") < pos("<r>FLD</r>"),
        "method body before iinit"
    );
}

/// Packaged classes: private and protected namespace URIs share the
/// single colon-qualified string (`pkg:Class`), never the dotted form.
#[test]
fn packaged_class_private_ns_uses_colon_form() {
    let (bytes, _) = emit_src(
        r"package com.acme {
            public class Pkg {
                private var x:int;
                protected var y:int;
                public function Pkg() {}
            }
        }",
    );
    let r = ruffle_abc(&bytes);
    let pool = &r.constant_pool;
    let uri_of = |i: &swf::avm2::types::Index<String>| -> String {
        String::from_utf8_lossy(&pool.strings[(i.0 as usize).saturating_sub(1)]).into_owned()
    };
    let entries: Vec<(String, String)> = pool
        .namespaces
        .iter()
        .filter_map(|ns| match ns {
            swf::avm2::types::Namespace::Private(i) => Some(("Private".into(), uri_of(i))),
            swf::avm2::types::Namespace::Protected(i) => Some(("Protected".into(), uri_of(i))),
            _ => None,
        })
        .collect();
    assert!(
        entries
            .iter()
            .any(|e| e == &("Private".into(), "com.acme:Pkg".into())),
        "private ns colon form: {entries:?}"
    );
    assert!(
        entries
            .iter()
            .any(|e| e == &("Protected".into(), "com.acme:Pkg".into())),
        "protected ns colon form: {entries:?}"
    );
    assert!(
        !entries.iter().any(|(_, u)| u == "com.acme.Pkg"),
        "no dotted namespace URI: {entries:?}"
    );
}

/// Object-literal keys: string/numeric literal keys get `convert.s`
/// after the key push; identifier keys push bare.
#[test]
fn object_literal_key_convert_s() {
    let (bytes, _) = emit_src(
        r#"package {
            public class Main {
                public function f():Object { return {"k1": 1, ident: 2, 42: "n"}; }
                public function Main() {}
            }
        }"#,
    );
    let r = ruffle_abc(&bytes);
    let sidx = |s: &str| -> u8 {
        let pos = r
            .constant_pool
            .strings
            .iter()
            .position(|b| b.as_slice() == s.as_bytes())
            .expect(s);
        u8::try_from(pos + 1).expect("pool fits one byte in fixture")
    };
    let code: Vec<u8> = r
        .method_bodies
        .iter()
        .find(|b| b.code.windows(3).any(|w| w == [0x2c, sidx("k1"), 0x70]))
        .expect("body with k1 convert.s")
        .code
        .clone();
    assert!(
        code.windows(3).any(|w| w == [0x24, 42, 0x70]),
        "numeric key pushint+convert.s: {code:02x?}"
    );
    let ident_at = code
        .windows(2)
        .position(|w| w == [0x2c, sidx("ident")])
        .expect("ident key pushstring");
    assert_ne!(
        code[ident_at + 2],
        0x70,
        "identifier key has no convert.s: {code:02x?}"
    );
}

#[test]
fn control_flow_and_exceptions() {
    let (bytes, stats) = emit_src(
        r#"package {
            public class Flow {
                public function run(n:int):int {
                    var total:int = 0;
                    for (var i:int = 0; i < n; i += 1) {
                        if (i == 2) { continue; }
                        if (i > 10) { break; }
                        switch (i) {
                            case 0: total += 1; break;
                            case 1: total += 2; break;
                            default: total += i; break;
                        }
                    }
                    var k:String = "a";
                    while (k != "aaaa") { k += "a"; }
                    do { n -= 1; } while (n > 100);
                    for each (var v:String in ["x", "y"]) { total += 1; }
                    for (var key:String in {a: 1}) { total += 1; }
                    try {
                        throw new Error("boom");
                    } catch (e:Error) {
                        total += 10;
                    } catch (e2:*) {
                        total += 20;
                    } finally {
                        total += 100;
                    }
                    return total;
                }
            }
        }"#,
    );
    let r = ruffle_abc(&bytes);
    // One body must carry 3 exception entries (2 catches + finally).
    let with_exc: Vec<_> = r
        .method_bodies
        .iter()
        .filter(|b| !b.exceptions.is_empty())
        .collect();
    assert_eq!(with_exc.len(), 1, "exactly one body has exceptions");
    assert_eq!(
        with_exc[0].exceptions.len(),
        3,
        "2 catches + finally catch-all"
    );
    let _ = stats;
}
