//! Java-derived builder/slot semantics (builder-probe + slot-probe +
//! util-probe adaptation).
//!
//! Java references (`modules/asc/src/java/macromedia/asc/...`):
//! - `embedding/avmplus/{InstanceBuilder,ClassBuilder,PackageBuilder,
//!   GlobalBuilder}`: instance slots, class (static) slots, package
//!   variables and global functions are built by separate builders
//!   (`ExplicitVar`/`ExplicitGet`/`ExplicitSet`/`ExplicitCall` in
//!   single-namespace and `Namespaces` forms; `Variable`/`Method` on
//!   each builder). The same name may therefore live in the package
//!   scope and in a class scope at once.
//! - `semantics/Slot`: overload `dispatch` by argument types and
//!   `implicit`/`implies` call/construct indices.
//! - `semantics/TypeValue`: `getPrintableName` and parameterized
//!   types (`Vector.<int>` resolves through
//!   `instantiateParameterizedType`).
//! - `semantics/ObjectValue`/`ObjectValueWrapper`: name lookup walks
//!   the base-object chain (protected-qualifier walk).
//! - `util/{Names,Multinames}`: `exist`/`get`/`containsKey` over
//!   namespace-qualified name tables, `putAll` merging.
//!
//! Rust equivalents are the resolver's package symbol tables
//! (`PackageSymbols` members/functions/variables), the typed
//! lowering (`Lowering` vars/calls), and `type_lattice`. The Java
//! slot-machine itself (`Slot.dispatch` overload tables, implicit
//! indices, `VariableSlot` decl styles, `ObjectValueWrapper`
//! delegation, `ContextStatics` AVM1/AVM2 switching, `Names`/
//! `Multinames` map internals, `ByteList`, number-constant value
//! objects) has no direct Rust API — recorded in
//! `docs/workflow/probe-adaptation.md`. Number-literal classification
//! lives in the `abc` emitter and is tested there.

use asc_parser::ast::StmtKind;
use asc_parser::parser::parse;
use asc_semantics::semantics::{Resolution, Resolver};
use asc_semantics::typed::{CallKind, Lowering};

fn resolve_files(files: &[(&str, &str)]) -> Resolution {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        resolver.add_source(path, &parse(src).expect("fixture parses"));
    }
    resolver.finish()
}

fn lowering_of(src: &str) -> Lowering {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.lowering(None, None)
}

#[test]
fn builder_member_census_covers_every_decl_style() {
    // InstanceBuilder + ClassBuilder ExplicitVar/Get/Set/Call census:
    // private/protected/internal/public instance slots, a static
    // slot and static const (class builder), accessors (ExplicitGet/
    // ExplicitSet), and a method with a rest + default parameter.
    let resolution = resolve_files(&[(
        "Foo.as",
        r"
            package demo {
                public class Foo {
                    private var _priv:int = 0;
                    protected var _prot:int = 0;
                    internal var _int:int = 0;
                    public var pub:int = 0;
                    public static var stat:int = 0;
                    public static const KONST:int = 7;
                    public function get val():int { return _priv; }
                    public function set val(v:int):void { _priv = v; }
                    public function m(a:int = 3, ...rest):void {
                        _priv = _prot + _int + pub + stat + KONST + this.val;
                    }
                }
            }
        ",
    )]);
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    let foo = &resolution.packages["demo"].classes["Foo"];
    for member in ["_priv", "_prot", "_int", "pub", "stat", "KONST", "val", "m"] {
        assert!(foo.members.contains_key(member), "member {member} missing");
    }
}

#[test]
fn package_class_and_global_scopes_coexist() {
    // PackageBuilder.Variable and InstanceBuilder.ExplicitVar are
    // separate builders: a package-level `x` and a class member `x`
    // do not collide.
    let resolution = resolve_files(&[(
        "C.as",
        r"
            package demo {
                var shared:int = 1;
                function pkgFn():void {}
                public class C {
                    public var shared:int = 2;
                    public function m():void { shared = shared + 1; }
                }
            }
        ",
    )]);
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    let pkg = &resolution.packages["demo"];
    assert!(pkg.variables.contains_key("shared"), "package var present");
    assert!(pkg.functions.contains_key("pkgFn"), "package fn present");
    assert!(pkg.classes["C"].members.contains_key("shared"));

    // GlobalBuilder analog: script-level (no package wrapper) code
    // resolves its own globals without diagnostics. (The finished
    // `Resolution` exposes no global-scope package table to census —
    // recorded gap in docs/workflow/probe-adaptation.md.)
    let resolution = resolve_files(&[(
        "G.as",
        r"
            var gvar:int = 1;
            function gfn():void { gvar = gvar + 1; }
            gfn();
        ",
    )]);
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
fn inherited_member_resolves_across_files() {
    // ObjectValue protected-qualifier base walk: the subclass lives
    // in a second file; its unqualified use of the inherited
    // protected slot resolves through the base object.
    let base = r"
        package demo {
            public class Base {
                protected var inherited:int = 0;
                protected function helper():void { inherited = 1; }
            }
        }
    ";
    // (A bare cross-file inherited *method* call is a recorded gap:
    // method checks trust only the use's own file, so `helper()`
    // errors "possibly undefined method" — see probe-adaptation.md.
    // The inherited slot read/write below is the base-walk arm.)
    let sub = r"
        package demo {
            public class Sub extends Base {
                public function tick():void {
                    inherited = inherited + 1;
                    this.helper();
                }
            }
        }
    ";
    let resolution = resolve_files(&[("Base.as", base), ("Sub.as", sub)]);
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
    let sub_info = &resolution.packages["demo"].classes["Sub"];
    assert_eq!(
        sub_info
            .base
            .as_ref()
            .map(asc_parser::ast::TypeRef::head)
            .as_deref(),
        Some("Base")
    );
}

#[test]
fn static_call_lowering_carries_class_receiver() {
    // ClassBuilder ExplicitCall analog: a call through the class
    // name lowers with that class as the static receiver, distinct
    // from a typed-variable receiver and a bare call.
    let lowering = lowering_of(
        r"
            package demo {
                public class Foo {
                    public static function stat():void {}
                    public function inst():void {}
                    public function run():void {
                        Foo.stat();
                        this.inst();
                    }
                }
            }
        ",
    );
    let call = |name: &str| {
        lowering
            .calls
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("call {name}"))
    };
    assert_eq!(call("stat").kind, CallKind::Method);
    assert_eq!(call("stat").receiver_static.as_deref(), Some("Foo"));
    assert_eq!(call("inst").kind, CallKind::Method);
    assert_eq!(call("inst").receiver_static.as_deref(), Some("Foo"));
}

#[test]
fn parameterized_types_keep_apply_form_on_bindings() {
    // TypeValue parameterized form: `Vector.<int>` (and nested
    // `Vector.<Vector.<int>>`) keep their type arguments on the
    // binding's type expression, printed in apply form. (The typed
    // lowering's declared/flow strings currently drop the arguments
    // — recorded gap in docs/workflow/probe-adaptation.md.)
    let program = parse(
        r"
            function f():void {
                var plain:Vector.<int> = new Vector.<int>([1]);
                var nested:Vector.<Vector.<int>>;
            }
        ",
    )
    .expect("fixture parses");
    let StmtKind::Function(f) = &program.statements[0].kind else {
        panic!("expected function");
    };
    let body = f.body.as_ref().expect("body");
    let ty_of = |index: usize| {
        let StmtKind::Var(def) = &body[index].kind else {
            panic!("expected var at {index}");
        };
        def.bindings[0]
            .ty
            .as_ref()
            .expect("typed binding")
            .qualified()
    };
    assert_eq!(ty_of(0), "Vector.<int>");
    assert_eq!(ty_of(1), "Vector.<Vector.<int>>");
    // And the parameterized construction resolves cleanly.
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let resolution = resolver.finish();
    assert!(resolution.errors().next().is_none());
    assert!(resolution.warnings().next().is_none());
}

#[test]
fn cyclic_hierarchy_resolution_terminates() {
    // `InterfaceWalker` (ported in `inherit_views.rs`) queued
    // base/interface edges without a visited check, so resolving
    // a cyclic hierarchy with members looped forever. The
    // reference never walks such a hierarchy (its circular check
    // aborts first, `FlowAnalyzer.java:2860-2882`); this resolver
    // runs unconditionally, so it must terminate on its own.
    for src in [
        "class A extends A { var x = 1; function m() { return this.x; } }",
        "interface I extends I { function m(); }",
        "class B extends C implements I {}\ninterface I extends D {}\nclass C extends B {}\nclass D {}",
    ] {
        let resolution = resolve_files(&[("Cyc.as", src)]);
        let _ = resolution.diagnostics.len();
    }
}
