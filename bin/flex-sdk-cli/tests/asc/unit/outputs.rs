//! Secondary outputs: `.swf`, `.exe`, `.il`, `.p`, `.log`, `.xml`,
//! coach warnings, sanity format, and optimizer flags.

use crate::common::{TempDir, run_port, swf_summary};

fn good(temp: &TempDir) {
    temp.write_src("Good.as", "var x = 1;\n");
}

#[test]
fn swf_output_parses_with_symbol_class() {
    let temp = TempDir::new("swf");
    good(&temp);
    let res = run_port(
        &temp.path,
        &["-swf", "com.example.Main,550,400", "src/Good.as"],
    );
    assert_eq!(res.code, 0, "{}", res.stderr);
    let swf = std::fs::read(temp.path.join("src/Good.swf")).expect("swf");
    assert!(temp.path.join("src/Good.abc").exists());
    assert!(res.stderr.contains("Good.swf,"));
    assert!(!res.stderr.contains("Good.abc,"));
    let summary = swf_summary(&swf);
    assert!(summary.starts_with("ver=10"), "{summary}");
    assert!(summary.contains("com.example.Main"), "{summary}");
    assert!(summary.contains('x'), "{summary}");
}

#[test]
fn swf_invalid_options_and_number_crash() {
    let temp = TempDir::new("swfbad");
    good(&temp);
    let res = run_port(&temp.path, &["-swf", "bad", "src/Good.as"]);
    assert_eq!(res.code, 0);
    assert!(
        res.stderr
            .contains("ERROR: invalid -swf options, should be classname,width,height"),
        "{}",
        res.stderr
    );
    assert!(temp.path.join("src/Good.abc").exists());
    assert!(!temp.path.join("src/Good.swf").exists());

    let temp2 = TempDir::new("swfnfe");
    good(&temp2);
    let res2 = run_port(
        &temp2.path,
        &["-swf", "com.example.Main,550,400-g", "src/Good.as"],
    );
    assert_eq!(res2.code, 1);
    assert!(
        res2.stderr
            .contains("NumberFormatException: For input string: \"400-g\""),
        "{}",
        res2.stderr
    );
    assert!(
        res2.stderr
            .contains("SwfMaker.EncodeABC(SwfMaker.java:271)"),
        "{}",
        res2.stderr
    );
    assert!(temp2.path.join("src/Good.abc").exists());
}

#[test]
fn exe_projector_layout() {
    let temp = TempDir::new("exe");
    good(&temp);
    std::fs::write(temp.path.join("exe.bin"), b"EXEHEADER").expect("exe.bin");
    let res = run_port(&temp.path, &["-exe", "exe.bin", "src/Good.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    let exe = std::fs::read(temp.path.join("src/Good.exe")).expect("exe");
    let abc = std::fs::read(temp.path.join("src/Good.abc")).expect("abc");
    assert!(exe.starts_with(b"EXEHEADER"));
    assert!(exe.windows(abc.len()).any(|w| w == abc.as_slice()));
    assert_eq!(
        &exe[exe.len() - 8..exe.len() - 4],
        &[0x56, 0x34, 0x12, 0xFA]
    );
    assert_eq!(
        u32::from_le_bytes(exe[exe.len() - 4..].try_into().expect("tail")),
        u32::try_from(abc.len()).expect("len")
    );
    assert!(res.stderr.contains("Good.exe,"));
}

#[test]
fn il_and_p_outputs_exist_without_abc_for_p() {
    let temp = TempDir::new("il");
    good(&temp);
    let res = run_port(&temp.path, &["-i", "src/Good.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    let il = std::fs::read_to_string(temp.path.join("src/Good.il")).expect("il");
    assert!(
        il.contains("Good") || il.to_lowercase().contains("abc"),
        "{il}"
    );
    assert!(temp.path.join("src/Good.abc").exists());

    let temp2 = TempDir::new("pout");
    good(&temp2);
    let res2 = run_port(&temp2.path, &["-p", "src/Good.as"]);
    assert_eq!(res2.code, 0);
    assert!(res2.stderr.is_empty());
    assert!(!temp2.path.join("src/Good.abc").exists());
    let p = std::fs::read_to_string(temp2.path.join("src/Good.p")).expect("p");
    assert!(p.starts_with("program"), "{p}");
}

#[test]
fn log_redirects_summaries_only() {
    let temp = TempDir::new("log");
    good(&temp);
    let res = run_port(&temp.path, &["-log", "src/Good.as"]);
    assert_eq!(res.code, 0);
    assert_eq!(res.stderr, "Logging to src/Good.log\n");
    let log = std::fs::read_to_string(temp.path.join("src/Good.log")).expect("log");
    assert!(log.contains("Good.abc,"), "{log}");

    let temp2 = TempDir::new("logbad");
    temp2.write_src("Bad.as", "var x = 1 + ;\n");
    let res2 = run_port(&temp2.path, &["-log", "src/Bad.as"]);
    assert_eq!(res2.code, 0);
    assert!(res2.stderr.contains("Logging to src/Bad.log"));
    assert!(res2.stderr.contains("[Compiler] Error #1084:"));
    let log2 = std::fs::read_to_string(temp2.path.join("src/Bad.log")).expect("log2");
    assert!(log2.contains("1 error found"), "{log2}");
    assert!(!log2.contains("[Compiler]"));
}

#[test]
fn doc_xml_for_plain_var() {
    let temp = TempDir::new("doc");
    temp.write_src("D.as", "var x = 1;\n");
    let res = run_port(&temp.path, &["-doc", "src/D.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    assert!(res.stderr.contains("wrote .xml doc file:"));
    assert!(!temp.path.join("src/D.abc").exists());
    let xml = std::fs::read_to_string(temp.path.join("src/D.xml")).expect("xml");
    assert!(xml.contains("<field name='x'"), "{xml}");
    assert!(xml.contains("defaultValue='1'"), "{xml}");
}

/// `doc_xml` escapes attribute values (genco migration,
/// FLEX-32 follow-up 4): a string-literal default containing
/// a quote and `&` previously produced malformed XML; the
/// document now parses and the decoded value round-trips.
#[test]
fn doc_xml_escapes_values_and_parses() {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let src = "var s = \"a'b&c\";\nvar n = 1;\n";
    let program = asc_frontend::parser::parse(src).unwrap();
    let unit = flex_sdk_cli::asc::doc::DocUnit {
        origin: "D.as".to_string(),
        text: src.to_string(),
        program,
        ticket: 0,
    };
    let xml = flex_sdk_cli::asc::doc::doc_xml(&[unit], "D.as");
    let mut reader = Reader::from_str(&xml);
    let mut defaults: Vec<String> = Vec::new();
    loop {
        match reader.read_event().expect("well-formed doc xml") {
            Event::Start(e) | Event::Empty(e) => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == "defaultValue" {
                        defaults.push(
                            attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_or_else(|_| String::new(), std::borrow::Cow::into_owned),
                        );
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert!(
        defaults.iter().any(|d| d.contains("a'b&c")),
        "{xml} {defaults:?}"
    );
    assert!(defaults.iter().any(|d| d == "1"), "{xml} {defaults:?}");
}

/// `-doc` retains descriptions and `@param`/`@return` tags as
/// CDATA segments (`DocCommentNode.emit` doctext verbatim) and
/// emits `<method>` entries the port previously dropped.
#[test]
fn doc_retains_descriptions_param_return_and_methods() {
    let temp = TempDir::new("docret");
    temp.write_src(
        "D.as",
        "package {\n  /** Top var doc. */\n  public var topv = 1;\n  /**\n   * Does add.\n   * @param a first\n   * @return the sum\n   */\n  public function add(a) { return a; }\n}\n",
    );
    let res = run_port(&temp.path, &["-doc", "src/D.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    let xml = std::fs::read_to_string(temp.path.join("src/D.xml")).expect("xml");
    assert!(
        xml.contains(
            "<field name='topv' fullname='topv' type='' isStatic='false' isConst='false' defaultValue='1'><description><![CDATA[ Top var doc. ]]></description>"
        ),
        "{xml}"
    );
    assert!(xml.contains("<method name='add' fullname='add'"), "{xml}");
    assert!(xml.contains("param_names='a'"), "{xml}");
    assert!(
        xml.contains("<description><![CDATA[\n   Does add.\n   ]]></description>"),
        "{xml}"
    );
    assert!(
        xml.contains("<param><![CDATA[a first\n   ]]></param>"),
        "{xml}"
    );
    assert!(
        xml.contains("<return><![CDATA[the sum\n   ]]></return>"),
        "{xml}"
    );
}

/// Class/interface/member doc shapes (fullnames, typed fields,
/// signature canonical strings, deferred classRec order) over a
/// parsed program directly.
#[test]
fn doc_class_member_and_signature_shapes() {
    let src = "package {\n  public class Object {}\n  /** Lib class doc. */\n  public class Lib {\n    /** A field. */\n    public var f = 1;\n    /** Getter doc. */\n    public function get g() { return 1; }\n    public static const C = 2;\n    /** Multi. */\n    public var a = 1, b = 2;\n  }\n  /** Iface doc. */\n  public interface IFace {\n    /** Method doc. */\n    function m(x, y = 3, ...rest);\n  }\n}\n";
    let program = asc_frontend::parser::parse(src).unwrap();
    let unit = flex_sdk_cli::asc::doc::DocUnit {
        origin: "D.as".to_string(),
        text: src.to_string(),
        program,
        ticket: 0,
    };
    let xml = flex_sdk_cli::asc::doc::doc_xml(&[unit], "D.as");
    assert!(xml.contains("fullname='Lib/f'"), "{xml}");
    assert!(xml.contains("fullname='Lib/g/get'"), "{xml}");
    assert!(
        xml.contains(
            "name='C' fullname='Lib/C' type='' isStatic='true' isConst='true' defaultValue='2'"
        ),
        "{xml}"
    );
    // Multi-binding vars emit the first binding only.
    assert!(xml.contains("name='a' fullname='Lib/a'"), "{xml}");
    assert!(!xml.contains("name='b'"), "{xml}");
    assert!(xml.contains("fullname='IFace/IFace:m'"), "{xml}");
    assert!(xml.contains("param_names='x;y;rest'"), "{xml}");
    assert!(xml.contains("param_types=';;restParam'"), "{xml}");
    assert!(
        xml.contains("param_defaults='undefined;3;undefined'"),
        "{xml}"
    );
    // classRec/interfaceRec deferred after member entries.
    let member_at = xml.find("name='f'").expect("member");
    let class_at = xml.find("<classRec name='Object'").expect("classRec");
    let iface_at = xml
        .find("<interfaceRec name='IFace'")
        .expect("interfaceRec");
    assert!(member_at < class_at && class_at < iface_at, "{xml}");
    assert!(
        xml.contains("<classRec name='Lib' fullname='Lib' sourcefile='D.as' namespace='' access='public' baseclass='Object'"),
        "{xml}"
    );
    assert!(
        xml.contains("<interfaceRec name='IFace' fullname='IFace' sourcefile='D.as' namespace='' access='public' baseClasses='Object'"),
        "{xml}"
    );
}

/// Scanner doctext machine quirks (`Scanner.java:1426-1570`):
/// `*` eats the next char, `@tag` whitespace is skipped.
#[test]
fn doctext_scanner_quirks() {
    use flex_sdk_cli::asc::doc_comment::doctext;
    assert_eq!(
        doctext("/** Top var doc. */"),
        "<description><![CDATA[ Top var doc. ]]></description>"
    );
    assert_eq!(
        doctext("/** a*b */"),
        "<description><![CDATA[ a ]]></description>"
    );
    assert_eq!(
        doctext("/**\n   * Does add.\n   * @param a first\n   */"),
        "<description><![CDATA[\n   Does add.\n   ]]></description>\n<param><![CDATA[a first\n   ]]></param>"
    );
}

#[test]
fn coach_warnings_report_and_file() {
    let temp = TempDir::new("coach");
    good(&temp);
    let res = run_port(&temp.path, &["-coach", "src/Good.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    assert!(res.stderr.contains("Warning Report:"), "{}", res.stderr);
    assert!(
        res.stderr
            .contains("[Coach] Warning #1008: Missing type declaration."),
        "{}",
        res.stderr
    );
    assert!(
        res.stderr.contains("variable 'x' has no type declaration."),
        "{}",
        res.stderr
    );
    assert!(temp.path.join("src/Good.abc").exists());
    let warnings =
        std::fs::read_to_string(temp.path.join("src/Good_warnings.txt")).expect("warnings file");
    assert!(warnings.contains("Warning Report:"));
    // Without lint flags the same warning stays silent.
    let temp2 = TempDir::new("nocoach");
    good(&temp2);
    let res2 = run_port(&temp2.path, &["src/Good.as"]);
    assert_eq!(res2.code, 0);
    assert!(!res2.stderr.contains("Warning Report"));
    assert!(!temp2.path.join("src/Good_warnings.txt").exists());
}

#[test]
fn sanity_format_and_success_quietness() {
    let temp = TempDir::new("sanity");
    temp.write_src("Bad.as", "var x = 1 + ;\n");
    let res = run_port(&temp.path, &["-sanity", "src/Bad.as"]);
    assert_eq!(res.code, 0);
    assert!(
        res.stderr.contains("ERROR:   file = Bad.as(1:13)"),
        "{}",
        res.stderr
    );
    assert!(
        res.stderr
            .contains("mesg = code=1084; arg1=identifier; arg2=semicolon"),
        "{}",
        res.stderr
    );
    assert!(
        res.stderr.contains("srce = var x = 1 + ;"),
        "{}",
        res.stderr
    );

    let temp2 = TempDir::new("sanityok");
    good(&temp2);
    let res2 = run_port(&temp2.path, &["-sanity", "src/Good.as"]);
    assert_eq!(res2.code, 0);
    assert_eq!(res2.stderr, "\n");
    assert!(temp2.path.join("src/Good.abc").exists());
}

#[test]
fn optimizer_flags_o_o2_and_optimize_word() {
    let temp = TempDir::new("opt");
    good(&temp);
    let res = run_port(&temp.path, &["-o", "src/Good.as"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    assert!(temp.path.join("src/Good.abc").exists());

    // `-optimize` is a no-op in the reference (dispatch fall-through).
    let res2 = run_port(&temp.path, &["-optimize", "src/Good.as"]);
    assert_eq!(res2.code, 0);

    // Bare `-o2` (empty config list) crashes in the reference.
    let temp2 = TempDir::new("o2raw");
    good(&temp2);
    let res3 = run_port(&temp2.path, &["-o2", "src/Good.as"]);
    assert_eq!(res3.code, 1);
    assert!(
        res3.stderr.contains("java.lang.AssertionError"),
        "{}",
        res3.stderr
    );
    assert!(!temp2.path.join("src/Good.abc").exists());

    // Unknown `-o2` config: caught, unoptimized abc still written.
    let temp3 = TempDir::new("o2cfg");
    good(&temp3);
    let res4 = run_port(&temp3.path, &["-o2foo=bar", "src/Good.as"]);
    assert_eq!(res4.code, 0, "{}", res4.stderr);
    assert!(
        res4.stderr.contains("Unable to optimize due to:"),
        "{}",
        res4.stderr
    );
    assert!(
        res4.stderr.contains("Unknown -o2:configuration_value oo"),
        "{}",
        res4.stderr
    );
    assert!(temp3.path.join("src/Good.abc").exists());
}
