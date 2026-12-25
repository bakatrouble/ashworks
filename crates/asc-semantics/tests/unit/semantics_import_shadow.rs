//! An explicit `import a.b.Name;` shadows same-package and
//! same-simple-name definitions when call arity is checked.

use ash_asc_semantics::semantics::validate::check_sources;

#[test]
fn explicit_import_beats_same_package_class_for_constructor_arity() {
    // `import lib.Dictionary;` shadows the same-package `Dictionary`
    // (no-arg constructor): `new Dictionary(true)` checks against the
    // imported class's `(weak:Boolean = false)` signature.
    let imported = "package lib { public class Dictionary { public function Dictionary(weak:Boolean = false) {} } }";
    let sibling = "package x { public class Dictionary { public function Dictionary() {} } }";
    let user = "package x {\nimport lib.Dictionary;\npublic class Users { public function f():void { var d:Dictionary = new Dictionary(true); } }\n}";
    let diags = check_sources(
        &[
            ("lib/Dictionary.as", imported),
            ("x/Dictionary.as", sibling),
            ("x/Users.as", user),
        ],
        true,
    );
    let bodies: Vec<&str> = diags.iter().map(|d| d.body.as_str()).collect();
    assert!(
        !bodies
            .iter()
            .any(|b| b.contains("Incorrect number of arguments")),
        "{diags:?}"
    );
}

#[test]
fn explicit_import_beats_same_simple_name_elsewhere_for_method_arity() {
    // `List` is imported from `lib`; an unrelated `other.List` with a
    // zero-arg `get` must not supply the signature.
    let imported = "package lib { public interface List { function get(index:uint):*; } }";
    let other = "package other { public class List { public function get():* { return null; } } }";
    let user = "package x {\nimport lib.List;\npublic class Users { public function f(items:List):void { var v:* = items.get(0); } }\n}";
    let diags = check_sources(
        &[
            ("lib/List.as", imported),
            ("other/List.as", other),
            ("x/Users.as", user),
        ],
        true,
    );
    let bodies: Vec<&str> = diags.iter().map(|d| d.body.as_str()).collect();
    assert!(
        !bodies
            .iter()
            .any(|b| b.contains("Incorrect number of arguments")),
        "{diags:?}"
    );
}

fn resolver_arity_errors(files: &[(&str, &str)]) -> Vec<String> {
    use ash_asc_parser::parser::parse;
    use ash_asc_semantics::semantics::{Resolver, Severity};
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    for (path, src) in files {
        resolver.add_source(path, &parse(src).expect("fixture parses"));
    }
    resolver
        .finish()
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .filter(|m| m.contains("Incorrect number of arguments"))
        .collect()
}

#[test]
fn resolver_constructor_arity_uses_the_imported_class() {
    let imported = "package lib { public class Dictionary { public function Dictionary(weak:Boolean = false) {} } }";
    let sibling = "package x { public class Dictionary { public function Dictionary() {} } }";
    let user = "package x { import lib.Dictionary; public class Users { public function f():void { var d:Dictionary = new Dictionary(true); } } }";
    let errors = resolver_arity_errors(&[
        ("lib/Dictionary.as", imported),
        ("x/Dictionary.as", sibling),
        ("x/Users.as", user),
    ]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn resolver_method_arity_uses_the_imported_interface() {
    let imported = "package lib { public interface List { function get(index:uint):*; } }";
    let other = "package other { public class List { public function get():* { return null; } } }";
    let user = "package x { import lib.List; public class Users { public function f(items:List):void { var v:* = items.get(0); } } }";
    let errors = resolver_arity_errors(&[
        ("lib/List.as", imported),
        ("other/List.as", other),
        ("x/Users.as", user),
    ]);
    assert!(errors.is_empty(), "{errors:?}");
}
