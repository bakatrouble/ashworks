use genco::quote;
use genco_lang_as3::Tokens;
use genco_lang_as3::{
    ArrayItem, AttributeItem, BinaryItem, BreakItem, Case, Catch, ClassItem, ComputedAttributeItem,
    ConditionalItem, ContinueItem, DefaultXmlNamespaceItem, DescendantsItem, DoWhileItem,
    ExpressionStatementItem, FilterItem, ForInItem, ForItem, FunctionItem, IfItem, IfStatementItem,
    ImportDirectiveItem, IncludeItem, IndexItem, InterfaceItem, LabeledItem, MemberItem,
    MetadataItem, NamespaceItem, NewItem, ObjectItem, PackageItem, Parameter, PostfixItem,
    PrefixItem, QualifiedItem, ReturnItem, SequenceItem, SignatureItem, SwitchItem, ThrowItem,
    TryItem, UseNamespaceItem, VectorItem, WhileItem, WithItem, XmlItem, XmlPart,
};

fn parses(source: &str) {
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("handwritten parser: {error:?}\n{source}"));
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("default parser: {error:?}\n{source}"));
}

#[test]
fn classes_interfaces_and_function_signatures() {
    let signature = SignatureItem::tokens("", "read", &[], Some("String"));
    let interface = InterfaceItem::tokens("public", "Readable", &["Base", "Other"], &signature);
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
        &ReturnItem::tokens(Some(&quote!("ok"))),
    );
    let class = ClassItem::tokens(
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
    let addition = BinaryItem::tokens(&quote!(a), "+", &quote!(b));
    let product = BinaryItem::tokens(&addition, "*", &quote!(c));
    assert_eq!(product.to_string().unwrap(), "((a) + (b)) * (c)");
    let access = IndexItem::tokens(&MemberItem::tokens(&quote!(object), "items"), &quote!(0));
    let value = ConditionalItem::tokens(&quote!(flag), &product, &access);
    let array = ArrayItem::tokens(&[value, PrefixItem::tokens("typeof", &quote!(object))]);
    let statement = ReturnItem::tokens(Some(&array));
    let source = FunctionItem::tokens("", "run", &[], None, &statement)
        .to_file_string()
        .unwrap();
    parses(&source);
}

#[test]
fn nested_control_flow_and_empty_branches() {
    let loop_body = SequenceItem::tokens(&[
        IfItem::tokens(
            &BinaryItem::tokens(&quote!(i), "==", &quote!(2)),
            &ThrowItem::tokens(&quote!(i)),
            Some(&Tokens::new()),
        ),
        ExpressionStatementItem::tokens(&quote!(i++)),
    ]);
    let while_loop =
        WhileItem::tokens(&BinaryItem::tokens(&quote!(i), "<", &quote!(5)), &loop_body);
    let for_loop = ForItem::tokens(&quote!(i = 0), &quote!(i < 2), &quote!(i++), &Tokens::new());
    let body = SequenceItem::tokens(&[while_loop, for_loop, ReturnItem::tokens(None)]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    assert!(source.contains("else"));
    assert!(source.contains("for (i = 0; i < 2; i++)"));
    parses(&source);
}

#[test]
fn object_literal_and_exception_handling() {
    let object = ObjectItem::tokens(&[
        (quote!(name), quote!("hello")),
        (quote!("count"), quote!(1)),
    ]);
    let body = ReturnItem::tokens(Some(&object));
    let catch_body = ThrowItem::tokens(&quote!(error));
    let finally_body = ExpressionStatementItem::tokens(&quote!(cleanup()));
    let statement = TryItem::tokens(
        &body,
        &[Catch {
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
    let break_statement = BreakItem::tokens(None);
    let continue_statement = ContinueItem::tokens(None);
    let switch = SwitchItem::tokens(
        &quote!(item),
        &[
            Case {
                value: Some(&one),
                body: &empty,
            },
            Case {
                value: Some(&two),
                body: &break_statement,
            },
            Case {
                value: None,
                body: &continue_statement,
            },
        ],
    );
    let for_each = ForInItem::tokens(&quote!(var item:Object), &quote!(items), true, &switch);
    let for_in = ForInItem::tokens(&quote!(var key:String), &quote!(items), false, &empty);
    let do_while = DoWhileItem::tokens(
        &ExpressionStatementItem::tokens(&PostfixItem::tokens(&quote!(i), "++")),
        &quote!(i < 3),
    );
    let body = SequenceItem::tokens(&[for_each, for_in, do_while]);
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
    let construction = NewItem::tokens("Widget", &[quote!("hello"), quote!(42)]);
    assert_eq!(
        construction.to_string().unwrap(),
        "new Widget(\"hello\", 42)"
    );
    let value = genco_lang_as3::VariableItem::tokens(
        "public",
        false,
        "item",
        Some("Widget"),
        Some(&construction),
    );
    let annotated = MetadataItem::tokens("Bindable", &[], &value);
    let class = ClassItem::tokens("public", "Example", None, &[], &annotated);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("[Bindable]"));
    parses(&source);
}

#[test]
fn metadata_arguments_and_finally_without_catch() {
    let value = genco_lang_as3::VariableItem::tokens("public", false, "item", Some("String"), None);
    let annotated = MetadataItem::tokens("Event", &[quote!(name = "change")], &value);
    let class = ClassItem::tokens("public", "Example", None, &[], &annotated);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("[Event(name = \"change\")]"));
    parses(&source);

    let body = TryItem::tokens(
        &Tokens::new(),
        &[],
        Some(&ExpressionStatementItem::tokens(&quote!(cleanup()))),
    );
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
    assert_eq!(
        BreakItem::tokens(Some("outer")).to_string().unwrap(),
        "break outer;"
    );
    assert_eq!(
        ContinueItem::tokens(Some("outer")).to_string().unwrap(),
        "continue outer;"
    );
}

#[test]
fn namespaces_vectors_and_e4x_access() {
    let ns = NamespaceItem::tokens("public", "custom", Some(&quote!("urn:custom")));
    let use_ns = UseNamespaceItem::tokens("custom");
    let vector = VectorItem::tokens("String", &[quote!("a"), quote!("b")]);
    let value = genco_lang_as3::VariableItem::tokens(
        "",
        false,
        "items",
        Some("Vector.<String>"),
        Some(&vector),
    );
    let descendants = DescendantsItem::tokens(&quote!(xml), "@id");
    let filter = FilterItem::tokens(&quote!(xml), &quote!(price > 1));
    let qualified = QualifiedItem::tokens("custom", "item");
    let body = SequenceItem::tokens(&[
        value,
        ExpressionStatementItem::tokens(&descendants),
        ExpressionStatementItem::tokens(&filter),
        ExpressionStatementItem::tokens(&qualified),
    ]);
    let members = SequenceItem::tokens(&[
        ns,
        use_ns,
        FunctionItem::tokens("public", "run", &[], None, &body),
    ]);
    let class = ClassItem::tokens("public", "Example", None, &[], &members);
    let source = PackageItem::tokens("demo", &[], &class)
        .to_file_string()
        .unwrap();
    assert!(source.contains("new <String>[\"a\", \"b\"]"));
    parses(&source);
}

#[test]
fn labeled_loop_and_xml_namespace() {
    let body = SequenceItem::tokens(&[
        DefaultXmlNamespaceItem::tokens(&quote!("urn:test")),
        LabeledItem::tokens(
            "outer",
            &WhileItem::tokens(&quote!(true), &BreakItem::tokens(Some("outer"))),
        ),
        WithItem::tokens(
            &quote!(object),
            &ExpressionStatementItem::tokens(&quote!(trace(value))),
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
    let xml = XmlItem::tokens(&[
        XmlPart::Markup("<item id=\"1\">"),
        XmlPart::Expression(&value),
        XmlPart::Markup("</item>"),
    ]);
    let attr = AttributeItem::tokens("id");
    let computed = ComputedAttributeItem::tokens(&quote!(key));
    let body = SequenceItem::tokens(&[
        genco_lang_as3::VariableItem::tokens("", false, "item", Some("XML"), Some(&xml)),
        ExpressionStatementItem::tokens(&attr),
        ExpressionStatementItem::tokens(&computed),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    assert!(source.contains("<item id=\"1\">{name}</item>"));
    parses(&source);
}

#[test]
fn include_quotes_paths() {
    let source = IncludeItem::tokens("some\"file.as")
        .to_file_string()
        .unwrap();
    assert!(source.contains(r#"include "some\"file.as";"#));
    parses(&source);
}

#[test]
fn getter_and_setter_accessors_render_without_function_keyword() {
    let opts = genco_lang_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_lang_as3::FormatOptions::default()
    };
    let getter = FunctionItem::getter_tokens(
        "public",
        "preloadedRSLs",
        Some("Dictionary"),
        &ReturnItem::tokens(Some(&quote!(null))),
    );
    let setter = FunctionItem::setter_tokens(
        "public",
        "preloadedRSLs",
        &Parameter {
            name: "value",
            ty: Some("Dictionary"),
            default: None,
        },
        Some("void"),
        &ReturnItem::tokens(None),
    );
    let class = ClassItem::tokens(
        "public",
        "Example",
        None,
        &[],
        &SequenceItem::tokens(&[getter, setter]),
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
    let opts = genco_lang_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_lang_as3::FormatOptions::default()
    };
    let directives = [
        ImportDirectiveItem::new_unterminated("flash.events.Event"),
        ImportDirectiveItem::new("flash.display.LoaderInfo"),
        ImportDirectiveItem::new_unterminated("flash.system.Security"),
    ];
    let class = ClassItem::tokens("public", "Example", None, &[], &Tokens::new());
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
    let opts = genco_lang_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_lang_as3::FormatOptions::default()
    };
    let guard = IfStatementItem::tokens(
        &quote!(!mainClass),
        &ReturnItem::tokens(Some(&quote!(null))),
        Some(&ReturnItem::tokens(Some(&quote!(mainClass)))),
    );
    let body = IfItem::tokens(&quote!(ready), &guard, None);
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
