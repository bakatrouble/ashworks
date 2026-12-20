//! FormatOptions behavior and `write_quoted` agreement
//! with string operands.

use genco_lang_avmasm::{FormatOptions, InstructionItem, Operand, Tokens};

#[test]
fn defaults_format_without_and_format_file_with_trailing_newline() {
    let mut tokens = Tokens::new();
    tokens.append(InstructionItem::new("returnvoid", vec![]));
    let default = FormatOptions::default();
    assert_eq!(default.indent_size, 4);
    assert!(default.insert_final_new_line);
    assert_eq!(default.format(&tokens).expect("format"), "returnvoid");
    assert_eq!(
        default.format_file(&tokens).expect("format"),
        "returnvoid\n"
    );

    let no_final = FormatOptions {
        insert_final_new_line: false,
        ..FormatOptions::default()
    };
    assert_eq!(no_final.format_file(&tokens).expect("format"), "returnvoid");
}

#[test]
fn indent_size_controls_indent_token_width() {
    for (indent_size, expected_prefix) in [(4usize, "    "), (2, "  "), (0, "")] {
        let mut tokens = Tokens::new();
        tokens.indent();
        tokens.append(InstructionItem::new("pushscope", vec![]));
        let options = FormatOptions {
            indent_size,
            ..FormatOptions::default()
        };
        let out = options.format(&tokens).expect("format");
        assert_eq!(
            out,
            format!("{expected_prefix}pushscope"),
            "indent_size={indent_size}"
        );
    }
}

#[test]
fn write_quoted_matches_string_operand_escaping() {
    let value = "a\"b\nc\u{1}";
    let quoted: Tokens = genco::quote!($(genco::tokens::quoted(value)));
    let via_quote = FormatOptions::default().format(&quoted).expect("format");
    let via_operand = InstructionItem::new("pushstring", vec![Operand::Str(value.to_owned())]);
    assert_eq!(via_quote, "\"a\\\"b\\nc\\x01\"");
    assert_eq!(via_operand.render(), format!("pushstring {via_quote}"));
}
