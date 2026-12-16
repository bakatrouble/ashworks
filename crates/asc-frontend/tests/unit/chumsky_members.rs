//! Chumsky-spike member-declaration harness (feature
//! `chumsky-spike` only): class/interface member forms and
//! member-level recovery first-diagnostic parity against the
//! production parser.

use super::chumsky_spike::{prod_unit_shape, spike_unit_shape};
use asc_frontend::ast::Stmt;
use asc_frontend::parser::parse_all_handwritten as parse_all;

#[test]
fn spike_member_decls_match_production() {
    // Valid member forms: class/interface members with every
    // attribute combination, getters/setters, metadata, qualifier
    // attrs, native/semicolon bodies, interface init blocks.
    let cases = [
        "package { public class C { public static var x:int; private const Y:int = 3; protected var a:int, b:String = \"s\"; } }",
        "package { public class C { public static function get v():int { return 0; } public override function set v(x:int):void {} final function m():void {} } }",
        "package { public class C { public native function n():void; } }",
        "package { public class C { [Bindable] public var x:int; [Event(name=\"x\", type=\"E\")] public static function go():void {} } }",
        "package { public class C { public function C(a:int = 1) {} } }",
        "package { public interface I { function m():void; function get v():int; function set v(x:int):void; { var z:int; } } }",
        "package { public interface I extends A, B { function m():void; } public class C extends A implements I, J { } }",
        "package { namespace ns; public class C { ns function m():void {} ns var x:int; } }",
        "package { public class C { namespace foo; } }",
        "package { public class C { public function m():void; } }",
        "package { public class C { public function get():int { return 1; } } }",
        "package { public class C { override protected function m():void {} public static const K:int = 1, L:int = 2; } }",
        "package { public interface I { static function m():void; } }",
        "package { public class C { x = 1; } }",
        "package { dynamic public class C { } }",
        "package { public class C { public var x:int } }",
        "package { public interface I { function m():void } }",
        "package { public interface I { {} function m():void; } }",
        "package { public class C { public public var x:int; } }",
    ];
    for src in cases {
        assert_eq!(
            spike_unit_shape(src),
            prod_unit_shape(src),
            "member shape mismatch for {src:?}"
        );
    }
}

#[test]
fn spike_member_recovery_first_diag_matches_production() {
    // Broken members: production's committed first diagnostic (in
    // `parse_all` recovery mode) must be the spike's first
    // diagnostic — param names, committed types/operands, the
    // definition-keyword check, and interface member recovery.
    let cases = [
        "package { public class C { static get x():int { return 0; } } }",
        "package { public class C { get y():int { return 0; } } }",
        "package { public class C { public garbage; } }",
        "package { public class C { public function () {} } }",
        "package { public class C { public function m( { } public var x:int; } }",
        "package { public class C { public var x:; public var y:int; } }",
        "package { public class C { function m():void { var q:int = ; } public var y:int; } }",
        "package { public class C extends { } }",
        "package { public class C { function m(x:int = ):void {} } }",
        "package { public class C { function m(x:):void {} } }",
        "package { public class C { garbage tokens here; public var y:int; } }",
        "package { public class C { public var x:int;",
        "package { public interface I { function m(; function n():void; } }",
        "package { public interface I { var x:int; } }",
        "package { public interface I { function m():void; garbage; function n():void; } }",
        "package { public interface I { public garbage; } }",
    ];
    for src in cases {
        let prod_errors = parse_all(src).expect_err("production must reject");
        let spike_errors = asc_frontend::parser::chumsky_spike::parse_unit(src).1;
        assert_eq!(
            (
                spike_errors[0].line,
                spike_errors[0].column,
                spike_errors[0].message.as_str()
            ),
            (
                prod_errors[0].line,
                prod_errors[0].column,
                prod_errors[0].message.as_str()
            ),
            "member recovery first diag mismatch for {src:?}: spike {spike_errors:?} prod {prod_errors:?}"
        );
    }
    // Recovery still reaches the good member after a broken one.
    let (prog, _) = asc_frontend::parser::chumsky_spike::parse_unit(
        "package { public class C { public var x:; public var y:int; } }",
    );
    let prog = prog.expect("recovered unit");
    let asc_frontend::ast::PackageItem::Stmt(stmt) = &prog.packages[0].items[0] else {
        panic!("expected class stmt");
    };
    let Stmt::Class(class) = &**stmt else {
        panic!("expected class");
    };
    assert!(
        class
            .members
            .iter()
            .any(|m| matches!(m, Stmt::Var(def) if def.bindings.iter().any(|b| b.name == "y"))),
        "good member after broken var must survive: {:?}",
        class.members
    );
    let (prog, _) = asc_frontend::parser::chumsky_spike::parse_unit(
        "package { public interface I { function m():void; garbage; function n():void; } }",
    );
    let prog = prog.expect("recovered unit");
    let asc_frontend::ast::PackageItem::Stmt(stmt) = &prog.packages[0].items[0] else {
        panic!("expected interface stmt");
    };
    let Stmt::Interface(iface) = &**stmt else {
        panic!("expected interface");
    };
    assert!(
        iface.members.iter().any(|m| matches!(
            m,
            asc_frontend::ast::InterfaceMember::Method { name: Some(n), .. } if n == "n"
        )),
        "good interface method after garbage must survive: {:?}",
        iface.members
    );
}

#[test]
fn spike_bad_parameter_type_recovers_at_closing_paren() {
    let src = "package { public class C { function add(a:int, b:in[t = 2):int { return 1; } } }";
    let expected = parse_all(src).expect_err("handwritten parser rejects input");
    let (_, errors) = asc_frontend::parser::chumsky_spike::parse_unit(src);
    assert_eq!(errors, expected);
}
