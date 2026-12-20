//! Dependency classification against the reference catalog sets.

use flex_as3::dependencies::DependencyKind;

const BAR: &str = "package com.acme {
  public class Bar {
    public var foo:Foo;
    public function Bar() { foo = new Foo(); }
    public function twice(s:String):String { return foo.hello(s) + foo.hello(s); }
  }
}
";

const BAZ: &str = "package com.beta {
  import com.acme.Foo;
  public class Baz {
    public var foo:Foo;
    public function Baz() { foo = new Foo(); }
  }
}
";

fn deps(source: &str) -> Vec<(String, DependencyKind)> {
    let program = asc_frontend::parser::parse(source).expect("parse");
    flex_compiler::compc::deps::unit_dependencies(&program)
        .into_iter()
        .map(|d| (d.qname, d.kind))
        .collect()
}

#[test]
fn same_package_types_are_signature_and_expression_deps() {
    let deps = deps(BAR);
    assert!(deps.contains(&("com.acme:Foo".into(), DependencyKind::Signature)));
    assert!(deps.contains(&("com.acme:Foo".into(), DependencyKind::Expression)));
    assert!(deps.contains(&("Object".into(), DependencyKind::Inheritance)));
}

#[test]
fn imported_types_qualify() {
    let deps = deps(BAZ);
    assert!(deps.contains(&("com.acme:Foo".into(), DependencyKind::Signature)));
    assert!(deps.contains(&("com.acme:Foo".into(), DependencyKind::Expression)));
}

fn has(deps: &[(String, DependencyKind)], id: &str, kind: DependencyKind) -> bool {
    deps.contains(&(id.into(), kind))
}

#[test]
fn interface_no_extends_carries_object_and_method_types() {
    // InheritanceEvaluator.evaluateInterface adds `:Object` when
    // baseclass is absent (InheritanceEvaluator.java:289-292); method
    // signature types are `s` (FlowAnalyzer FunctionCommonNode:2368-2371).
    let deps = deps(
        "package com.acme { public interface IFoo {
           function m(a:Foo):Bar;
           function n(s:String, i:int, o:Object, any:*):void;
           function r():*;
         } }",
    );
    assert!(has(&deps, "Object", DependencyKind::Inheritance));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Bar", DependencyKind::Signature));
    assert!(!has(&deps, "String", DependencyKind::Signature));
    assert!(!has(&deps, "int", DependencyKind::Signature));
    assert!(!has(&deps, "Object", DependencyKind::Signature));
}

#[test]
fn interface_extends_every_base_plus_object() {
    let deps = deps(
        "package com.acme { public interface IFoo extends IBar, IBaz {
           function m(a:Foo):String;
         } }",
    );
    assert!(has(&deps, "Object", DependencyKind::Inheritance));
    assert!(has(&deps, "com.acme:IBar", DependencyKind::Inheritance));
    assert!(has(&deps, "com.acme:IBaz", DependencyKind::Inheritance));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
}

#[test]
fn interface_imported_base_and_types_qualify() {
    let deps = deps(
        "package com.acme {
           import com.beta.Gadget;
           import com.beta.IThing;
           public interface IFoo extends IThing {
             function m(g:Gadget):com.beta.Gadget;
           }
         }",
    );
    assert!(has(&deps, "com.beta:IThing", DependencyKind::Inheritance));
    assert!(has(&deps, "com.beta:Gadget", DependencyKind::Signature));
    assert!(has(&deps, "Object", DependencyKind::Inheritance));
}

#[test]
fn package_function_signature_includes_builtin_types() {
    // Package-level functions evaluate in the Inheritance phase
    // (As3Compiler.java:524-533, FlowAnalyzer.java:2697-2702) where the
    // intrinsic slots are not yet bound, so every named type is
    // unresolved and lands in `ce_unresolved` (`s`); `void`/`*` never do.
    let deps = deps(
        "package com.acme { public function doThing(
             a:Foo, s:String, i:int, o:Object, arr:Array, u:uint, any:*):Bar {
             return null;
           } }",
    );
    for id in [
        "com.acme:Foo",
        "com.acme:Bar",
        "String",
        "int",
        "Object",
        "Array",
        "uint",
    ] {
        assert!(
            has(&deps, id, DependencyKind::Signature),
            "missing {id} s in {deps:?}"
        );
    }
    assert!(!has(&deps, "*", DependencyKind::Signature));
}

#[test]
fn package_function_body_local_types_and_new_are_deps() {
    let deps = deps(
        "package com.acme { public function make():Foo {
             var w:Widget;
             var n:int;
             var f:Foo = new Foo();
             return new Foo();
           } }",
    );
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "int", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Expression));
}

#[test]
fn package_function_body_builtin_expressions_are_deps() {
    let deps = deps(
        "package com.acme { public function make():String {
             var s:String = String(1);
             var a:Array = new Array();
             return s + Math.max(1, 2);
           } }",
    );
    assert!(has(&deps, "String", DependencyKind::Expression));
    assert!(has(&deps, "Array", DependencyKind::Expression));
    assert!(has(&deps, "Math", DependencyKind::Expression));
}

#[test]
fn package_function_catch_type_is_signature_and_expression() {
    // CatchClauseNode evaluates the parameter twice
    // (FlowAnalyzer.java:2103-2133): first flush to `rt`
    // (expressions), then the type to body/ce (types).
    let deps = deps(
        "package com.acme { public function make():void {
             try {} catch (e:Widget) {}
             try {} catch (e2:Error) {}
           } }",
    );
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Expression));
    assert!(has(&deps, "Error", DependencyKind::Signature));
    assert!(has(&deps, "Error", DependencyKind::Expression));
}

#[test]
fn package_function_nested_function_types_are_deps() {
    let deps = deps(
        "package com.acme {
           import com.beta.Gadget;
           public function make():Foo {
             var g:Function = function (x:Widget, s:String):Bar {
               var w:Gadget;
               var n:int;
               return null;
             };
             return null;
           }
         }",
    );
    assert!(has(&deps, "Function", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Widget", DependencyKind::Signature));
    assert!(has(&deps, "String", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Bar", DependencyKind::Signature));
    assert!(has(&deps, "com.beta:Gadget", DependencyKind::Signature));
    assert!(has(&deps, "int", DependencyKind::Signature));
}

#[test]
fn package_var_binding_types_include_builtins_not_star() {
    // VariableDefinitionNode in a non-Activation scope flushes the type
    // to `ce_unresolved` (FlowAnalyzer.java:3302-3309) -> `s`.
    let deps = deps(
        "package com.acme {
           public var thing:Foo;
           public var label:String;
           public var obj:Object;
           public var arr:Array;
           public var anything:*;
           public const MAX:int = 3;
         }",
    );
    for id in ["com.acme:Foo", "String", "Object", "Array", "int"] {
        assert!(
            has(&deps, id, DependencyKind::Signature),
            "{id} in {deps:?}"
        );
    }
    assert!(!has(&deps, "*", DependencyKind::Signature));
}

#[test]
fn package_var_initializer_is_expression_and_builtin_call_counts() {
    let deps = deps(
        "package com.acme {
           public var thing:Foo = new Foo();
           public var cnt:int = int(\"3\");
         }",
    );
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Signature));
    assert!(has(&deps, "com.acme:Foo", DependencyKind::Expression));
    assert!(has(&deps, "int", DependencyKind::Signature));
    assert!(has(&deps, "int", DependencyKind::Expression));
}

#[test]
fn package_var_imported_type_qualifies() {
    let deps = deps(
        "package com.acme {
           import com.beta.Gadget;
           public var g:Gadget;
         }",
    );
    assert!(has(&deps, "com.beta:Gadget", DependencyKind::Signature));
}

#[test]
fn split_always_carries_the_as3_namespace() {
    let program = asc_frontend::parser::parse(BAR).expect("parse");
    let split =
        flex_compiler::compc::deps::split(&flex_compiler::compc::deps::unit_dependencies(&program));
    let [inheritance, types, namespaces, expressions] = split;
    assert_eq!(inheritance, ["Object"]);
    assert_eq!(types, ["com.acme:Foo"]);
    assert_eq!(namespaces, ["AS3"]);
    assert_eq!(expressions, ["com.acme:Foo"]);
}
