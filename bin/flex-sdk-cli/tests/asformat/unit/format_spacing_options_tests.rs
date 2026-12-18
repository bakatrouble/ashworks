//! FU18 spacing options (Royale `FormatterSettings`
//! defaults): anonymous-function keyword (default false —
//! the one default-visible change), control-flow keywords,
//! comma delimiter, for-header semicolon, and
//! `mxml-indent-cdata` framing inside Scripts.

use flex_sdk_cli::asformat::{FormatOptions, format_mxml, format_source};

fn fmt(src: &str, opts: &FormatOptions) -> String {
    format_source(src, opts).unwrap()
}

#[test]
fn anonymous_function_default_matches_royale_no_space() {
    let src = "function f():void {\nvar g = function() { return 1; };\n}\n";
    assert_eq!(
        fmt(src, &FormatOptions::default()),
        "function f(): void {\n\tvar g = function() { return 1; };\n}\n"
    );
    let spaced = FormatOptions {
        insert_space_after_anonymous_function_keyword: true,
        ..FormatOptions::default()
    };
    assert_eq!(
        fmt(src, &spaced),
        "function f(): void {\n\tvar g = function () { return 1; };\n}\n"
    );
    // Named functions are unaffected either way.
    assert!(fmt(src, &spaced).contains("function f(): void"));
}

#[test]
fn control_flow_and_comma_gates() {
    let src = "function f():void {\nif(x) { y(a,b); }\nwhile(x) { z(); }\n}\n";
    assert_eq!(
        fmt(src, &FormatOptions::default()),
        "function f(): void {\n\tif (x) { y(a, b); }\n\twhile (x) { z(); }\n}\n"
    );
    let tight = FormatOptions {
        insert_space_after_control_flow_keywords: false,
        insert_space_after_comma: false,
        ..FormatOptions::default()
    };
    assert_eq!(
        fmt(src, &tight),
        "function f(): void {\n\tif(x) { y(a,b); }\n\twhile(x) { z(); }\n}\n"
    );
}

#[test]
fn for_semicolon_gate_only_inside_for_header() {
    let src = "function f():void {\nfor (var i:int=0;i<3;i++) { z(i); }; w();\n}\n";
    assert_eq!(
        fmt(src, &FormatOptions::default()),
        "function f(): void {\n\tfor (var i: int = 0; i < 3; i++) { z(i); }; w();\n}\n"
    );
    let tight = FormatOptions {
        insert_space_after_for_semicolon: false,
        ..FormatOptions::default()
    };
    // For-header separators lose their spaces; the
    // statement semicolon before `w()` keeps its space.
    assert_eq!(
        fmt(src, &tight),
        "function f(): void {\n\tfor (var i: int = 0;i < 3;i++) { z(i); }; w();\n}\n"
    );
}

#[test]
fn mxml_indent_cdata_false_rebases_script_framing() {
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Script><![CDATA[private function go():void{ x=1; }]]></fx:Script></fx:Application>\n";
    let flat = FormatOptions {
        mxml_indent_cdata: false,
        ..FormatOptions::default()
    };
    let out = format_mxml(src, &flat).unwrap();
    assert_eq!(
        out,
        "<fx:Application xmlns:fx=\"urn:fx\">\n\
         \t<fx:Script>\n\
         \t<![CDATA[\n\
         \t\tprivate function go(): void { x = 1; }\n\
         \t]]>\n\
         \t</fx:Script>\n\
         </fx:Application>\n"
    );
    assert_eq!(format_mxml(&out, &flat).unwrap(), out);
}
