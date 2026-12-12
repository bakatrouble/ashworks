//! Expression and statement shapes verified byte-for-byte against the
//! reference `-optimize=false` compile (constructor bodies):
//! assignments in value position (temp spill + reload), `if`/loop/ternary
//! test coercion (`convertb`), the `if` jump only with an else arm, and
//! constructor `this.x` stores (`initproperty`).

use super::emitter_helpers::{emit_src, prop_ops, qname_parts, ruffle_abc};
use abc::{AbcFile, Emitter};

fn ctor_body(src: &str, class: &str) -> Vec<u8> {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let want = format!("{class}/{class}");
    let pool = &file.constant_pool;
    file.method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == want
        })
        .map(|body| body.code.clone())
        .expect("constructor body present")
}

/// Pa: assignment in value position (local, typed local, member), `+`/`=` mixes (reference bytes: 61).
const PA_SRC: &str = r"package {
import flash.display.Sprite;
public class Pa extends Sprite {
public function Pa() {
var x:int = 0;
var y:int = (x = 1);
var z:* = (x = 2) + 3;
trace(x = 4);
var o:Object = {};
var k:* = (o.p = 5);
}
}
}";

const PA_CTOR: &[u8] = &[
    0xd0, 0x30, 0xd0, 0x49, 0x00, 0x24, 0x00, 0x73, 0xd5, 0x24, 0x01, 0x2a, 0x63, 0x06, 0x73, 0xd5,
    0x62, 0x06, 0x08, 0x06, 0x73, 0xd6, 0x24, 0x02, 0x2a, 0x63, 0x06, 0x73, 0xd5, 0x62, 0x06, 0x08,
    0x06, 0x24, 0x03, 0xa0, 0x82, 0xd7, 0x55, 0x00, 0x80, 0x01, 0x63, 0x04, 0x62, 0x04, 0x24, 0x05,
    0x2a, 0x63, 0x06, 0x61, 0x02, 0x62, 0x06, 0x08, 0x06, 0x82, 0x63, 0x05, 0x47,
];

#[test]
fn pa_shapes_ctor_matches_reference() {
    assert_eq!(
        ctor_body(PA_SRC, "Pa"),
        PA_CTOR,
        "Pa shape differs from reference"
    );
}

/// Pb: computed/this/bare stores in value position; constructor `this.f` initializes (reference bytes: 60).
const PB_SRC: &str = r#"package {
import flash.display.Sprite;
public class Pb extends Sprite {
public var f:int;
public function Pb() {
var a:Array = [];
var k:String = "q";
var r:* = (a[k] = 6);
var s:* = (this.f = 7);
var t:* = (f = 8);
}
}
}"#;

const PB_CTOR: &[u8] = &[
    0xd0, 0x30, 0xd0, 0x49, 0x00, 0x56, 0x00, 0x80, 0x01, 0xd5, 0x2c, 0x04, 0x85, 0xd6, 0xd1, 0xd2,
    0x24, 0x06, 0x2a, 0x63, 0x06, 0x61, 0x02, 0x62, 0x06, 0x08, 0x06, 0x82, 0xd7, 0xd0, 0x24, 0x07,
    0x2a, 0x63, 0x06, 0x68, 0x03, 0x62, 0x06, 0x08, 0x06, 0x82, 0x63, 0x04, 0xd0, 0x24, 0x08, 0x2a,
    0x63, 0x06, 0x68, 0x03, 0x62, 0x06, 0x08, 0x06, 0x82, 0x63, 0x05, 0x47,
];

#[test]
fn pb_shapes_ctor_matches_reference() {
    assert_eq!(
        ctor_body(PB_SRC, "Pb"),
        PB_CTOR,
        "Pb shape differs from reference"
    );
}

/// Pe: `if` tests: `convertb` on non-Boolean tests, no jump without else, assignment test (reference bytes: 74).
const PE_SRC: &str = r#"package {
import flash.display.Sprite;
public class Pe extends Sprite {
public function Pe() {
var x:int = 0;
var s:String = "a";
var o:Object = {};
if (x) { trace("1"); }
if (s) { trace("2"); }
if (o) { trace("3"); }
if (x = 1) { trace("4"); }
if (x && s) { trace("5"); }
if (!x) { trace("6"); }
}
}
}"#;

const PE_CTOR: &[u8] = &[
    0xd0, 0x30, 0xd0, 0x49, 0x00, 0x24, 0x00, 0x73, 0xd5, 0x2c, 0x03, 0x85, 0xd6, 0x55, 0x00, 0x80,
    0x01, 0xd7, 0xd1, 0x76, 0x12, 0x00, 0x00, 0x00, 0xd2, 0x76, 0x12, 0x00, 0x00, 0x00, 0xd3, 0x76,
    0x12, 0x00, 0x00, 0x00, 0x24, 0x01, 0x2a, 0x63, 0x04, 0x73, 0xd5, 0x62, 0x04, 0x08, 0x04, 0x76,
    0x12, 0x00, 0x00, 0x00, 0xd1, 0x76, 0x2a, 0x76, 0x12, 0x03, 0x00, 0x00, 0x29, 0xd2, 0x76, 0x12,
    0x00, 0x00, 0x00, 0xd1, 0x96, 0x12, 0x00, 0x00, 0x00, 0x47,
];

#[test]
fn pe_shapes_ctor_matches_reference() {
    assert_eq!(
        ctor_body(PE_SRC, "Pe"),
        PE_CTOR,
        "Pe shape differs from reference"
    );
}

/// Pf: loop and ternary tests: `convertb`, loop back-branch shape (reference bytes: 77).
const PF_SRC: &str = r#"package {
import flash.display.Sprite;
public class Pf extends Sprite {
public function Pf() {
var x:int = 0;
var s:String = "a";
while (x) { x = 0; }
do { x = 1; } while (s);
var q:int = s ? 1 : 2;
for (; x; ) { x = 2; }
}
}
}"#;

const PF_CTOR: &[u8] = &[
    0xd0, 0x30, 0xd0, 0x49, 0x00, 0x24, 0x00, 0x73, 0xd5, 0x2c, 0x03, 0x85, 0xd6, 0x10, 0x05, 0x00,
    0x00, 0x09, 0x24, 0x00, 0x73, 0xd5, 0xd1, 0x76, 0x11, 0xf5, 0xff, 0xff, 0x10, 0x01, 0x00, 0x00,
    0x09, 0x24, 0x01, 0x73, 0xd5, 0xd2, 0x76, 0x11, 0xf5, 0xff, 0xff, 0xd2, 0x76, 0x12, 0x07, 0x00,
    0x00, 0x24, 0x01, 0x73, 0x10, 0x03, 0x00, 0x00, 0x24, 0x02, 0x73, 0x73, 0xd7, 0x10, 0x05, 0x00,
    0x00, 0x09, 0x24, 0x02, 0x73, 0xd5, 0xd1, 0x76, 0x11, 0xf5, 0xff, 0xff, 0x47,
];

#[test]
fn pf_shapes_ctor_matches_reference() {
    assert_eq!(
        ctor_body(PF_SRC, "Pf"),
        PF_CTOR,
        "Pf shape differs from reference"
    );
}

/// Pg: duplicate `var` slots (method-entry default for the redeclared name),
/// unary `+` emitting nothing, and an XML literal built with
/// `findpropstrict; getproperty; construct` (reference bytes: 41).
const PG_SRC: &str = r"package {
import flash.display.Sprite;
public class Pg extends Sprite {
public function Pg() {
var d:int = 1;
var d:int = 2;
var y:int = +3;
var w:int = 0;
var v:int = +w;
var q:XML = <a/>;
}
}
}";

const PG_CTOR: &[u8] = &[
    0xd0, 0x30, 0x24, 0x00, 0xd5, 0xd0, 0x49, 0x00, 0x24, 0x01, 0x73, 0xd5, 0x24, 0x02, 0x73, 0xd5,
    0x24, 0x03, 0x73, 0xd6, 0x24, 0x00, 0x73, 0xd7, 0xd3, 0x73, 0x63, 0x04, 0x5d, 0x01, 0x66, 0x01,
    0x2c, 0x04, 0x42, 0x01, 0x80, 0x01, 0x63, 0x05, 0x47,
];

#[test]
fn pg_shapes_ctor_matches_reference() {
    assert_eq!(
        ctor_body(PG_SRC, "Pg"),
        PG_CTOR,
        "Pg shape differs from reference"
    );
}

/// A named nested function inside a method with an activation is an
/// activation slot: `getscopeobject 1; newfunction; coerce Function;
/// setslot 1` (reference bytes: 18, `as3-w-lintshapes-02`).
const NESTED_SRC: &str = r"package {
import flash.display.Sprite;
public class As3wlintshapes02 extends Sprite {
public function As3wlintshapes02() {
function dup2(a:int, a:int):int { return a; }
trace(dup2(1, 2));
}
}
}";

const NESTED_CTOR: &[u8] = &[
    0xd0, 0x30, 0x57, 0x2a, 0xd5, 0x30, 0xd0, 0x49, 0x00, 0x65, 0x01, 0x40, 0x01, 0x80, 0x02, 0x6d,
    0x01, 0x47,
];

#[test]
fn nested_function_activation_slot_matches_reference() {
    assert_eq!(
        ctor_body(NESTED_SRC, "As3wlintshapes02"),
        NESTED_CTOR,
        "nested function activation slot differs from reference"
    );
}

/// Single-program emission (no sibling `namespace nsA;` unit indexed):
/// an unknown member attribute still resolves as that user namespace
/// (package-internal kind), matching the joint reference compile where
/// the defining unit is present (`NSHelp`/`nsA` shape).
#[test]
fn user_ns_attr_falls_back_when_unindexed() {
    use super::emitter_helpers::emit_src;
    use abc::constant_pool::{C_PACKAGE_INTERNAL_NS, Multiname};
    let src = "package {\npublic class NSHelp {\nnsA function getV():int { return 42; }\n}\n}\n";
    let (bytes, _) = emit_src(src);
    let file = AbcFile::decode(&bytes).expect("decode");
    let pool = &file.pool;
    let text =
        |idx: u32| -> String { String::from_utf8_lossy(&pool.strings[idx as usize]).into_owned() };
    let ns_text = |raw: u32| -> (u8, String) {
        let (kind, name) = pool.namespaces[raw as usize];
        (kind, text(name))
    };
    let found = pool.multinames.iter().any(|mn| match mn {
        Multiname::QName { ns, name } if text(*name) == "getV" => {
            ns_text(*ns) == (C_PACKAGE_INTERNAL_NS, "nsA".to_string())
        }
        _ => false,
    });
    assert!(
        found,
        "getV trait must carry the nsA package-internal namespace: {:?} {:?}",
        pool.namespaces, pool.multinames
    );
}

/// Op names of the (single) class `iinit` body, with property targets
/// resolved (`InitProperty(f)`), for ctor-entry order assertions.
fn iinit_op_names(src: &str) -> Vec<String> {
    use swf::avm2::types::Op as Instruction;
    let (bytes, _) = emit_src(src);
    let file = ruffle_abc(&bytes);
    let mi = file.instances[0].init_method.0;
    let body = file
        .method_bodies
        .iter()
        .find(|b| b.method.0 == mi)
        .expect("iinit body present");
    let pool = &file.constant_pool;
    let mut names = Vec::new();
    let mut r = swf::avm2::read::Reader::new(&body.code);
    while let Ok(insn) = r.read_op() {
        names.push(match insn {
            Instruction::GetLocal { .. } => "GetLocal".to_string(),
            Instruction::PushScope => "PushScope".to_string(),
            Instruction::FindPropStrict { .. } => "FindPropertyStrict".to_string(),
            Instruction::Construct { .. } => "Construct".to_string(),
            Instruction::InitProperty { index } => {
                let local = qname_parts(pool, index).map_or_else(String::new, |(_, _, n)| n);
                format!("InitProperty({local})")
            }
            Instruction::GetProperty { .. } => "GetProperty".to_string(),
            Instruction::ConstructSuper { .. } => "ConstructSuper".to_string(),
            Instruction::ReturnVoid => "ReturnVoid".to_string(),
            _ => "Other".to_string(),
        });
    }
    names
}

fn position(ops: &[String], want: &str) -> usize {
    ops.iter()
        .position(|op| op == want)
        .unwrap_or_else(|| panic!("{want} in {ops:?}"))
}

/// Non-constant field initializers run before the implicit super call in
/// the synthetic (no explicit constructor) iinit, matching the reference
/// `doCtorSetup` order (the `[Bindable]` `_bindingEventDispatcher`
/// initializer relies on this).
#[test]
fn implicit_iinit_field_init_precedes_super() {
    let ops = iinit_op_names(
        "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function getF():Object { return f; }\n}\n}\n",
    );
    assert!(
        position(&ops, "InitProperty(f)") < position(&ops, "ConstructSuper"),
        "field init must precede constructsuper in implicit iinit: {ops:?}"
    );
}

/// Same order for an explicit constructor without `super()`: field
/// initializers hoist before the implicit super call, body follows.
#[test]
fn explicit_iinit_field_init_precedes_implicit_super() {
    let ops = iinit_op_names(
        "package {\npublic class Main {\nprivate var f:Object = new Object();\npublic function Main() { out = f; }\npublic var out:Object;\n}\n}\n",
    );
    assert!(
        position(&ops, "InitProperty(f)") < position(&ops, "ConstructSuper"),
        "field init must precede constructsuper in explicit iinit: {ops:?}"
    );
}

/// A dotted conversion call (`flash.events.IEventDispatcher(this)`, the
/// `[Bindable]` dispatcher initializer) resolves to the qualified
/// multiname (`findpropstrict` + `callproperty`), never a member call
/// on a loaded `flash.events` chain.
#[test]
fn dotted_conversion_call_resolves_qualified() {
    let (bytes, _) = emit_src(
        "package {\npublic class Main {\nprivate var d:Object = new flash.events.EventDispatcher(flash.events.IEventDispatcher(this));\npublic function getD():Object { return d; }\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let ops = prop_ops(&file);
    assert!(
        ops.iter().any(|(o, k, u, n)| o == "call"
            && k == "Package"
            && u == "flash.events"
            && n == "IEventDispatcher"),
        "dotted conversion call missing: {ops:?}"
    );
    assert!(
        !ops.iter().any(|(_, _, _, n)| n == "flash" || n == "events"),
        "dotted conversion call must not load the package chain: {ops:?}"
    );
}

/// `if (this.check())` with `check():Boolean` declared: the call result
/// is typed Boolean, so the test branches without a redundant
/// `convertb` (the synthesized `[Bindable]` setter shape; the extra
/// byte inflated raw unit ABCs by one).
#[test]
fn this_boolean_call_test_has_no_convertb() {
    use swf::avm2::types::Op as Instruction;
    let prog = asc_frontend::parser::parse(
        "package {\npublic class Main {\npublic function check(s:String):Boolean { return s != null; }\npublic function run():void { if (this.check(\"x\")) { trace(1); } }\npublic function Main() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/run"
        })
        .expect("run body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut saw_convertb = false;
    while let Ok(insn) = r.read_op() {
        if matches!(insn, Instruction::ConvertB) {
            saw_convertb = true;
        }
    }
    assert!(
        !saw_convertb,
        "Boolean-typed this-call test must not emit convertb"
    );
}
