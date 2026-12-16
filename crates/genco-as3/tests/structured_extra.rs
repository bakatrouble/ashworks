use genco::quote;
use genco_as3::Tokens;
use genco_as3::{FunctionItem, PackageItem, helpers as h};

fn parses(source: &str) {
    asc_frontend::parser::parse_handwritten(source)
        .unwrap_or_else(|error| panic!("handwritten parser: {error:?}\n{source}"));
    asc_frontend::parser::parse(source)
        .unwrap_or_else(|error| panic!("default parser: {error:?}\n{source}"));
}

#[test]
fn accessors_anonymous_functions_rest_parameters_and_comments() {
    let getter = FunctionItem::tokens(
        "public",
        "get value",
        &[],
        Some("int"),
        &h::ReturnItem::tokens(Some(&quote!(1))),
    );
    let setter = FunctionItem::tokens(
        "public",
        "set value",
        &[genco_as3::Parameter {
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
        &[genco_as3::Parameter {
            name: "...args",
            ty: None,
            default: None,
        }],
        None,
        &h::ReturnItem::tokens(None),
    );
    let variable = genco_as3::VariableItem::tokens(
        "private",
        false,
        "callback",
        Some("Function"),
        Some(&anonymous),
    );
    let members = h::SequenceItem::tokens(&[
        genco_as3::CommentItem::tokens("first\nsecond\u{2028}third"),
        getter,
        setter,
        variable,
    ]);
    let source = PackageItem::tokens(
        "",
        &[],
        &h::ClassItem::tokens("public", "Example", None, &[], &members),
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
    let regex = h::RegexItem::tokens("a\\/b", "gi");
    let body = h::SequenceItem::tokens(&[
        h::UsePragmaItem::tokens(&quote!(precision 34)),
        genco_as3::VariableItem::tokens("", false, "pattern", Some("RegExp"), Some(&regex)),
        h::ExpressionStatementItem::tokens(&h::QualifiedIndexItem::tokens("custom", &quote!(key))),
    ]);
    let program = h::SequenceItem::tokens(&[
        h::ImportDirectiveItem::tokens("flash.utils.Dictionary"),
        FunctionItem::tokens("", "run", &[], None, &body),
    ]);
    let source = program.to_file_string().unwrap();
    assert!(source.contains("/a\\/b/gi"));
    parses(&source);
}

#[test]
fn super_member_access() {
    let access = h::MemberItem::tokens(&quote!(super), "value");
    let source = FunctionItem::tokens("", "run", &[], None, &h::ReturnItem::tokens(Some(&access)))
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn e4x_text_escapes_interpolation_delimiters() {
    let escaped = h::XmlTextItem::tokens("a {value} & <x>");
    assert_eq!(
        escaped.to_string().unwrap(),
        "a &#x7B;value&#x7D; &amp; &lt;x&gt;"
    );
    let mut literal = Tokens::new();
    literal.append("<item>");
    literal.append(&escaped);
    literal.append("</item>");
    let source = FunctionItem::tokens("", "run", &[], None, &h::ReturnItem::tokens(Some(&literal)))
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn multi_bindings_for_initializers_and_composed_selectors() {
    let zero: Tokens = quote!(0);
    let one: Tokens = quote!(1);
    let bindings = [
        h::Binding {
            name: "i",
            ty: Some("int"),
            value: Some(&zero),
        },
        h::Binding {
            name: "j",
            ty: Some("int"),
            value: Some(&one),
        },
    ];
    let initializer = h::BindingsItem::tokens("", false, &bindings);
    assert_eq!(
        initializer.to_string().unwrap(),
        "var i: int = 0, j: int = 1"
    );
    let selector = h::MemberSelectorItem::tokens(&quote!(xml), &h::AttributeItem::tokens("id"));
    let body = h::SequenceItem::tokens(&[
        h::ForItem::tokens(
            &initializer,
            &quote!(i < 3),
            &quote!(i++),
            &h::ExpressionStatementItem::tokens(&selector),
        ),
        h::StandaloneBlockItem::tokens(&h::EmptyItem::tokens()),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn constructor_super_and_dynamic_constructor_expression() {
    let parent = h::SuperCallItem::tokens(&[quote!(value)]);
    let dynamic = h::NewExpressionItem::tokens(&quote!(factory.Widget), &[quote!(value)]);
    let constructor = FunctionItem::tokens("public", "Example", &[], None, &parent);
    let method = FunctionItem::tokens(
        "public",
        "make",
        &[],
        None,
        &h::ReturnItem::tokens(Some(&dynamic)),
    );
    let class = h::ClassItem::tokens(
        "public",
        "Example",
        Some("Base"),
        &[],
        &h::SequenceItem::tokens(&[constructor, method]),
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
        let value = h::BinaryItem::tokens(&quote!(left), operator, &quote!(right));
        let source = h::ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in unary {
        let value = h::PrefixItem::tokens(operator, &quote!(item));
        let source = h::ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in ["++", "--"] {
        let value = h::PostfixItem::tokens(&quote!(item), operator);
        let source = h::ExpressionStatementItem::tokens(&value)
            .to_file_string()
            .unwrap();
        parses(&source);
    }
    for operator in ["as", "is", "instanceof"] {
        let value = h::TypeOperatorItem::tokens(&quote!(item), operator, "Widget");
        parses(
            &h::ExpressionStatementItem::tokens(&value)
                .to_file_string()
                .unwrap(),
        );
    }
}
