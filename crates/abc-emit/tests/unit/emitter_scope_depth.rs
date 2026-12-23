//! Nested-function `init_scope` fidelity against the reference
//! (`-optimize=false` probe SWFs, Java ASC `CodeGenerator`/
//! `FlowAnalyzer` scope-chain snapshots):
//!
//! - A closure defined inside a `with` body (or `catch` handler)
//!   captures one extra scope per enclosing `with`/`catch` — the
//!   `WithBuilder`/`CatchBuilder` is on the reference scope chain at
//!   the definition site (`FlowAnalyzer.java` snapshots the chain
//!   when it contains such scopes).
//! - Field-initializer closures sit one scope shallower than the
//!   ctor only when the ctor needs an activation object (the scope
//!   excluded is the ctor's activation scope, pushed after the
//!   initializers evaluate — `CodeGenerator.java:3733-3736`); a ctor
//!   without nested functions has no activation scope to exclude, so
//!   field-init closures capture the full ctor depth.
//! - Function declarations nested in blocks (built lazily, not
//!   prebuilt) are still nested closures: no `this` prologue push.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::AbcFile;
use swf::avm2::types::MethodBody;
use swf::avm2::types::Op as Instruction;

type RuffleAbc = AbcFile;

fn emit(src: &str) -> RuffleAbc {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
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
    let body = body_of(file, method);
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

/// Method index of the (unique) method whose body pushes `literal`.
fn method_by_literal(file: &RuffleAbc, literal: &str) -> u32 {
    (0..u32::try_from(file.methods.len()).unwrap())
        .find(|&m| body_strings(file, m).iter().any(|s| s == literal))
        .unwrap_or_else(|| panic!("method returning {literal:?} was emitted"))
}

/// First opcode of a method body.
fn first_op(file: &RuffleAbc, method: u32) -> Instruction {
    let body = body_of(file, method);
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    reader.read_op().expect("body has an opcode")
}

/// Constructor method index (debug name `C/C`).
fn ctor_method(file: &RuffleAbc) -> u32 {
    (0..u32::try_from(file.methods.len()).unwrap())
        .find(|&m| {
            let raw = file.methods[m as usize].name.0;
            pool_string(file, raw).as_deref() == Some("C/C")
        })
        .expect("ctor present")
}

const WITH_SRC: &str = r#"package {
public class C {
public function C() {
var o:Object = {x: 1};
with (o) {
var f:Function = function():String { return "in-with"; };
trace(f());
}
with (o) {
with (o) {
var g:Function = function():String { return "in-double-with"; };
trace(g());
}
}
var plain:Function = function():String { return "plain"; };
trace(plain());
}
}
}"#;

#[test]
fn closure_in_with_captures_with_scopes() {
    let file = emit(WITH_SRC);
    let ctor_scope = body_of(&file, ctor_method(&file)).init_scope_depth;
    let plain = method_by_literal(&file, "plain");
    let in_with = method_by_literal(&file, "in-with");
    let in_double = method_by_literal(&file, "in-double-with");
    let plain_scope = body_of(&file, plain).init_scope_depth;
    assert_eq!(
        plain_scope, ctor_scope,
        "plain body closure captures the ctor depth (plain={plain_scope}, ctor={ctor_scope})"
    );
    assert_eq!(
        body_of(&file, in_with).init_scope_depth,
        ctor_scope + 1,
        "closure inside one `with` captures one extra scope"
    );
    assert_eq!(
        body_of(&file, in_double).init_scope_depth,
        ctor_scope + 2,
        "closure inside nested `with`s captures one scope per `with`"
    );
}

const CATCH_SRC: &str = r#"package {
public class C {
public function C() {
try {
trace("try-body");
} catch (e:Error) {
var k:Function = function():String { return "in-catch"; };
trace(k());
} finally {
var m:Function = function():String { return "in-finally"; };
trace(m());
}
}
}
}"#;

#[test]
fn closure_in_catch_captures_catch_scope() {
    let file = emit(CATCH_SRC);
    let ctor_scope = body_of(&file, ctor_method(&file)).init_scope_depth;
    let in_catch = method_by_literal(&file, "in-catch");
    let in_finally = method_by_literal(&file, "in-finally");
    assert_eq!(
        body_of(&file, in_catch).init_scope_depth,
        ctor_scope + 1,
        "closure inside `catch` captures the catch scope"
    );
    assert_eq!(
        body_of(&file, in_finally).init_scope_depth,
        ctor_scope,
        "closure inside `finally` captures no extra scope"
    );
}

const FIELD_NO_ACT_SRC: &str = r#"package {
public class C {
private var f:Function = function():String {
var g:Function = function():String { return "inner"; };
return g();
};
public function C() {
trace("plain-ctor");
}
}
}"#;

#[test]
fn field_init_closure_scope_without_ctor_activation() {
    // Ctor body has no nested functions (no activation object), so
    // there is no activation scope for field initializers to sit
    // above: the field closure captures the full ctor depth and its
    // own activation adds one on top.
    let file = emit(FIELD_NO_ACT_SRC);
    let ctor = ctor_method(&file);
    let ctor_scope = body_of(&file, ctor).init_scope_depth;
    // The field closure is the only other activation-carrying body
    // (it contains the nested `g`): its first opcode is `newactivation`
    // (nested closures skip the `this` push).
    let field = (0..u32::try_from(file.methods.len()).unwrap())
        .find(|&m| m != ctor && matches!(first_op(&file, m), Instruction::NewActivation))
        .expect("field closure body present");
    assert_eq!(
        body_of(&file, field).init_scope_depth,
        ctor_scope + 1,
        "field closure captures the full ctor depth plus its own activation \
         (no ctor activation scope exists to exclude)"
    );
    // The inner closure of the field closure captures the field
    // closure's depth (no own activation).
    let inner = method_by_literal(&file, "inner");
    assert_eq!(
        body_of(&file, inner).init_scope_depth,
        ctor_scope + 1,
        "inner closure captures the field closure's depth"
    );
}

const DECL_IN_BLOCK_SRC: &str = r#"package {
public class C {
public function C() {
if (true) {
function blk():String { return "in-block"; }
trace(blk());
}
var o:Object = {x: 1};
with (o) {
function inwith():String { return "in-with-decl"; }
trace(inwith());
}
}
}
}"#;

#[test]
fn block_nested_declaration_has_no_this_prologue() {
    let file = emit(DECL_IN_BLOCK_SRC);
    let ctor_scope = body_of(&file, ctor_method(&file)).init_scope_depth;
    let blk = method_by_literal(&file, "in-block");
    assert_eq!(
        body_of(&file, blk).init_scope_depth,
        ctor_scope,
        "block declaration captures the ctor depth"
    );
    assert!(
        !matches!(first_op(&file, blk), Instruction::GetLocal { .. }),
        "block declaration is a nested closure: no `this` prologue push"
    );
    let inwith = method_by_literal(&file, "in-with-decl");
    assert_eq!(
        body_of(&file, inwith).init_scope_depth,
        ctor_scope + 1,
        "declaration inside `with` captures the with scope"
    );
    assert!(
        !matches!(first_op(&file, inwith), Instruction::GetLocal { .. }),
        "with declaration is a nested closure: no `this` prologue push"
    );
}
