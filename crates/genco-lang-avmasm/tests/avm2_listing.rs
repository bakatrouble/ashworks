//! AVM2 listing items: instructions, method/body/trait
//! headers, labels, try ranges. Equivalence bar is
//! structural (trimmed lines): same instructions,
//! operands, labels and block structure as the
//! decompiler's listings, without legacy-whitespace
//! chasing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use genco_lang_avmasm::{
    BodyHeaderItem, InstructionItem, LabelItem, Line, ListingItem, MethodHeaderItem,
    MethodListingItem, Operand, Tokens, TraitHeaderItem, TraitKind, TryItem,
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

fn ins(name: &str, operands: Vec<Operand>) -> Line {
    Line::Instruction(InstructionItem::new(name, operands))
}

fn q(text: &str) -> Operand {
    Operand::Raw(text.to_owned())
}

#[test]
fn operand_kinds_render() {
    let mut tokens = Tokens::new();
    tokens.append(ListingItem::new(vec![
        ins("pushnull", vec![]),
        ins("pushdouble", vec![q("1.1")]),
        ins(
            "constructprop",
            vec![
                q("QName(PackageNamespace(\"\"),\"Sprite\")"),
                Operand::Index(0),
            ],
        ),
        ins("jump", vec![Operand::Label("ofs015e".to_owned())]),
        ins(
            "lookupswitch",
            vec![
                Operand::Label("ofs009f".to_owned()),
                Operand::CaseLabels(vec![
                    "ofs001b".to_owned(),
                    "ofs003c".to_owned(),
                    "ofs005d".to_owned(),
                ]),
            ],
        ),
        ins("pushstring", vec![Operand::Null]),
        ins(
            "pushdecimal",
            vec![Operand::Float4([
                "1.5".to_owned(),
                "2.5".to_owned(),
                "3.5".to_owned(),
                "4.5".to_owned(),
            ])],
        ),
        ins("setlocal", vec![Operand::Index(2)]),
    ]));
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "pushnull",
            "pushdouble 1.1",
            "constructprop QName(PackageNamespace(\"\"),\"Sprite\"), 0",
            "jump ofs015e",
            "lookupswitch ofs009f, [ofs001b, ofs003c, ofs005d]",
            "pushstring null",
            "pushdecimal 1.5 2.5 3.5 4.5",
            "setlocal 2",
        ]
    );
}

#[test]
fn string_operand_uses_pcode_escapes() {
    let item = InstructionItem::new(
        "pushstring",
        vec![Operand::Str("a\"b\\c\nd\te\u{1}".to_owned())],
    );
    assert_eq!(item.render(), "pushstring \"a\\\"b\\\\c\\nd\\te\\x01\"");
}

#[test]
fn comments_render_after_one_space() {
    let ignored = InstructionItem::new("nop", vec![]).with_comment("ignored");
    assert_eq!(ignored.render(), "nop ;ignored");
    let spaced = InstructionItem::new("pop", vec![]).with_comment(" ignored");
    assert_eq!(spaced.render(), "pop ; ignored");
}

#[test]
fn method_listing_matches_real_sample_structure() {
    // Script-init method of DT_HighlightFilter in the
    // reference sample (trimmed-line structural equality).
    let expected = "\
method
name null
returns null
body
maxstack 2
localcount 1
initscopedepth 1
maxscopedepth 5
code
getlocal0
pushscope
findpropstrict Multiname(\"DT_HighlightFilter\",[PackageNamespace(\"\")])
getlex QName(PackageNamespace(\"\"),\"Object\")
pushscope
getlex QName(PackageNamespace(\"flash.utils\"),\"ByteArray\")
pushscope
getlex QName(PackageNamespace(\"mx.core\"),\"ByteArrayAsset\")
pushscope
getlex QName(PackageNamespace(\"mx.core\"),\"ByteArrayAsset\")
newclass 246
popscope
popscope
popscope
initproperty QName(PackageNamespace(\"\"),\"DT_HighlightFilter\")
returnvoid
end ; code
end ; body
end ; method
";
    let listing = MethodListingItem {
        header: Some(MethodHeaderItem {
            name: None,
            flags: vec![],
            params: vec![],
            param_names: vec![],
            optional: vec![],
            returns: "null".to_owned(),
        }),
        body: Some(BodyHeaderItem {
            max_stack: 2,
            local_count: 1,
            init_scope_depth: 1,
            max_scope_depth: 5,
        }),
        traits: vec![],
        code: vec![
            ins("getlocal0", vec![]),
            ins("pushscope", vec![]),
            ins(
                "findpropstrict",
                vec![q(
                    "Multiname(\"DT_HighlightFilter\",[PackageNamespace(\"\")])",
                )],
            ),
            ins(
                "getlex",
                vec![q("QName(PackageNamespace(\"\"),\"Object\")")],
            ),
            ins("pushscope", vec![]),
            ins(
                "getlex",
                vec![q("QName(PackageNamespace(\"flash.utils\"),\"ByteArray\")")],
            ),
            ins("pushscope", vec![]),
            ins(
                "getlex",
                vec![q("QName(PackageNamespace(\"mx.core\"),\"ByteArrayAsset\")")],
            ),
            ins("pushscope", vec![]),
            ins(
                "getlex",
                vec![q("QName(PackageNamespace(\"mx.core\"),\"ByteArrayAsset\")")],
            ),
            ins("newclass", vec![Operand::Index(246)]),
            ins("popscope", vec![]),
            ins("popscope", vec![]),
            ins("popscope", vec![]),
            ins(
                "initproperty",
                vec![q("QName(PackageNamespace(\"\"),\"DT_HighlightFilter\")")],
            ),
            ins("returnvoid", vec![]),
        ],
        exceptions: vec![],
    };
    let out = format(&listing.tokens());
    assert_eq!(
        trimmed_lines(&out),
        trimmed_lines(expected),
        "\nactual:\n{out}"
    );
}

#[test]
fn method_listing_labels_stand_outdented_and_try_follows_code() {
    // Label + try fragment shape from the reference sample.
    let listing = MethodListingItem {
        header: Some(MethodHeaderItem {
            name: None,
            flags: vec![],
            params: vec![],
            param_names: vec![],
            optional: vec![],
            returns: "null".to_owned(),
        }),
        body: Some(BodyHeaderItem {
            max_stack: 2,
            local_count: 3,
            init_scope_depth: 1,
            max_scope_depth: 5,
        }),
        traits: vec![],
        code: vec![
            Line::Label(LabelItem::new("ofs0145:")),
            ins("getlocal0", vec![]),
            ins(
                "callpropvoid",
                vec![
                    q("QName(PrivateNamespace(null,\"51\"),\"initContextMenu\")"),
                    Operand::Index(0),
                ],
            ),
            Line::Label(LabelItem::new("ofs014a:")),
            ins("jump", vec![Operand::Label("ofs015e".to_owned())]),
            Line::Label(LabelItem::new("ofs014e:")),
            ins("newcatch", vec![Operand::Index(0)]),
            Line::Label(LabelItem::new("ofs015e:")),
            ins("returnvoid", vec![]),
        ],
        exceptions: vec![TryItem::new(
            "ofs0145",
            "ofs014a",
            "ofs014e",
            "QName(PackageNamespace(\"\"),\"Error\")",
            "QName(PackageNamespace(\"\"),\"e\")",
        )],
    };
    let out = format(&listing.tokens());
    assert_eq!(
        trimmed_lines(&out),
        [
            "method",
            "name null",
            "returns null",
            "body",
            "maxstack 2",
            "localcount 3",
            "initscopedepth 1",
            "maxscopedepth 5",
            "code",
            "ofs0145:",
            "getlocal0",
            "callpropvoid QName(PrivateNamespace(null,\"51\"),\"initContextMenu\"), 0",
            "ofs014a:",
            "jump ofs015e",
            "ofs014e:",
            "newcatch 0",
            "ofs015e:",
            "returnvoid",
            "end ; code",
            "try from ofs0145 to ofs014a target ofs014e type QName(PackageNamespace(\"\"),\"Error\") name QName(PackageNamespace(\"\"),\"e\") end",
            "end ; body",
            "end ; method",
        ],
        "\nactual:\n{out}"
    );
    // Labels sit at a lower indentation than instructions.
    let label_line = out.lines().find(|l| l.trim() == "ofs0145:").expect("label");
    let ins_line = out.lines().find(|l| l.trim() == "getlocal0").expect("ins");
    let indent = |l: &str| l.len() - l.trim_start().len();
    assert!(indent(label_line) < indent(ins_line), "{out}");
}

#[test]
fn method_listing_with_body_trait() {
    let listing = MethodListingItem {
        header: None,
        body: Some(BodyHeaderItem {
            max_stack: 2,
            local_count: 3,
            init_scope_depth: 0,
            max_scope_depth: 0,
        }),
        traits: vec![TraitHeaderItem {
            kind: TraitKind::Slot,
            name: "QName(PackageNamespace(\"com.example\"),\"myProp\")".to_owned(),
            flags: vec![],
            metadata: vec![],
            slot_or_disp: 7,
            ty: Some("QName(PackageNamespace(\"com.example\"),\"Foo\")".to_owned()),
            value: None,
            class: None,
        }],
        code: vec![ins("returnvoid", vec![])],
        exceptions: vec![],
    };
    let out = format(&listing.tokens());
    let lines = trimmed_lines(&out);
    let trait_pos = lines
        .iter()
        .position(|l| *l == "end ; trait")
        .expect("end trait");
    let code_pos = lines.iter().position(|l| *l == "code").expect("code");
    assert!(lines.contains(&"trait slot QName(PackageNamespace(\"com.example\"),\"myProp\")"));
    assert!(lines.contains(&"slotid 7"));
    assert!(trait_pos < code_pos, "{out}");
}
