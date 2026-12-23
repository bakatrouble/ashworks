//! Activation slots, captured variables, unary-plus conversion, E4X
//! filter lowering and static-const initialization, verified against
//! reference-compiled bytecode shapes (opcode sequences and body
//! traits, not full byte equality).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::AbcFile;
use swf::avm2::types::MethodBody;
use swf::avm2::types::Multiname;
use swf::avm2::types::TraitKind;

fn emit_debug(src: &str) -> AbcFile {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    ruffle_abc(&bytes)
}

fn body_by_debug<'a>(file: &'a AbcFile, want: &str) -> &'a MethodBody {
    let pool = &file.constant_pool;
    file.method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == want
        })
        .expect("body present")
}

fn contains_seq(code: &[u8], seq: &[u8]) -> bool {
    code.windows(seq.len()).any(|w| w == seq)
}

const ACT_SRC: &str = r"package {
public class Act {
public function m(p:int):int {
var f:Function = function():int { return p; };
var v:int = p + 1;
return v + f();
}
}
}";

#[test]
fn activation_slots_traits_and_param_copy() {
    let file = emit_debug(ACT_SRC);
    // Debug name for a plain method is `{Class}/{method}`.
    let body = body_by_debug(&file, "Act/m");
    // Slots: p=1 (param), f=2, v=3 — one slot trait each, in order.
    let slots: Vec<u32> = body
        .traits
        .iter()
        .filter_map(|t| match t.kind {
            TraitKind::Slot { slot_id, .. } => Some(slot_id),
            _ => None,
        })
        .collect();
    assert_eq!(slots, vec![1, 2, 3], "activation slot traits");
    // Registers: this + param + activation temp only.
    assert_eq!(body.num_locals, 3);
    // NewActivation prologue and the param copy (`getscopeobject 1;
    // getlocal 1; setslot 1`), slot loads via getscopeobject+getslot.
    assert!(contains_seq(&body.code, &[0x57]), "newactivation");
    assert!(contains_seq(&body.code, &[0x65, 0x01, 0xd1]), "param copy");
    assert!(contains_seq(&body.code, &[0x65, 0x01, 0x6c]), "slot load");
    // The nested closure reads `p` through the scope chain
    // (`findpropstrict` + `getproperty`, fused to `getlex` downstream).
    let inner = file
        .method_bodies
        .iter()
        .find(|b| b.traits.is_empty() && b.code.contains(&0x5d))
        .expect("closure body with captured load");
    assert!(
        contains_seq(&inner.code, &[0x5d]),
        "captured findpropstrict load"
    );
    assert!(inner.code.contains(&0x66), "captured getproperty load");
}

const UPLUS_STAR_SRC: &str = r"package {
import flash.display.Sprite;
public class UpS extends Sprite {
public function UpS() {
var w:* = 3;
var r:* = +w;
this.fs = r;
}
public var fs:*;
}
}";

const UPLUS_INT_SRC: &str = r"package {
import flash.display.Sprite;
public class UpI extends Sprite {
public function UpI() {
var w:int = 3;
var r:* = +w;
this.fs = r;
}
public var fs:*;
}
}";

#[test]
fn unary_plus_converts_non_int_operands() {
    let star = emit_debug(UPLUS_STAR_SRC);
    let body = body_by_debug(&star, "UpS/UpS");
    assert!(body.code.contains(&0x75), "convert_d for * operand");
    let int = emit_debug(UPLUS_INT_SRC);
    let body = body_by_debug(&int, "UpI/UpI");
    assert!(!body.code.contains(&0x75), "no convert_d for int operand");
}

const FILTER_SRC: &str = r#"package {
import flash.display.Sprite;
public class Filt extends Sprite {
public function Filt() {
var x:XML = <a><b>3</b><b>7</b></a>;
var f:XMLList = x.b.(text() == "7");
this.fs = f;
}
public var fs:*;
}
}"#;

#[test]
fn e4x_filter_loop_shape() {
    let file = emit_debug(FILTER_SRC);
    let body = body_by_debug(&file, "Filt/Filt");
    // checkfilter, pushwith (predicate scope), nextvalue, hasnext2.
    for op in [0x78u8, 0x1c, 0x23, 0x32] {
        assert!(body.code.contains(&op), "filter opcode {op:#x}");
    }
    // Late-name store target exists with a multi-namespace set.
    let late = file.constant_pool.multinames.iter().any(|mn| {
        matches!(mn, Multiname::MultinameL { namespace_set }
            if file.constant_pool.namespace_sets
                .get((namespace_set.0 as usize).saturating_sub(1))
                .is_some_and(|s| s.len() > 1))
    });
    assert!(late, "scope-set MultinameL in pool");
}

const STATIC_SRC: &str = r#"package {
public class Stat {
public static const S:String = "s";
public static var V:int = 3;
public function Stat() {}
}
}"#;

#[test]
fn static_const_uses_initproperty() {
    let file = emit_debug(STATIC_SRC);
    let codes: Vec<&[u8]> = file
        .method_bodies
        .iter()
        .map(|b| b.code.as_slice())
        .collect();
    // initproperty (0x68) for the const slot, setproperty (0x61) for the var.
    assert!(
        codes.iter().any(|c| c.contains(&0x68)),
        "initproperty present"
    );
    assert!(
        codes.iter().any(|c| c.contains(&0x61)),
        "setproperty present"
    );
}
