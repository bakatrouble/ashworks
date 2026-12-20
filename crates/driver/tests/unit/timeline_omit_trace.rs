//! Authored `OmitTraceActions` on the XFL publish path
//! (`EmitOptions::omit_trace_authored`): timeline generation
//! strips only bare statement `trace(...)` calls proven to
//! resolve to the global builtin (no same-named binding in
//! scope, no `with`, statement position); member, shadowed,
//! value-position and `with`-enclosed calls are preserved.
//! Unauthored compiles keep today's name-based emitter
//! omission byte-identical.

use ash_resolve::abc_emit::{
    EmitOptions, FrameScript, InstanceSlot, emit_document_timeline_class, emit_timeline_class,
};

fn authored() -> EmitOptions {
    EmitOptions {
        omit_trace_authored: true,
        ..Default::default()
    }
}

fn pool_has(bytes: &[u8], marker: &str) -> bool {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured decode");
    abc.pool
        .strings
        .iter()
        .any(|s| String::from_utf8_lossy(s) == marker)
}

fn emit(src: &str, opts: &EmitOptions) -> Vec<u8> {
    emit_timeline_class(
        "sparkle",
        &[FrameScript {
            frame_index: 0,
            source: src,
        }],
        opts,
    )
    .expect("timeline ABC")
}

#[test]
fn authored_omit_strips_proven_global_statement_trace() {
    let bytes = emit("trace(\"zqxGlobal\"); stop();", &authored());
    assert!(!pool_has(&bytes, "zqxGlobal"), "global trace stripped");
    assert!(!pool_has(&bytes, "trace"), "no trace multiname remains");
    // Conditional statement position (braced and bare) strips too.
    let bytes = emit(
        "if (true) { trace(\"zqxCond\"); } if (true) trace(\"zqxCond2\");",
        &authored(),
    );
    assert!(!pool_has(&bytes, "zqxCond"));
    assert!(!pool_has(&bytes, "zqxCond2"));
    // Nested function literal with a clean scope strips inside.
    let bytes = emit(
        "var f:Function = function():void { trace(\"zqxNested\"); };",
        &authored(),
    );
    assert!(!pool_has(&bytes, "zqxNested"));
}

#[test]
fn authored_omit_preserves_member_and_shadowed_trace() {
    // Member call: receiver trace is never the global builtin.
    let bytes = emit("var o:Object; o.trace(\"zqxMember\");", &authored());
    assert!(pool_has(&bytes, "zqxMember"), "member trace preserved");
    // Local var holding a function shadows the builtin.
    let bytes = emit(
        "var trace:Function = function(x):void {}; trace(\"zqxShadow\");",
        &authored(),
    );
    assert!(pool_has(&bytes, "zqxShadow"), "local trace preserved");
    // Parameter named trace shadows inside its function.
    let bytes = emit(
        "function f(trace:Function):void { trace(\"zqxParam\"); } f(null);",
        &authored(),
    );
    assert!(pool_has(&bytes, "zqxParam"), "param trace preserved");
    // Top-level function named trace in another frame becomes a
    // class trait: the frame-0 bare call resolves to it.
    let bytes = emit_timeline_class(
        "sparkle",
        &[
            FrameScript {
                frame_index: 0,
                source: "trace(\"zqxCross\");",
            },
            FrameScript {
                frame_index: 1,
                source: "function trace(x):void {}",
            },
        ],
        &authored(),
    )
    .expect("timeline ABC");
    assert!(pool_has(&bytes, "zqxCross"), "cross-frame trace preserved");
    // Value-position trace call is not a statement: preserved.
    let bytes = emit("var v:* = trace(\"zqxValue\");", &authored());
    assert!(pool_has(&bytes, "zqxValue"), "value trace preserved");
    // `with` scope: bare trace may be a member of the target.
    let bytes = emit("with (this) { trace(\"zqxWith\"); }", &authored());
    assert!(pool_has(&bytes, "zqxWith"), "with trace preserved");
}

#[test]
fn authored_omit_slot_named_trace_preserves_on_document() {
    let src = "trace(\"zqxSlot\");";
    let shadowed = emit_document_timeline_class(
        "Test_fla",
        &[FrameScript {
            frame_index: 0,
            source: src,
        }],
        &[InstanceSlot {
            name: "trace",
            type_qname: "flash.display.MovieClip",
        }],
        &authored(),
    )
    .expect("document timeline ABC");
    assert!(pool_has(&shadowed, "zqxSlot"), "slot trace preserved");
    let clean = emit_document_timeline_class(
        "Test_fla",
        &[FrameScript {
            frame_index: 0,
            source: src,
        }],
        &[InstanceSlot {
            name: "stats",
            type_qname: "flash.display.MovieClip",
        }],
        &authored(),
    )
    .expect("document timeline ABC");
    assert!(!pool_has(&clean, "zqxSlot"), "global trace stripped");
}

#[test]
fn authored_omit_include_blocks_stripping() {
    // `#include` nodes reach timeline generation unexpanded
    // (the raw parser keeps `StmtKind::Include`; only the ASC
    // adapter splices includes), so an included file could
    // bind `trace` in the authored source: nothing strips.
    let bytes = emit("include \"foo.as\";\ntrace(\"zqxInclude\");", &authored());
    assert!(pool_has(&bytes, "zqxInclude"), "include keeps trace");
    assert!(pool_has(&bytes, "trace"), "trace call intact");
    let bytes = emit(
        "function f():void {\ninclude \"foo.as\";\ntrace(\"zqxIncFn\");\n}\nf();",
        &authored(),
    );
    assert!(
        pool_has(&bytes, "zqxIncFn"),
        "include in function keeps trace"
    );
}

#[test]
fn unauthored_omit_behavior_unchanged_and_debug_wins() {
    // Unauthored (today's path): name-based emitter omission
    // strips even a shadowed trace, exactly as before.
    let bytes = emit(
        "var trace:Function = function(x):void {}; trace(\"zqxLegacy\");",
        &EmitOptions::default(),
    );
    assert!(!pool_has(&bytes, "zqxLegacy"), "legacy omission unchanged");
    // Debug disables omission entirely (reference
    // `omitTrace = !debug && omitTraceStatements`).
    let debug_opts = EmitOptions {
        debug: true,
        ..authored()
    };
    let bytes = emit("trace(\"zqxDebug\");", &debug_opts);
    assert!(pool_has(&bytes, "zqxDebug"), "debug keeps trace");
}
