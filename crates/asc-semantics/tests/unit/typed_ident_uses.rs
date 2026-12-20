//! Per-point declared-type ident facts (FLEX-341 S1): declared-only
//! rule — parameters, most-recent preceding declaration, no flow
//! narrowing from assignments, catch/captured/member sites.

use asc_parser::parser::parse;
use asc_semantics::semantics::Resolver;
use asc_semantics::typed::{IdentSite, IdentUse, Lowering};

fn lowering_of(src: &str) -> Lowering {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.lowering(None, None)
}

fn uses_named<'a>(lowering: &'a Lowering, name: &str) -> Vec<&'a IdentUse> {
    lowering
        .ident_uses
        .iter()
        .filter(|u| u.name == name)
        .collect()
}

fn declared_head(use_: &IdentUse) -> Option<String> {
    use_.declared
        .as_ref()
        .map(asc_parser::ast::TypeRef::qualified)
}

fn per_point_lowering() -> Lowering {
    lowering_of(
        "package p { public class T { public function m(a:String):void {\n\
             var w:Widget; w.paint();\n\
             var u = new Widget(); u.paint();\n\
             a.length;\n\
             var w2:String; var w2; w2.x;\n\
         } } }",
    )
}

#[test]
fn declared_only_per_point_rule() {
    let lowering = per_point_lowering();
    let w = uses_named(&lowering, "w");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(declared_head(w[0]).as_deref(), Some("Widget"));
    assert_eq!(w[0].site, IdentSite::Local);
    assert!(w[0].binding.is_some());

    let a = uses_named(&lowering, "a");
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(declared_head(a[0]).as_deref(), Some("String"));
    assert_eq!(a[0].site, IdentSite::Param);
}

#[test]
fn untyped_decls_seed_and_clear_nothing() {
    let lowering = per_point_lowering();
    // No flow narrowing and no entry for untyped declarations:
    // `new Widget()` assignment never types `u`, and the untyped
    // binding itself seeds/inserts nothing.
    let u = uses_named(&lowering, "u");
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(declared_head(u[0]), None);
    assert_eq!(u[0].site, IdentSite::None);
    assert_eq!(u[0].binding, None);

    // An untyped redeclaration never clears the typed entry
    // (emitter seeding: only non-`*` annotations insert).
    let w2 = uses_named(&lowering, "w2");
    assert_eq!(w2.len(), 1, "{w2:?}");
    assert_eq!(declared_head(w2[0]).as_deref(), Some("String"));
    assert_eq!(w2[0].site, IdentSite::Local);
    assert!(w2[0].binding.is_some());
}

#[test]
fn use_before_decl_and_catch_sites() {
    let lowering = lowering_of(
        "function f():void {\n\
             x.go();\n\
             var x:Widget;\n\
             try { boom(); } catch (e:Err) { e.go(); }\n\
         }",
    );
    // The try makes this an activation frame: slot seeds make the
    // first-declared type visible from frame entry.
    let x = uses_named(&lowering, "x");
    assert_eq!(x.len(), 1, "{x:?}");
    assert_eq!(declared_head(x[0]).as_deref(), Some("Widget"));
    assert_eq!(x[0].site, IdentSite::Activation);
    assert!(x[0].binding.is_some());

    // Catch parameters are seeded like parameters (FLEX-342).
    let e = uses_named(&lowering, "e");
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(declared_head(e[0]).as_deref(), Some("Err"));
    assert_eq!(e[0].site, IdentSite::Catch);
    assert!(e[0].binding.is_some());
}

#[test]
fn catch_shadow_and_restore() {
    // An untyped catch parameter shadows the same-name local inside
    // the handler; the local's type is restored after it.
    let lowering = lowering_of(
        "function f():void {\n\
             var e:String;\n\
             try { boom(); } catch (e) { e.go(); }\n\
             e.toUpperCase();\n\
         }",
    );
    let e = uses_named(&lowering, "e");
    assert_eq!(e.len(), 2, "{e:?}");
    assert_eq!(declared_head(e[0]), None);
    assert_eq!(e[0].site, IdentSite::Catch);
    assert!(e[0].binding.is_some());
    assert_eq!(declared_head(e[1]).as_deref(), Some("String"));
    assert_eq!(e[1].site, IdentSite::Activation);
}

#[test]
fn catch_captured_in_nested_fn() {
    let lowering = lowering_of(
        "function f():void {\n\
             try { boom(); } catch (e:Err) {\n\
                 var g = function():void { e.go(); };\n\
             }\n\
         }",
    );
    let e = uses_named(&lowering, "e");
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(declared_head(e[0]).as_deref(), Some("Err"));
    assert_eq!(e[0].site, IdentSite::Captured);
}

#[test]
fn captured_and_member_sites() {
    let lowering = lowering_of(
        "package p { public class T {\n\
             public var field:Widget;\n\
             public function m():void {\n\
                 var cap:Gadget;\n\
                 var f = function():void { cap.go(); field.go(); };\n\
             }\n\
         } }",
    );
    let cap = uses_named(&lowering, "cap");
    assert_eq!(cap.len(), 1, "{cap:?}");
    assert_eq!(declared_head(cap[0]).as_deref(), Some("Gadget"));
    assert_eq!(cap[0].site, IdentSite::Captured);

    let field = uses_named(&lowering, "field");
    assert_eq!(field.len(), 1, "{field:?}");
    assert_eq!(declared_head(field[0]).as_deref(), Some("Widget"));
    assert_eq!(field[0].site, IdentSite::Member);
    assert!(field[0].binding.is_some());
}

#[test]
fn hoisted_seed_visible_before_decl() {
    let lowering = lowering_of("function f():void { w.paint(); var w:Widget; }");
    let w = uses_named(&lowering, "w");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(declared_head(w[0]).as_deref(), Some("Widget"));
    assert_eq!(w[0].site, IdentSite::Local);
    assert!(w[0].binding.is_some());
}

#[test]
fn script_vars_are_seeded() {
    // FLEX-343: typed script vars seed the script frame, so $init
    // uses read the declared type at the Local site.
    let lowering = lowering_of("var top:Widget;\ntop.go();");
    let top = uses_named(&lowering, "top");
    assert_eq!(top.len(), 1, "{top:?}");
    assert_eq!(declared_head(top[0]).as_deref(), Some("Widget"));
    assert_eq!(top[0].site, IdentSite::Local);
    assert!(top[0].binding.is_some());
}

#[test]
fn script_untyped_first_redeclare() {
    let lowering = lowering_of("var top; top.go(); var top:Widget; top.go();");
    let top = uses_named(&lowering, "top");
    assert_eq!(top.len(), 2, "{top:?}");
    for use_ in &top {
        assert_eq!(declared_head(use_).as_deref(), Some("Widget"));
        assert_eq!(use_.site, IdentSite::Local);
    }
}

#[test]
fn untyped_first_redeclare_adopts_typed_seed() {
    // FLEX-344 slot-global final typeref: uses before, between and
    // after the declarations all read the first non-null typeref.
    let lowering =
        lowering_of("function f():void { w.paint(); var w; w.paint(); var w:Widget; w.paint(); }");
    let w = uses_named(&lowering, "w");
    assert_eq!(w.len(), 3, "{w:?}");
    for use_ in &w {
        assert_eq!(declared_head(use_).as_deref(), Some("Widget"));
        assert_eq!(use_.site, IdentSite::Local);
    }
}

#[test]
fn untyped_first_redeclare_activation_and_captured() {
    let lowering = lowering_of(
        "function f():void {\n\
             var g = function():void { w.paint(); };\n\
             var w; var w:Widget; w.paint(); g();\n\
         }",
    );
    let w = uses_named(&lowering, "w");
    assert_eq!(w.len(), 2, "{w:?}");
    // Captured use (nested fn defined before the typed declaration)
    // and the direct activation-slot use both read the final typeref.
    assert_eq!(declared_head(w[0]).as_deref(), Some("Widget"));
    assert_eq!(w[0].site, IdentSite::Captured);
    assert_eq!(declared_head(w[1]).as_deref(), Some("Widget"));
    assert_eq!(w[1].site, IdentSite::Activation);
}

#[test]
fn untyped_param_adopts_typed_var() {
    let lowering = lowering_of("function f(w):void { w.paint(); var w:Widget; w.paint(); }");
    let w = uses_named(&lowering, "w");
    assert_eq!(w.len(), 2, "{w:?}");
    for use_ in &w {
        assert_eq!(declared_head(use_).as_deref(), Some("Widget"));
    }
}

#[test]
fn activation_frame_var_site() {
    let lowering = lowering_of(
        "function f():void {\n\
             var inner = function():void {};\n\
             var v:Widget;\n\
             v.go();\n\
         }",
    );
    let v = uses_named(&lowering, "v");
    assert_eq!(v.len(), 1, "{v:?}");
    assert_eq!(declared_head(v[0]).as_deref(), Some("Widget"));
    assert_eq!(v[0].site, IdentSite::Activation);
}
