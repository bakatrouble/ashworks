//! `abc` emitter features: functions, regex, E4X, vectors, namespaces,
//! interfaces and inheritance.

use super::emitter_helpers::{emit_src, ruffle_abc};

#[test]
fn functions_regex_e4x_vector_namespaces() {
    let (bytes, stats) = emit_src(
        r#"package p {
            namespace example = "value";
            use namespace example;
            public class Holder { public var vv:Vector.<int>; }
            public function defaults(a:int, b:String = "hi", ...rest):String {
                var re:RegExp = /ab+c*/gi;
                var x:XML = <a attr="1"><b>{b}</b></a>;
                var list:XMLList = <></>;
                var v:Vector.<int> = new <int>[1, 2, 3];
                var w:* = new Vector.<String>("s");
                var q:QName = new QName("namespace", "name");
                var ns:Namespace = new Namespace("otherUri");
                default xml namespace = "http://example.com";
                with (x) { b = "2"; }
                delete x.@attr;
                var t:String = typeof re;
                var ok:Boolean = (x is XML) && (re is RegExp);
                var n:* = q as QName;
                return t + ok + n;
            }
        }"#,
    );
    let r = ruffle_abc(&bytes);
    // Defaults + rest surface in the method flags the Ruffle reader sees.
    // The reference excludes `...rest` from `MethodInfo` (params, names,
    // defaults count only the fixed params; `NEED_REST` marks the last
    // register as the rest array): `defaults(a:int, b:String = "hi",
    // ...rest)` has 2 params with one default.
    let m = r
        .methods
        .iter()
        .find(|m| {
            use swf::avm2::types::MethodFlags;
            m.params.len() == 2
                && m.params.iter().any(|p| p.default_value.is_some())
                && m.flags.contains(MethodFlags::NEED_REST)
                && m.flags.contains(MethodFlags::HAS_OPTIONAL)
        })
        .expect("default-arg method with rest");
    assert_eq!(m.params.len(), 2);
    // E4X / regex / Vector multinames populate the pool.
    let has_typename = r
        .constant_pool
        .multinames
        .iter()
        .any(|mn| matches!(mn, swf::avm2::types::Multiname::TypeName { .. }));
    assert!(has_typename, "Vector.<int> needs a TypeName multiname");
    let _ = (bytes, stats);
}

#[test]
fn interfaces_and_inheritance() {
    let (bytes, _stats) = emit_src(
        r"package {
            public interface ITest2 { function method():void; function method2():void; }
            public interface ITest3 extends ITest2 { function method3():void; }
            public class Base {
                public function method():void {}
                public function method2():void {}
            }
            public class Child extends Base implements ITest3 {
                public function Child() { super(); }
                public override function method():void { super.method(); }
                public function method3():void {}
            }
        }",
    );
    let r = ruffle_abc(&bytes);
    assert_eq!(r.instances.len(), 4, "2 interfaces + 2 classes");
    assert!(r.instances[0].is_interface);
    assert!(r.instances[1].is_interface);
    assert!(!r.instances[2].is_interface);
    // Interface methods are bodiless declarations (the reference leaves
    // their flags clear); the two interface iinits are bodiless too.
    let bodied: std::collections::HashSet<u32> =
        r.method_bodies.iter().map(|b| b.method.0).collect();
    let mut bodiless = 0;
    for (i, m) in r.methods.iter().enumerate() {
        use swf::avm2::types::MethodFlags;
        if !bodied.contains(&u32::try_from(i).expect("method index fits")) {
            bodiless += 1;
            assert!(
                !m.flags.contains(MethodFlags::NATIVE),
                "bodiless interface method {i} carries NATIVE"
            );
        }
    }
    assert!(
        bodiless >= 5,
        "interface methods/iinits are bodiless ({bodiless})"
    );
}
