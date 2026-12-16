use genco::{quote, tokens::quoted};
use genco_as3::Tokens;
use genco_as3::{As3, BlockItem, CallItem, FunctionItem, PackageItem, Parameter, VariableItem};

#[test]
fn package_imports_and_nested_declarations_parse() {
    let body: Tokens = quote!(return value;);
    let method = BlockItem::tokens("public function read():String", &body);
    let class = BlockItem::tokens("public class Example", &method);
    let output = PackageItem::tokens("demo", &["flash.utils.Dictionary"], &class)
        .to_file_string()
        .expect("format");
    assert!(output.find("package demo").unwrap() < output.find("import ").unwrap());
    assert!(output.find("import ").unwrap() < output.find("public class").unwrap());
    asc_frontend::parser::parse_handwritten(&output).expect("generated AS3 parses");
}

#[test]
fn quoted_strings_escape_controls_and_preserve_unicode() {
    let text = "π 😀 \"\\\n\r\t\u{0}\u{2028}\u{2029}";
    let literal: genco::Tokens<As3> = quote!($(quoted(text)));
    let rendered = literal.to_string().expect("format");
    assert!(rendered.contains("π 😀"));
    let source = format!("var value:String = {rendered};");
    let tokens = asc_frontend::lexer::tokenize(&source).expect("lex");
    let value = tokens.iter().find_map(|token| match &token.kind {
        asc_frontend::lexer::TokenKind::Str(value) => Some(value),
        _ => None,
    });
    assert_eq!(value.map(String::as_str), Some(text));
}

#[test]
fn empty_package_and_block_parse() {
    let class = BlockItem::tokens("public class Empty", &Tokens::new());
    let output = PackageItem::tokens("", &[], &class)
        .to_file_string()
        .expect("format");
    asc_frontend::parser::parse_handwritten(&output).expect("generated AS3 parses");
}

#[test]
fn structured_functions_variables_and_calls_parse() {
    let value: Tokens = quote!($(quoted("hello")));
    let variable = VariableItem::tokens("private", false, "greeting", Some("String"), Some(&value));
    let callee: Tokens = quote!(trace);
    let argument: Tokens = quote!(greeting);
    let invocation = CallItem::tokens(&callee, &[argument]);
    let statement: Tokens = quote!($invocation;);
    let method = FunctionItem::tokens(
        "public",
        "run",
        &[Parameter {
            name: "count",
            ty: Some("int"),
            default: Some("1"),
        }],
        Some("void"),
        &statement,
    );
    let mut members = Tokens::new();
    members.append(variable);
    members.push();
    members.append(method);
    let output = PackageItem::tokens(
        "demo",
        &[],
        &BlockItem::tokens("public class Example", &members),
    )
    .to_file_string()
    .expect("format");
    asc_frontend::parser::parse_handwritten(&output).expect("generated AS3 parses");
}

#[test]
fn optional_declaration_parts_and_multiple_arguments() {
    let first: Tokens = quote!(1);
    let second: Tokens = quote!(2);
    let invocation = CallItem::tokens(&quote!(sum), &[first, second]);
    assert_eq!(invocation.to_string().unwrap(), "sum(1, 2)");
    assert_eq!(
        CallItem::tokens(&quote!(reset), &[]).to_string().unwrap(),
        "reset()"
    );

    let declaration = VariableItem::tokens("", true, "answer", None, Some(&invocation));
    assert_eq!(
        declaration.to_string().unwrap(),
        "const answer = sum(1, 2);"
    );
    let bare = VariableItem::tokens("", false, "item", None, None);
    assert_eq!(bare.to_string().unwrap(), "var item;");
    let mut body = Tokens::new();
    body.append(declaration);
    body.push();
    body.append(bare);
    let function = FunctionItem::tokens("", "run", &[], None, &body);
    let source = PackageItem::tokens("", &[], &function)
        .to_file_string()
        .unwrap();
    asc_frontend::parser::parse_handwritten(&source).expect("generated AS3 parses");
}

#[test]
fn all_control_characters_round_trip_through_lexer() {
    let text: String = (0..=0x9f)
        .filter_map(char::from_u32)
        .filter(|ch| ch.is_control())
        .collect();
    let literal: Tokens = quote!($(quoted(&text)));
    let source = format!("var value:String = {};", literal.to_string().unwrap());
    let tokens = asc_frontend::lexer::tokenize(&source).expect("lex");
    let value = tokens.iter().find_map(|token| match &token.kind {
        asc_frontend::lexer::TokenKind::Str(value) => Some(value),
        _ => None,
    });
    assert_eq!(value, Some(&text));
}

#[test]
fn import_is_a_composable_genco_language_item() {
    let import = genco_as3::Import("flash.utils.Dictionary".to_owned());
    let rendered: Tokens = quote!($(&import));
    assert_eq!(
        rendered.to_string().unwrap(),
        "import flash.utils.Dictionary;"
    );
    let class = BlockItem::tokens("public class Example", &Tokens::new());
    let source = PackageItem::tokens("demo", &[], &{
        let mut body = Tokens::new();
        body.append(&import);
        body.push();
        body.append(class);
        body
    })
    .to_file_string()
    .unwrap();
    asc_frontend::parser::parse_handwritten(&source).expect("generated AS3 parses");
}

#[test]
fn grammar_families_use_language_items_and_preserve_layout() {
    let value = genco_as3::helpers::BinaryItem::tokens(&quote!(left), "+", &quote!(right));
    let statement = genco_as3::helpers::ReturnItem::tokens(Some(&value));
    let declaration = FunctionItem::tokens("public", "sum", &[], Some("int"), &statement);
    assert_eq!(value.iter_lang().count(), 1);
    assert_eq!(statement.iter_lang().count(), 1);
    assert_eq!(declaration.iter_lang().count(), 1);
    let composed: Tokens = quote!($(genco_as3::Declaration(declaration)));
    let source = PackageItem::tokens(
        "",
        &[],
        &BlockItem::tokens("public class Example", &composed),
    )
    .to_file_string()
    .unwrap();
    assert!(source.contains("        return (left) + (right);"));
    asc_frontend::parser::parse_handwritten(&source).expect("generated AS3 parses");
}

#[test]
fn construct_specific_items_interpolate_directly() {
    let sum = genco_as3::BinaryItem {
        left: quote!(left),
        operator: "+".to_owned(),
        right: quote!(right),
    };
    let value: Tokens = quote!($sum);
    let branch = genco_as3::IfItem {
        condition: quote!(ready),
        then_body: quote!(return 1;),
        else_body: None,
    };
    let body: Tokens = quote!($branch);
    assert_eq!(value.to_string().unwrap(), "(left) + (right)");
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    asc_frontend::parser::parse_handwritten(&source).expect("generated AS3 parses");
}

#[test]
fn language_items_render_owned_fields_after_construction() {
    let mut expression = genco_as3::BinaryItem {
        left: quote!(first),
        operator: "+".into(),
        right: quote!(second),
    };
    expression.operator = "*".into();
    expression.right = quote!(third);
    let mut statement = genco_as3::ReturnItem {
        value: Some(quote!($expression)),
    };
    let initial: Tokens = quote!($(&statement));
    assert_eq!(initial.to_string().unwrap(), "return (first) * (third);");
    statement.value = None;
    let changed: Tokens = quote!($statement);
    assert_eq!(changed.to_string().unwrap(), "return;");
}
