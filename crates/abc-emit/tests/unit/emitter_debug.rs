//! `abc` emitter debug/stripped modes, the qualified-`implements`
//! regression, and the AS3 corpus sweep.

use super::emitter_fixtures::{emit_src, extract_mxml_script, ruffle_abc, ruffle_dotted};
use ash_abc_core::UnifiedAbc;
use ash_abc_emit::{Emitter, emit_program};

/// The first-interface-dependency mark round-trips through the setter
/// the driver plumbing drives (default off).
#[test]
fn interface_first_dep_setter_roundtrips() {
    let mut emitter = Emitter::new();
    assert!(!emitter.interface_first_dep());
    emitter.set_interface_first_dep(true);
    assert!(emitter.interface_first_dep());
    emitter.set_interface_first_dep(false);
    assert!(!emitter.interface_first_dep());
}

/// An already package-qualified `implements` is never re-prefixed with
/// the current package (regression: `pkg.pkg.IFoo`).
#[test]
fn qualified_implements_is_never_reprefixed() {
    let (bytes, _) = emit_src(
        "package pkg { public class MyClass extends flash.display.Sprite implements pkg.IFoo {} }",
    );
    let file = UnifiedAbc::decode(&bytes).expect("fixture decodes");
    let strings: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(
        !strings.iter().any(|s| s == "pkg.pkg.IFoo"),
        "re-prefixed interface leaked: {strings:?}"
    );
    let r = ruffle_abc(&bytes);
    let mut ifaces = Vec::new();
    for inst in &r.instances {
        for iface in &inst.interfaces {
            if iface.0 == 0 {
                continue;
            }
            let at = usize::try_from(iface.0 - 1).expect("pool fits");
            if let Some(mn) = r.constant_pool.multinames.get(at)
                && let Some(dotted) = ruffle_dotted(&r.constant_pool, mn)
            {
                ifaces.push(dotted);
            }
        }
    }
    assert_eq!(ifaces, vec!["pkg.IFoo".to_string()]);
}

/// Default (release) mode carries no `MethodInfo` debug names and no
/// parameter names — the binary-SDK blessed ABCs have neither.

#[test]
fn stripped_by_default_no_debug_or_param_names() {
    let (bytes, _) = emit_src(
        "package { public class basicLoader { public function basicLoader() {} private function enterFrameHandler(event:*):void {} } }",
    );
    let file = UnifiedAbc::decode(&bytes).expect("fixture decodes");
    let strings: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(
        !strings.iter().any(|s| s.contains('/')),
        "debug path leaked: {strings:?}"
    );
    assert!(
        !strings.iter().any(|s| s == "event"),
        "param name leaked: {strings:?}"
    );
    let r = ruffle_abc(&bytes);
    for m in &r.methods {
        use swf::avm2::types::MethodFlags;
        assert!(
            !m.flags.contains(MethodFlags::HAS_PARAM_NAMES),
            "param-name flag set in stripped mode"
        );
        assert!(
            m.params.iter().all(|p| p.name.is_none()),
            "param name recorded in stripped mode"
        );
    }
}

/// Opt-in debug mode (`-optimize=false` parity) keeps `MethodInfo`
/// debug names and parameter names.

#[test]
fn debug_mode_keeps_names() {
    let prog = ash_asc_parser::parser::parse(
        "package { public class basicLoader { public function basicLoader() {} private function enterFrameHandler(event:*):void {} } }",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip debug ABC");
    ruffle_abc(&bytes);
    let file = UnifiedAbc::decode(&bytes).expect("fixture decodes");
    let strings: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    for want in [
        "basicLoader/basicLoader",
        "basicLoader/private:enterFrameHandler",
        "event",
    ] {
        assert!(
            strings.iter().any(|s| s == want),
            "debug string {want} missing: {strings:?}"
        );
    }
}

/// Debug-line placement follows the reference per-node position model:
/// every node evaluation sets the position (`CodeGenerator.checkFeature`
/// → `Emitter.setPosition`, `CodeGenerator.java:4964-4974`), and the
/// emitter flushes it only before ops whose `ActionBlockEmitter`
/// method calls `flushDebugInfo` — `NewArray` (:5208), `FindProperty`
/// (:3803), `HasNext` (:6106), `Return`, `LoadRegister`.
/// String pushes never flush (`PushString`, :5880), so a flush can land
/// mid-expression: before `newarray` for a multi-line object field, at
/// the for-in back-edge `hasnext2`, before a bare `returnvoid`, and after
/// the `"x"` push of an `in` condition (before its `getlocal` RHS load).
#[test]
fn debug_lines_flush_at_flushing_ops_mid_expression() {
    use swf::avm2::types::Op;
    let lines = [
        "package {",                                                 // 1
        "  public class C {",                                        // 2
        "    private var _info:Object;",                             // 3
        "    private var sinkCount:int;",                            // 4
        "    public function info():Object",                         // 5
        "    {",                                                     // 6
        "      if (!_info)",                                         // 7
        "      {",                                                   // 8
        "        _info = {",                                         // 9
        "          a: [ \"x\" ],",                                   // 10
        "          b: flash.system.ApplicationDomain.currentDomain", // 11
        "        };",                                                // 12
        "      }",                                                   // 13
        "      return _info;",                                       // 14
        "    }",                                                     // 15
        "    public function loop(m:Object):void",                   // 16
        "    {",                                                     // 17
        "      for (var k:Object in m)",                             // 18
        "        sinkCount = 1;",                                    // 19
        "    }",                                                     // 20
        "    public function h(o:Object):void",                      // 21
        "    {",                                                     // 22
        "      if (!o)",                                             // 23
        "        return;",                                           // 24
        "      if (\"x\" in o)",                                     // 25
        "        sinkCount = 2;",                                    // 26
        "    }",                                                     // 27
        "  }",                                                       // 28
        "}",                                                         // 29
    ];
    let src = lines.join("\n");
    let prog = ash_asc_parser::parser::parse(&src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_debug_ops(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip debug ABC");
    let abc = ruffle_abc(&bytes);
    let bodies: Vec<Vec<Op>> = abc
        .method_bodies
        .iter()
        .map(|b| {
            let mut reader = swf::avm2::read::Reader::new(&b.code);
            let mut ops = Vec::new();
            while let Ok(op) = reader.read_op() {
                ops.push(op);
            }
            ops
        })
        .collect();
    let has_pair = |line: u32, f: fn(&Op) -> bool| {
        bodies.iter().any(|ops| {
            ops.windows(2)
                .any(|w| matches!(w[0], Op::DebugLine { line_num } if line_num == line) && f(&w[1]))
        })
    };
    assert!(
        has_pair(10, |op| matches!(op, Op::NewArray { .. })),
        "expected DebugLine 10 immediately before newarray (object field a)"
    );
    assert!(
        has_pair(11, |op| matches!(
            op,
            Op::FindPropStrict { .. } | Op::GetLex { .. } | Op::GetProperty { .. }
        )),
        "expected DebugLine 11 immediately before the field-b value load"
    );
    assert!(
        has_pair(18, |op| matches!(op, Op::HasNext2 { .. })),
        "expected DebugLine 18 (for line) immediately before hasnext2 back-edge"
    );
    assert!(
        has_pair(24, |op| matches!(op, Op::ReturnVoid)),
        "expected DebugLine 24 (bare return line) immediately before returnvoid"
    );
    let in_ordered = bodies.iter().any(|ops| {
        ops.windows(3).any(|w| {
            matches!(&w[0], Op::PushString { .. })
                && matches!(w[1], Op::DebugLine { line_num: 25 })
                && matches!(w[2], Op::GetLocal { .. })
        })
    });
    assert!(
        in_ordered,
        "expected pushstring, DebugLine 25, getlocal order for the `in` condition"
    );
}

/// Packaged debug names follow `Context.debugName`: class members
/// record as `{pkg}:{Class}/{member}` (the package is the namespace
/// part, not a `/`-segment), interface members as
/// `{pkg}:{Iface}/{pkg}:{Iface}:{member}`, and the `DebugFile`
/// operand is the plain absolutized source path (no `;` splice of the
/// source-relative directory).
#[test]
fn packaged_debug_names_and_debugfile_splice() {
    let src = "package pkg {\n\
        public interface IFace { function m():void; }\n\
        public class Widget implements IFace {\n\
            public function Widget() {}\n\
            public function m():void {}\n\
            private function helper(x:int):int { return x; }\n\
        }\n\
        public function topFn(a:int):int { return a; }\n\
    }";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_debug_ops(true);
    em.set_source_name(Some("/work/pkg/Widget.as".to_string()));
    em.set_debug_relative_path(Some("pkg".to_string()));
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let file = UnifiedAbc::decode(&bytes).expect("fixture decodes");
    let strings: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    for want in [
        "pkg:Widget/Widget",
        "pkg:Widget/m",
        "pkg:Widget/private:helper",
        "pkg:IFace/pkg:IFace:m",
        "pkg:topFn",
        "/work/pkg/Widget.as",
    ] {
        assert!(
            strings.iter().any(|s| s == want),
            "debug string {want} missing: {strings:?}"
        );
    }
}

/// Emit every `~/tmp/flex-samples/as3` sample and re-parse with the
/// Ruffle reader. Skips (green) when the directory is absent so other
/// machines stay green.

#[test]
fn corpus_emit_ruffle() {
    let dir = std::path::PathBuf::from(std::env::var("FLEX_SAMPLES_AS3").unwrap_or_else(|_| {
        format!(
            "{}/tmp/flex-samples/as3",
            std::env::var("HOME").unwrap_or_default()
        )
    }));
    if !dir.is_dir() {
        return;
    }
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x.eq_ignore_ascii_case("as"))
                || p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("mxml"))
        })
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "as3 corpus must not be empty");
    let mut ok = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for path in &entries {
        let src = std::fs::read_to_string(path).unwrap();
        let src = if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("mxml"))
        {
            match extract_mxml_script(&src) {
                Some(s) => s,
                None => continue,
            }
        } else {
            src
        };
        // Strip a leading BOM if present (samples ship one).
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src);
        let prog = match ash_asc_parser::parser::parse(src) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{}: parse {e}", path.display()));
                continue;
            }
        };
        match emit_program(&prog) {
            Ok((bytes, _)) => {
                if let Err(e) = swf::avm2::read::Reader::new(&bytes).read().map(|_| ()) {
                    failures.push(format!("{}: ruffle {e:?}", path.display()));
                } else if UnifiedAbc::round_trip(&bytes).is_err() {
                    failures.push(format!(
                        "{}: UnifiedAbc round-trip mismatch",
                        path.display()
                    ));
                } else {
                    ok += 1;
                }
            }
            Err(e) => failures.push(format!("{}: emit {e}", path.display())),
        }
    }
    assert!(
        failures.is_empty(),
        "{ok} emitted, {} failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(ok >= 30, "expected most samples to emit, got {ok}");
}

/// Java `Context.debugName` (`Context.java:1610-1646`) over the
/// namespace ids from `FlowAnalyzer.computeNamespaces`
/// (`FlowAnalyzer.java:3080-3178`): private -> `private:`,
/// protected -> `protected:`, internal/default -> package-uri `:`,
/// public -> no part (public namespace name is empty).
#[test]
fn debug_method_names_carry_access_namespace_part() {
    let src = "package p { public class C { \
        protected function prot():void {} \
        public function pub():void {} \
        internal function intern():void {} \
        private function priv():void {} \
        function deflt():void {} \
        protected function get pg():int { return 1; } \
        } }";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let file = UnifiedAbc::decode(&bytes).expect("fixture decodes");
    let strings: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect();
    for want in [
        "p:C/protected:prot",
        "p:C/pub",
        "p:C/p:intern",
        "p:C/private:priv",
        "p:C/p:deflt",
        "p:C/protected:pg/get",
    ] {
        assert!(
            strings.iter().any(|s| s == want),
            "debug name {want} missing: {strings:?}"
        );
    }
}
