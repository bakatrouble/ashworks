//!  tests: plain progress lines are
//! throttled phase/symbol lines, the timing
//! table aggregates marks, and `--progress`
//! leaves stdout + exit code unchanged.

use std::sync::Arc;

use ash_decompiler::progress::{PlainTicker, ProgressState, poll_plain, timing_lines};
use ffdec_lib::flash::xfl::progress::{XflPhase, XflProgressSink};

#[test]
fn plain_ticker_emits_phase_and_throttled_symbol_lines() {
    let state = ProgressState::new();
    state.phase(XflPhase::Load);
    let mut ticker = PlainTicker::default();
    let mut out: Vec<u8> = Vec::new();

    poll_plain(&mut out, &state, &mut ticker);
    state.phase(XflPhase::Symbols);
    state.symbols_total(100);
    poll_plain(&mut out, &state, &mut ticker);
    for _ in 0..7 {
        state.symbol_completed();
    }
    poll_plain(&mut out, &state, &mut ticker);
    // Same bucket: no new line.
    state.symbol_completed();
    poll_plain(&mut out, &state, &mut ticker);
    for _ in 0..50 {
        state.symbol_completed();
    }
    poll_plain(&mut out, &state, &mut ticker);
    state.phase(XflPhase::Done);
    poll_plain(&mut out, &state, &mut ticker);

    let text = String::from_utf8(out).expect("utf8 lines");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "ffdec: loading SWF",
            "ffdec: converting symbols",
            "ffdec: converting symbols 0/100",
            "ffdec: converting symbols 7/100",
            "ffdec: converting symbols 58/100",
        ],
        "throttled lines: {text:?}"
    );
}

#[test]
fn timing_lines_aggregate_phase_marks() {
    let state = ProgressState::new();
    state.phase(XflPhase::Load);
    state.phase(XflPhase::Symbols);
    state.symbols_total(3);
    for _ in 0..3 {
        state.symbol_completed();
    }
    state.phase(XflPhase::Done);
    let lines = timing_lines(&state);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("ffdec-profile: loading SWF wall=")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("ffdec-profile: converting symbols wall=")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("ffdec-profile: total wall=")),
        "{lines:?}"
    );
    assert_eq!(state.symbols(), (3, 3));
}

#[test]
fn decompile_progress_flag_keeps_stdout_line() {
    let dir = crate::fixtures::temp_dir("progress-flag");
    let path = dir.join("movie.swf");
    std::fs::write(&path, crate::fixtures::minimal_timeline_swf()).expect("fixture written");
    let plain_out = dir.join("plain.xfl");
    let (code_plain, stdout_plain, _) = crate::run(&[
        "decompile",
        &path.display().to_string(),
        "--output",
        &plain_out.display().to_string(),
    ]);
    let progress_out = dir.join("progress.xfl");
    let (code_progress, stdout_progress, _) = crate::run(&[
        "decompile",
        &path.display().to_string(),
        "--output",
        &progress_out.display().to_string(),
        "--progress",
    ]);
    assert_eq!(code_plain, std::process::ExitCode::SUCCESS);
    assert_eq!(code_progress, std::process::ExitCode::SUCCESS);
    assert_eq!(
        stdout_progress.replace(&progress_out.display().to_string(), "OUT"),
        stdout_plain.replace(&plain_out.display().to_string(), "OUT"),
        "stdout line unchanged by --progress"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plain_ticker_does_not_deadlock_stderr_writers() {
    // Regression (a hang seen on a loaded host): the plain
    // ticker must not hold the stderr lock across
    // polls — the work thread writes warnings to
    // the same stderr. Writes here go to the real
    // process stderr (captured per-test by nextest).
    use std::io::Write as _;

    let state = Arc::new(ProgressState::new());
    let result = ash_decompiler::progress::run_tracked(
        &state,
        ash_decompiler::progress::Mode::Plain,
        || {
            for _ in 0..5 {
                let mut stderr = std::io::stderr().lock();
                let _ = writeln!(stderr, "progress-test: work stderr write");
                drop(stderr);
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            42_u8
        },
    );
    assert_eq!(result, 42);
}

#[test]
fn progress_state_is_the_sink() {
    let state: Arc<dyn XflProgressSink> = Arc::new(ProgressState::new());
    state.phase(XflPhase::Writing);
    state.symbols_total(2);
    state.symbol_completed();
    state.symbol_completed();
}
