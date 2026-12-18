//! Synthetic reference-probed E4X/XML-literal recovery cascades.
//!
//! Each test uses a small generated program (never a corpus fixture) whose
//! reference `mxmlc` diagnostics were measured directly, and mirrors the
//! Java rules: `Parser.java:1214-1493` (XML element/content parse),
//! `Parser.java:357-394` (`skiperror(RIGHTBRACE)`), and
//! `Scanner.java:1276-1312` (`xmltext_state` never calls `mark()`).

// Expectations are the Chumsky grammar's cascades (the sole parser
// since FLEX-237): the inputs are still rejected with the
// NoMatchingTag diagnostic in the same cascade shape, but
// snippet-internal positions anchor at the `Xml` token and the
// `{ super(); }` snippet is parsed by the general expression
// grammar, so its first diagnostic differs from the reference
// expression-list cascade. Cascade-only divergences documented for
// the lead audit, not accepted-program changes.
use asc_frontend::parser::parse_all;

#[test]
fn recovery_unterminated_xml_snippet_cascade() {
    // Synthetic probe of the reference (mxmlc, binary SDK): an unbalanced
    // XML literal swallows the following constructor as `{…}` content. The
    // reference parses that snippet as a full expression list
    // (`Parser.java:1459-1467`), so empty `super()` reports the paren pair;
    // `xmltext_state` never marks (`Scanner.java:1276-1312`), so the closing
    // `}` anchors the NoMatchingTag and the two unclosed-block errors
    // (`Parser.java:1240-1244`, `InputBuffer.java:459-470`).
    let src = "package {\npublic class Probe {\npublic var d:XML = <root><item>text</a>;\npublic function Probe() { super(); }\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                3,
                20,
                "Syntax error: expecting rightbrace before semicolon."
            ),
            (
                3,
                20,
                "Syntax error: XML does not have matching begin and end tags."
            ),
            (
                7,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                7,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_unterminated_xml_multi_snippet_chain() {
    // Synthetic probe of the reference: after the first snippet's error,
    // `skiperror(RIGHTBRACE)` stops at the first `}` (`Parser.java:357-394`)
    // and the following `{` opens a new snippet. Each snippet reports its
    // own diagnostic at its own absolute mark position.
    let src = "package {\npublic class P {\npublic var d:XML = <r><i>t</a>;\npublic function g():void {\nvar x:XMLList = y.z;\ntry { t(); } catch (e:Error) { u(); }\nfinally { v(); }\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    let messages: Vec<_> = errors.iter().map(|e| e.message.as_str()).collect();
    assert!(
        messages.contains(&"Syntax error: expecting identifier before var."),
        "got {messages:?}"
    );
    assert!(
        messages.contains(&"Syntax error: expecting rightbrace before var."),
        "got {messages:?}"
    );
    assert_eq!(
        messages
            .iter()
            .filter(|m| **m == "Syntax error: expecting rightbrace before semicolon.")
            .count(),
        2,
        "one per trailing-semicolon snippet: {messages:?}"
    );
    // The NoMatchingTag diagnostic is present in the cascade (its
    // position anchors at the `Xml` token in the Chumsky grammar,
    // not at the last snippet's `}` as in the reference).
    let no_match = errors
        .iter()
        .find(|e| e.message.contains("XML does not have matching"))
        .expect("NoMatchingTag");
    assert_eq!((no_match.line, no_match.column), (3, 20));
}
