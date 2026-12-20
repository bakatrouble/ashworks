//! Builtin-receiver member checks (continued): MXML script
//! receivers and runtime-loaded SWC table override. See
//! `builtins.rs`.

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

fn cls(name: &str, body: &str) -> String {
    format!("package p\n{{\n    /** Doc. */\n    public class {name}\n    {{\n{body}\n    }}\n}}\n")
}

fn run_one(dir: &std::path::Path, file: &str, tag: &str) -> (ExitCode, String, String) {
    run_cli(&[
        "-doc-sources",
        dir.join(file).to_str().unwrap(),
        "-output",
        dir.join(tag).to_str().unwrap(),
        "-skip-xsl=true",
    ])
}

#[test]
fn mxml_script_builtin_receiver_line_only() {
    let scripted = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n    <fx:Script>\n        <![CDATA[\n            public function handle(s:String):void { s.nosuchFn(); }\n        ]]>\n    </fx:Script>\n</s:Application>\n";
    let dir = tree("builtin-mxml", &[("src/Script.mxml", scripted)]);
    let (code, _stdout, stderr) = run_one(&dir, "src/Script.mxml", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains(
        "Call to a possibly undefined method nosuchFn through a reference with static type String."
    ));
    assert!(stderr.contains("(5):  Error:"), "stderr: {stderr}");
    assert!(!stderr.contains("col:"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// ABC bytes for a sealed `String` class whose only instance
/// trait is `customMethod():String` (hand-encoded; validated
/// against the `swf` reader shape).
fn fake_string_abc() -> Vec<u8> {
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
    u30(&mut out, 1); // int_count
    u30(&mut out, 1); // uint_count
    u30(&mut out, 1); // double_count
    u30(&mut out, 4); // string_count
    for s in ["String", "Object", "customMethod"] {
        u30(&mut out, u32::try_from(s.len()).unwrap());
        out.extend_from_slice(s.as_bytes());
    }
    u30(&mut out, 2); // namespace_count
    out.push(0x16);
    u30(&mut out, 0);
    u30(&mut out, 1); // nsset_count
    u30(&mut out, 4); // multiname_count
    for name in [1u32, 2, 3] {
        out.push(0x07);
        u30(&mut out, 1);
        u30(&mut out, name);
    }
    u30(&mut out, 1); // methods
    u30(&mut out, 0); // params
    u30(&mut out, 1); // return String
    u30(&mut out, 0); // name
    out.push(0x00); // flags
    u30(&mut out, 0); // metadata
    u30(&mut out, 1); // instances
    u30(&mut out, 1); // name String
    u30(&mut out, 2); // super Object
    out.push(0x01); // sealed
    u30(&mut out, 0); // interfaces
    u30(&mut out, 0); // iinit
    u30(&mut out, 1); // trait_count
    u30(&mut out, 3); // customMethod
    out.push(0x01); // Method trait
    u30(&mut out, 0); // disp_id
    u30(&mut out, 0); // method 0
    u30(&mut out, 0); // class cinit (one per instance, no count)
    u30(&mut out, 0); // class traits
    u30(&mut out, 1); // scripts
    u30(&mut out, 0); // script init
    u30(&mut out, 0); // script traits
    u30(&mut out, 0); // method bodies
    out
}

#[test]
fn runtime_swc_tables_override_embedded() {
    use ash_swc::write::{CatalogScript, assemble_archive_with_payloads};

    let dir = tree(
        "builtin-runtime",
        &[(
            "src/p/Uses.as",
            &cls(
                "Uses",
                "        public function m(s:String):void { var a = s.charAt(0); var b = s.customMethod(); }",
            ),
        )],
    );
    let scripts = [CatalogScript {
        name: "scripts/String".to_string(),
        modtime: 0,
        signature_checksum: None,
        defs: vec!["String".to_string()],
        deps: Vec::new(),
    }];
    let payloads = vec![("scripts/String".to_string(), fake_string_abc())];
    let swc_path = dir.join("fake-playerglobal.swc");
    let bytes = assemble_archive_with_payloads(&scripts, &[], &[], &[], &payloads, "String", &[]);
    std::fs::write(&swc_path, bytes).unwrap();
    let src = dir.join("src/p/Uses.as");

    // Embedded table: charAt valid, customMethod bogus.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/Uses.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("possibly undefined method customMethod"));

    // Loaded SWC table wins per type: charAt bogus now.
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-compiler.external-library-path",
        swc_path.to_str().unwrap(),
        "-output",
        dir.join("o2").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("possibly undefined method charAt"));
    assert!(
        !stderr.contains("possibly undefined method customMethod"),
        "stderr: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
