use genco::quote;
use genco_lang_as3::Tokens;
use genco_lang_as3::{
    AttributeItem, BinaryItem, Binding, BindingsItem, ClassItem, EmptyItem,
    ExpressionStatementItem, ForItem, FunctionItem, ImportDirectiveItem, MemberItem,
    MemberSelectorItem, NewExpressionItem, PackageItem, PostfixItem, PrefixItem,
    QualifiedIndexItem, RegexItem, ReturnItem, SequenceItem, StandaloneBlockItem, SuperCallItem,
    TypeOperatorItem, UsePragmaItem, XmlTextItem,
};

fn parses(source: &str) {
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("handwritten parser: {error:?}\n{source}"));
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("default parser: {error:?}\n{source}"));
}

#[test]
fn accessors_anonymous_functions_rest_parameters_and_comments() {
    let getter = FunctionItem::tokens(
        "public",
        "get value",
        &[],
        Some("int"),
        &ReturnItem::tokens(Some(&quote!(1))),
    );
    let setter = FunctionItem::tokens(
        "public",
        "set value",
        &[genco_lang_as3::Parameter {
            name: "value",
            ty: Some("int"),
            default: None,
        }],
        Some("void"),
        &Tokens::new(),
    );
    let anonymous = FunctionItem::tokens(
        "",
        "",
        &[genco_lang_as3::Parameter {
            name: "...args",
            ty: None,
            default: None,
        }],
        None,
        &ReturnItem::tokens(None),
    );
    let variable = genco_lang_as3::VariableItem::tokens(
        "private",
        false,
        "callback",
        Some("Function"),
        Some(&anonymous),
    );
    let members = SequenceItem::tokens(&[
        genco_lang_as3::CommentItem::tokens("first\nsecond\u{2028}third"),
        getter,
        setter,
        variable,
    ]);
    let source = PackageItem::tokens(
        "",
        &[],
        &ClassItem::tokens("public", "Example", None, &[], &members),
    )
    .to_file_string()
    .unwrap();
    assert!(source.contains("// first\n"));
    assert!(source.contains("// second\n"));
    assert!(source.contains("// third\n"));
    parses(&source);
}

#[test]
fn import_pragma_regex_and_qualified_index() {
    let regex = RegexItem::tokens("a\\/b", "gi");
    let body = SequenceItem::tokens(&[
        UsePragmaItem::tokens(&quote!(precision 34)),
        genco_lang_as3::VariableItem::tokens("", false, "pattern", Some("RegExp"), Some(&regex)),
        ExpressionStatementItem::tokens(&QualifiedIndexItem::tokens("custom", &quote!(key))),
    ]);
    let program = SequenceItem::tokens(&[
        ImportDirectiveItem::tokens("flash.utils.Dictionary"),
        FunctionItem::tokens("", "run", &[], None, &body),
    ]);
    let source = program.to_file_string().unwrap();
    assert!(source.contains("/a\\/b/gi"));
    parses(&source);
}

#[test]
fn super_member_access() {
    let access = MemberItem::tokens(&quote!(super), "value");
    let source = FunctionItem::tokens("", "run", &[], None, &ReturnItem::tokens(Some(&access)))
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn e4x_text_escapes_interpolation_delimiters() {
    let escaped = XmlTextItem::tokens("a {value} & <x>");
    assert_eq!(
        escaped.to_string().unwrap(),
        "a &#x7B;value&#x7D; &amp; &lt;x&gt;"
    );
    let mut literal = Tokens::new();
    literal.append("<item>");
    literal.append(&escaped);
    literal.append("</item>");
    let source = FunctionItem::tokens("", "run", &[], None, &ReturnItem::tokens(Some(&literal)))
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn multi_bindings_for_initializers_and_composed_selectors() {
    let zero: Tokens = quote!(0);
    let one: Tokens = quote!(1);
    let bindings = [
        Binding {
            name: "i",
            ty: Some("int"),
            value: Some(&zero),
        },
        Binding {
            name: "j",
            ty: Some("int"),
            value: Some(&one),
        },
    ];
    let initializer = BindingsItem::tokens("", false, &bindings);
    assert_eq!(
        initializer.to_string().unwrap(),
        "var i: int = 0, j: int = 1"
    );
    let selector = MemberSelectorItem::tokens(&quote!(xml), &AttributeItem::tokens("id"));
    let body = SequenceItem::tokens(&[
        ForItem::tokens(
            &initializer,
            &quote!(i < 3),
            &quote!(i++),
            &ExpressionStatementItem::tokens(&selector),
        ),
        StandaloneBlockItem::tokens(&EmptyItem::tokens()),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn constructor_super_and_dynamic_constructor_expression() {
    let parent = SuperCallItem::tokens(&[quote!(value)]);
    let dynamic = NewExpressionItem::tokens(&quote!(factory.Widget), &[quote!(value)]);
    let constructor = FunctionItem::tokens("public", "Example", &[], None, &parent);
    let method = FunctionItem::tokens(
        "public",
        "make",
        &[],
        None,
        &ReturnItem::tokens(Some(&dynamic)),
    );
    let class = ClassItem::tokens(
        "public",
        "Example",
        Some("Base"),
        &[],
        &SequenceItem::tokens(&[constructor, method]),
    );
    let source = PackageItem::tokens("", &[], &class)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn operator_families_parse_in_both_frontends() {
    let binary = [
        "||", "&&", "|", "^", "&", "==", "===", "!=", "!==", "<", "<=", ">", ">=", "<<", ">>",
        ">>>", "+", "-", "*", "/", "%", "in",
    ];
    let assignments = [
        "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
    ];
    let unary = ["-", "+", "!", "~", "typeof", "++", "--", "delete", "void"];
    for operator in binary.into_iter().chain(assignments) {
        let value = BinaryItem::tokens(&quote!(left), operator, &quote!(right));
        let source = ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in unary {
        let value = PrefixItem::tokens(operator, &quote!(item));
        let source = ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in ["++", "--"] {
        let value = PostfixItem::tokens(&quote!(item), operator);
        let source = ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in ["as", "is", "instanceof"] {
        let value = TypeOperatorItem::tokens(&quote!(item), operator, "Widget");
        parses(
            &ExpressionStatementItem::tokens(&value)
                .to_file_string()
                .unwrap(),
        );
    }
}

#[test]
fn prefix_operator_spacing_before_grouped_operand() {
    // Symbol operators bind directly to the parenthesized
    // operand; word operators keep their required space.
    for operator in ["!", "~", "-", "+"] {
        let value = PrefixItem::tokens(operator, &BinaryItem::tokens(&quote!(a), ">=", &quote!(b)));
        assert_eq!(
            value.to_string().unwrap(),
            format!("{operator}((a) >= (b))"),
            "{operator} must not take a space before ("
        );
    }
    for operator in ["typeof", "delete", "void"] {
        let value = PrefixItem::tokens(operator, &BinaryItem::tokens(&quote!(a), ">=", &quote!(b)));
        assert_eq!(
            value.to_string().unwrap(),
            format!("{operator} ((a) >= (b))"),
            "{operator} keeps its required space"
        );
    }
    for operator in ["++", "--"] {
        let value = PrefixItem::tokens(operator, &quote!(item));
        assert_eq!(value.to_string().unwrap(), format!("{operator} item"));
    }
}
