//! Resolver scope/import tests (was `semantics.rs` unit tests, part 1).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("test.as", &program);
    resolver.finish()
}

#[test]
fn builtins_and_locals_resolve() {
    let resolution = resolve_one(
        r#"
            var x:int = 1;
            function f(a:String):void {
                var re:RegExp = /ab+c*/gi;
                trace(typeof a);
                var v:Vector.<int> = new Vector.<int>([x]);
            }
            f("hi");
        "#,
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    assert!(
        resolution.warnings().next().is_none(),
        "warnings: {:?}",
        resolution.warnings().collect::<Vec<_>>()
    );
}

#[test]
fn class_members_resolve_unqualified() {
    let resolution = resolve_one(
        r"
            package foo {
                public class Widget {
                    private var _w:Number = 0;
                    public function get width():Number { return _w; }
                    public function set width(v:Number):void { _w = v; }
                    public function grow():void { _w = width + 1; }
                }
            }
        ",
    );
    assert!(resolution.errors().next().is_none());
    assert!(resolution.warnings().next().is_none());
    let pkg = &resolution.packages["foo"];
    let widget = &pkg.classes["Widget"];
    assert_eq!(widget.fqname, "foo.Widget");
    assert!(widget.members.contains_key("_w"));
    assert!(widget.members.contains_key("width"));
}

#[test]
fn cross_file_import_resolves() {
    let assert_src = r"
            package com.adobe.test {
                import com.adobe.test.Utils;
                public class Assert {
                    public static function expectEq(a:String, b:String):Boolean {
                        return Utils.check(a, b);
                    }
                }
            }
    ";
    let utils_src = r"
            package com.adobe.test {
                import com.adobe.test.Assert;
                public class Utils {
                    public static function check(a:String, b:String):Boolean {
                        return a == b;
                    }
                }
            }
    ";
    let mut resolver = Resolver::new();
    resolver.add_source("Assert.as", &parse(assert_src).unwrap());
    resolver.add_source("Utils.as", &parse(utils_src).unwrap());
    let resolution = resolver.finish();
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    assert!(
        resolution.packages["com.adobe.test"]
            .classes
            .contains_key("Assert")
    );
    assert!(
        resolution.packages["com.adobe.test"]
            .classes
            .contains_key("Utils")
    );
}

#[test]
fn missing_import_and_base_error() {
    let resolution = resolve_one(
        r"
            package foo {
                import no.such.Widget;
                public class Broken extends Missing {
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    assert!(errors.iter().any(|d| d.message.contains("no.such.Widget")));
    assert!(errors.iter().any(|d| d.message.contains("Missing")));
}

#[test]
fn external_imports_are_silent() {
    let resolution = resolve_one(
        r#"
            package {
                import flash.utils.getDefinitionByName;
                import flash.display.*;
                public class Test {
                    public function f():void {
                        var c:Class = getDefinitionByName("Foo") as Class;
                    }
                }
            }
        "#,
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    assert!(
        resolution.warnings().next().is_none(),
        "warnings: {:?}",
        resolution.warnings().collect::<Vec<_>>()
    );
}

#[test]
fn bare_call_to_broken_import_errors_like_strict_1180() {
    // Blessed `listcollectionview-sort` shape: the import is broken,
    // so the call slot is empty and `ConstantEvaluator` would log
    // `kError_Strict_PlainUndefinedMethod` (id 1180).
    let resolution = resolve_one(
        r"
            package {
                import org.flexunit.asserts.assertEquals;
                public class T {
                    public function run():void {
                        assertEquals(0, 1);
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    let method = errors
        .iter()
        .find(|d| d.message.contains("possibly undefined method"))
        .expect("method error");
    assert!(
        method
            .message
            .starts_with("Call to a possibly undefined method assertEquals."),
        "{}",
        method.message
    );
    // Position trailer rides in the message for the driver adapters.
    assert!(method.message.ends_with(" [at 6:25]"), "{}", method.message);
    assert_eq!((method.span.line, method.span.column), (6, 25));
    // Import error sorts after method errors (reference phase split).
    let import = errors
        .iter()
        .find(|d| d.message.contains("unresolved import"))
        .expect("import error");
    let method_pos = errors
        .iter()
        .position(|d| d.message.contains("possibly undefined"))
        .unwrap();
    let import_pos = errors
        .iter()
        .position(|d| d.message.contains("unresolved import"))
        .unwrap();
    assert!(method_pos < import_pos, "{errors:?}");
    let _ = import;
}

#[test]
fn upper_camel_bare_call_stays_warning() {
    // `SomeVO(…)` may be an off-path sibling type used as a cast.
    let resolution = resolve_one("var x:int = 0; var t:Object = SomeVO(x);");
    assert!(resolution.errors().next().is_none());
    let warnings: Vec<_> = resolution.warnings().collect();
    assert!(
        warnings.iter().any(|d| d.message.contains("SomeVO")),
        "warnings: {warnings:?}"
    );
}

#[test]
fn this_call_to_missing_member_errors_through_static_type() {
    // `kError_Strict_UndefinedMethod` (id 1061): receiver type known
    // (baseless class), method absent.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run():void {
                        this.missing();
                    }
                    public function present():void {}
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.starts_with(
            "Call to a possibly undefined method missing through a reference with static type T."
        ),
        "{}",
        errors[0].message
    );
}

#[test]
fn this_call_with_base_stays_silent() {
    // A base class may inherit the method (playerglobal bases live
    // off-path), so no error — mirrors the Java dynamic-base guard.
    let resolution = resolve_one(
        r"
            package {
                import flash.display.MovieClip;
                public class T extends MovieClip {
                    public function run():void {
                        this.addChild(null);
                    }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}

#[test]
fn member_call_on_unknown_receiver_stays_silent() {
    // `_sut` is a field of unknown (off-path) type: no static type,
    // no error — the `listcollectionview-sort` member-call shape.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    private var _sut:Object;
                    public function run():void {
                        _sut.getItemIndex(null);
                    }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
}

#[test]
fn unbound_names_cover_siblings_not_locals() {
    // Bound names (locals, params, imports, same-file classes) never name
    // a sibling file; unbound uses (`NSHelp`, `nsA`) do — the staging
    // layer probes exactly these against the source path.
    let program = parse(
        r"
            package {
                import flash.display.Sprite;
                public class T extends Sprite {
                    public function run():void {
                        var h:NSHelp = new NSHelp();
                        use namespace nsA;
                        trace(h);
                    }
                }
            }
        ",
    )
    .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let mut unbound = resolver.unbound_bare_names();
    unbound.sort();
    assert!(unbound.contains(&"NSHelp".to_string()), "{unbound:?}");
    assert!(unbound.contains(&"nsA".to_string()), "{unbound:?}");
    for bound in ["T", "run", "h", "Sprite", "trace"] {
        assert!(
            !unbound.contains(&bound.to_string()),
            "{bound} binds, must not probe: {unbound:?}"
        );
    }
}

#[test]
fn bare_member_read_uses_class_chain() {
    // `message` binds nowhere, but the enclosing `Custom1` chain reaches
    // the player base `Error` through the member tables — silent, like a
    // `this.` read. A fully-known chain lacking the member still errors.
    use ash_asc_semantics::typed::{ClassCatalog, ClassView};
    use std::collections::HashMap;
    struct Tables {
        classes: HashMap<String, ClassView>,
    }
    impl ClassCatalog for Tables {
        fn class_view(&self, qname: &str) -> Option<ClassView> {
            self.classes.get(qname).cloned()
        }

        fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
            // Same contract as the production tables: hint-qualified
            // first, then the bare short name.
            if let Some(package) = package_hint.filter(|package| !package.is_empty())
                && let Some(view) = self.class_view(&format!("{package}.{short}"))
            {
                return Some(view);
            }
            self.class_view(short)
        }
    }
    let error_view = ClassView {
        qname: "Error".to_string(),
        base: None,
        interfaces: Vec::new(),
        members: vec!["message".to_string()],
        member_details: Vec::new(),
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    };
    let tables = Tables {
        classes: HashMap::from([("Error".to_string(), error_view)]),
    };
    let program = parse(
        r"
            package {
                public class Custom1 extends Error {
                    public function kind():String { return message; }
                    public function bad():String { return noSuchProp; }
                    public function dotted():Number { return message.length; }
                    public function dottedStore():void { message.length = 1; }
                    public function dottedBad():Number { return noSuchProp.x; }
                }
            }
        ",
    )
    .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("test.as", &program);
    // The base name resolves through the definition catalog (as staged
    // siblings and SWC seeds do in the driver); the member resolves
    // through the class tables.
    let catalog = std::collections::HashSet::from(["Error".to_string()]);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    let errors: Vec<_> = resolution.errors().collect();
    // Bare and dotted-head misses error once each; the inherited
    // `message` reads/stores (bare and dotted) stay silent.
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    assert!(
        errors
            .iter()
            .all(|e| e.message == "Access of undefined property noSuchProp."),
        "errors: {errors:?}"
    );
}
