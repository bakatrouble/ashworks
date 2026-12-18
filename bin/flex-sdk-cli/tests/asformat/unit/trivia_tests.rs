//! Lossless-layer tests: gaps between token spans classify cleanly
//! and rebuild the source byte for byte.

use asc_frontend::lexer::tokenize;
use flex_sdk_cli::asformat::trivia::{Segment, newline_count, reconstruct, split_gap};

const SAMPLES: &[&str] = &[
    "package p {}\n",
    "// head\n/* block\n   multi */\nvar x:int=1; // trail\n",
    "\u{FEFF}package p {\r\n\tpublic var s:String=\"a//not comment\";\r\n}\r\n",
    "var r = /a\\/b/gi; /* x */ var y = a /* mid */ + b;\n",
    "/*only comment*/",
    "",
];

#[test]
fn gaps_rebuild_every_sample() {
    for src in SAMPLES {
        let toks = tokenize(src).unwrap();
        assert_eq!(reconstruct(src, &toks), *src, "sample: {src:?}");
    }
}

#[test]
fn gap_segments_classify_comments_and_whitespace() {
    let segments = split_gap(" \t// trail\n/* block */\r\n\u{FEFF}").unwrap();
    assert_eq!(
        segments,
        vec![
            Segment::Whitespace(" \t".to_string()),
            Segment::LineComment("// trail".to_string()),
            Segment::Whitespace("\n".to_string()),
            Segment::BlockComment("/* block */".to_string()),
            Segment::Whitespace("\r\n".to_string()),
            Segment::Other("\u{FEFF}".to_string()),
        ]
    );
}

#[test]
fn gap_segments_concatenate_back_to_the_gap() {
    for gap in [
        "  //x\n\n/* y */  ",
        "\r\n\t",
        "",
        "/* unterminated-looking */",
    ] {
        let joined: String = split_gap(gap)
            .unwrap()
            .iter()
            .map(|s| match s {
                Segment::Whitespace(s)
                | Segment::LineComment(s)
                | Segment::BlockComment(s)
                | Segment::Other(s) => s.as_str(),
            })
            .collect();
        assert_eq!(joined, gap);
    }
}

#[test]
fn unterminated_block_comment_in_a_gap_is_an_error() {
    assert!(split_gap("/* never closed").is_err());
}

#[test]
fn newline_count_treats_crlf_as_one() {
    assert_eq!(newline_count(""), 0);
    assert_eq!(newline_count("  \t"), 0);
    assert_eq!(newline_count("\n"), 1);
    assert_eq!(newline_count("\r\n"), 1);
    assert_eq!(newline_count("\r\n\n\r"), 3);
}
