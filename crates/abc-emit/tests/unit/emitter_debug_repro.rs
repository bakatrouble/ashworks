//! Reproducible `DebugFile` naming (FLEX-8).

use abc_core::UnifiedAbc;
use abc_emit::Emitter;

/// Reproducible builds (FLEX-8): a source under the working
/// directory gets a cwd-relative `DebugFile` (`./…`), never the
/// machine's absolute checkout path; sources outside the cwd keep
/// their absolute form (see the `/work/pkg` case above).
#[test]
fn debugfile_under_cwd_is_relative() {
    let src = "package pkg { public class Widget { public function Widget() {} } }";
    let prog = asc_parser::parser::parse(src).expect("fixture must parse");
    let cwd = std::env::current_dir().expect("cwd");
    let cwd_str = cwd.to_string_lossy().into_owned();
    for (file, rel, want) in [
        (
            cwd.join("pkg/Widget.as").to_string_lossy().into_owned(),
            Some("pkg"),
            "./pkg/Widget.as",
        ),
        (
            cwd.join("Main.as").to_string_lossy().into_owned(),
            None,
            "./Main.as",
        ),
    ] {
        let mut em = Emitter::new();
        em.set_debug(true);
        em.set_debug_ops(true);
        em.set_source_name(Some(file.clone()));
        em.set_debug_relative_path(rel.map(str::to_string));
        em.emit_program(&prog).expect("fixture must emit");
        let bytes = em.finish();
        let decoded = UnifiedAbc::decode(&bytes).expect("fixture decodes");
        let strings: Vec<String> = decoded
            .pool
            .strings
            .iter()
            .skip(1)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .collect();
        assert!(
            strings.iter().any(|s| s == want),
            "debug string {want} missing for {file}: {strings:?}"
        );
        assert!(
            !strings.iter().any(|s| s.contains(cwd_str.as_str())),
            "absolute cwd leaked into strings for {file}: {strings:?}"
        );
    }
}
