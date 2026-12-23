//! Increment/decrement opcode selection (`ConstantEvaluator`
//! `IncrementNode` + `GlobalBuilder` int overloads): an `int`-typed
//! operand resolves to `increment_i`/`decrement_i`; `Number`, `uint`
//! (explicitly excluded from the overload lookup) and untyped (`*`)
//! operands keep the generic `increment`/`decrement`. The
//! getter-backed member is the `[Bindable]` var shape (accessor pair,
//! no storage slot type on the getter name).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;

/// Debug-format op names of the method body named `method`
/// (`Main/f` with debug names on).
fn ops_of(src: &str, method: &str) -> Vec<String> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip emitted ABC");
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == method
        })
        .unwrap_or_else(|| panic!("method {method} present"));
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(insn) = r.read_op() {
        ops.push(format!("{insn:?}"));
    }
    ops
}

fn count_exact(ops: &[String], name: &str) -> usize {
    ops.iter().filter(|o| o.as_str() == name).count()
}

/// `[Bindable] public var count:int` lowered to a getter/setter pair:
/// void postfix `count++` takes the int overload. Bare and `this.`-
/// qualified receivers hit the same getter-backed member shape, so both
/// spellings share one parameterized test (each keeps both opcode pins).
#[test]
fn getter_int_member_void_postinc_uses_increment_i() {
    for (receiver, src) in [
        (
            "bare",
            "package {\npublic class Main {\n\
             private var _count:int = 3;\n\
             public function get count():int { return _count; }\n\
             public function set count(v:int):void { _count = v; }\n\
             public function f():void { count++; }\n\
             public function Main() {}\n}\n}\n",
        ),
        (
            "this-qualified",
            "package {\npublic class Main {\n\
             private var _count:int = 3;\n\
             public function get count():int { return _count; }\n\
             public function set count(v:int):void { _count = v; }\n\
             public function f():void { this.count++; }\n\
             public function Main() {}\n}\n}\n",
        ),
    ] {
        let ops = ops_of(src, "Main/f");
        assert_eq!(
            count_exact(&ops, "IncrementI"),
            1,
            "{receiver} getter-int void postfix must emit increment_i: {ops:?}"
        );
        assert_eq!(
            count_exact(&ops, "Increment"),
            0,
            "{receiver} getter-int void postfix must not emit generic increment: {ops:?}"
        );
    }
}

/// Prefix (value) and postfix-value decrement on the same
/// getter-backed `int` member take the `_i` overloads, with no
/// `Number` conversion of the postfix old value.
#[test]
fn getter_int_member_prefix_and_postdec_use_i_opcodes() {
    let src = |body: &str| {
        format!(
            "package {{\npublic class Main {{\n\
             private var _count:int = 3;\n\
             public function get count():int {{ return _count; }}\n\
             public function set count(v:int):void {{ _count = v; }}\n\
             {body}\n\
             public function Main() {{}}\n}}\n}}\n"
        )
    };
    let pre = ops_of(
        &src("public function f():int { return ++count; }"),
        "Main/f",
    );
    assert_eq!(count_exact(&pre, "IncrementI"), 1, "prefix ++: {pre:?}");
    assert_eq!(count_exact(&pre, "Increment"), 0, "prefix ++: {pre:?}");
    let predec = ops_of(
        &src("public function f():int { return --count; }"),
        "Main/f",
    );
    assert_eq!(
        count_exact(&predec, "DecrementI"),
        1,
        "prefix --: {predec:?}"
    );
    assert_eq!(
        count_exact(&predec, "Decrement"),
        0,
        "prefix --: {predec:?}"
    );
    let postdec = ops_of(
        &src("public function f():int { return count--; }"),
        "Main/f",
    );
    assert_eq!(
        count_exact(&postdec, "DecrementI"),
        1,
        "postfix --: {postdec:?}"
    );
    assert_eq!(
        count_exact(&postdec, "Decrement"),
        0,
        "postfix --: {postdec:?}"
    );
    assert_eq!(
        count_exact(&postdec, "ConvertD"),
        0,
        "int postfix old value needs no Number conversion: {postdec:?}"
    );
}

/// Plain `int` slot members (bare and `this.`): the int overload,
/// the control shape that already worked.
#[test]
fn plain_int_slot_member_bare_and_this_use_i_opcodes() {
    let ops = ops_of(
        "package {\npublic class Main {\n\
         public var plain:int;\n\
         public function f():void { plain++; this.plain--; }\n\
         public function Main() {}\n}\n}\n",
        "Main/f",
    );
    assert_eq!(count_exact(&ops, "IncrementI"), 1, "{ops:?}");
    assert_eq!(count_exact(&ops, "DecrementI"), 1, "{ops:?}");
    assert_eq!(count_exact(&ops, "Increment"), 0, "{ops:?}");
    assert_eq!(count_exact(&ops, "Decrement"), 0, "{ops:?}");
}

/// `Number`-, `uint`- and `*`-typed getter/slot members keep the
/// generic opcodes (the reference excludes `uint` from the overload
/// lookup; only the exact int overload exists).
#[test]
fn number_uint_and_untyped_members_use_generic_opcodes() {
    let ops = ops_of(
        "package {\npublic class Main {\n\
         private var _num:Number;\n\
         public function get num():Number { return _num; }\n\
         public function set num(v:Number):void { _num = v; }\n\
         private var _u:uint;\n\
         public function get u():uint { return _u; }\n\
         public function set u(v:uint):void { _u = v; }\n\
         public var any:*;\n\
         public function f():void { num++; u++; any++; }\n\
         public function Main() {}\n}\n}\n",
        "Main/f",
    );
    assert_eq!(count_exact(&ops, "Increment"), 3, "{ops:?}");
    assert_eq!(count_exact(&ops, "IncrementI"), 0, "{ops:?}");
}

/// Typed-receiver members (`d.n++`): a same-file receiver whose
/// field is an `int` slot or an `int` getter takes the `_i` opcode.
#[test]
fn typed_receiver_int_slot_and_getter_use_increment_i() {
    let ops = ops_of(
        "package {\n\
         public class D {\n\
         public var n:int;\n\
         private var _m:int;\n\
         public function get m():int { return _m; }\n\
         public function set m(v:int):void { _m = v; }\n\
         public function D() {}\n}\n\
         public class Main {\n\
         public function f(d:D):void { d.n++; d.m++; }\n\
         public function Main() {}\n}\n}\n",
        "Main/f",
    );
    assert_eq!(
        count_exact(&ops, "IncrementI"),
        2,
        "typed-receiver int slot+getter must emit increment_i: {ops:?}"
    );
    assert_eq!(count_exact(&ops, "Increment"), 0, "{ops:?}");
}
