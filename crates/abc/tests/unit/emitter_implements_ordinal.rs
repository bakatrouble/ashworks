//! Implements-entry ordinal consumer: a second/subsequent `implements` entry
//! is published class-style (allocated slot + `getscopeobject 0`), while the
//! first/only entry keeps the slot-0 `findpropstrict Multiname` interface path.

use abc::structured::{Abc, decode_abc};
use abc::{Emitter, emit_program};
use asc_frontend::parser::parse;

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
                        abc::Multiname::QName { name, .. } => Some(*name),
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

#[test]
fn ordinary_interface_is_byte_identical_to_default() {
    // as3-v-interfaces-00 control: a single-implements program has ordinal 0
    // and must stay byte-for-byte what the emitter produced before the
    // ordinal was introduced.
    let baseline = emit_program(&parse(IFACE_SRC).expect("parse"))
        .expect("emit")
        .0;
    assert_eq!(
        emit_iface(0),
        baseline,
        "ordinal 0 must not change ordinary interface emission"
    );
}
