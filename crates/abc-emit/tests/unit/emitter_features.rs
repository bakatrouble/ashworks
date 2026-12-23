//! `abc` emitter features: functions, regex, E4X, vectors, namespaces,
//! interfaces and inheritance.

use super::emitter_fixtures::{emit_src, has_op, prop_ops, qname_parts, ruffle_abc};
use swf::avm2::types::Multiname;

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
        .any(|mn| matches!(mn, Multiname::TypeName { .. }));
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

#[test]
fn interface_receiver_uses_declaring_namespace() {
    // Default-package interface: member calls/loads/stores on an
    // IDef-typed receiver resolve in Namespace("IDef"); the implementing
    // class's own traits stay in the public namespace.
    let (bytes, _stats) = emit_src(
        r#"package {
            public interface IDef {
                function hello():String;
                function get label():String;
                function set label(v:String):void;
            }
            public class DefImpl implements IDef {
                private var _s:String = "s";
                public function hello():String { return _s; }
                public function get label():String { return _s; }
                public function set label(v:String):void { _s = v; }
            }
            public class Main {
                public var out:String;
                public function run():void {
                    var x:IDef = new DefImpl();
                    out = x.hello() + x.label;
                    x.label = "m";
                    out += x.label;
                }
            }
        }"#,
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(&ops, "call", "Namespace", "IDef", "hello");
    has_op(&ops, "get", "Namespace", "IDef", "label");
    has_op(&ops, "set", "Namespace", "IDef", "label");
}

#[test]
fn packaged_interface_traits_and_receiver_qnames() {
    // Packaged interface: trait namespace is Namespace("<pkg>:<Iface>")
    // and receiver accesses use it; the implementing class's public
    // traits use the public namespace Package("").
    let (bytes, _stats) = emit_src(
        r#"package demo.iface {
            public interface IFoo {
                function greet():String;
                function get name():String;
                function set name(v:String):void;
            }
            public class Foo implements IFoo {
                private var _n:String = "n";
                public function greet():String { return _n; }
                public function get name():String { return _n; }
                public function set name(v:String):void { _n = v; }
            }
        }
        package {
            import demo.iface.IFoo;
            import demo.iface.Foo;
            public class Main {
                public var out:String;
                public function run():void {
                    var x:IFoo = new Foo();
                    out = x.greet() + x.name;
                    x.name = "m";
                    out += x.name;
                }
                public function runClass():void {
                    var y:Foo = new Foo();
                    out = y.greet() + y.name;
                    y.name = "m";
                    out += y.name;
                }
            }
        }"#,
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    // IFoo instance traits live in Namespace("demo.iface:IFoo").
    let iface = file
        .instances
        .iter()
        .find(|i| {
            super::emitter_fixtures::ruffle_dotted(pool, &pool.multinames[i.name.0 as usize - 1])
                == Some("demo.iface.IFoo".to_string())
        })
        .expect("IFoo instance");
    for tr in &iface.traits {
        let parts = qname_parts(pool, tr.name).expect("trait QName");
        assert_eq!(parts.0, "Namespace", "trait {parts:?}");
        assert_eq!(parts.1, "demo.iface:IFoo", "trait {parts:?}");
    }
    let ops = prop_ops(&file);
    has_op(&ops, "call", "Namespace", "demo.iface:IFoo", "greet");
    has_op(&ops, "get", "Namespace", "demo.iface:IFoo", "name");
    has_op(&ops, "set", "Namespace", "demo.iface:IFoo", "name");
    // Class-typed receiver control: public namespace.
    has_op(&ops, "call", "Package", "", "greet");
    has_op(&ops, "get", "Package", "", "name");
    has_op(&ops, "set", "Package", "", "name");
}

#[test]
fn subinterface_inherited_members_use_declaring_namespace() {
    // Inherited members resolve in the *declaring* base interface's
    // namespace, own members in the receiver interface's.
    let (bytes, _stats) = emit_src(
        r#"package demo.iface {
            public interface IBase {
                function base():String;
                function get value():int;
                function set value(v:int):void;
            }
            public interface IMid extends IBase {
                function mid():String;
            }
            public class MidImpl implements IMid {
                private var _v:int;
                public function base():String { return "b"; }
                public function get value():int { return _v; }
                public function set value(v:int):void { _v = v; }
                public function mid():String { return "m"; }
            }
        }
        package {
            import demo.iface.IMid;
            import demo.iface.MidImpl;
            public class Main {
                public var out:String;
                public var n:int;
                public function run():void {
                    var x:IMid = new MidImpl();
                    out = x.base() + x.mid();
                    n = x.value;
                    x.value = 3;
                    n += x.value;
                }
            }
        }"#,
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(&ops, "call", "Namespace", "demo.iface:IBase", "base");
    has_op(&ops, "call", "Namespace", "demo.iface:IMid", "mid");
    has_op(&ops, "get", "Namespace", "demo.iface:IBase", "value");
    has_op(&ops, "set", "Namespace", "demo.iface:IBase", "value");
}

/// Bare/`this.` getter and bare-call receivers: the declared return
/// of an own getter or method types the receiver, so calls on it
/// resolve in the declaring interface's namespace (distinct member
/// per cell so each assertion pins its own shape).
#[test]
fn getter_and_call_result_receivers_use_declaring_namespace() {
    let (bytes, _stats) = emit_src(
        r"package demo.iface {
            public interface IBase {
                function viaGetter():void;
                function viaThis():void;
                function viaCall():void;
            }
            public interface IMid extends IBase {}
            public class Main {
                private var _sm:IMid;
                public function get sm():IMid { return _sm; }
                public function getSM():IMid { return _sm; }
                public function run():void {
                    sm.viaGetter();
                    this.sm.viaThis();
                    getSM().viaCall();
                }
                public function Main() {}
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(&ops, "call", "Namespace", "demo.iface:IBase", "viaGetter");
    has_op(&ops, "call", "Namespace", "demo.iface:IBase", "viaThis");
    has_op(&ops, "call", "Namespace", "demo.iface:IBase", "viaCall");
}

#[test]
fn packaged_class_member_visibility_namespaces() {
    // Explicit `public` members use Package(""); unannotated members
    // (default internal) use PackageInternal(pkg).
    let (bytes, _stats) = emit_src(
        r"package demo.vis {
            public class V {
                public function pubM():void {}
                internal function intM():void {}
                function defM():void {}
                public var pubV:int;
                var defV:int;
                public function V() {}
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let class = file
        .instances
        .iter()
        .find(|i| {
            super::emitter_fixtures::ruffle_dotted(pool, &pool.multinames[i.name.0 as usize - 1])
                == Some("demo.vis.V".to_string())
        })
        .expect("V instance");
    let trait_ns = |name: &str| -> (String, String) {
        let tr = class
            .traits
            .iter()
            .find(|t| qname_parts(pool, t.name).is_some_and(|(_, _, local)| local == name))
            .unwrap_or_else(|| panic!("trait {name} present"));
        let (kind, uri, _) = qname_parts(pool, tr.name).expect("trait QName");
        (kind, uri)
    };
    assert_eq!(trait_ns("pubM"), ("Package".into(), String::new()));
    assert_eq!(trait_ns("pubV"), ("Package".into(), String::new()));
    assert_eq!(
        trait_ns("intM"),
        ("PackageInternal".into(), "demo.vis".into())
    );
    assert_eq!(
        trait_ns("defM"),
        ("PackageInternal".into(), "demo.vis".into())
    );
    assert_eq!(
        trait_ns("defV"),
        ("PackageInternal".into(), "demo.vis".into())
    );
}

#[test]
fn cast_receiver_resolves_interface_namespace() {
    // `(IDef(o)).label` loads/stores resolve in the interface
    // namespace: the conversion-call result carries the named type.
    let (bytes, _stats) = emit_src(
        r#"package {
            public interface IDef {
                function get label():String;
                function set label(v:String):void;
            }
            public class Main {
                public var out:String;
                public function run(o:Object):void {
                    out = (IDef(o)).label;
                    (IDef(o)).label = "x";
                }
            }
        }"#,
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(&ops, "get", "Namespace", "IDef", "label");
    has_op(&ops, "set", "Namespace", "IDef", "label");
}

#[test]
fn bare_field_receivers_resolve_declared_types() {
    // Bare (implicit-`this`) field receivers use the field's declared
    // type: `Vector.<Array>` push resolves in the builtin namespace,
    // an interface-typed field in the interface namespace.
    let (bytes, _stats) = emit_src(
        r"package {
            public interface IDef {
                function get label():String;
            }
            public class Main {
                public var out:String;
                private var _v:Vector.<Array> = new Vector.<Array>();
                private var _d:IDef;
                public function run():void {
                    _v.push([1]);
                    out = _d.label;
                }
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    has_op(
        &ops,
        "call",
        "Namespace",
        "http://adobe.com/AS3/2006/builtin",
        "push",
    );
    has_op(&ops, "get", "Namespace", "IDef", "label");
}
