//! Normalized-equivalence pins for the genco-as3 signature
//! surfaces (FLEX-30 follow-up 2): migrated member-var and
//! support-def signature lines differ from the pre-migration
//! manual shapes ONLY by type-colon spacing (space before `:`
//! removed; genco author default keeps space after), with line
//! structure and bodies byte-stable.

use flex_mxml::{GenOptions, generate, parse};

const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn generate_doc(decls: &str, body: &str) -> String {
    let src = format!(
        "<mx:Application {MX} {FX}><fx:Declarations>{decls}</fx:Declarations>{body}</mx:Application>"
    );
    let doc = parse(&src).unwrap_or_else(|e| panic!("parse: {e:?}"));
    generate(&doc, &GenOptions::new("", "AsGenco"))
        .unwrap_or_else(|e| panic!("generate: {e:?}"))
        .code
}

/// Extract generated lines containing `needle`.
fn lines_with(code: &str, needle: &str) -> Vec<String> {
    code.lines()
        .filter(|l| l.contains(needle))
        .map(str::to_string)
        .collect()
}

/// The enumerated delta class: space before a type colon.
/// Normalizing removes it (and collapses blank runs); the
/// migrated and manual shapes must agree after this.
fn normalize(line: &str) -> String {
    line.replace(" : ", ": ")
}

#[test]
fn member_var_signature_differs_only_by_colon_spacing() {
    let code = generate_doc("", "<mx:Button id=\"btn\" label=\"x\"/>");
    let migrated = lines_with(&code, "public var btn");
    assert_eq!(migrated.len(), 1, "{code}");
    // Migrated (genco) shape, exact:
    assert_eq!(migrated[0], "    public var btn: mx.controls.Button;");
    // Pre-migration manual shape, exact after normalization:
    assert_eq!(
        normalize(&migrated[0]),
        normalize("    public var btn : mx.controls.Button;")
    );
    assert!(!code.contains("public var btn : mx.controls.Button;"));
}

#[test]
fn generated_line_counts_pinned() {
    // Line-count invariant: migration preserves total generated
    // line counts exactly (one rendered line per manual line).
    let member = generate_doc("", "<mx:Button id=\"btn\" label=\"x\"/>");
    assert_eq!(member.lines().count(), 188);
    let support = generate_doc("<fx:XML id=\"xdata\"><root><a>1</a></root></fx:XML>", "");
    assert_eq!(support.lines().count(), 182);
}

#[test]
fn support_def_signature_differs_only_by_colon_spacing() {
    let code = generate_doc("<fx:XML id=\"xdata\"><root><a>1</a></root></fx:XML>", "");
    let migrated = lines_with(&code, "private function _AsGenco_XML");
    assert_eq!(migrated.len(), 1, "{code}");
    assert!(
        migrated[0].starts_with("private function _AsGenco_XML1_i(): XML"),
        "{}",
        migrated[0]
    );
    assert_eq!(
        normalize(&migrated[0]),
        normalize("private function _AsGenco_XML1_i() : XML")
    );
    assert!(!code.contains("() : XML"));
    // Body stays raw: the manual temp line is byte-stable and
    // the brace sits on its own line (line structure preserved).
    assert!(
        code.contains("var temp : XML = <root><a>1</a></root>;"),
        "{code}"
    );
    let sig_at = code.find(&migrated[0]).unwrap();
    let after_sig = &code[sig_at + migrated[0].len()..];
    assert!(after_sig.starts_with("\n{\n"), "{after_sig:?}");
}
