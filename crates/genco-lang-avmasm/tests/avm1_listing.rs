//! AVM1/2 (Flasm pcode) listing items: constant pool,
//! push operand lists, typed literals, `loc` labels,
//! container blocks, ignored markers. Rendered lines are
//! the inverse of what the Flasm lexer accepts: quoted
//! strings with pcode escapes, `register<N>`/`constant<N>`
//! operands, `true`/`false`/`null`/`undefined`, integral
//! doubles with `.0`, floats with the `f` suffix.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use genco_lang_avmasm::{
    BlockItem, ConstantPoolItem, InstructionItem, LabelItem, Line, ListingItem, Operand, Tokens,
};

fn format(tokens: &Tokens) -> String {
    genco_lang_avmasm::FormatOptions::default()
        .format_file(tokens)
        .expect("format")
}

fn trimmed_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

fn action(name: &str, operands: Vec<Operand>) -> Line {
    Line::Instruction(InstructionItem::new(name, operands))
}

fn s(text: &str) -> Operand {
    Operand::Str(text.to_owned())
}

#[test]
fn constant_pool_line_matches_sample_shape() {
    let values: Vec<String> = [
        "difex",
        "xini",
        "",
        "Math",
        "abs",
        "difey",
        "yini",
        "flash",
        "filters",
        "BlurFilter",
        "Array",
        "push",
        "carrega",
        "Mouse",
        "hide",
        "escuchador",
        "Object",
        "onMouseMove",
        "diferencia",
        "addListener",
        "onEnterFrame",
        "caucula",
        "getBytesLoaded",
        "getBytesTotal",
        "floor",
        "pct",
        "text",
        "%",
        "_alpha",
        "gotoAndPlay",
    ]
    .iter()
    .map(|v| (*v).to_owned())
    .collect();
    let mut tokens = Tokens::new();
    tokens.append(ConstantPoolItem::new(values));
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "ConstantPool \"difex\", \"xini\", \"\", \"Math\", \"abs\", \"difey\", \"yini\", \"flash\", \"filters\", \"BlurFilter\", \"Array\", \"push\", \"carrega\", \"Mouse\", \"hide\", \"escuchador\", \"Object\", \"onMouseMove\", \"diferencia\", \"addListener\", \"onEnterFrame\", \"caucula\", \"getBytesLoaded\", \"getBytesTotal\", \"floor\", \"pct\", \"text\", \"%\", \"_alpha\", \"gotoAndPlay\""
        ]
    );
}

#[test]
fn push_operand_lists_and_typed_literals() {
    let mut tokens = Tokens::new();
    tokens.append(ListingItem::new(vec![
        action("Push", vec![s("difex"), s("xini")]),
        action(
            "Push",
            vec![
                Operand::Register(2),
                Operand::Integer(1),
                Operand::Register(1),
                s("push"),
            ],
        ),
        action("Push", vec![Operand::Double(0.0), s("Mouse")]),
        action("Push", vec![Operand::Double(20.0)]),
        action("Push", vec![Operand::Float(1.5)]),
        action(
            "Push",
            vec![
                Operand::Bool(true),
                Operand::Bool(false),
                Operand::Null,
                Operand::Undefined,
            ],
        ),
        action("Push", vec![Operand::Constant(3), Operand::Integer(-5)]),
        action("If", vec![Operand::Label("loc0345".to_owned())]),
    ]));
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "Push \"difex\", \"xini\"",
            "Push register2, 1, register1, \"push\"",
            "Push 0.0, \"Mouse\"",
            "Push 20.0",
            "Push 1.5f",
            "Push true, false, null, undefined",
            "Push constant3, -5",
            "If loc0345",
        ]
    );
}

#[test]
fn non_finite_floats_use_lexer_spellings() {
    assert_eq!(
        InstructionItem::new("Push", vec![Operand::Double(f64::NAN)]).render(),
        "Push NaN"
    );
    assert_eq!(
        InstructionItem::new("Push", vec![Operand::Double(f64::INFINITY)]).render(),
        "Push Infinity"
    );
    assert_eq!(
        InstructionItem::new("Push", vec![Operand::Float(f32::NEG_INFINITY)]).render(),
        "Push -Infinityf"
    );
}

#[test]
fn define_function_container_block() {
    // First lines of a DefineFunction2 body in the wild:
    // header instruction with `{`, body actions, `}`.
    let block = BlockItem::new(
        InstructionItem::new(
            "DefineFunction2",
            vec![
                s("diferencia"),
                Operand::Index(0),
                Operand::Index(3),
                Operand::Bool(false),
                Operand::Bool(false),
                Operand::Bool(true),
                Operand::Bool(false),
                Operand::Bool(true),
                Operand::Bool(false),
                Operand::Bool(true),
                Operand::Bool(false),
                Operand::Bool(false),
            ],
        ),
        vec![
            action("Push", vec![s("difex"), s("xini")]),
            action("GetVariable", vec![]),
            action("Push", vec![s(""), Operand::Integer(20)]),
            action("GetProperty", vec![]),
            action("Subtract", vec![]),
        ],
    );
    let mut tokens = Tokens::new();
    tokens.append(ListingItem::new(vec![Line::Block(Box::new(block))]));
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "DefineFunction2 \"diferencia\", 0, 3, false, false, true, false, true, false, true, false, false {",
            "Push \"difex\", \"xini\"",
            "GetVariable",
            "Push \"\", 20",
            "GetProperty",
            "Subtract",
            "}",
        ]
    );
}

#[test]
fn loc_labels_standalone_and_inline() {
    let mut tokens = Tokens::new();
    tokens.append(ListingItem::new(vec![
        Line::Label(LabelItem::new("loc0345:")),
        action("SetMember", vec![]),
        Line::Instruction(
            InstructionItem::new("SetMember", vec![]).with_label(LabelItem::new("loc0345:")),
        ),
    ]));
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        ["loc0345:", "SetMember", "loc0345:SetMember"]
    );
}

#[test]
fn ignored_marker_is_a_comment() {
    let item = InstructionItem::new("Pop", vec![]).with_comment(" ignored");
    assert_eq!(item.render(), "Pop ; ignored");
}

#[test]
fn string_escapes_match_lexer_accepted_forms() {
    let item = InstructionItem::new("Push", vec![Operand::Str("a\"b\nc\u{1}".to_owned())]);
    assert_eq!(item.render(), "Push \"a\\\"b\\nc\\x01\"");
}
