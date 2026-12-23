//! Expression and statement shapes of constructor bodies on synthetic
//! source: assignments in value position (temp spill + reload), `if`/loop/
//! ternary test coercion (`convertb`), constructor field stores
//! (`initproperty`), duplicate var slots, and activation slots. The
//! assertions are on op shapes, not on a frozen reference byte dump.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Op;

fn ctor_body(src: &str, class: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip emitted ABC");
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

/// Stable op-kind names (Debug variant names, operands ignored) for
/// reference-derived codegen-shape assertions on synthetic input.
fn op_kinds(code: &[u8]) -> Vec<String> {
    debug_ops(code)
        .iter()
        .map(|debug| {
            debug
                .split(|c: char| !c.is_alphanumeric())
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// Full Debug op strings, retaining the register/slot operands.
fn debug_ops(code: &[u8]) -> Vec<String> {
    let mut reader = swf::avm2::read::Reader::new(code);
    let mut out = Vec::new();
    while let Ok(op) = reader.read_op() {
        out.push(format!("{op:?}"));
    }
    out
}

/// Register/slot operand of a `SetLocal`/`GetLocal`/`Kill`/`SetSlot` op.
fn slot_of(op: &str) -> Option<u32> {
    let mut parts = op.split_whitespace();
    if !matches!(parts.next()?, "SetLocal" | "GetLocal" | "Kill" | "SetSlot") {
        return None;
    }
    parts.nth(2)?.trim_end_matches('}').parse().ok()
}

/// Assignment-in-value-position rule: every `dup` spills into a temp
/// register, the temp is reloaded, then killed before the next statement.
fn each_spill_is_reloaded_and_killed(code: &[u8]) -> bool {
    let ops = debug_ops(code);
    for (i, op) in ops.iter().enumerate() {
        if op != "Dup" {
            continue;
        }
        // A `dup` followed by `convertb` is a short-circuit boolean
        // duplicate, not an assignment-value spill.
        let Some(slot) = ops
            .get(i + 1)
            .filter(|next| next.starts_with("SetLocal"))
            .and_then(|next| slot_of(next))
        else {
            continue;
        };
        let (mut reloaded, mut killed) = (false, false);
        for later in ops.iter().skip(i + 2) {
            if later == "Dup" {
                break;
            }
            if later.starts_with("GetLocal") && slot_of(later) == Some(slot) {
                reloaded = true;
            }
            if later.starts_with("Kill") && slot_of(later) == Some(slot) {
                killed = true;
            }
        }
        if !(reloaded && killed) {
            return false;
        }
    }
    true
}

/// Pa: assignment in value position (local, typed local, member), `+`/`=` mixes.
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

/// Assignment used as a value spills through a temp register (dup/setlocal),
/// reloads it, and kills it before the next statement; mixed `+`/`=` coerces
/// the result to `any`.
#[test]
fn pa_assignment_in_value_position_spills_to_a_temp() {
    let code = ctor_body(PA_SRC, "Pa");
    let ops = op_kinds(&code);
    assert_eq!(
        &ops[..4],
        ["GetLocal", "PushScope", "GetLocal", "ConstructSuper"],
        "constructor prologue: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op == "Dup"),
        "assignment in value position must spill: {ops:?}"
    );
    assert!(
        each_spill_is_reloaded_and_killed(&code),
        "spill temp must be reloaded and killed: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op == "Add") && ops.iter().any(|op| op == "CoerceA"),
        "mixed +/= result coerces to any: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Pb: computed/this/bare stores in value position; constructor `this.f` initializes.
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

/// Computed member stores use `setproperty`, `this.f` field initializers use
/// `initproperty`, and every value-position store still spills through a
/// temp that is reloaded and killed.
#[test]
fn pb_member_and_field_stores_use_temp_and_initproperty() {
    let code = ctor_body(PB_SRC, "Pb");
    let ops = op_kinds(&code);
    assert!(
        each_spill_is_reloaded_and_killed(&code),
        "value-position store temp must be reloaded and killed: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op == "SetProperty"),
        "computed member store uses setproperty: {ops:?}"
    );
    assert!(
        ops.iter().filter(|op| *op == "InitProperty").count() >= 2,
        "this.f stores use initproperty: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Pe: `if` tests on int/String/Object/assignment/`&&`/`!`.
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

/// Every `if` branch tests a boolean value: non-Boolean tests are coerced
/// with `convertb` (and `!` negates before branching). An assignment used
/// as the test still goes through the temp spill rule.
#[test]
fn pe_if_tests_boolean_coerce_before_branching() {
    let code = ctor_body(PE_SRC, "Pe");
    let ops = op_kinds(&code);
    let branches: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| matches!(op.as_str(), "IfFalse" | "IfTrue"))
        .map(|(i, _)| i)
        .collect();
    assert!(branches.len() >= 6, "one branch per if: {ops:?}");
    for i in branches {
        assert!(
            i > 0 && matches!(ops[i - 1].as_str(), "ConvertB" | "Not"),
            "if test must be boolean-coerced before branch {i}: {ops:?}"
        );
    }
    assert!(
        each_spill_is_reloaded_and_killed(&code),
        "assignment-as-test spills through a temp: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Pf: loop and ternary tests.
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

/// Loop tests are boolean-coerced and branch backwards (`iftrue` with a
/// negative offset); a ternary emits a conditional jump over the alternate
/// arm (`pushbyte; converti; jump; pushbyte`).
#[test]
fn pf_loop_tests_coerce_and_ternary_jumps_over_alternate_arm() {
    let code = ctor_body(PF_SRC, "Pf");
    let ops = op_kinds(&code);
    let backs = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| *op == "IfTrue")
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert!(backs.len() >= 3, "while/do/for back-branches: {ops:?}");
    for i in backs {
        assert_eq!(
            ops.get(i.wrapping_sub(1)).map(String::as_str),
            Some("ConvertB"),
            "loop test must be boolean-coerced: {ops:?}"
        );
    }
    assert!(
        ops.windows(4)
            .any(|w| w == ["PushByte", "ConvertI", "Jump", "PushByte"]),
        "ternary must jump over the alternate arm: {ops:?}"
    );
    // Verify the loop branches really step backwards (negative offsets).
    let mut reader = swf::avm2::read::Reader::new(&code);
    let mut backward = 0usize;
    while let Ok(op) = reader.read_op() {
        if let Op::IfTrue { offset } = op
            && offset < 0
        {
            backward += 1;
        }
    }
    assert!(backward >= 3, "loop branches step backwards: {ops:?}");
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Pg: duplicate `var` slots, unary `+`, XML literal.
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

/// A redeclared slot gets its method-entry default before the implicit
/// super call; unary `+` on an int emits no numeric conversion; an XML
/// literal is built with `findpropstrict; getproperty; construct`.
#[test]
fn pg_duplicate_slot_unary_plus_and_xml_literal_shape() {
    let ops = op_kinds(&ctor_body(PG_SRC, "Pg"));
    let entry_default = ops
        .iter()
        .position(|op| op == "SetLocal")
        .expect("entry default for redeclared slot");
    let super_call = ops
        .iter()
        .position(|op| op == "ConstructSuper")
        .expect("implicit super call");
    assert!(
        entry_default < super_call,
        "redeclared slot default must precede super: {ops:?}"
    );
    assert!(
        !ops.iter().any(|op| op == "ConvertD"),
        "unary + on an int must not convert: {ops:?}"
    );
    assert!(
        ops.windows(4)
            .any(|w| w == ["FindPropStrict", "GetProperty", "PushString", "Construct"]),
        "XML literal uses findpropstrict/getproperty/construct: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}

/// Synthetic nested named function with duplicate parameter names.
const NESTED_SRC: &str = r"package {
import flash.display.Sprite;
public class NestedFnShape extends Sprite {
public function NestedFnShape() {
function dup2(a:int, a:int):int { return a; }
trace(dup2(1, 2));
}
}
}";

/// A named nested function inside a method with an activation is stored in
/// an activation slot: `getscopeobject; newfunction; coerce; setslot` —
/// not as a property on the activation object.
#[test]
fn nested_function_uses_activation_slot() {
    let ops = op_kinds(&ctor_body(NESTED_SRC, "NestedFnShape"));
    assert_eq!(
        &ops[..4],
        ["GetLocal", "PushScope", "NewActivation", "Dup"],
        "activation prologue: {ops:?}"
    );
    assert!(
        ops.windows(4)
            .any(|w| w == ["GetScopeObject", "NewFunction", "Coerce", "SetSlot"]),
        "nested function stored via getscopeobject/newfunction/coerce/setslot: {ops:?}"
    );
    assert!(
        !ops.iter().any(|op| op == "SetProperty"),
        "nested function is a slot, not a property: {ops:?}"
    );
    assert_eq!(ops.last().map(String::as_str), Some("ReturnVoid"));
}
