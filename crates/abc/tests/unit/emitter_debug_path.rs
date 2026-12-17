//! `DebugFile` operand shape: the plain source path for every
//! source-name shape (absolute pass-through outside the cwd,
//! relative sources absolutized then cwd-relativized per FLEX-8,
//! `.` components dropped) — never a `;`-spliced reconstruction,
//! with or without a recorded source-relative directory.

use abc::{AbcFile, Emitter};

fn debug_file_operand(source_name: &str, rel: Option<&str>) -> String {
    let src = "package pkg {\n\
        public class Widget {\n\
            public function Widget() {}\n\
        }\n\
    }";
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_debug_ops(true);
    em.set_source_name(Some(source_name.to_string()));
    em.set_debug_relative_path(rel.map(str::to_string));
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let file = AbcFile::decode(&bytes).expect("fixture decodes");
    let hits: Vec<String> = file
        .pool
        .strings
        .iter()
        .skip(1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .filter(|s| s.ends_with("Widget.as"))
        .collect();
    assert_eq!(hits.len(), 1, "one DebugFile operand: {hits:?}");
    hits.into_iter().next().expect("one hit")
}

#[test]
fn debug_file_operand_is_plain_absolutized_path() {
    // Plain absolute, recorded relative directory ignored.
    assert_eq!(
        debug_file_operand("/work/pkg/Widget.as", Some("pkg")),
        "/work/pkg/Widget.as"
    );
    assert_eq!(
        debug_file_operand("/work/pkg/Widget.as", None),
        "/work/pkg/Widget.as"
    );
    // `.` components are filtered out of absolute paths too.
    assert_eq!(
        debug_file_operand("/work/./pkg/Widget.as", Some("pkg")),
        "/work/pkg/Widget.as"
    );
    // Relative sources absolutize against the current directory,
    // drop `.` components, then cwd-relativize (FLEX-8).
    let expected = "./pkg/Widget.as";
    assert_eq!(debug_file_operand("pkg/Widget.as", Some("pkg")), expected);
    assert_eq!(debug_file_operand("./pkg/./Widget.as", None), expected);
    // `..` resolves lexically against the absolutized prefix.
    assert_eq!(
        debug_file_operand("pkg/../Widget.as", None),
        "./Widget.as"
    );
    assert_eq!(
        debug_file_operand("/work/pkg/../Widget.as", None),
        "/work/Widget.as"
    );
}
