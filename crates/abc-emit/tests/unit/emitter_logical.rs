//! Nested-logical `coerce_a` insertion shapes (reference
//! branch-test lowering, probe-pinned).

use super::emitter_fixtures::ruffle_abc;

/// Raw code bytes of method `f` in `src`.
fn f_body_code(src: &str) -> Vec<u8> {
    use ash_abc_emit::Emitter;
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let file = ruffle_abc(&em.finish());
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]).ends_with("/f")
        })
        .expect("method f present");
    body.code.clone()
}

/// Fall-off-end epilogue: `returnvoid` for void, `*`, and untyped
/// returns (reference shape — no `pushundefined`/`returnvalue`).
#[test]
fn implicit_return_epilogue_shapes() {
    let wrap = |sig: &str| {
        format!(
            "package {{\npublic class Main {{\npublic function g():Object {{ return null; }}\npublic function f(){sig} {{ g(); }}\npublic function Main() {{}}\n}}\n}}\n"
        )
    };
    for sig in [":*", "", ":void"] {
        let code = f_body_code(&wrap(sig));
        assert!(
            code.ends_with(&[0x29, 0x47]),
            "{sig:?} falls off with pop+returnvoid: {code:02x?}"
        );
        assert!(
            !code.windows(2).any(|w| w == [0x21, 0x48]),
            "{sig:?} has no pushundefined+returnvalue epilogue: {code:02x?}"
        );
    }
    // Conditional value return, then fall-off: still returnvoid.
    let code = f_body_code(
        "package {\npublic class Main {\npublic function g():Object { return null; }\n\
         public function f(c:Boolean):* { if (c) return g(); g(); }\n\
         public function Main() {}\n}\n}\n",
    );
    assert!(
        code.ends_with(&[0x29, 0x47]),
        "cond-return fall-off returnvoid: {code:02x?}"
    );
}

/// Op names of method `f` in `src` (relevant ops named, the rest
/// collapsed to `other` so subsequence windows stay meaningful).
fn f_op_names(src: &str) -> Vec<String> {
    use ash_abc_emit::Emitter;
    use swf::avm2::types::Op as Instruction;
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]).ends_with("/f")
        })
        .expect("method f present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(insn) = r.read_op() {
        ops.push(
            match insn {
                Instruction::Equals => "equals",
                Instruction::CoerceA => "coerce_a",
                Instruction::ConvertB => "convert_b",
                Instruction::Dup => "dup",
                Instruction::CallProperty { .. } => "callproperty",
                Instruction::IfTrue { .. } => "iftrue",
                Instruction::IfFalse { .. } => "iffalse",
                Instruction::Pop => "pop",
                Instruction::Not => "not",
                _ => "other",
            }
            .to_string(),
        );
    }
    ops
}

fn has_subseq(ops: &[String], seq: &[&str]) -> bool {
    ops.windows(seq.len())
        .any(|w| w.iter().map(String::as_str).eq(seq.iter().copied()))
}

/// Nested-logical `coerce_a` insertion (reference shapes): a logical
/// operand of a logical node converts to the inner node's unified
/// type — `coerce_a` at both inner operands when that type is
/// `Object`, never at the top level or for `Boolean`/`*` inners.
#[test]
fn nested_logical_coerce_a_insertion() {
    let wrap = |extra: &str, body: &str| {
        format!(
            "package {{\npublic class Main {{\n{extra}\npublic function f(ms:Object):void {{ {body} }}\npublic function Main() {{}}\n}}\n}}\n"
        )
    };
    // q03 shape: `A && (eq || call:Object)` — coerce_a at both sites.
    let ops = f_op_names(&wrap(
        "public function g():Object { return null; }",
        "if (ms != null && (ms.defaultFactory == null || g())) {}",
    ));
    assert!(
        has_subseq(&ops, &["equals", "coerce_a", "convert_b", "dup"]),
        "eq site coerce_a: {ops:?}"
    );
    assert!(
        has_subseq(&ops, &["callproperty", "coerce_a", "convert_b", "iffalse"]),
        "call site coerce_a: {ops:?}"
    );
    assert_eq!(
        ops.iter().filter(|o| *o == "coerce_a").count(),
        2,
        "exactly two coerce_a: {ops:?}"
    );
    // Top-level `||` in the test: no coercion.
    let ops = f_op_names(&wrap(
        "public function g():Object { return null; }",
        "if (ms.defaultFactory == null || g()) {}",
    ));
    assert!(
        !ops.iter().any(|o| o == "coerce_a"),
        "top-level no coerce_a: {ops:?}"
    );
    // `Boolean`-typed inner operands: no coercion.
    let ops = f_op_names(&wrap(
        "public function g():Boolean { return true; }",
        "if (ms != null && (ms.x == null || g())) {}",
    ));
    assert!(
        !ops.iter().any(|o| o == "coerce_a"),
        "bool call no coerce_a: {ops:?}"
    );
    // Same-type inner operands (`Object || Object`): no coercion,
    // post-dup convert_b kept.
    let ops = f_op_names(&wrap(
        "public function g():Object { return null; }",
        "if (ms != null && (g() || g())) {}",
    ));
    assert!(
        !ops.iter().any(|o| o == "coerce_a"),
        "same-type inner no coerce_a: {ops:?}"
    );
    assert!(
        has_subseq(
            &ops,
            &["callproperty", "convert_b", "dup", "convert_b", "iftrue"]
        ),
        "same-type inner dup branch: {ops:?}"
    );
    // Both inner operands untyped calls (`*` unified): no coercion,
    // and no post-dup convert_b on the first call.
    let ops = f_op_names(&wrap(
        "public function g() { return null; }",
        "if (ms != null && (g() || g())) {}",
    ));
    assert!(
        !ops.iter().any(|o| o == "coerce_a"),
        "star inner no coerce_a: {ops:?}"
    );
    assert!(
        has_subseq(&ops, &["callproperty", "convert_b", "dup", "iftrue"]),
        "star inner dup branch: {ops:?}"
    );
    // Value contexts (assignment) never coerce: expected type wins.
    let ops = f_op_names(&wrap(
        "public function g():Object { return null; }",
        "var b:Boolean = (ms.x == null || g());",
    ));
    assert!(
        !ops.iter().any(|o| o == "coerce_a"),
        "assignment no coerce_a: {ops:?}"
    );
}
