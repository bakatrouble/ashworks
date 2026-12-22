//! Class-body dependency edges sharing the package-level
//! mechanisms: local/catch/for types, nested-function signatures,
//! the Else-phase builtin partition, `Vector.<T>`, self-reference
//! resolution, and `as`/`is` expression typing. Java citations are
//! in `deps.rs` (same module family).

use ash_as3::dependencies::DependencyKind;
use ash_compiler::compc::deps::unit_dependencies;

fn deps(source: &str) -> Vec<(String, DependencyKind)> {
    let program = ash_asc_parser::parser::parse(source).expect("parse");
    unit_dependencies(&program)
        .into_iter()
        .map(|d| (d.qname, d.kind))
        .collect()
}

fn has(deps: &[(String, DependencyKind)], id: &str, kind: DependencyKind) -> bool {
    deps.contains(&(id.into(), kind))
}

#[test]
fn class_body_local_var_types_are_signature_deps() {
    // ActivationBuilder scope flushes local types to
    // `body_unresolved` (FlowAnalyzer.java:3302-3305) -> `s`, the same
    // set `ce_unresolved` feeds (As3Compiler.java:606-607). Core
    // intrinsic types resolve in the Else phase and never appear.
    let deps = deps(
        "package com.acme { public class C {
             public function m():void {
               var w:Widget;
               var n:int;
               var s:String;
               var f:Foo = new Foo();
             }
           } }",
    );
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Expression));
    assert!(!has(&deps, "int", DependencyKind::Signature));
    assert!(!has(&deps, "String", DependencyKind::Signature));
}

#[test]
fn class_catch_builtin_partition_matches_types() {
    let deps = deps(
        "package com.acme { public class C {
             public function m():void {
               try {} catch (e:Error) {}
               try {} catch (e2:String) {}
             }
           } }",
    );
    assert!(has(&deps, "Error", DependencyKind::Signature));
    assert!(has(&deps, "Error", DependencyKind::Expression));
    assert!(!has(&deps, "String", DependencyKind::Signature));
    assert!(!has(&deps, "String", DependencyKind::Expression));
}

#[test]
fn class_nested_function_signature_and_locals_are_deps() {
    let deps = deps(
        "package com.acme { public class C {
             public function m():void {
               var g:Function = function (x:Foo):Bar {
                 var w:Widget;
                 var n:int;
                 return null;
               };
             }
           } }",
    );
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Bar", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(!has(&deps, "Function", DependencyKind::Signature));
    assert!(!has(&deps, "int", DependencyKind::Signature));
}

#[test]
fn parameterized_vector_type_is_vec_dep_in_every_context() {
    // `Vector.<T>` resolves via `__AS3__.vec` (Context.java:1301-1315).
    let member = deps("package com.acme { public class C { public var v:Vector.<Foo>; } }");
    assert!(has(
        &member,
        "__AS3__.vec:Vector",
        DependencyKind::Signature
    ));
    assert!(has(&member, "com.acme:Foo", DependencyKind::Signature));

    let bare_class = deps("package com.acme { public class C { public var v:Vector; } }");
    assert!(!has(
        &bare_class,
        "__AS3__.vec:Vector",
        DependencyKind::Signature
    ));

    let bare_pkgfn =
        deps("package com.acme { public function make(x:Vector):Vector { return null; } }");
    assert!(has(
        &bare_pkgfn,
        "__AS3__.vec:Vector",
        DependencyKind::Signature
    ));
}

#[test]
fn class_extends_object_explicit_is_inheritance_dep() {
    let deps = deps("package com.acme { public class C extends Object { public var s:String; } }");
    assert!(has(&deps, "Object", DependencyKind::Inheritance));
}

#[test]
fn own_unit_definitions_are_not_deps() {
    // Own-unit definitions bind in the unit frame (see also
    // InheritanceEvaluator.java:349-375).
    let deps = deps(
        "package com.acme { public class Node {
             public var next:Node;
             public function clone():Node { return this; }
           } }",
    );
    assert!(!has(&deps, "com.acme:Node", DependencyKind::Signature));
    assert!(has(&deps, "Object", DependencyKind::Inheritance));
}

#[test]
fn as_is_types_are_expression_deps_not_signature() {
    let deps = deps(
        "package com.acme { public class C {
             public function m(o:Object):Object {
               var x:Object = o as Widget;
               var y:Object = o as XML;
               var b:Boolean = o is Date;
               return x;
             }
           } }",
    );
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Expression));
    assert!(!has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "XML", DependencyKind::Expression));
    assert!(has(&deps, "Date", DependencyKind::Expression));
}

#[test]
fn else_phase_builtin_partition_for_types() {
    // Playerglobal types without intrinsic slots stay unresolved in
    // class/interface contexts; core intrinsic types never appear
    // (FlowAnalyzer.java:656-660 slot-null rule).
    let deps = deps(
        "package com.acme { public class C {
             public var a:Date; public var b:Error; public var c:XML;
             public var d:RegExp; public var e:JSON; public var f:Math;
             public var g:QName; public var h:XMLList;
             public var i:String; public var j:int; public var k:Class;
             public var l:Namespace; public var m:Function; public var n:Array;
           } }",
    );
    for id in [
        "Date", "Error", "XML", "RegExp", "JSON", "Math", "QName", "XMLList",
    ] {
        assert!(
            has(&deps, id, DependencyKind::Signature),
            "{id} in {deps:?}"
        );
    }
    for id in ["String", "int", "Class", "Namespace", "Function", "Array"] {
        assert!(
            !has(&deps, id, DependencyKind::Signature),
            "{id} in {deps:?}"
        );
    }
}

#[test]
fn class_for_loop_var_type_is_signature_dep() {
    let deps = deps(
        "package com.acme { public class C {
             public function m():void {
               for (var i:int = 0; i < 3; i++) {}
               for (var w:Widget = null; w != null;) {}
               do { var v:Foo; } while (false);
             }
           } }",
    );
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(!has(&deps, "int", DependencyKind::Signature));
}
