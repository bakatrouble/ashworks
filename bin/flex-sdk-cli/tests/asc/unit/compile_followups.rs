//! FLEX-204 follow-up compile surfaces: `-import .abc` name
//! registration and the `-f` flow-graph gate pin (split from
//! `compile.rs` for the layout cap; assertions unchanged).

use crate::common::{TempDir, run_port};

fn compile(temp: &TempDir, args: &[&str]) -> (i32, String, String) {
    let res = run_port(&temp.path, args);
    (res.code, res.stdout, res.stderr)
}

/// Emit `src` to `.abc` bytes through the shared abc emitter
/// (the producing compile's resolution is asc-alone strict, so
/// fixtures are generated directly).
fn emit_abc(src: &str) -> Vec<u8> {
    let program = asc_frontend::parser::parse(src).expect("parse fixture");
    let mut emitter = abc::Emitter::new();
    emitter
        .emit_program_with(&program, None)
        .expect("emit fixture");
    emitter.finish()
}

#[test]
fn abc_import_registers_script_names_in_strict_mode() {
    let temp = TempDir::new("abcimp");
    let lib = emit_abc(
        "package {\n  public function libfn() { return 7; }\n  public var libvar = 3;\n}\n",
    );
    std::fs::write(temp.path.join("src/Lib.abc"), &lib).expect("write abc");
    let harvest = flex_sdk_cli::asc::abc_import::harvest(&lib);
    assert!(harvest.names.contains("libfn"), "{:?}", harvest.names);
    assert!(harvest.names.contains("libvar"), "{:?}", harvest.names);
    temp.write_src(
        "Main.as",
        "package {\n  public function main() {\n    var v = libfn();\n    var w = libvar;\n    return v;\n  }\n}\n",
    );
    let (_, _, err) = compile(&temp, &["-strict", "-import", "src/Lib.abc", "src/Main.as"]);
    assert!(!err.contains("#1180"), "{err}");
    assert!(!err.contains("#1120"), "{err}");
}

#[test]
fn abc_import_registers_class_types_and_bases() {
    let temp = TempDir::new("abccls");
    let lib = emit_abc(
        "package {\n  public class Lib {\n    public static function help() { return 42; }\n  }\n}\n",
    );
    std::fs::write(temp.path.join("src/Lib.abc"), &lib).expect("write abc");
    let harvest = flex_sdk_cli::asc::abc_import::harvest(&lib);
    assert!(harvest.types.contains("Lib"), "{:?}", harvest.types);
    assert_eq!(harvest.sites.len(), 1);
    assert_eq!(harvest.sites[0].qualified, "Lib");
    temp.write_src(
        "Main.as",
        "package {\n  public class Main extends Lib {\n    public function go():Lib { var w:Lib; return w; }\n  }\n}\n",
    );
    let (code, _, err) = compile(&temp, &["-import", "src/Lib.abc", "src/Main.as"]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("#1017"), "{err}");
    assert!(!err.contains("#1046"), "{err}");
    assert!(temp.path.join("src/Main.abc").exists(), "{err}");
}

/// `-f` flow-graph dump is a named gate (`FlowGraphEmitter`
/// has no port): the flag is accepted, prints nothing to
/// stdout, and the compile otherwise proceeds normally.
#[test]
fn flow_flag_is_accepted_and_gated() {
    let temp = TempDir::new("flowgate");
    temp.write_src("F.as", "function f() { return 1; }\n");
    let (code, out, err) = compile(&temp, &["-f", "src/F.as"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(temp.path.join("src/F.abc").exists(), "{err}");
}
