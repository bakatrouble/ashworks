//! Programmatic-generation `arguments` stickiness: on a shared
//! `NodeFactory` the `has_arguments` flag is set by any `arguments`
//! identifier (bare or member selector) and captured by every later
//! `functionCommon` without reset (`NodeFactory.java:823,900-903`;
//! `Parser.java:1666-1715` saves/restores only on the text-parse
//! path). The emitter pre-pass applies that sequence to
//! AST-built document units; text units keep per-function flags.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;
use swf::avm2::types::MethodFlags;

fn emit(src: &str, programmatic: bool) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_programmatic_generation(programmatic);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// `(NEED_ARGUMENTS?, num_locals)` for the method with debug name
/// `Main/<name>` in `bytes`.
fn arguments_state(bytes: &[u8], name: &str) -> (bool, u32) {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let mi = file
        .methods
        .iter()
        .position(|m| {
            m.name.0 != 0 && String::from_utf8_lossy(&pool.strings[m.name.0 as usize - 1]) == name
        })
        .unwrap_or_else(|| panic!("method {name} present"));
    let flag = file.methods[mi].flags.contains(MethodFlags::NEED_ARGUMENTS);
    let body = file
        .method_bodies
        .iter()
        .find(|b| b.method.0 as usize == mi)
        .unwrap_or_else(|| panic!("body for {name} present"));
    (flag, body.num_locals)
}

#[test]
fn programmatic_generation_sticks_arguments_after_first_use() {
    // Document order: ctor first, then a member assigning through
    // an `arguments` selector, then plain members after it.
    let src = "package {\npublic class Main {\n\
        public function Main() {}\n\
        public function before():void {}\n\
        public function setter():void { var t:Object = null; t.arguments = {x: 1}; }\n\
        public function after():int { var t:Object = new Object(); return 1; }\n\
        public function last():void {}\n\
        }\n}\n";
    let bytes = emit(src, true);
    assert_eq!(
        arguments_state(&bytes, "Main/Main"),
        (false, 1),
        "ctor built before the first `arguments` identifier"
    );
    assert_eq!(
        arguments_state(&bytes, "Main/before"),
        (false, 1),
        "member before the setter stays clean"
    );
    assert_eq!(
        arguments_state(&bytes, "Main/setter"),
        (true, 3),
        "`temp.arguments` flags its own function and reserves the slot \
         (this + arguments + temp)"
    );
    assert_eq!(
        arguments_state(&bytes, "Main/after"),
        (true, 3),
        "later members inherit the flag and the reserved slot"
    );
    assert_eq!(
        arguments_state(&bytes, "Main/last"),
        (true, 2),
        "empty later member still carries the reserved slot (this + arguments)"
    );

    let text_bytes = emit(src, false);
    assert_eq!(
        arguments_state(&text_bytes, "Main/setter"),
        (true, 3),
        "text units still flag a selector-named `arguments` use"
    );
    assert_eq!(
        arguments_state(&text_bytes, "Main/after"),
        (false, 2),
        "text units do not stick the flag to later members"
    );
    assert_eq!(
        arguments_state(&text_bytes, "Main/last"),
        (false, 1),
        "text units keep later empty members clean"
    );
}
