//! Stage 4 CLI optimizer wiring tests: explicit `-optimizer.*`
//! opt-in through the real `cli::run` compile pipeline (default
//! output byte-identical with the optimizer explicitly off;
//! requested output verifies), selection errors, and the
//! `link_movie_reported` surface on a unit ABC with dead code.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ash_compiler::mxmlc::cli::run;
use ash_compiler::mxmlc::movie::link::{MovieLinkInputs, link_movie, link_movie_reported};

use super::movie_link::link_inputs;

pub(crate) fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("mxmlc-optstage4-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

pub(crate) fn fixture() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

const TOP_SRC: &str = "package {\n\
public class Top {\n\
public function hold(n:int):int { var s:int = 0; \
for (var i:int = 0; i < n; i++) { s += i; } return s; }\n\
}\n\
}\n";

/// Compile `Top.as` in `dir` with the hermetic fixture config;
/// returns `(exit, stdout, stderr, output_bytes)`.
pub(crate) fn compile(
    dir: &Path,
    extra: &[&str],
    output_name: &str,
) -> (u8, String, String, Option<Vec<u8>>) {
    let output = dir.join(output_name);
    let mut owned: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        format!("--output={}", output.to_string_lossy()),
    ];
    owned.extend(extra.iter().map(std::string::ToString::to_string));
    owned.push(dir.join("Top.as").to_string_lossy().into_owned());
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&owned, &mut out, &mut err);
    let n = if code == std::process::ExitCode::SUCCESS {
        0
    } else if code == std::process::ExitCode::from(1) {
        1
    } else {
        2
    };
    (n, out, err, std::fs::read(&output).ok())
}

/// All `DoAbc2` payloads of a compiled SWF, in tag order.
pub(crate) fn doabcs(swf: &[u8]) -> Vec<Vec<u8>> {
    let buf = swf::decompress_swf(swf).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(d) => Some(d.data.to_vec()),
            _ => None,
        })
        .collect()
}

pub(crate) fn assert_all_verify(swf: &[u8]) {
    let payloads = doabcs(swf);
    assert!(!payloads.is_empty(), "expected DoAbc2 tags");
    for abc in &payloads {
        let report = ash_abc_core::verify_abc(abc).expect("abc decodes");
        assert!(report.is_ok(), "failures: {:?}", report.failures);
    }
}

#[test]
fn default_output_is_unchanged_by_explicit_off() {
    let dir = scratch("default-off");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, default_bytes) = compile(&dir, &[], "default.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    let (code, _, err, off_bytes) = compile(&dir, &["-optimizer.optimize=false"], "off.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    // Compare ABC payloads, not whole SWFs: ProductInfo embeds a
    // build timestamp, so any two compiles differ there.
    let default_bytes = default_bytes.expect("default swf");
    assert_eq!(
        doabcs(&default_bytes),
        doabcs(&off_bytes.expect("off swf")),
        "default (optimizer off) ABC bytes must not change"
    );
    // The historic explicit veto also wins over `-optimize=true`
    // for the ABC passes (merge shape stays the historic one).
    let (code, _, err, veto_bytes) = compile(
        &dir,
        &["-optimize=true", "-optimizer.optimize=false"],
        "veto.swf",
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert_eq!(
        doabcs(&default_bytes),
        doabcs(&veto_bytes.expect("veto swf"))
    );
}

#[test]
fn explicitly_requested_output_verifies() {
    let dir = scratch("requested");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    for (label, extra) in [
        ("new flag", vec!["-optimizer.optimize=true"]),
        ("passes imply on", vec!["-optimizer.passes=nop-removal"]),
        ("historic explicit", vec!["-optimize=true"]),
        ("historic dotted explicit", vec!["-compiler.optimize=true"]),
    ] {
        let output = format!("{}.swf", label.replace(' ', "-"));
        let (code, _, err, bytes) = compile(&dir, &extra, &output);
        assert_eq!(code, 0, "{label}: stderr was: {err}");
        assert!(
            !err.contains("unavailable"),
            "{label}: unexpected unavailable warning: {err}"
        );
        let bytes = bytes.unwrap_or_else(|| panic!("{label}: no output swf"));
        assert_all_verify(&bytes);
    }
}

#[test]
fn unknown_and_conflicting_selection_are_config_errors() {
    let dir = scratch("bad-selection");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, bytes) = compile(&dir, &["-optimizer.passes=bogus"], "bogus.swf");
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("bogus"), "stderr was: {err}");
    assert!(err.contains("optimizer.passes"), "stderr was: {err}");
    assert!(bytes.is_none(), "no output on a selection error");
    let (code, _, err, _) = compile(
        &dir,
        &["-optimizer.optimize=false", "-optimizer.passes=nop-removal"],
        "conflict.swf",
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("optimizer.passes"), "stderr was: {err}");
    assert!(err.contains("conflict"), "stderr was: {err}");
    let (code, _, err, _) = compile(&dir, &["-optimizer.passes="], "empty.swf");
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("optimizer.passes"), "stderr was: {err}");
}

/// Unit ABC with dead code after `return` (mirrors the stage 3
/// Ruffle fixture shape; traces kept so the dead `trace` emits).
pub(crate) fn dead_code_abc() -> Vec<u8> {
    let src = "package {\n\
import flash.display.Sprite;\n\
public class OptDoc extends Sprite {\n\
public function OptDoc() { trace(\"start\"); helper(); trace(\"end\"); }\n\
private function helper():void { trace(\"h\"); return; trace(\"dead\"); }\n\
}\n\
}\n";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

pub(crate) fn dead_inputs<'a>(
    units: &'a [ash_linker::LinkUnit],
    bootstrap: &'a ash_linker::FlexBootstrap,
    reachable: &'a HashSet<String>,
    optimizer: Option<ash_abc_core::OptimizeConfig>,
) -> MovieLinkInputs<'a> {
    MovieLinkInputs {
        optimizer,
        ..link_inputs(units, bootstrap, reachable)
    }
}

#[test]
fn link_level_requested_optimizer_applies_dead_code_removal() {
    let units = vec![ash_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("OptDoc");
    // Off: today's bytes, no reports.
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    assert_all_verify(&off);
    // On (all passes): report shows the dead-code transformation
    // survived into the SWF's ABC; output verifies.
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(ash_abc_core::OptimizeConfig::new(true)),
    ))
    .expect("link on");
    assert_all_verify(&on);
    assert!(
        reports
            .iter()
            .any(|r| r.applied_transforms && r.dead_removed > 0),
        "reports: {reports:?}"
    );
    assert!(
        reports
            .iter()
            .all(|r| r.outcome != ash_abc_core::OptimizeOutcome::Unavailable),
        "reports: {reports:?}"
    );
    // Selected subset: nop-removal only cannot claim dead removal.
    let (_, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(ash_abc_core::OptimizeConfig::only(
            ash_abc_core::OptimizePass::NopRemoval,
        )),
    ))
    .expect("link nop only");
    assert!(
        reports.iter().all(|r| r.dead_removed == 0),
        "reports: {reports:?}"
    );
    assert!(
        reports
            .iter()
            .all(|r| r.selected_passes == vec!["nop-removal"]),
        "reports: {reports:?}"
    );
}

/// Stage 5b: `-optimizer.passes=tree-shaking` on a closed
/// single-unit movie (`Top` is the document class and the only
/// class): roots are passed, nothing is removable, so there is
/// no unavailable warning and ABC bytes are unchanged.
#[test]
fn tree_shaking_selection_runs_closed_world_and_keeps_rooted_bytes() {
    let dir = scratch("treeshake-cli");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, default_bytes) = compile(&dir, &[], "shake-default.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    let (code, _, err, shake_bytes) =
        compile(&dir, &["-optimizer.passes=tree-shaking"], "shake.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("unavailable"),
        "closed single-unit movie must not warn: {err}"
    );
    let shake_bytes = shake_bytes.expect("shake swf");
    assert_all_verify(&shake_bytes);
    assert_eq!(
        doabcs(&shake_bytes),
        doabcs(&default_bytes.expect("default swf")),
        "rooted class kept => ABC bytes unchanged"
    );
}

/// Pool cleanup: `-optimizer.passes=pool-cleanup` parses and runs
/// on a real compile (no unavailable warning, output verifies).
#[test]
fn pool_cleanup_selection_runs_and_verifies() {
    let dir = scratch("pool-cli");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, bytes) = compile(&dir, &["-optimizer.passes=pool-cleanup"], "pool.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("unavailable"),
        "pool-cleanup must run clean on this compile: {err}"
    );
    assert_all_verify(&bytes.expect("pool swf"));
}

/// Pure-pop: `-optimizer.passes=pure-pop` parses and runs on a
/// real compile (no unavailable warning, output verifies). The
/// pass firing itself is proven at the abc level
/// (`optimizer_pure_pop`); this pins the CLI name acceptance.
#[test]
fn pure_pop_selection_runs_and_verifies() {
    let dir = scratch("purepop-cli");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, bytes) = compile(&dir, &["-optimizer.passes=pure-pop"], "purepop.swf");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("unavailable"),
        "pure-pop must run clean on this compile: {err}"
    );
    assert_all_verify(&bytes.expect("pure-pop swf"));
}

/// Const passes: `-optimizer.passes=const-fold,const-branch`
/// parses and runs on a real compile (no unavailable warning,
/// output verifies). Firing is proven at the abc level
/// (`optimizer_const_*`); this pins CLI name acceptance.
#[test]
fn const_passes_selection_runs_and_verifies() {
    let dir = scratch("const-cli");
    std::fs::write(dir.join("Top.as"), TOP_SRC).expect("write Top.as");
    let (code, _, err, bytes) = compile(
        &dir,
        &["-optimizer.passes=const-fold,const-branch"],
        "const.swf",
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("unavailable"),
        "const passes must run clean on this compile: {err}"
    );
    assert_all_verify(&bytes.expect("const swf"));
}

/// Link-level: dead-code removal orphans the dead `trace` string;
/// pool cleanup selected after it removes that entry (report
/// counts only verified/emitted removals).
#[test]
fn link_level_pool_cleanup_after_dead_code() {
    let units = vec![ash_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("OptDoc");
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::DeadCode)
        .with(ash_abc_core::OptimizePass::PoolCleanup);
    let config = ash_abc_core::OptimizeConfig::with_passes(sel);
    let (on, reports) =
        link_movie_reported(dead_inputs(&units, &bootstrap, &reachable, Some(config)))
            .expect("link on");
    assert_all_verify(&on);
    assert!(
        reports
            .iter()
            .any(|r| r.dead_removed > 0 && r.pool_entries_removed > 0),
        "reports: {reports:?}"
    );
    assert!(
        reports
            .iter()
            .all(|r| r.outcome != ash_abc_core::OptimizeOutcome::Unavailable),
        "reports: {reports:?}"
    );
    assert!(
        reports
            .iter()
            .all(|r| r.applied_pass_names().contains(&"pool-cleanup")),
        "reports: {reports:?}"
    );
}
