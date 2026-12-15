//! Stage 5b optimizer CLI/Ruffle tests: closed-movie CLI
//! compile, malformed-unit fallback, and the gated Ruffle
//! differential through `link_movie_reported`. Shared link
//! fixtures live in `optimizer_cli_roots.rs`. See
//! `docs/workflow/optimizer-stage5b.md`.

use std::collections::HashSet;

use mxmlc_cli::movie::link::{link_movie, link_movie_reported};

use super::optimizer_cli::{assert_all_verify, compile, dead_inputs, doabcs, scratch};
use super::optimizer_cli_roots::{
    LINK_SHAKE_SRC, SHAKE_TOP_SRC, SHAKE_USED_SRC, emit_abc, shake_config, swf_class_locals,
};

/// Stage 5b CLI closed movie: document `Top` references `Used`
/// (discovered via the source path); `-optimizer.passes=
/// tree-shaking` passes the SWF roots (no unavailable warning),
/// keeps both classes, and — nothing being removable — leaves
/// ABC bytes byte-identical to the default compile. Real
/// removal through the same `link_movie_reported` code path is
/// asserted at link level below (`link_tree_shaking_removes_
/// under_swf_roots`): a CLI-source fixture cannot carry an
/// unreachable class into the merged ABC (one visible
/// definition per file, one source per filespec), whereas
/// precompiled multi-class scripts (SWC catalog units) can and
/// do — that is the link-level fixture shape.
#[test]
fn cli_tree_shaking_closed_movie_keeps_referenced_bytes() {
    let dir = scratch("treeshake-cli-positive");
    std::fs::write(dir.join("Top.as"), SHAKE_TOP_SRC).expect("write Top.as");
    std::fs::write(dir.join("Used.as"), SHAKE_USED_SRC).expect("write Used.as");
    let (code, _, err, default_bytes) = compile(&dir, &[], "shake-pos-default.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    let default_bytes = default_bytes.expect("default swf");
    let default_locals = swf_class_locals(&default_bytes);
    assert!(
        default_locals.contains(&"Used".to_string()),
        "source-path discovery links Used: {default_locals:?}"
    );
    let (code, _, err, shake_bytes) =
        compile(&dir, &["-optimizer.passes=tree-shaking"], "shake-pos.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("unavailable"),
        "closed movie must not warn: {err}"
    );
    let shake_bytes = shake_bytes.expect("shake swf");
    assert_all_verify(&shake_bytes);
    let locals = swf_class_locals(&shake_bytes);
    assert!(locals.contains(&"Top".to_string()), "locals: {locals:?}");
    assert!(locals.contains(&"Used".to_string()), "locals: {locals:?}");
    assert_eq!(
        doabcs(&shake_bytes),
        doabcs(&default_bytes),
        "nothing removable => ABC bytes unchanged"
    );
    // `-optimizer.optimize=true` alone does NOT imply tree
    // shaking (ALL stays the stage 3 set): same bytes here too.
    let (code, _, err, all_bytes) = compile(&dir, &["-optimizer.optimize=true"], "shake-all.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    assert_eq!(doabcs(&all_bytes.expect("all swf")), doabcs(&default_bytes));
}

/// Malformed unit ABC through the movie pipeline with tree
/// shaking selected: the optimizer falls back (Unavailable
/// report) and the link still succeeds with the original bytes
/// in the SWF — never a panic, never partial transforms. (The
/// merge of a malformed unit may itself fall back to the stub;
/// either way the SWF parses and verifies.)
#[test]
fn link_tree_shaking_malformed_unit_falls_back() {
    let units = vec![flex_linker::LinkUnit::new(
        "Bad.as",
        &["Bad"],
        vec![1, 2, 3],
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("Bad");
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("link malformed unit");
    assert_all_verify(&on);
    assert!(
        reports.iter().all(|r| r.classes_removed == 0),
        "malformed input removes nothing: {reports:?}"
    );
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    assert_eq!(
        doabcs(&on),
        doabcs(&off),
        "fallback bytes equal unoptimized link"
    );
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c2 in chars.by_ref() {
                if c2 == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Run one SWF under Ruffle (bounded by `timeout`) and return
/// the observable `avm_trace` messages in order (mirrors the
/// abc-crate oracle harness).
fn run_ruffle(swf: &[u8], tag_name: &str) -> Vec<String> {
    let bin = std::env::var("RUFFLE_BIN").unwrap_or_else(|_| "/usr/bin/ruffle".into());
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-optroots-ruffle-{tag_name}-{}.swf",
        std::process::id()
    ));
    std::fs::write(&dir, swf).expect("write swf");
    let output = std::process::Command::new("timeout")
        .args(["-k", "2s", "10s", &bin, "--no-gui", "-g", "gl"])
        .arg(&dir)
        .env_remove("WAYLAND_DISPLAY")
        .env("RUST_LOG", "avm_trace=info,ruffle=info")
        .output()
        .expect("spawn timeout/ruffle");
    let text = String::from_utf8_lossy(&output.stdout);
    let err = String::from_utf8_lossy(&output.stderr);
    let mut traces: Vec<String> = Vec::new();
    for line in text.lines().chain(err.lines()) {
        let clean = strip_ansi(line);
        if let Some(pos) = clean.find("avm_trace: ") {
            traces.push(clean[pos + "avm_trace: ".len()..].to_string());
        }
    }
    traces
}

/// Stage 5b gated Ruffle differential through the real movie
/// pipeline: the same program linked off vs with explicit
/// opt-in tree shaking (SWF roots from `link_movie_reported`),
/// removal asserted, observable traces must match. Gated on
/// `FLEXSDK_RUFFLE_ORACLE=1` like the abc-crate oracle (see
/// `docs/workflow/optimizer-stage5b.md` for the Xvfb recipe).
#[test]
fn ruffle_differential_link_tree_shaking() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping Ruffle differential (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let bin = std::env::var("RUFFLE_BIN").unwrap_or_else(|_| "/usr/bin/ruffle".into());
    if !std::path::Path::new(&bin).exists() {
        eprintln!("skipping Ruffle differential (no binary at {bin})");
        return;
    }
    let units = vec![flex_linker::LinkUnit::new(
        "ShakeDoc.as",
        &["ShakeDoc"],
        emit_abc(LINK_SHAKE_SRC),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("ShakeDoc");
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("link shaken");
    assert!(
        reports.iter().any(|r| r.classes_removed >= 1),
        "expected ShakeUnused removal through SWF roots: {reports:?}"
    );
    assert_all_verify(&on);
    let expected = vec!["start".to_string(), "used".into(), "end".into()];
    let off_traces = run_ruffle(&off, "off");
    let on_traces = run_ruffle(&on, "on");
    assert_eq!(off_traces, expected, "unoptimized traces");
    assert_eq!(
        on_traces, off_traces,
        "tree-shaken (SWF roots) traces must match"
    );
}
