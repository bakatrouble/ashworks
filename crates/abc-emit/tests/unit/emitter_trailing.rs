//! Script-init trailing debug flush (`$init` close): identity-mapped
//! sourcepath units reset the position to the package line (with the
//! file re-dirtied for class scripts), while verbatim generated
//! TextFile units (loader/factory sources) keep the pending
//! dance-trailing position. The closing `Return` flushes the pending
//! position as-is (`CodeGenerator.java:4055-4067`).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Op;

/// Ops of the (single) script-init body of an emitted debug ABC.
fn script_init_ops(src: &str, configure: fn(&mut Emitter)) -> Vec<Op> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_debug_ops(true);
    configure(&mut em);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = ruffle_abc(&bytes);
    let init = abc.scripts[0].init_method;
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method == init)
        .expect("script init body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(op);
    }
    ops
}

/// Ops after the (last) `initproperty` of the script-init body.
fn after_initproperty(ops: &[Op]) -> &[Op] {
    let at = ops
        .iter()
        .rposition(|op| matches!(op, Op::InitProperty { .. }))
        .expect("initproperty in script init");
    &ops[at + 1..]
}

#[test]
fn sourcepath_unit_resets_trailing_to_package_line() {
    // Package line 1, class line 3: the pending dance position is
    // the class line, but the reference trailing flush re-dirties
    // the file and resets to the package line.
    let ops = script_init_ops(
        "package pkg {\n  public class Widget {\n    public function Widget() {}\n  }\n}\n",
        |em| {
            em.set_source_name(Some("/work/pkg/Widget.as".to_string()));
            em.set_debug_relative_path(Some("pkg".to_string()));
        },
    );
    let tail = after_initproperty(&ops);
    assert!(
        matches!(
            tail,
            [
                Op::DebugFile { .. },
                Op::DebugLine { line_num: 1 },
                Op::ReturnVoid
            ]
        ),
        "sourcepath trailing must be DebugFile + DebugLine 1 + returnvoid, got {tail:?}"
    );
}

#[test]
fn verbatim_generated_unit_keeps_pending_dance_line() {
    // Generated loader shape: package line 1, [ExcludeClass] line 2,
    // class line 3. The pending dance-trailing position is the
    // attribute line (2); the reference flushes it alone at the
    // closing return, with no package-line reset and no DebugFile.
    let ops = script_init_ops(
        "package {\n  [ExcludeClass]\n  public class _Gen {\n    public function _Gen() {}\n  }\n}\n",
        |em| {
            em.set_source_name(Some("_Gen.as".to_string()));
            em.set_debug_file_verbatim(true);
        },
    );
    let tail = after_initproperty(&ops);
    assert!(
        matches!(tail, [Op::DebugLine { line_num: 2 }, Op::ReturnVoid]),
        "verbatim trailing must be lone DebugLine 2 + returnvoid, got {tail:?}"
    );
}
