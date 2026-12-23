//! Regression for the iinit nested-closure prebuild order: closures in
//! instance field initializers are evaluated inside ctor generation
//! before the ctor body (`CodeGenerator.java:3922-3940` `doCtorSetup`),
//! and before the ctor's `this` scope is pushed
//! (`CodeGenerator.java:3733-3736`). Their anonymous closures must
//! therefore be prebuilt first in the pending table (all anonymous
//! closures share the `None` pending key) and sit one scope shallower
//! than ctor-body closures. Before the fix only body closures were
//! prebuilt, so a field initializer's `newfunction` stole the body
//! closure's method index and the field closure itself was never
//! emitted.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::AbcFile;
use swf::avm2::types::MethodBody;
use swf::avm2::types::Op as Instruction;

const SRC: &str = r#"package {
public class C {
public var maker:Function = function():String { return "field-closure"; };
public function C() {
var local:Function = function():String { return "body-closure"; };
trace(local());
}
}
}"#;

type RuffleAbc = AbcFile;

fn emit() -> RuffleAbc {
    let prog = ash_asc_parser::parser::parse(SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    ruffle_abc(&bytes)
}

fn pool_string(file: &RuffleAbc, raw: u32) -> Option<String> {
    let at = usize::try_from(raw.checked_sub(1)?).ok()?;
    file.constant_pool
        .strings
        .get(at)
        .map(|b| String::from_utf8_lossy(b).into_owned())
}

/// String literals pushed by the body of method `method`.
fn body_strings(file: &RuffleAbc, method: u32) -> Vec<String> {
    let body = file
        .method_bodies
        .iter()
        .find(|b| b.method.0 == method)
        .unwrap_or_else(|| panic!("method {method} has a body"));
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut out = Vec::new();
    while let Ok(op) = reader.read_op() {
        if let Instruction::PushString { value } = op
            && let Some(s) = pool_string(file, value.0)
        {
            out.push(s);
        }
    }
    out
}

fn body_of(file: &RuffleAbc, method: u32) -> &MethodBody {
    file.method_bodies
        .iter()
        .find(|b| b.method.0 == method)
        .unwrap_or_else(|| panic!("method {method} has a body"))
}

/// `newfunction` targets of the `C` constructor (`C/C`), in emission
/// order: field initializers first, then the ctor body.
fn ctor_newfunctions(file: &RuffleAbc) -> Vec<u32> {
    let body = file
        .method_bodies
        .iter()
        .find(|b| {
            let raw = file.methods[b.method.0 as usize].name.0;
            pool_string(file, raw).as_deref() == Some("C/C")
        })
        .expect("ctor body present");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut out = Vec::new();
    while let Ok(op) = reader.read_op() {
        if let Instruction::NewFunction { index } = op {
            out.push(index.0);
        }
    }
    out
}

/// Method index of the closure whose body pushes `literal`.
fn closure_method(file: &RuffleAbc, literal: &str) -> u32 {
    (0..u32::try_from(file.methods.len()).unwrap())
        .find(|&m| body_strings(file, m).iter().any(|s| s == literal))
        .unwrap_or_else(|| panic!("closure returning {literal:?} was emitted"))
}

/// Field-init closure binds first in the ctor, at one scope shallower
/// than the body closure; the body closure keeps its own method.
#[test]
fn field_init_closure_prebuilt_before_body_closure() {
    let file = emit();
    let field_method = closure_method(&file, "field-closure");
    let body_method = closure_method(&file, "body-closure");
    assert_ne!(
        field_method, body_method,
        "field and body closures are distinct methods"
    );

    let newfunctions = ctor_newfunctions(&file);
    assert_eq!(
        newfunctions.first(),
        Some(&field_method),
        "first newfunction in the ctor (the field initializer) must bind \
         the field-init closure's method {field_method}, got {newfunctions:?} \
         (body closure is method {body_method})"
    );
    assert!(
        newfunctions.contains(&body_method),
        "ctor body newfunction must bind the body closure's method \
         {body_method}, got {newfunctions:?}"
    );
    assert!(
        newfunctions
            .iter()
            .position(|&m| m == field_method)
            .expect("field closure referenced")
            < newfunctions
                .iter()
                .position(|&m| m == body_method)
                .expect("body closure referenced"),
        "field-init closure must be referenced before the body closure: {newfunctions:?}"
    );

    let field_scope = body_of(&file, field_method).init_scope_depth;
    let body_scope = body_of(&file, body_method).init_scope_depth;
    assert_eq!(
        field_scope + 1,
        body_scope,
        "field-init closure sits one scope shallower than the body closure \
         (field={field_scope}, body={body_scope})"
    );
}
