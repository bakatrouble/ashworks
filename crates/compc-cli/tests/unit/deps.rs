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
    compc_cli::deps::unit_dependencies(&program)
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

#[test]
fn split_always_carries_the_as3_namespace() {
    let program = asc_frontend::parser::parse(BAR).expect("parse");
    let split = compc_cli::deps::split(&compc_cli::deps::unit_dependencies(&program));
    let [inheritance, types, namespaces, expressions] = split;
    assert_eq!(inheritance, ["Object"]);
    assert_eq!(types, ["com.acme:Foo"]);
    assert_eq!(namespaces, ["AS3"]);
    assert_eq!(expressions, ["com.acme:Foo"]);
}
