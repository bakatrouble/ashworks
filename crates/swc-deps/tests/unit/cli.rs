//! Direct unit tests (no reference binary): hash-order
//! simulation vectors, Java split/parse semantics through
//! the library entry point, and `formatText` wrapping.

use flex_swc_deps::config::Buffer;
use flex_swc_deps::help::format_text;
use flex_swc_deps::javahash::{JavaHashMap, java_string_hash};

fn run_lib(args: &[String]) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = flex_cli_kit::Invocation::new(args, &mut out, &mut err);
    let code = flex_swc_deps::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("swcdepends stdout is utf8"),
        String::from_utf8(err).expect("swcdepends stderr is utf8"),
    )
}

#[test]
fn java_hash_order_vectors() {
    // "a"=97, "b"=98, ... single-char strings hash to their
    // code point; spread h^(h>>16) is identity below 2^16, so
    // iteration is bucket order at capacity 16.
    assert_eq!(java_string_hash("a"), 97);
    let mut map = JavaHashMap::new();
    for k in ["b", "a", "c"] {
        map.put(k);
    }
    assert_eq!(map.iteration_order(), ["a", "b", "c"]);
    // Duplicate put keeps the original slot.
    map.put("a");
    assert_eq!(map.iteration_order(), ["a", "b", "c"]);
    // Removal preserves sibling order.
    assert!(map.remove("b"));
    assert_eq!(map.iteration_order(), ["a", "c"]);
}

#[test]
fn capacity_five_allocates_eight() {
    // HashSet(5) (the Vertex predecessor sets) allocates
    // tableSizeFor(5) = 8 buckets on first put.
    let mut map = JavaHashMap::with_capacity(5);
    for k in ["h", "a", "g", "b", "f", "c", "e", "d"] {
        map.put(k);
    }
    // Buckets at cap 8: a=97->1, b=98->2, c=99->3, d=100->4,
    // e=101->5, f=102->6, g=103->7, h=104->0; the 7th insert
    // (size 7 > threshold 6) resizes to 16, preserving order.
    assert_eq!(
        map.iteration_order(),
        ["a", "b", "c", "d", "e", "f", "g", "h"]
    );
}

#[test]
fn format_text_wraps_like_reference() {
    let lines = format_text("one two three four five six", 10);
    assert_eq!(lines, ["one two", "three four", "four five", "six"]);
    assert!(format_text("", 70).is_empty());
    // Newlines force breaks and survive as empty lines.
    let lines = format_text("a\n\nb", 70);
    assert_eq!(lines, ["a", "", "b"]);
}

#[test]
fn buffer_store_semantics() {
    let mut buf = Buffer::default();
    buf.set_var(
        "compiler.locale",
        vec!["en_US".to_string()],
        "command line",
        -1,
        None,
        false,
    )
    .expect("first set");
    // Same source, allowMultiple var: accumulates.
    buf.set_var(
        "compiler.locale",
        vec!["de_DE".to_string()],
        "command line",
        -1,
        None,
        false,
    )
    .expect("second set");
    // Different source replaces.
    buf.set_var(
        "compiler.locale",
        vec!["fr_FR".to_string()],
        "file.xml",
        3,
        None,
        false,
    )
    .expect("file set");
    let vals = buf.var_values("compiler.locale").expect("values");
    assert_eq!(vals.len(), 1);
    assert_eq!(vals[0].args, ["fr_FR"]);
    // Non-multiple var set twice from one source errors.
    let _ = buf.set_var(
        "warnings",
        vec!["true".to_string()],
        "command line",
        -1,
        None,
        false,
    );
    let err = buf
        .set_var(
            "warnings",
            vec!["false".to_string()],
            "command line",
            -1,
            None,
            false,
        )
        .expect_err("must only be set once");
    assert_eq!(
        err.message,
        "configuration variable 'warnings' must only be set once"
    );
}

#[test]
fn library_run_help_and_version() {
    let args: Vec<String> = vec!["-version".to_string()];
    let (code, out, err) = run_lib(&args);
    assert_eq!(code, 0);
    assert_eq!(out, "Version 4.16.1 build 20171115\n");
    assert!(err.is_empty());

    let args: Vec<String> = vec!["-help".to_string()];
    let (code, out, _) = run_lib(&args);
    assert_eq!(code, 0);
    assert!(out.starts_with("Apache Flex Compiler (swcdepends)\n"));
    assert!(out.contains("-help [keyword] [...]"));
}
