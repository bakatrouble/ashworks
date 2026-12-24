//! Activation entry-default selection (StoreDefaultValue parity):
//! the filter-flip rule (vars after a var-init filter default; the
//! result var does not unless the predicate refs a local, the binding
//! is nested, or the filter is the first activator), the ternary
//! cancel of pre-flip retroactive defaults, and write-only `try`
//! references not counting as reads. Probe-verified against the
//! reference compiler.

use super::emitter_fixtures::{emit_src, op_sequence, ruffle_abc};
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Multiname;
use swf::avm2::types::Namespace;
use swf::avm2::types::TraitKind;

fn emit_debug(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// Entry-default act slots of method `name`: `SetSlot` indices in the
/// prologue before the parameter copies (`getlocal k; setslot k`).
fn entry_default_slots(bytes: &[u8], name: &str, nparams: u32) -> Vec<u32> {
    let ops = op_sequence(bytes, name);
    let mut out = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        if op.starts_with("getlocal")
            && let Some(k) = op
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<u32>().ok())
            && (1..=nparams).contains(&k)
            && ops.get(i + 1).map(String::as_str)
                == Some(format!("SetSlot {{ index: {k} }}").as_str())
        {
            break;
        }
        if let Some(rest) = op.strip_prefix("SetSlot { index: ")
            && let Some(k) = rest.trim_end_matches(" }").parse::<u32>().ok()
        {
            out.push(k);
        }
    }
    out
}

const DOC_FIELD: &str = "private var doc:XML = <r><i id=\"1\">t</i></r>;\n";

#[test]
fn filter_flip_defaults_following_vars_not_result() {
    let src = format!(
        "package {{ public class Main {{ {DOC_FIELD}
public function f(p1:int):int {{
var anchor:int = 0;
try {{ throw new Error(\"x\"); }} catch (e:Error) {{ anchor = anchor + 1; }}
var flt:XMLList = doc..i.(@id == \"1\");
var a:int = 1;
var b:String = \"x\";
return a + b.length + anchor;
}}
public function Main() {{}}
}} }}"
    );
    let bytes = emit_debug(&src);
    // Slots: p1=1, anchor=2, flt=3, a=4, b=5. Defaults: anchor (try
    // read), a, b (post-flip); the filter result flt is excluded.
    assert_eq!(entry_default_slots(&bytes, "Main/f", 1), vec![2, 4, 5]);
}

#[test]
fn ternary_initializer_cancels_retroactive_defaults() {
    let src = format!(
        "package {{ public class Main {{ {DOC_FIELD}
public function f(p1:int):int {{
var s:String = \"v\";
var dyn:Object = {{}};
var probe:int = 1;
try {{ throw new Error(\"x\"); }} catch (e:Error) {{ s += e.message; }} finally {{ s += \"!\"; }}
var flt:XMLList = doc..i.(@id == \"1\");
var box:Object = 5;
var t:* = (p1 > 0) ? \"y\" : \"n\";
return probe;
}}
public function Main() {{}}
}} }}"
    );
    let bytes = emit_debug(&src);
    // Slots: p1=1, s=2, dyn=3, probe=4, flt=5, box=6, t=7. The ternary
    // initializer cancels retroactive defaults (dyn, probe); s keeps
    // its try-read default; box and t are post-flip.
    assert_eq!(entry_default_slots(&bytes, "Main/f", 1), vec![2, 6, 7]);
}

#[test]
fn try_write_only_reference_gets_no_default() {
    let src = "package { public class Main {
public function f(p1:int):int {
var probe:int = 1;
try { throw new Error(\"x\"); } catch (e:Error) { probe = 5; }
return probe;
}
public function g(p1:int):int {
var probe:int = 1;
try { throw new Error(\"x\"); } catch (e:Error) { probe = probe + 1; }
return probe;
}
public function Main() {}
} }";
    let bytes = emit_debug(src);
    // Slots: p1=1, probe=2 in both methods.
    assert_eq!(
        entry_default_slots(&bytes, "Main/f", 1),
        Vec::<u32>::new(),
        "write-only try reference"
    );
    assert_eq!(
        entry_default_slots(&bytes, "Main/g", 1),
        vec![2],
        "read-write try reference"
    );
}

#[test]
fn for_each_untyped_binding_stores_coerce_a() {
    let src = "package { public class Main {
public function f(arr:Array):int {
var n:int = 0;
for each (var x in arr) { n += 1; }
return n;
}
public function g(arr:Array):int {
var n:int = 0;
for each (var x:String in arr) { n += x.length; }
return n;
}
public function h(arr:Array):int {
var n:int = 0;
var x;
for each (x in arr) { n += 1; }
return n;
}
public function Main() {}
} }";
    let bytes = emit_debug(src);
    let after_next = |name: &str| -> Vec<String> {
        let ops = op_sequence(&bytes, name);
        let i = ops
            .iter()
            .position(|o| o == "NextValue")
            .unwrap_or_else(|| panic!("{name} has NextValue"));
        ops[i + 1..i + 3].to_vec()
    };
    assert_eq!(after_next("Main/f"), vec!["coerce_a", "setlocal 3"]);
    assert_eq!(
        after_next("Main/g")[0],
        "CoerceS",
        "typed binding coerces to type"
    );
    assert_eq!(after_next("Main/h"), vec!["coerce_a", "setlocal 3"]);
}

#[test]
fn logical_operands_convert_to_expected_type() {
    let src = "package { public class Main {
public function f(n:int):Object {
var c:* = (n === 1) && (n !== 2);
return c;
}
public function g(n:int):Boolean {
var c:Boolean = (n === 1) && (n !== 2);
return c;
}
public function h(n:int):Object {
var c:* = n && n;
return c;
}
public function Main() {}
} }";
    let bytes = emit_debug(src);
    let count = |name: &str, needle: &str| -> usize {
        op_sequence(&bytes, name)
            .iter()
            .filter(|o| o.as_str() == needle)
            .count()
    };
    // Untyped target: operands coerce to `*` (left + right); the
    // post-dup test convert_b stays for the comparison operand.
    assert_eq!(count("Main/f", "coerce_a"), 3, "two operand + store");
    assert_eq!(count("Main/f", "ConvertB"), 1, "post-dup test convert");
    // Boolean target: operand converts are convert_b throughout.
    assert_eq!(count("Main/g", "coerce_a"), 0);
    assert_eq!(
        count("Main/g", "ConvertB"),
        4,
        "left + dup test + right + store"
    );
    // Untyped target, non-boolean operand: no post-dup convert.
    assert_eq!(count("Main/h", "coerce_a"), 3, "two operand + store");
    assert_eq!(count("Main/h", "ConvertB"), 0);
}

#[test]
fn enclosing_class_is_rhs_loads_script_slot() {
    let src = "package { public class Main {
public function f(x:Object):Boolean { return x is Main; }
public function g(x:Object):Boolean { return x is String; }
public function h(x:Object):Boolean { return x is Vector.<int>; }
public function Main() {}
} }";
    let bytes = emit_debug(src);
    let f = op_sequence(&bytes, "Main/f");
    assert!(
        f.windows(2)
            .any(|w| w[0] == "GetGlobalScope" && w[1] == "GetSlot { index: 1 }"),
        "enclosing-class RHS via scope slot: {f:?}"
    );
    let g = op_sequence(&bytes, "Main/g");
    assert!(
        !g.iter().any(|o| o == "GetGlobalScope"),
        "builtin RHS keeps the late name form: {g:?}"
    );
    let h = op_sequence(&bytes, "Main/h");
    assert!(
        h.iter().any(|o| o.starts_with("ApplyType")),
        "parameterized RHS builds the type value: {h:?}"
    );
}

#[test]
fn rest_param_slot_trait_is_package_array() {
    let bytes = emit_debug(
        "package { public class Main {
public function f(...rest):int {
var cap:int = 0;
var g:Function = function():int { return cap; };
cap += rest.length;
return cap + g();
}
public function Main() {}
} }",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|b| {
            let idx = file.methods[b.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/f"
        })
        .expect("f body present");
    let trait_str = |raw: u32| -> String {
        String::from_utf8_lossy(&pool.strings[raw as usize - 1]).to_string()
    };
    let (name_mn, type_mn) = match &body.traits[0].kind {
        TraitKind::Slot { type_name, .. } => (body.traits[0].name, *type_name),
        other => panic!("rest slot is a slot trait: {other:?}"),
    };
    let qname_parts = |raw: u32| -> (String, String) {
        match &pool.multinames[raw as usize - 1] {
            Multiname::QName { namespace, name } => {
                let uri = match &pool.namespaces[namespace.0 as usize - 1] {
                    Namespace::Package(i) | Namespace::PackageInternal(i) => trait_str(i.0),
                    other => format!("{other:?}"),
                };
                (uri, trait_str(name.0))
            }
            other => panic!("expected QName: {other:?}"),
        }
    };
    assert_eq!(qname_parts(name_mn.0), (String::new(), "rest".to_string()));
    assert_eq!(qname_parts(type_mn.0), (String::new(), "Array".to_string()));
}

#[test]
fn filter_first_activator_defaults_result_var() {
    let src = format!(
        "package {{ public class Main {{ {DOC_FIELD}
public function f(p1:int):int {{
var probe:int = 1;
var flt:XMLList = doc..i.(@id == \"1\");
return probe;
}}
public function Main() {{}}
}} }}"
    );
    let bytes = emit_debug(&src);
    // Slots: p1=1, probe=2, flt=3. With no prior activator, the flip
    // defaults the pre-declared probe retroactively and the result var.
    assert_eq!(entry_default_slots(&bytes, "Main/f", 1), vec![2, 3]);
}

#[test]
fn unary_minus_param_defaults_fold_to_double() {
    // A negative literal default (`p:int = -1`) is a unary
    // expression, not a number literal: it must still fold
    // to a constant-pool double default. Encoding it as
    // undefined makes omitted-arg calls receive 0 after
    // int coercion instead of the authored default.
    let (bytes, _) = emit_src(
        "package { public class Main {
public function f(p:int = -1, q:Number = -1.5, r:int = -(1 + 2), s:int = 1 + -2):int { return p; }
public function Main() {}
} }",
    );
    let file = UnifiedAbc::decode(&bytes).expect("decodes");
    let m = file
        .methods
        .iter()
        .find(|m| m.optional.len() == 4)
        .expect("f method with four defaults");
    let vals: Vec<f64> = m
        .optional
        .iter()
        .map(|v| {
            assert_eq!(v.kind, 0x06, "double kind");
            f64::from_bits(file.pool.doubles[v.index as usize])
        })
        .collect();
    assert_eq!(vals, vec![-1.0, -1.5, -3.0, -1.0]);
}
