//! Implements-entry ordinal consumer: a second/subsequent `implements` entry
//! is published class-style (allocated slot + `getscopeobject 0`), while the
//! first/only entry keeps the slot-0 `findpropstrict Multiname` interface path.

use ash_abc_core::structured::{Abc, decode_abc};
use ash_abc_emit::{Emitter, emit_program};
use ash_asc_parser::parser::parse;

const IFACE_SRC: &str = "package { public interface IFace { function f():void; } }";

fn emit_iface(ordinal: usize) -> Vec<u8> {
    let prog = parse(IFACE_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_implements_entry_ordinal(ordinal);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// (trait slot, script-init opcode at offset 2) for the interface unit.
fn iface_shape(bytes: &[u8]) -> (u32, u8) {
    let abc: Abc = decode_abc(bytes).expect("structured decode");
    let script = abc
        .scripts
        .iter()
        .find(|s| {
            s.traits.iter().any(|t| {
                abc.pool
                    .multinames
                    .get(t.name as usize)
                    .and_then(|mn| match mn {
                        ash_abc_core::Multiname::QName { name, .. } => Some(*name),
                        _ => None,
                    })
                    .and_then(|idx| abc.pool.strings.get(idx as usize))
                    .is_some_and(|s| s.as_slice() == b"IFace")
            })
        })
        .expect("IFace script trait");
    let slot = script.traits[0].slot_or_disp;
    let body = abc
        .bodies
        .iter()
        .find(|b| b.method == script.init_method)
        .expect("script init body");
    (slot, body.code[2])
}

#[test]
fn implements_ordinal_selects_script_path() {
    // Two-implements shape: IExtra (second entry) class-style, IMid
    // (first entry) ordinary. Each unit is emitted with its own ordinal,
    // as the driver does for separate generated interface units.
    let (extra_slot, extra_op) = iface_shape(&emit_iface(1));
    assert_eq!(
        (extra_slot, extra_op),
        (1, 0x65),
        "second implements entry: slot 1 + getscopeobject 0"
    );
    let (mid_slot, mid_op) = iface_shape(&emit_iface(0));
    assert_eq!(
        (mid_slot, mid_op),
        (0, 0x5d),
        "first implements entry: slot 0 + findpropstrict Multiname"
    );
}

/// An interface sharing its script with slot-allocated traits
/// (a class here) takes an allocated slot itself: a lone slot-0
/// (auto-assigned) interface trait collides with the explicit
/// slot ids around it when the script vtable is built, so the
/// reference allocates script slots sequentially across the whole
/// script (`getscopeobject 0` publish dance, like the class-style
/// path). An interface-only script keeps the slot-0 path above.
#[test]
fn interface_sharing_script_with_class_allocates_slot() {
    let src = "package {\n\
        public interface IFace { function f():void; }\n\
        public class Impl implements IFace {\n\
            public function Impl() {}\n\
            public function f():void {}\n\
        }\n\
        }\n";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let (slot, op) = iface_shape(&bytes);
    assert_eq!(
        (slot, op),
        (1, 0x65),
        "mixed script: interface allocates slot 1 + getscopeobject 0"
    );
}

/// Class-trait slot ids of the first script, in trait order.
fn script_class_slots(bytes: &[u8]) -> Vec<u32> {
    let abc: Abc = decode_abc(bytes).expect("structured decode");
    abc.scripts[0]
        .traits
        .iter()
        .filter(|t| t.kind & 0x0f == 4)
        .map(|t| t.slot_or_disp)
        .collect()
}

fn emit_with_placeholders(src: &str, placeholders: &[&str]) -> Vec<u8> {
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_placeholders(
        placeholders
            .iter()
            .map(|s| (*s).to_string())
            .collect::<std::collections::HashSet<_>>(),
    );
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

#[test]
fn placeholder_class_allocates_when_script_also_allocates() {
    // A slot-0 (auto-assigned) placeholder trait takes vtable index
    // 0; the next allocated slot id (1) would collide with it when
    // the script globals vtable is built, so mixed scripts allocate
    // the placeholder sequentially too.
    let bytes = emit_with_placeholders(
        "package test {\n\
            public class First { public function First() {} }\n\
            public class Second { public function Second() {} }\n\
            }\n",
        &["test.First"],
    );
    assert_eq!(script_class_slots(&bytes), vec![1, 2]);
}

#[test]
fn lone_placeholder_class_keeps_slot_zero() {
    let bytes = emit_with_placeholders(
        "package test { public class First { public function First() {} } }\n",
        &["test.First"],
    );
    assert_eq!(script_class_slots(&bytes), vec![0]);
}

#[test]
fn ordinary_interface_shape_matches_default() {
    // as3-v-interfaces-00 control: a single-implements program has
    // ordinal 0; setting ordinal 0 explicitly must produce the same
    // decoded shape as the default emitter path — same script trait
    // slot/opcode and same body code. (The ordinal-1 shape differs;
    // see `implements_ordinal_selects_script_path`.)
    let baseline = emit_program(&parse(IFACE_SRC).expect("parse"))
        .expect("emit")
        .0;
    let ordinal0 = emit_iface(0);
    assert_eq!(
        iface_shape(&ordinal0),
        (0, 0x5d),
        "ordinal 0 keeps the slot-0 findpropstrict path"
    );
    assert_eq!(
        iface_shape(&ordinal0),
        iface_shape(&baseline),
        "ordinal 0 must not change ordinary interface emission"
    );
    let a = decode_abc(&ordinal0).expect("decode ordinal-0");
    let b = decode_abc(&baseline).expect("decode default");
    assert_eq!(a.scripts.len(), b.scripts.len());
    assert_eq!(a.bodies.len(), b.bodies.len());
    for (body_a, body_b) in a.bodies.iter().zip(&b.bodies) {
        assert_eq!(body_a.code, body_b.code, "script-init body code unchanged");
    }
}
