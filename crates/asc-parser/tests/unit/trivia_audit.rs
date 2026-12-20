//! Trivia-retention audit.
//!
//! The default tokenizers drop comments/whitespace, keeping only
//! spans plus a `newline_before` flag (pinned below). The opt-in
//! `tokenize_with_trivia` records classified gaps instead, and
//! `crate::trivia` keys them by `NodeId` — see `trivia_table` tests
//! in this file. Gaps concatenate back to the exact source slices
//! either way (`crates/lint` rebuilds them from spans the same way).

use ash_asc_parser::ast::{StmtKind, UNNUMBERED_NODE};
use ash_asc_parser::lexer::{Segment, TokenKind, tokenize, tokenize_with_trivia};
use ash_asc_parser::parser::parse;
use ash_asc_parser::trivia::{CommentKind, build_trivia_table, parse_with_trivia};

/// Kinds plus the one retained trivia bit, spans excluded.
/// Literal payloads render resolved against `src` (span-carried
/// payloads would otherwise compare by offset).
fn kinds_and_newlines(src: &str) -> Vec<(String, bool)> {
    tokenize(src)
        .unwrap()
        .iter()
        .map(|t| {
            let rendered = match &t.kind {
                TokenKind::Number(_) => {
                    format!("Number({:?})", t.number_text(src).unwrap_or_default())
                }
                TokenKind::Str(_) => format!(
                    "Str({:?})",
                    t.string_text(src)
                        .map_or_else(String::new, std::borrow::Cow::into_owned)
                ),
                other => format!("{other:?}"),
            };
            (rendered, t.newline_before)
        })
        .collect()
}

#[test]
fn comments_and_asdoc_are_skipped_not_tokenized() {
    let src = "// SECRET_LINE\n/* SECRET_BLOCK */\n/** SECRET_ASDOC */\nvar x:int = 1; // SECRET_TRAIL\nvar y = 2;\n";
    let toks = tokenize(src).unwrap();
    // No token text comes from inside a comment.
    for tok in &toks {
        let text = &src[tok.span.offset..tok.span.end()];
        assert!(
            !text.contains("SECRET"),
            "token at {} leaked comment text: {text:?}",
            tok.span.offset
        );
    }
    // Concatenating token source slices loses every comment.
    let joined: String = toks
        .iter()
        .flat_map(|t| src[t.span.offset..t.span.end()].chars())
        .collect();
    assert!(!joined.contains("SECRET"));
    // The comments live in the gaps between token spans.
    let mut prev_end = 0;
    let mut gaps = String::new();
    for tok in &toks {
        gaps.push_str(&src[prev_end..tok.span.offset]);
        prev_end = tok.span.end();
    }
    gaps.push_str(&src[prev_end..]);
    for secret in [
        "SECRET_LINE",
        "SECRET_BLOCK",
        "SECRET_ASDOC",
        "SECRET_TRAIL",
    ] {
        assert!(gaps.contains(secret), "gap lost {secret}: {gaps:?}");
    }
}

#[test]
fn token_spans_plus_gaps_rebuild_the_source() {
    // The lossless-layer basis: token slices interleaved with the gaps
    // between them reproduce the input byte for byte.
    let src = "\u{FEFF}// head\r\npackage foo {\n\t/* body\n       multi */\npublic var x:int=1; // tail\n}\n";
    let toks = tokenize(src).unwrap();
    let mut rebuilt = String::new();
    let mut prev_end = 0;
    for tok in &toks {
        rebuilt.push_str(&src[prev_end..tok.span.offset]);
        rebuilt.push_str(&src[tok.span.offset..tok.span.end()]);
        prev_end = tok.span.end();
    }
    rebuilt.push_str(&src[prev_end..]);
    assert_eq!(rebuilt, src);
}

#[test]
fn whitespace_survives_only_as_a_newline_bool_on_the_next_token() {
    // Blank-line count, tab-vs-space indent, and trailing spaces are
    // not represented: all three sources lex to the same kind stream.
    let plain = kinds_and_newlines("var a = 1\nvar b = 2");
    let blanky = kinds_and_newlines("var a = 1\n\n\nvar b = 2");
    let indented = kinds_and_newlines("var a = 1\n\t\tvar b = 2   ");
    assert_eq!(plain, blanky);
    assert_eq!(plain, indented);
    // ...but their spans differ, so the source gaps still tell them apart.
    let spans = |src: &str| {
        tokenize(src)
            .unwrap()
            .iter()
            .map(|t| (t.span.offset, t.span.len))
            .collect::<Vec<_>>()
    };
    assert_ne!(
        spans("var a = 1\nvar b = 2"),
        spans("var a = 1\n\n\nvar b = 2")
    );
}

#[test]
fn ast_carries_no_comment_text() {
    let src = "package p { /* SECRET_IN_CLASS */\npublic class C {\n// SECRET_IN_BODY\npublic function f():void {}\n} }\n";
    let program = parse(src).unwrap();
    let debug = format!("{program:?}");
    assert!(!debug.contains("SECRET"), "AST kept comment text: {debug}");
    // Positions survive (that is what makes gap recovery possible).
    assert!(debug.contains("offset:"));
}

#[test]
fn string_tokens_are_decoded_and_quote_style_is_lost() {
    // `\x41` decodes to `A` in the token payload; only the source slice
    // still shows the escape and the quote characters.
    let src = "var s = \"A\\x41B\";";
    let toks = tokenize(src).unwrap();
    let tok = toks
        .iter()
        .find(|t| matches!(t.kind, TokenKind::Str(_)))
        .unwrap();
    assert!(tok.string_text(src).is_some_and(|s| s == "AAB"));
    assert_eq!(&src[tok.span.offset..tok.span.end()], "\"A\\x41B\"");
    // Single- and double-quoted forms are the same token modulo spans.
    assert_eq!(
        kinds_and_newlines("var s = 'x';"),
        kinds_and_newlines("var s = \"x\";")
    );
}

#[test]
fn xml_literal_token_keeps_its_full_source_slice() {
    let src = "var x:XML = <a b=\"1\">text {v}</a>;";
    let toks = tokenize(src).unwrap();
    let tok = toks
        .iter()
        .find(|t| matches!(t.kind, TokenKind::Xml { .. }))
        .unwrap();
    assert_eq!(
        &src[tok.span.offset..tok.span.end()],
        "<a b=\"1\">text {v}</a>"
    );
}

#[test]
fn recorded_gaps_classify_and_reconstruct() {
    let src = "\u{FEFF}// head\r\npackage p {\n\t/* body\n       multi */\npublic var x:int=1; // tail\n}\n";
    let (toks, gaps) = tokenize_with_trivia(src).unwrap();
    assert_eq!(toks.len(), gaps.len());
    // Recording never changes the token stream.
    assert_eq!(toks, tokenize(src).unwrap());
    // Every gap's segments concatenate to the exact source slice,
    // and token slices interleaved with gaps rebuild the input.
    let mut rebuilt = String::new();
    let mut prev_end = 0_usize;
    for (tok, gap) in toks.iter().zip(&gaps) {
        let slice: String = gap
            .segments
            .iter()
            .map(|seg| match seg {
                Segment::Whitespace(t)
                | Segment::LineComment(t)
                | Segment::BlockComment(t)
                | Segment::Other(t) => t.as_str(),
            })
            .collect();
        assert_eq!(slice, src[prev_end..tok.span.offset], "gap slice");
        rebuilt.push_str(&slice);
        rebuilt.push_str(&src[tok.span.offset..tok.span.end()]);
        prev_end = tok.span.end();
    }
    assert_eq!(rebuilt, src);
    // BOM is an Other segment; both comment shapes classify.
    assert!(matches!(gaps[0].segments.first(), Some(Segment::Other(t)) if t == "\u{FEFF}"));
    assert!(
        gaps.iter()
            .flat_map(ash_asc_parser::lexer::Gap::comment_texts)
            .any(|(line, text)| line && text == "// head")
    );
    assert!(
        gaps.iter()
            .flat_map(ash_asc_parser::lexer::Gap::comment_texts)
            .any(|(line, text)| !line && text.contains("multi"))
    );
}

#[test]
fn trivia_table_keys_comments_and_blanks_by_node() {
    let src = "// file header\npackage p {\n    // before x\n    public var x:int = 1; // trail x\n\n\n    public var y:int = 2;\n}\n";
    let (program, table) = parse_with_trivia(src).expect("fixture parses with trivia");
    assert!(program.id != UNNUMBERED_NODE, "parse numbers the roots");

    let header = table.get(program.id).expect("program trivia");
    assert_eq!(header.leading.len(), 1);
    assert_eq!(header.leading[0].kind, CommentKind::Line);
    assert_eq!(header.leading[0].text, "// file header");

    let pkg = &program.packages[0];
    let mut found_x = None;
    let mut found_y = None;
    for item in &pkg.items {
        let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item else {
            continue;
        };
        match &stmt.kind {
            StmtKind::Var(def) if def.bindings[0].name.as_str() == "x" => found_x = Some(stmt),
            StmtKind::Var(def) if def.bindings[0].name.as_str() == "y" => found_y = Some(stmt),
            _ => {}
        }
    }
    let x = found_x.expect("x statement");
    let x_trivia = table.get(x.id).expect("x trivia");
    assert_eq!(x_trivia.leading.len(), 1);
    assert_eq!(x_trivia.leading[0].text, "// before x");
    assert_eq!(x_trivia.trailing.len(), 1);
    assert_eq!(x_trivia.trailing[0].text, "// trail x");

    let y = found_y.expect("y statement");
    let y_trivia = table.get(y.id).expect("y trivia");
    assert_eq!(y_trivia.blank_lines_before, 2, "two empty lines before y");
    assert!(y_trivia.leading.is_empty());
}

#[test]
fn trivia_table_tolerates_unnumbered_and_mismatched_input() {
    // Hand-built (unnumbered, spanless) trees match no gap.
    let mut program = ash_asc_parser::ast::Program::empty();
    let (toks, gaps) = tokenize_with_trivia("var x = 1; // c\n").unwrap();
    assert!(build_trivia_table(&program, &toks, &gaps).is_empty());
    ash_asc_parser::number_nodes(&mut program);
    // Numbered but spanless: still nothing to match against.
    assert!(build_trivia_table(&program, &toks, &gaps).is_empty());
    // Misaligned slices never panic.
    assert!(build_trivia_table(&program, &toks, &gaps[..1]).is_empty());
    assert!(build_trivia_table(&program, &[], &[]).is_empty());
}
