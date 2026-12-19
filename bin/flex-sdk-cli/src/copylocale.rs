//! Legacy `copylocale` adapter (FLEX-302): the copy phase
//! lives in the `flex-copylocale` library (kit signature);
//! this module wires its in-process bundle compile to the
//! legacy `compc` pipeline, which still speaks the
//! `fmt::Write` signature pending its own kit port (cli
//! C4'). The `io`→`fmt` bridge below is localized to that
//! seam. The historical `copylocale` binary stays in this
//! crate as a thin main over [`run`].

use flex_cli_kit::{ExitCode, Invocation};

/// Adapter letting the legacy `compc` pipeline (a
/// `fmt::Write` tool) write to the kit's `io::Write`
/// streams for the duration of one compile.
struct IoFmt<'a>(&'a mut dyn std::io::Write);

impl std::fmt::Write for IoFmt<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0
            .write_all(text.as_bytes())
            .map_err(|_| std::fmt::Error)
    }
}

/// Run `copylocale` over the invocation: the library copy
/// phase with `compc` as its bundle compiler, plus the
/// dispatch's `FLEX_IDS_STATS` post-run hook (preserved
/// from the pre-FLEX-302 dispatch wiring).
pub fn run(inv: &mut Invocation<'_>) -> ExitCode {
    let mut compc =
        |args: &[String], out: &mut dyn std::io::Write, err: &mut dyn std::io::Write| {
            // `CopyLocale.compileSWC` drops the compc result
            // (errors are only logged), exactly as before.
            let _ = flex_compiler::compc::run(args, &mut IoFmt(out), &mut IoFmt(err));
        };
    let code = flex_copylocale::run(inv, &mut compc);
    crate::dispatch::report_ids_stats(&mut IoFmt(inv.stderr()));
    code
}
