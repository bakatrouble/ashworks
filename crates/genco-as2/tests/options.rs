use genco::quote;
use genco_as2::Tokens;
use genco_as2::{CallItem, FormatOptions, FunctionItem, Semicolons, VariableItem, helpers as h};

#[test]
fn defaults_use_four_spaces_and_same_line_braces() {
    let body = h::IfItem::tokens(
        &quote!(ready),
        &h::ReturnItem::tokens(Some(&quote!(1))),
        Some(&h::ReturnItem::tokens(Some(&quote!(2)))),
    );
    let method = FunctionItem::tokens("", "run", &[], None, &body);
    let source = FormatOptions::default()
        .format_file(&method)
        .expect("format");
    assert_eq!(
        source,
        "function run() {\n    if (ready) {\n        return 1;\n    } else {\n        return 2;\n    }\n}\n"
    );
}

#[test]
fn brace_flow_and_semicolon_options_apply() {
    let body = h::IfItem::tokens(
        &quote!(ready),
        &h::ReturnItem::tokens(None),
        Some(&Tokens::new()),
    );
    let options = FormatOptions {
        open_brace_new_line: true,
        insert_new_line_else: true,
        insert_space_control_flow_keywords: false,
        insert_space_for_loop_semicolon: false,
        collapse_empty_blocks: true,
        ..FormatOptions::default()
    };
    let source = options.format(&body).expect("format");
    assert_eq!(source, "if(ready)\n{\n    return;\n}\nelse\n{}");

    let for_loop = h::ForItem::tokens(&quote!(i = 0), &quote!(i < 2), &quote!(i++), &Tokens::new());
    let source = options.format(&for_loop).expect("format");
    assert!(source.starts_with("for(i = 0;i < 2;i++)\n{}"));
}

#[test]
fn spacing_and_indentation_options_apply() {
    let value = h::BinaryItem::tokens(&quote!(a), "+", &quote!(b));
    let invocation = CallItem::tokens(&quote!(sum), &[quote!(1), quote!(2)]);
    let source = FormatOptions {
        insert_space_comma_delimiter: false,
        ..FormatOptions::default()
    }
    .format(&invocation)
    .expect("format");
    assert_eq!(source, "sum(1,2)");
    assert_eq!(
        FormatOptions {
            insert_space_binary_operators: false,
            ..FormatOptions::default()
        }
        .format(&value)
        .expect("format"),
        "(a)+(b)"
    );

    let body = h::ReturnItem::tokens(None);
    let method = FunctionItem::tokens("", "run", &[], None, &body);
    let class = h::ClassItem::tokens("", "Example", None, &[], &method);
    let indented = FormatOptions {
        insert_spaces: false,
        tab_size: 2,
        ..FormatOptions::default()
    }
    .format(&class)
    .expect("format");
    assert!(indented.contains("\n\tfunction run() {"));
    assert!(indented.contains("\n\t\treturn;"));
    let two_spaces = FormatOptions {
        tab_size: 2,
        ..FormatOptions::default()
    }
    .format(&class)
    .expect("format");
    assert!(two_spaces.contains("\n  function run() {"));
    assert!(two_spaces.contains("\n    return;"));
}

#[test]
fn anonymous_function_comment_and_semicolon_options_apply() {
    let empty_anonymous = FunctionItem::tokens("", "", &[], None, &Tokens::new());
    let compact = FormatOptions {
        collapse_empty_blocks: true,
        ..FormatOptions::default()
    }
    .format(&empty_anonymous)
    .expect("format");
    assert_eq!(compact, "function() {}");
    let spaced = FormatOptions {
        insert_space_anonymous_function_keyword: true,
        collapse_empty_blocks: true,
        ..FormatOptions::default()
    }
    .format(&empty_anonymous)
    .expect("format");
    assert_eq!(spaced, "function () {}");

    let comment = h::CommentItem::tokens("note");
    let source = FormatOptions {
        insert_space_line_comment: false,
        ..FormatOptions::default()
    }
    .format(&comment)
    .expect("format");
    assert_eq!(source, "//note");

    let removed = FormatOptions {
        semicolons: Semicolons::Remove,
        ..FormatOptions::default()
    }
    .format(&h::ReturnItem::tokens(Some(&quote!(42))))
    .expect("format");
    assert_eq!(removed, "return 42");
}

#[test]
fn switch_and_initclip_indentation_options_apply() {
    let case_body = h::ReturnItem::tokens(Some(&quote!(1)));
    let switch = h::SwitchItem::tokens(
        &quote!(item),
        &[h::Case {
            value: Some(&quote!(1)),
            body: &case_body,
        }],
    );
    let indented = FormatOptions::default().format(&switch).expect("format");
    assert!(indented.contains("case 1:\n        return 1;"));
    let flat = FormatOptions {
        indent_switch_contents: false,
        ..FormatOptions::default()
    }
    .format(&switch)
    .expect("format");
    assert!(flat.contains("case 1:\n    return 1;"));

    // AS2 adaptation: indent_package_contents governs the #initclip body.
    let variable = VariableItem::tokens("", "value", None, None);
    let initclip = h::InitClipItem::tokens(None, &variable);
    let indented = FormatOptions::default().format(&initclip).expect("format");
    assert!(indented.contains("#initclip\n    var value;\n#endinitclip"));
    let flat = FormatOptions {
        indent_package_contents: false,
        ..FormatOptions::default()
    }
    .format(&initclip)
    .expect("format");
    assert!(flat.contains("#initclip\nvar value;\n#endinitclip"));
}

#[test]
fn insert_final_new_line_is_honored_by_file_formatting() {
    let tokens = h::ReturnItem::tokens(Some(&quote!(1)));
    let without = FormatOptions {
        insert_final_new_line: false,
        ..FormatOptions::default()
    }
    .format_file(&tokens)
    .expect("format");
    assert_eq!(without, "return 1;");
    let with = FormatOptions::default()
        .format_file(&tokens)
        .expect("format");
    assert_eq!(with, "return 1;\n");
}

#[test]
fn formatting_constructors_are_available_from_helpers_module() {
    let body = h::ReturnItem::tokens(Some(&quote!(ready)));
    let branch = h::IfItem::tokens(&quote!(ready), &body, None);
    let asserted = h::BlockItem::tokens("assert", &branch);
    let output = FormatOptions::default().format(&asserted).expect("format");
    assert!(output.contains("if (ready)"));
    assert!(output.contains("return ready;"));
}

#[test]
fn space_after_type_colon_option_applies_to_annotations() {
    let declaration = VariableItem::tokens("", "value", Some("Number"), None);
    let method = FunctionItem::tokens(
        "",
        "run",
        &[genco_as2::Parameter {
            name: "count",
            ty: Some("Number"),
            default: Some("1"),
        }],
        Some("Void"),
        &h::TryItem::tokens(
            &Tokens::new(),
            &[
                genco_as2::Catch {
                    name: "error",
                    ty: Some("Error"),
                    body: &Tokens::new(),
                },
                genco_as2::Catch {
                    name: "anything",
                    ty: None,
                    body: &Tokens::new(),
                },
            ],
            None,
        ),
    );
    let default = FormatOptions::default()
        .format(&declaration)
        .expect("format");
    assert_eq!(default, "var value: Number;");
    let spaced = FormatOptions {
        insert_space_after_type_colon: true,
        ..FormatOptions::default()
    };
    assert_eq!(
        spaced.format(&declaration).expect("format"),
        "var value: Number;"
    );
    let source = spaced.format(&method).expect("format");
    assert!(source.contains("function run(count: Number = 1): Void {"));
    assert!(source.contains("catch (error: Error) {"));
    // Untyped AS2 catch carries no colon at all.
    assert!(source.contains("catch (anything) {"));
    let compact = FormatOptions {
        insert_space_after_type_colon: false,
        ..FormatOptions::default()
    }
    .format(&declaration)
    .expect("format");
    assert_eq!(compact, "var value:Number;");
}
