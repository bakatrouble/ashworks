//! `ashworks build` progress display gating: the
//! display resolves on only for a TTY stderr in an
//! interactive environment, and a non-TTY build's
//! stdout/stderr/SWF are byte-identical to the
//! direct `mxmlc` invocation (the sink is never
//! even attached off-TTY).

use ash_compiler::BuildProgressSink as _;
use ashworks::flex::progress::{
    BLOCK_CI, BLOCK_NO_COLOR, BLOCK_TERM_DUMB, BuildProgressState, ProgressDisplay, resolve_enabled,
};

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

#[test]
fn progress_display_resolves_only_for_interactive_tty() {
    // (stderr_is_tty, blockers) -> enabled
    let cases = [
        ((true, 0), true),
        ((false, 0), false),
        ((true, BLOCK_CI), false),
        ((true, BLOCK_NO_COLOR), false),
        ((true, BLOCK_TERM_DUMB), false),
        ((false, BLOCK_CI | BLOCK_NO_COLOR | BLOCK_TERM_DUMB), false),
    ];
    for ((tty, blockers), expected) in cases {
        assert_eq!(
            resolve_enabled(tty, blockers),
            expected,
            "tty={tty} blockers={blockers}"
        );
    }
}

#[test]
fn progress_state_counts_phases_and_units() {
    let state = BuildProgressState::new();
    assert_eq!(state.current_phase(), ash_compiler::BuildPhase::Discovering);
    assert_eq!(state.units(), (0, 0));

    state.phase(ash_compiler::BuildPhase::Parsing);
    state.units_total(3);
    state.unit_generated();
    state.unit_generated();
    assert_eq!(state.current_phase(), ash_compiler::BuildPhase::Parsing);
    assert_eq!(state.units(), (2, 3));

    state.phase(ash_compiler::BuildPhase::Codegen);
    state.unit_generated();
    assert_eq!(state.current_phase(), ash_compiler::BuildPhase::Codegen);
    assert_eq!(state.units(), (3, 3));
}

#[test]
fn disabled_display_attaches_no_sink_and_runs_plain() {
    let display = ProgressDisplay::with_enabled(false);
    assert!(!display.is_enabled());
    assert!(
        !display.sink().is_attached(),
        "off display must not attach a sink"
    );
    assert_eq!(display.run(|| 42_u8), 42);
    assert_eq!(display.state().units(), (0, 0));
}

#[test]
fn non_tty_build_output_matches_mxmlc_without_progress() {
    let dir = scratch("build-progress");
    std::fs::create_dir_all(dir.join("frameworks/libs")).expect("mkdir libs");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let libs = dir.join("frameworks/libs").to_string_lossy().into_owned();
    let out_arg = out.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend([
        "--output".to_string(),
        out_arg.clone(),
        "--library-path".to_string(),
        libs.clone(),
        "--target-player".to_string(),
        "27.0".to_string(),
        src_arg.clone(),
    ]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let ash_swf = std::fs::read(&out).expect("flex wrote the SWF");
    std::fs::remove_file(&out).expect("remove flex SWF");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend([
        "--output".to_string(),
        out_arg,
        "--compiler.library-path".to_string(),
        libs,
        "--target-player".to_string(),
        "27.0".to_string(),
        src_arg,
    ]);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote the SWF");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity (no progress residue)");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count"
    );
    assert_eq!(
        masked_tag_dump(&ash_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity"
    );
    for label in [
        "discovering sources",
        "generating code",
        "parsing",
        "semantics",
    ] {
        assert!(
            !flex_err.contains(label),
            "progress label {label:?} leaked into stderr: {flex_err}"
        );
        assert!(
            !flex_out.contains(label),
            "progress label {label:?} leaked into stdout: {flex_out}"
        );
    }
}
