//! Bare-reference ancestry via loaded SWC ABC tables
//! (hand-built sealed `fake.Base` fixture). See `ancestry.rs`.

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ashworks_compat::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

fn tree(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = crate::scratch(tag);
    for (rel, contents) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, contents).unwrap();
    }
    dir
}

fn sub_fake(name: &str, body: &str) -> String {
    format!(
        "package p\n{{\n    /** Doc. */\n    import fake.Base;\n    public class {name} extends Base\n    {{\n{body}\n    }}\n}}\n"
    )
}

fn run_with(
    dir: &std::path::Path,
    file: &str,
    tag: &str,
    extra: &[String],
) -> (ExitCode, String, String) {
    let mut args = vec![
        "-doc-sources".to_string(),
        dir.join(file).to_str().unwrap().to_string(),
    ];
    args.extend(extra.iter().cloned());
    args.push("-output".to_string());
    args.push(dir.join(tag).to_str().unwrap().to_string());
    args.push("-skip-xsl=true".to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_cli(&refs)
}

// strings: 1 Base, 2 fake, 3 Object, 4 hello, 5 count, 6 statFn,
// 7 String, 8 int; namespaces: 1 public "", 2 package "fake";
// multinames: 1 fake:Base, 2 Object, 3 hello, 4 count, 5 statFn,
// 6 String, 7 int. Sealed `fake.Base` with instance `hello():String`
// + slot `count:int` and static `statFn()`.
fn fake_base_abc() -> Vec<u8> {
    fn u30(out: &mut Vec<u8>, mut v: u32) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            out.push(b);
            if v == 0 {
                break;
            }
        }
    }
    let mut out = Vec::new();
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(&46u16.to_le_bytes());
    u30(&mut out, 1);
    u30(&mut out, 1);
    u30(&mut out, 1);
    u30(&mut out, 10);
    for s in [
        "Base", "fake", "Object", "hello", "count", "statFn", "String", "int", "void",
    ] {
        u30(&mut out, u32::try_from(s.len()).unwrap());
        out.extend_from_slice(s.as_bytes());
    }
    u30(&mut out, 3);
    out.push(0x16);
    u30(&mut out, 0);
    out.push(0x16);
    u30(&mut out, 2);
    u30(&mut out, 1);
    u30(&mut out, 9);
    out.push(0x07);
    u30(&mut out, 2);
    u30(&mut out, 1);
    for name in 2..=7u32 {
        out.push(0x07);
        u30(&mut out, 1);
        u30(&mut out, name + 1);
    }
    // multiname 8: void (string 9)
    out.push(0x07);
    u30(&mut out, 1);
    u30(&mut out, 9);
    u30(&mut out, 2); // methods
    u30(&mut out, 0);
    u30(&mut out, 6); // hello returns String
    u30(&mut out, 0);
    out.push(0x00);
    u30(&mut out, 0);
    u30(&mut out, 8); // statFn returns void
    u30(&mut out, 0);
    out.push(0x00);
    u30(&mut out, 0); // metadata
    u30(&mut out, 1); // instances
    u30(&mut out, 1);
    u30(&mut out, 2);
    out.push(0x01); // sealed
    u30(&mut out, 0);
    u30(&mut out, 0);
    u30(&mut out, 2); // traits
    u30(&mut out, 3);
    out.push(0x01);
    u30(&mut out, 0);
    u30(&mut out, 0);
    u30(&mut out, 4);
    out.push(0x00);
    u30(&mut out, 0);
    u30(&mut out, 7);
    u30(&mut out, 0);
    u30(&mut out, 0); // class cinit
    u30(&mut out, 1); // class traits
    u30(&mut out, 5);
    out.push(0x01);
    u30(&mut out, 0);
    u30(&mut out, 1);
    u30(&mut out, 1); // scripts
    u30(&mut out, 0);
    u30(&mut out, 0);
    u30(&mut out, 0); // bodies
    out
}

fn write_fake_base_swc(path: &std::path::Path) {
    use ash_swc::write::{CatalogScript, assemble_archive_with_payloads};
    let scripts = [CatalogScript {
        name: "fake/Base".to_string(),
        modtime: 0,
        signature_checksum: None,
        // Colon-form def id as in real catalogs.
        defs: vec!["fake:Base".to_string()],
        deps: Vec::new(),
    }];
    let payloads = vec![("fake/Base".to_string(), fake_base_abc())];
    let bytes =
        assemble_archive_with_payloads(&scripts, &[], &[], &[], &payloads, "fake:Base", &[]);
    std::fs::write(path, bytes).unwrap();
}

fn fake_tree(tag: &str) -> std::path::PathBuf {
    tree(
        tag,
        &[
            (
                "src/p/SubInherit.as",
                &sub_fake(
                    "SubInherit",
                    "        public function m():void { hello(); var q = count; statFn(); }",
                ),
            ),
            (
                "src/p/SubBogusCall.as",
                &sub_fake(
                    "SubBogusCall",
                    "        public function m():void { nosuchFn(); }",
                ),
            ),
            (
                "src/p/SubBogusIdent.as",
                &sub_fake(
                    "SubBogusIdent",
                    "        public function m():void { var q = nosuchVar; }",
                ),
            ),
            (
                "src/p/SubFieldBogus.as",
                &sub_fake("SubFieldBogus", "        public var y = nosuchFn();"),
            ),
            (
                "src/p/SubFieldInherit.as",
                &sub_fake("SubFieldInherit", "        public var y = hello();"),
            ),
            (
                "src/p/SubParamInherit.as",
                &sub_fake(
                    "SubParamInherit",
                    "        public function m(a = hello()):void {}",
                ),
            ),
            (
                "src/p/SubParamBogus.as",
                &sub_fake(
                    "SubParamBogus",
                    "        public function m(a = nosuchFn()):void {}",
                ),
            ),
            (
                "src/p/SubParamStatic.as",
                &sub_fake(
                    "SubParamStatic",
                    "        public function m(a = statFn()):void {}",
                ),
            ),
        ],
    )
}

#[test]
fn swc_base_bare_refs_body_and_field() {
    let dir = fake_tree("anc-swc-body");
    let swc = dir.join("fakebase.swc");
    write_fake_base_swc(&swc);
    let lib = vec![format!("-compiler.library-path={}", swc.to_str().unwrap())];

    // Without the SWC loaded the base is unresolved (header).
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubInherit.as", "o0", &[]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("definition of base class Base was not found"));

    // Inherited instance/static/field bare references bind.
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubInherit.as", "o1", &lib);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubFieldInherit.as", "o2", &lib);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubBogusCall.as", "o3", &lib);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("Call to a possibly undefined method nosuchFn."));

    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubBogusIdent.as", "o4", &lib);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("Access of undefined property nosuchVar."));

    // Field initializers report twice (AS classes).
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubFieldBogus.as", "o5", &lib);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swc_base_param_defaults() {
    let dir = fake_tree("anc-swc-param");
    let swc = dir.join("fakebase.swc");
    write_fake_base_swc(&swc);
    let lib = vec![format!("-compiler.library-path={}", swc.to_str().unwrap())];

    // Inherited String-returning call: ParamInit only.
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubParamInherit.as", "o1", &lib);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("Parameter initializer unknown"));
    assert!(!stderr.contains("possibly undefined"), "stderr: {stderr}");

    // Inherited void static call: clean.
    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubParamStatic.as", "o2", &lib);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    let (code, _stdout, stderr) = run_with(&dir, "src/p/SubParamBogus.as", "o3", &lib);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("possibly undefined method nosuchFn"));
    let _ = std::fs::remove_dir_all(&dir);
}
