//! Compiled-library member resolution: inherited protected bare stores
//! initialize, and a Boolean-typed static member needs no test conversion.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::Emitter;

use swf::avm2::types::Multiname;
use swf::avm2::types::Namespace;
use swf::avm2::types::Op as Instruction;

struct LibraryStub {
    /// Declared return type of `Capabilities.hasAccessibility` in the stub.
    capability_type: &'static str,
}

impl ash_abc_emit::emitter::ClassChainSource for LibraryStub {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }
    fn chain_from_base(&self, base: &str) -> Option<Vec<String>> {
        if base == "lib.Base" {
            Some(vec!["Object".to_string(), "lib.Base".to_string()])
        } else {
            None
        }
    }
    fn library_type_candidates(&self, short: &str) -> Vec<String> {
        if short == "Capabilities" {
            vec!["flash.system.Capabilities".to_string()]
        } else {
            Vec::new()
        }
    }
    fn library_member_info(&self, dotted: &str, member: &str) -> Option<(String, String, u8)> {
        match (dotted, member) {
            ("lib.Base", "field") => Some(("Number".to_string(), "lib:Base".to_string(), 0x18)),
            ("flash.system.Capabilities", "hasAccessibility") => {
                Some((self.capability_type.to_string(), String::new(), 0x16))
            }
            _ => None,
        }
    }
}

fn emit_with(stub: &LibraryStub, src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(stub as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("emitted ABC must round-trip");
    bytes
}

fn ctor_code(bytes: &[u8]) -> Vec<u8> {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "Main/Main"
        })
        .expect("constructor body present");
    body.code.clone()
}

/// A bare assignment to a protected property inherited from a compiled
/// library base initializes it through the declaring class's protected
/// namespace (`CodeGenerator.evaluate(SetExpressionNode)`: `bui instanceof
/// InstanceBuilder` → `is_constinit`; `SetProperty` → `OP_initproperty`).
#[test]
fn inherited_library_member_bare_store_initializes() {
    let bytes = emit_with(
        &LibraryStub {
            capability_type: "Boolean",
        },
        "package {\nimport lib.Base;\npublic class Main extends lib.Base {\npublic function Main() { super(); field = 1.0; }\n}\n}\n",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = ctor_code(&bytes);
    let mut r = swf::avm2::read::Reader::new(&body);
    let mut init = Vec::new();
    let mut set = Vec::new();
    let mut find = Vec::new();
    while let Ok(op) = r.read_op() {
        match op {
            Instruction::InitProperty { index } => init.push(index.0),
            Instruction::SetProperty { index } => set.push(index.0),
            Instruction::FindProperty { index } => find.push(index.0),
            _ => {}
        }
    }
    assert!(
        set.is_empty(),
        "inherited instance member must not use setproperty"
    );
    assert_eq!(init.len(), 1, "one initproperty for the inherited store");
    assert_eq!(find.len(), 1, "one findproperty for the store head");
    assert_eq!(
        init[0], find[0],
        "the store must reuse the searched multiname"
    );
    let mn = pool
        .multinames
        .get(init[0] as usize - 1)
        .expect("multiname present");
    let Multiname::QName { namespace, name } = mn else {
        panic!("inherited member must be a QName, got {mn:?}");
    };
    let ns = pool
        .namespaces
        .get(namespace.0 as usize - 1)
        .expect("namespace present");
    assert!(
        matches!(ns, Namespace::Protected(_)),
        "protected library member must carry the protected namespace, got {ns:?}"
    );
    let uri = match ns {
        Namespace::Protected(s) => String::from_utf8_lossy(
            pool.strings
                .get(s.0 as usize - 1)
                .expect("namespace uri present"),
        )
        .into_owned(),
        _ => unreachable!(),
    };
    assert_eq!(uri, "lib:Base");
    let local = String::from_utf8_lossy(
        pool.strings
            .get(name.0 as usize - 1)
            .expect("local name present"),
    );
    assert_eq!(local, "field");
}

/// `CodeGenerator.evaluate(CoerceNode)` emits `ToBoolean` only when the
/// condition's static type is not Boolean. A library-declared Boolean
/// static getter in a test position therefore needs no `convertb`; a
/// non-Boolean member keeps it.
#[test]
fn boolean_library_static_test_has_no_convertb() {
    let src = "package {\nimport flash.system.*;\npublic class Main {\npublic function Main() { if (Capabilities.hasAccessibility) { trace(1); } }\n}\n}\n";
    let bytes = emit_with(
        &LibraryStub {
            capability_type: "Boolean",
        },
        src,
    );
    let code = ctor_code(&bytes);
    let mut r = swf::avm2::read::Reader::new(&code);
    let mut convertb = 0;
    let mut iffalse = 0;
    while let Ok(op) = r.read_op() {
        match op {
            Instruction::ConvertB => convertb += 1,
            Instruction::IfFalse { .. } => iffalse += 1,
            _ => {}
        }
    }
    assert_eq!(iffalse, 1, "one plain if test");
    assert_eq!(
        convertb, 0,
        "Boolean-typed library member must not be converted"
    );

    let bytes = emit_with(
        &LibraryStub {
            capability_type: "String",
        },
        src,
    );
    let code = ctor_code(&bytes);
    let mut r = swf::avm2::read::Reader::new(&code);
    let mut convertb = 0;
    while let Ok(op) = r.read_op() {
        if matches!(op, Instruction::ConvertB) {
            convertb += 1;
        }
    }
    assert_eq!(convertb, 1, "a non-Boolean library member still converts");
}

fn store_counts(code: &[u8]) -> (usize, usize) {
    let mut r = swf::avm2::read::Reader::new(code);
    let (mut init, mut set) = (0, 0);
    while let Ok(op) = r.read_op() {
        match op {
            Instruction::InitProperty { .. } => init += 1,
            Instruction::SetProperty { .. } => set += 1,
            _ => {}
        }
    }
    (init, set)
}

fn named_code(bytes: &[u8], suffix: &str) -> Vec<u8> {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]).ends_with(suffix)
        })
        .expect("method body present");
    body.code.clone()
}

/// A compound assignment to an inherited `this` member initializes in a
/// constructor and sets in a method. The this-flag on the assignment's
/// selector survives the compound form, so CodeGenerator.java:1265's
/// `is_ctor && node.isThis()` still holds; `SetProperty` then selects
/// `OP_initproperty` (ActionBlockEmitter.java:3305-3307).
#[test]
fn compound_this_inherited_store_initializes_in_ctor_only() {
    let stub = LibraryStub {
        capability_type: "Boolean",
    };
    let src = "package {\nimport lib.Base;\npublic class Main extends lib.Base {\npublic function Main() { super(); this.field += 1.0; }\npublic function f():void { this.field += 2.0; }\n}\n}\n";
    let bytes = emit_with(&stub, src);
    assert_eq!(store_counts(&ctor_code(&bytes)), (1, 0));
    assert_eq!(store_counts(&named_code(&bytes, "/f")), (0, 1));
}

/// Value-position compound assignment obeys the same constructor rule:
/// the spilled result is stored back with `initproperty`, while a method
/// still uses `setproperty`.
#[test]
fn compound_this_inherited_value_store_initializes_in_ctor() {
    let stub = LibraryStub {
        capability_type: "Boolean",
    };
    let src = "package {\nimport lib.Base;\npublic class Main extends lib.Base {\npublic var out:Number;\npublic function Main() { super(); out = (this.field += 1.0); }\npublic function f():void { out = (this.field += 2.0); }\n}\n}\n";
    let bytes = emit_with(&stub, src);
    // The ctor initializes both the compound result and the bare `out`
    // member; in the method the `this` compound sets while bare `out`
    // still initializes via its instance scope.
    assert_eq!(store_counts(&ctor_code(&bytes)), (2, 0));
    assert_eq!(store_counts(&named_code(&bytes, "/f")), (1, 1));
}
