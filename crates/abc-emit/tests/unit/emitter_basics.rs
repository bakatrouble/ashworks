//! Basic `abc` emitter shapes: classes, control flow, exceptions.

use super::emitter_fixtures::{emit_src, ruffle_abc};
use swf::avm2::types::Index;
use swf::avm2::types::Multiname;
use swf::avm2::types::Namespace;
use swf::avm2::types::TraitKind;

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
            TraitKind::Method { method, .. } => Some(method.0),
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
    let uri_of = |i: &Index<String>| -> String {
        String::from_utf8_lossy(&pool.strings[(i.0 as usize).saturating_sub(1)]).into_owned()
    };
    let entries: Vec<(String, String)> = pool
        .namespaces
        .iter()
        .filter_map(|ns| match ns {
            Namespace::Private(i) => Some(("Private".into(), uri_of(i))),
            Namespace::Protected(i) => Some(("Protected".into(), uri_of(i))),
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

/// Compound assignment on members is object-first in the reference:
/// the base is evaluated twice around the load (no value spill);
/// value position dups the result to a temp instead.
#[test]
fn compound_assign_object_first_shapes() {
    let (bytes, _) = emit_src(
        r"package {
            public class Main {
                public var n:int;
                public function f(o:Object):void {
                    this.n += 2;
                    o.x += 2;
                    var r:int = (this.n += 2);
                }
                public function Main() {}
            }
        }",
    );
    let r = ruffle_abc(&bytes);
    let pool = &r.constant_pool;
    let mn_of = |s: &str| -> u8 {
        let pos = pool
            .strings
            .iter()
            .position(|b| b.as_slice() == s.as_bytes())
            .expect(s);
        let idx = pool
            .multinames
            .iter()
            .position(|m| {
                matches!(m, Multiname::QName { name, .. } if (name.0 as usize) == pos + 1)
                || matches!(m, Multiname::Multiname { name, .. } if (name.0 as usize) == pos + 1)
            })
            .unwrap_or_else(|| panic!("mn for {s}"));
        u8::try_from(idx + 1).expect("small pool")
    };
    let body = r
        .method_bodies
        .iter()
        .find(|b| b.code.windows(2).any(|w| w == [0x24, 2]) && b.code.len() < 200)
        .expect("f body");
    let code = &body.code;
    let (mn_n, mn_x) = (mn_of("n"), mn_of("x"));
    // Statement compounds: base, base, getprop, push2, add, setprop.
    assert!(
        code.windows(9)
            .any(|w| w == [0xd0, 0xd0, 0x66, mn_n, 0x24, 2, 0xa0, 0x61, mn_n]),
        "this.n += 2 object-first: {code:02x?}"
    );
    assert!(
        code.windows(9)
            .any(|w| w == [0xd1, 0xd1, 0x66, mn_x, 0x24, 2, 0xa0, 0x61, mn_x]),
        "o.x += 2 object-first: {code:02x?}"
    );
    // Value compound: dup + temp + kill around the store.
    assert!(
        code.windows(8)
            .any(|w| w[0] == 0xa0 && w[1] == 0x2a && w[3] == 0x61),
        "value compound dup shape: {code:02x?}"
    );
    assert!(
        code.windows(3).any(|w| w[0] == 0x08),
        "value compound kills temp: {code:02x?}"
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

#[test]
fn catch_handler_entry_depth_is_try_end_plus_exception() {
    // Java rule (`ActionBlockEmitter.java:4178`, `Catch`): the handler
    // tracker depth is the try body's end depth plus one (`stack(1); //
    // ex received on stack:`). Here the try body is balanced (ends at
    // depth 0) and peaks at 2, so the handler prologue peaks at
    // 1 (exception) +1 (this) -1 (pushscope) +1 (newcatch) +1 (dup) = 3,
    // and that peak is the body's `max_stack`. A flat entry depth of 2
    // would record 4.
    let (bytes, _) = emit_src(
        r"package {
            public class S {
                public var w:Number;
                public function S() {
                    try { this.w = 1; } catch (e:Error) { this.w = 2; }
                }
            }
        }",
    );
    let r = ruffle_abc(&bytes);
    let with_exc: Vec<_> = r
        .method_bodies
        .iter()
        .filter(|b| !b.exceptions.is_empty())
        .collect();
    assert_eq!(with_exc.len(), 1, "exactly one body has exceptions");
    assert_eq!(with_exc[0].exceptions.len(), 1, "one catch clause");
    assert_eq!(
        with_exc[0].max_stack, 3,
        "handler entry is try-end depth + the received exception"
    );
}
