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
fn classes_interfaces_and_function_signatures() {
    let signature = h::SignatureItem::tokens("", "read", &[], Some("String"));
    let interface = h::InterfaceItem::tokens("public", "Readable", &["Base", "Other"], &signature);
    let source = PackageItem::tokens("demo", &[], &interface)
        .to_file_string()
        .unwrap();
    assert!(source.contains("interface Readable extends Base, Other"));
    assert!(source.contains("function read(): String;"));
    parses(&source);

    let method = FunctionItem::tokens(
        "public",
        "read",
        &[],
        Some("String"),
        &h::ReturnItem::tokens(Some(&quote!("ok"))),
    );
    let class = h::ClassItem::tokens(
        "public",
        "Example",
        Some("Base"),
        &["Readable", "Other"],
        &method,
    );
    let source = PackageItem::tokens("demo", &["example.Base"], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("class Example extends Base implements Readable, Other"));
    parses(&source);
}

#[test]
fn expressions_preserve_operand_grouping() {
    let addition = h::BinaryItem::tokens(&quote!(a), "+", &quote!(b));
    let product = h::BinaryItem::tokens(&addition, "*", &quote!(c));
    assert_eq!(product.to_string().unwrap(), "((a) + (b)) * (c)");
    let access = h::IndexItem::tokens(&h::MemberItem::tokens(&quote!(object), "items"), &quote!(0));
    let value = h::ConditionalItem::tokens(&quote!(flag), &product, &access);
    let array = h::ArrayItem::tokens(&[value, h::PrefixItem::tokens("typeof", &quote!(object))]);
    let statement = h::ReturnItem::tokens(Some(&array));
    let source = FunctionItem::tokens("", "run", &[], None, &statement)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn nested_control_flow_and_empty_branches() {
    let loop_body = h::SequenceItem::tokens(&[
        h::IfItem::tokens(
            &h::BinaryItem::tokens(&quote!(i), "==", &quote!(2)),
            &h::ThrowItem::tokens(&quote!(i)),
            Some(&Tokens::new()),
        ),
        h::ExpressionStatementItem::tokens(&quote!(i++)),
    ]);
    let while_loop = h::WhileItem::tokens(
        &h::BinaryItem::tokens(&quote!(i), "<", &quote!(5)),
        &loop_body,
    );
    let for_loop = h::ForItem::tokens(&quote!(i = 0), &quote!(i < 2), &quote!(i++), &Tokens::new());
    let body = h::SequenceItem::tokens(&[while_loop, for_loop, h::ReturnItem::tokens(None)]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    assert!(source.contains("else"));
    assert!(source.contains("for (i = 0; i < 2; i++)"));
    parses(&source);
}

#[test]
fn object_literal_and_exception_handling() {
    let object = h::ObjectItem::tokens(&[
        (quote!(name), quote!("hello")),
        (quote!("count"), quote!(1)),
    ]);
    let body = h::ReturnItem::tokens(Some(&object));
    let catch_body = h::ThrowItem::tokens(&quote!(error));
    let finally_body = h::ExpressionStatementItem::tokens(&quote!(cleanup()));
    let statement = h::TryItem::tokens(
        &body,
        &[h::Catch {
            name: "error",
            ty: "Error",
            body: &catch_body,
        }],
        Some(&finally_body),
    );
    let source = FunctionItem::tokens("", "run", &[], None, &statement)
        .to_file_string()
        .unwrap();
    assert!(source.contains("{name: \"hello\", \"count\": 1}"));
    parses(&source);
}

#[test]
fn switch_fallthrough_and_loop_variants() {
    let one: Tokens = quote!(1);
    let two: Tokens = quote!(2);
    let empty = Tokens::new();
    let break_statement = h::BreakItem::tokens(None);
    let continue_statement = h::ContinueItem::tokens(None);
    let switch = h::SwitchItem::tokens(
        &quote!(item),
        &[
            h::Case {
                value: Some(&one),
                body: &empty,
            },
            h::Case {
                value: Some(&two),
                body: &break_statement,
            },
            h::Case {
                value: None,
                body: &continue_statement,
            },
        ],
    );
    let for_each = h::ForInItem::tokens(&quote!(var item:Object), &quote!(items), true, &switch);
    let for_in = h::ForInItem::tokens(&quote!(var key:String), &quote!(items), false, &empty);
    let do_while = h::DoWhileItem::tokens(
        &h::ExpressionStatementItem::tokens(&h::PostfixItem::tokens(&quote!(i), "++")),
        &quote!(i < 3),
    );
    let body = h::SequenceItem::tokens(&[for_each, for_in, do_while]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    assert!(source.contains("for each (var item:Object in items)"));
    assert!(source.contains("case 1:"));
    assert!(source.contains("default:"));
    assert!(source.contains("} while (i < 3);"));
    parses(&source);
}

#[test]
fn metadata_and_constructor_expressions() {
    let construction = h::NewItem::tokens("Widget", &[quote!("hello"), quote!(42)]);
    assert_eq!(
        construction.to_string().unwrap(),
        "new Widget(\"hello\", 42)"
    );
    let value = genco_as3::VariableItem::tokens(
        "public",
        false,
        "item",
        Some("Widget"),
        Some(&construction),
    );
    let annotated = h::MetadataItem::tokens("Bindable", &[], &value);
    let class = h::ClassItem::tokens("public", "Example", None, &[], &annotated);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("[Bindable]"));
    parses(&source);
}

#[test]
fn metadata_arguments_and_finally_without_catch() {
    let value = genco_as3::VariableItem::tokens("public", false, "item", Some("String"), None);
    let annotated = h::MetadataItem::tokens("Event", &[quote!(name = "change")], &value);
    let class = h::ClassItem::tokens("public", "Example", None, &[], &annotated);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("[Event(name = \"change\")]"));
    parses(&source);

    let body = h::TryItem::tokens(
        &Tokens::new(),
        &[],
        Some(&h::ExpressionStatementItem::tokens(&quote!(cleanup()))),
    );
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
    assert_eq!(
        h::BreakItem::tokens(Some("outer")).to_string().unwrap(),
        "break outer;"
    );
    assert_eq!(
        h::ContinueItem::tokens(Some("outer")).to_string().unwrap(),
        "continue outer;"
    );
}

#[test]
fn namespaces_vectors_and_e4x_access() {
    let ns = h::NamespaceItem::tokens("public", "custom", Some(&quote!("urn:custom")));
    let use_ns = h::UseNamespaceItem::tokens("custom");
    let vector = h::VectorItem::tokens("String", &[quote!("a"), quote!("b")]);
    let value =
        genco_as3::VariableItem::tokens("", false, "items", Some("Vector.<String>"), Some(&vector));
    let descendants = h::DescendantsItem::tokens(&quote!(xml), "@id");
    let filter = h::FilterItem::tokens(&quote!(xml), &quote!(price > 1));
    let qualified = h::QualifiedItem::tokens("custom", "item");
    let body = h::SequenceItem::tokens(&[
        value,
        h::ExpressionStatementItem::tokens(&descendants),
        h::ExpressionStatementItem::tokens(&filter),
        h::ExpressionStatementItem::tokens(&qualified),
    ]);
    let members = h::SequenceItem::tokens(&[
        ns,
        use_ns,
        FunctionItem::tokens("public", "run", &[], None, &body),
    ]);
    let class = h::ClassItem::tokens("public", "Example", None, &[], &members);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("new <String>[\"a\", \"b\"]"));
    parses(&source);
}

#[test]
fn labeled_loop_and_xml_namespace() {
    let body = h::SequenceItem::tokens(&[
        h::DefaultXmlNamespaceItem::tokens(&quote!("urn:test")),
        h::LabeledItem::tokens(
            "outer",
            &h::WhileItem::tokens(&quote!(true), &h::BreakItem::tokens(Some("outer"))),
        ),
        h::WithItem::tokens(
            &quote!(object),
            &h::ExpressionStatementItem::tokens(&quote!(trace(value))),
        ),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn e4x_literals_embedded_expressions_and_selectors() {
    let value: Tokens = quote!(name);
    let xml = h::XmlItem::tokens(&[
        h::XmlPart::Markup("<item id=\"1\">"),
        h::XmlPart::Expression(&value),
        h::XmlPart::Markup("</item>"),
    ]);
    let attr = h::AttributeItem::tokens("id");
    let computed = h::ComputedAttributeItem::tokens(&quote!(key));
    let body = h::SequenceItem::tokens(&[
        genco_as3::VariableItem::tokens("", false, "item", Some("XML"), Some(&xml)),
        h::ExpressionStatementItem::tokens(&attr),
        h::ExpressionStatementItem::tokens(&computed),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    assert!(source.contains("<item id=\"1\">{name}</item>"));
    parses(&source);
}

#[test]
fn include_quotes_paths() {
    let source = h::IncludeItem::tokens("some\"file.as")
        .to_file_string()
        .unwrap();
    assert!(source.contains(r#"include "some\"file.as";"#));
    parses(&source);
}

#[test]
fn getter_and_setter_accessors_render_without_function_keyword() {
    let opts = genco_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_as3::FormatOptions::default()
    };
    let getter = h::FunctionItem::getter_tokens(
        "public",
        "preloadedRSLs",
        Some("Dictionary"),
        &h::ReturnItem::tokens(Some(&quote!(null))),
    );
    let setter = h::FunctionItem::setter_tokens(
        "public",
        "preloadedRSLs",
        &h::Parameter {
            name: "value",
            ty: Some("Dictionary"),
            default: None,
        },
        Some("void"),
        &h::ReturnItem::tokens(None),
    );
    let class = h::ClassItem::tokens(
        "public",
        "Example",
        None,
        &[],
        &h::SequenceItem::tokens(&[getter, setter]),
    );
    let source = opts
        .format(&PackageItem::tokens("", &[], &class))
        .expect("format");
    assert!(
        source.contains("public function get preloadedRSLs():Dictionary"),
        "{source}"
    );
    assert!(
        source.contains("public function set preloadedRSLs(value:Dictionary):void"),
        "{source}"
    );
    parses(&source);
}

#[test]
fn unterminated_imports_render_without_semicolon() {
    let opts = genco_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_as3::FormatOptions::default()
    };
    let directives = [
        h::ImportDirectiveItem::new_unterminated("flash.events.Event"),
        h::ImportDirectiveItem::new("flash.display.LoaderInfo"),
        h::ImportDirectiveItem::new_unterminated("flash.system.Security"),
    ];
    let class = h::ClassItem::tokens("public", "Example", None, &[], &Tokens::new());
    let source = opts
        .format(&PackageItem::tokens_with_directives(
            "",
            &directives,
            &class,
        ))
        .expect("format");
    assert!(
        source.contains("import flash.events.Event\nimport flash.display.LoaderInfo;\n"),
        "{source}"
    );
    assert!(
        source.contains("import flash.system.Security\n"),
        "{source}"
    );
    parses(&source);
}

#[test]
fn braceless_if_statement_preserves_guard_shape() {
    let opts = genco_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_as3::FormatOptions::default()
    };
    let guard = h::IfStatementItem::tokens(
        &quote!(!mainClass),
        &h::ReturnItem::tokens(Some(&quote!(null))),
        Some(&h::ReturnItem::tokens(Some(&quote!(mainClass)))),
    );
    let body = h::IfItem::tokens(&quote!(ready), &guard, None);
    let source = opts
        .format(&FunctionItem::tokens("", "run", &[], None, &body))
        .expect("format");
    assert!(source.contains("if (!mainClass)"), "{source}");
    assert!(!source.contains("{\n            return"), "{source}");
    assert!(source.contains("else"), "{source}");
    parses(
        &FunctionItem::tokens("", "run", &[], None, &body)
            .to_file_string()
            .unwrap(),
    );
}

#[test]
fn type_operators_type_application_and_comma_expressions() {
    let applied = h::ApplyTypeItem::tokens(&quote!(Vector), &["String"]);
    let cast = h::TypeOperatorItem::tokens(&quote!(value), "as", "String");
    let combined = h::CommaItem::tokens(&[cast, quote!(value)]);
    let body = h::SequenceItem::tokens(&[
        h::ExpressionStatementItem::tokens(&applied),
        h::ReturnItem::tokens(Some(&combined)),
        h::EmptyItem::tokens(),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
}
