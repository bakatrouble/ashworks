//! Synthetic check of the Java `is_cinit_ref` rule for `new <enclosing
//! class>()` in a static member (`CodeGenerator.java:830,5049`;
//! `LoadThis()` at `ActionBlockEmitter.java:4940`, closure construct at
//! 4540). The instance-method counterpart must keep the property-search
//! shape because `isClassInitializerReference` sees an `InstanceBuilder`
//! scope there (`CodeGenerator.java:5059`).

use super::emitter_fixtures::{emit_src, ruffle_abc};
use swf::avm2::types::{Op, TraitKind};

fn body_ops(bytes: &[u8], static_method: bool) -> Vec<Op> {
    let abc = ruffle_abc(bytes);
    let traits = if static_method {
        &abc.classes[0].traits
    } else {
        &abc.instances[0].traits
    };
    let method = traits
        .iter()
        .find_map(|t| match t.kind {
            TraitKind::Method { method, .. } => Some(method.0),
            _ => None,
        })
        .expect("method trait");
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == method)
        .expect("method body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(op);
    }
    ops
}

#[test]
fn new_enclosing_class_in_static_member_loads_this() {
    let (bytes, _) = emit_src(
        r"package {
            public class C {
                public static var made:*;
                public static function init():void { made = new C(); }
                public function C() {}
            }
        }",
    );
    let ops = body_ops(&bytes, true);
    assert!(
        matches!(ops.first(), Some(Op::GetLocal { index: 0 })),
        "expected getlocal_0 (LoadThis) first: {ops:?}"
    );
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Construct { num_args: 0 })),
        "expected construct 0 on the loaded class object: {ops:?}"
    );
    assert!(
        !ops.iter()
            .any(|op| matches!(op, Op::ConstructProp { .. } | Op::FindPropStrict { .. })),
        "must not search the scope for the class name: {ops:?}"
    );
}

/// Java `DebugSlot` extra is the carried `debug_linenum`
/// (`ActionBlockEmitter.java:923-929`), which `setPosition` only
/// updates for real positions (`:8476-8494`): a synthetic (pos 0)
/// static var takes the line carried into `$cinit` evaluation —
/// the ctor's position, evaluated earlier in the class statements
/// walk (`CodeGenerator.java:4443-4446`) — not its own (absent)
/// line. A real static var keeps its own mapped line.
#[test]
fn synthetic_static_var_slot_uses_carried_ctor_line() {
    use ash_asc_parser::ast as A;
    let src = "package {\n\
        public class C {\n\
        public function C() {}\n\
        private static var _synth:Object = {};\n\
        private static var _real:Object = {};\n\
        }\n\
        }";
    let mut prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    for pkg in &mut prog.packages {
        for item in &mut pkg.items {
            if let A::PackageItem::Stmt(stmt) = item
                && let A::StmtKind::Class(c) = &mut stmt.as_mut().kind
            {
                for m in &mut c.members {
                    if let A::StmtKind::Var(v) = &mut m.kind
                        && v.bindings.iter().any(|b| b.name == "_synth")
                    {
                        for b in &mut v.bindings {
                            b.span.line = 0;
                        }
                    }
                }
            }
        }
    }
    // Generated-line map: ctor line 3 -> 30, _synth line 4 -> 40,
    // _real line 5 -> 50 (the synthetic slot must not use 40).
    let mut map: Vec<Option<u32>> = vec![None; 8];
    map[3] = Some(30);
    map[4] = Some(40);
    map[5] = Some(50);
    let mut em = ash_abc_emit::Emitter::new();
    em.set_debug(true);
    em.set_debug_ops(true);
    em.set_debug_line_map(Some(map));
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = ruffle_abc(&bytes);
    let cinit = abc.classes[0].init_method.0;
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == cinit)
        .expect("cinit body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut slots: Vec<(String, u32)> = Vec::new();
    while let Ok(op) = reader.read_op() {
        if let Op::Debug {
            register_name,
            extra,
            ..
        } = op
        {
            let at = usize::try_from(register_name.0).expect("pool fits");
            let name = abc
                .constant_pool
                .strings
                .get(at.saturating_sub(1))
                .or_else(|| abc.constant_pool.strings.get(at))
                .map_or_else(String::new, |s| String::from_utf8_lossy(s).into_owned());
            slots.push((name, extra));
        }
    }
    assert_eq!(
        slots,
        vec![("_synth".to_string(), 30), ("_real".to_string(), 50)]
    );
}

#[test]
fn new_enclosing_class_in_instance_member_keeps_scope_search() {
    let (bytes, _) = emit_src(
        r"package {
            public class C {
                public var made:*;
                public function make():void { made = new C(); }
                public function C() {}
            }
        }",
    );
    let ops = body_ops(&bytes, false);
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::ConstructProp { num_args: 0, .. })),
        "expected constructprop C,0 in instance context: {ops:?}"
    );
}
