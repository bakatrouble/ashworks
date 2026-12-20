use genco::{quote, tokens::quoted};
use genco_lang_as2::{
    As2, AssignmentItem, BinaryItem, BreakItem, CallItem, Case, Catch, ClassItem, DeleteItem,
    DoWhileItem, ExpressionStatementItem, ForInItem, ForItem, FunctionItem, IfFrameLoadedItem,
    IfItem, IncludeItem, InitClipItem, InterfaceItem, IntrinsicClassItem, NewItem, NullItem,
    Parameter, PostfixItem, PrototypeClassItem, PrototypeMethod, ReturnItem, SequenceItem,
    SignatureItem, StrictItem, SwitchItem, TellTargetItem, Tokens, TryItem, UndefinedItem,
    VariableItem, WhileItem,
};
#[expect(
    clippy::expect_used,
    reason = "test helper shared by #[test] functions; clippy's test allowance does not see through it"
)]
fn parse_ok(source: &str) {
    ash_asc_parser::parser::parse(source).expect("generated AS2 subset parses as AS3");
}

#[test]
fn prototype_class_parses() {
    let ctor_assign = AssignmentItem::tokens(&quote!(this.x), "=", &quote!(value));
    let ctor_body = ExpressionStatementItem::tokens(&ctor_assign);
    let get_body = ReturnItem::tokens(Some(&quote!(this.x)));
    let make_body = ReturnItem::tokens(Some(&NewItem::tokens("Foo", &[quote!(0)])));
    let rendered = PrototypeClassItem::tokens(
        "_global.Foo",
        Some("Bar"),
        &[Parameter {
            name: "value",
            ty: None,
            default: None,
        }],
        None,
        &ctor_body,
        &[PrototypeMethod {
            name: "getX",
            parameters: &[],
            return_type: None,
            body: &get_body,
        }],
        &[PrototypeMethod {
            name: "make",
            parameters: &[],
            return_type: None,
            body: &make_body,
        }],
    );
    let source = rendered.to_file_string().expect("format");
    assert!(source.contains("_global.Foo = function(value) {"));
    assert!(source.contains("_global.Foo.prototype = new Bar();"));
    assert!(source.contains("_global.Foo.prototype.getX = function() {"));
    assert!(source.contains("_global.Foo.make = function() {"));
    // The extends line precedes method assignments so it cannot wipe them.
    assert!(source.find("new Bar()").unwrap() < source.find("prototype.getX").unwrap());
    parse_ok(&source);
}

#[test]
fn as2_class_with_getter_parses() {
    let field = VariableItem::tokens("", "count", None, None);
    let ctor = FunctionItem::tokens("", "Foo", &[], None, &Tokens::new());
    let getter_body = ReturnItem::tokens(Some(&quote!(count)));
    let getter = FunctionItem::new("", "total", &[], None, &getter_body).with_getter();
    let mut members = Tokens::new();
    members.append(field);
    members.push();
    members.append(ctor);
    members.push();
    members.append(getter);
    let class = ClassItem::tokens("dynamic", "Foo", Some("Bar"), &["IThing"], &members);
    let source = class.to_file_string().expect("format");
    assert!(source.contains("dynamic class Foo extends Bar implements IThing {"));
    assert!(source.contains("var count;"));
    assert!(source.contains("function get total() {"));
    parse_ok(&source);
}

#[test]
fn intrinsic_and_interface_parse() {
    let sig = SignatureItem::tokens(
        "static",
        "f",
        &[Parameter {
            name: "a",
            ty: Some("Number"),
            default: None,
        }],
        Some("Void"),
    );
    let mut members = Tokens::new();
    members.append(sig);
    let intrinsic = IntrinsicClassItem::tokens(false, "Foo", None, &[], &members);
    let source = intrinsic.to_file_string().expect("format");
    assert!(source.contains("intrinsic class Foo {"));
    assert!(source.contains("static function f(a: Number): Void;"));
    parse_ok(&source);

    let method = SignatureItem::tokens("", "run", &[], Some("Void"));
    let mut members = Tokens::new();
    members.append(method);
    let iface = InterfaceItem::tokens("", "IThing", &[], &members);
    let source = iface.to_file_string().expect("format");
    assert!(source.contains("interface IThing {"));
    parse_ok(&source);
}

#[test]
fn statements_and_typed_signatures_parse() {
    let typed_var = VariableItem::tokens("", "total", Some("Number"), Some(&quote!(0)));
    let add_assign = AssignmentItem::tokens(&quote!(total), "+=", &quote!(amount));
    let add_stmt = ExpressionStatementItem::tokens(&add_assign);
    let bump = FunctionItem::tokens(
        "",
        "bump",
        &[Parameter {
            name: "amount",
            ty: Some("Number"),
            default: None,
        }],
        Some("Void"),
        &add_stmt,
    );
    let mut body = Tokens::new();
    body.append(typed_var);
    body.push();
    body.append(bump);
    let source = body.to_file_string().expect("format");
    assert!(source.contains("var total: Number = 0;"));
    assert!(source.contains("function bump(amount: Number): Void {"));
    ash_asc_parser::parser::parse_script_body(&source).expect("script body parses");
}

#[test]
fn control_flow_statements_parse() {
    let ret1 = ReturnItem::tokens(Some(&quote!(1)));
    let ret2 = ReturnItem::tokens(Some(&quote!(2)));
    let if_stmt = IfItem::tokens(&quote!(ready), &ret1, Some(&ret2));
    let incr = PostfixItem::tokens(&quote!(i), "++");
    let for_stmt = ForItem::tokens(&quote!(i = 0), &quote!(i < 3), &incr, &ret1);
    let while_stmt = WhileItem::tokens(&quote!(ready), &ret1);
    let do_stmt = DoWhileItem::tokens(&ret1, &quote!(ready));
    let for_in = ForInItem::tokens(&quote!(var k), &quote!(obj), false, &ret1);
    let case_body = BreakItem::tokens(None);
    let switch = SwitchItem::tokens(
        &quote!(total),
        &[Case {
            value: Some(&quote!(1)),
            body: &case_body,
        }],
    );
    let try_body = ExpressionStatementItem::tokens(&CallItem::tokens(&quote!(risky), &[]));
    let catch_body = ReturnItem::tokens(None);
    let try_stmt = TryItem::tokens(
        &try_body,
        &[Catch {
            name: "e",
            ty: None,
            body: &catch_body,
        }],
        None,
    );
    let undefined_var = VariableItem::tokens("", "maybe", None, Some(&UndefinedItem::tokens()));
    let null_var = VariableItem::tokens("", "empty", None, Some(&NullItem::tokens()));
    let delete_stmt =
        ExpressionStatementItem::tokens(&DeleteItem::tokens_member(&quote!(obj), "k"));
    let sequence = SequenceItem::tokens(&[
        if_stmt,
        for_stmt,
        while_stmt,
        do_stmt,
        for_in,
        switch,
        try_stmt,
        undefined_var,
        null_var,
        delete_stmt,
    ]);
    let source = sequence.to_file_string().expect("format");
    assert!(source.contains("catch (e) {"));
    assert!(source.contains("var maybe = undefined;"));
    assert!(source.contains("var empty = null;"));
    assert!(source.contains("delete (obj).k;"));
    ash_asc_parser::parser::parse_script_body(&source).expect("script body parses");
}

#[test]
fn as1_directives_and_tell_target_are_text_shape_only() {
    // Text-shape only: the AS3 parser rejects #initclip/#strict/#include,
    // tellTarget and ifFrameLoaded (verified by probe; see census doc).
    let body = VariableItem::tokens("", "x", None, Some(&quote!(1)));
    let initclip = InitClipItem::tokens(Some("500"), &body);
    let source = initclip.to_file_string().expect("format");
    assert!(source.starts_with("#initclip 500\n"));
    assert!(source.contains("#endinitclip"));

    let strict = StrictItem::tokens();
    assert_eq!(strict.to_string().unwrap(), "#strict");

    let include = IncludeItem::tokens("foo.as");
    assert_eq!(include.to_string().unwrap(), "#include \"foo.as\"");

    let stop_stmt = ExpressionStatementItem::tokens(&CallItem::tokens(&quote!(stop), &[]));
    let tell = TellTargetItem::tokens(&quote!("mc"), &stop_stmt);
    let source = tell.to_file_string().expect("format");
    assert!(source.contains("tellTarget (\"mc\") {"));
    assert!(source.contains("stop();"));

    let loaded = IfFrameLoadedItem::tokens(&quote!(2), &stop_stmt);
    let source = loaded.to_file_string().expect("format");
    assert!(source.contains("ifFrameLoaded (2) {"));
}

#[test]
fn word_operators_are_text_shape_only() {
    // Text-shape only: Flash 4 word operators do not parse under the AS3
    // parser (verified by probe; see census doc).
    let logical_and = BinaryItem::tokens(&quote!(a), "and", &quote!(b));
    assert_eq!(logical_and.to_string().unwrap(), "(a) and (b)");
    let string_add = BinaryItem::tokens(&quote!(a), "add", &quote!(b));
    assert_eq!(string_add.to_string().unwrap(), "(a) add (b)");
    let string_eq = BinaryItem::tokens(&quote!(a), "eq", &quote!(b));
    assert_eq!(string_eq.to_string().unwrap(), "(a) eq (b)");
}

#[test]
fn quoted_strings_escape_like_as3() {
    let text = "π 😀 \"\\\n\r\t\u{0}\u{2028}\u{2029}";
    let literal: genco::Tokens<As2> = quote!($(quoted(text)));
    let rendered = literal.to_string().expect("format");
    assert!(rendered.contains("π 😀"));
    let source = format!("var value = {rendered};");
    let tokens = ash_asc_parser::lexer::tokenize(&source).expect("lex");
    let value = tokens
        .iter()
        .find_map(|token| token.string_text(&source).map(std::borrow::Cow::into_owned));
    assert_eq!(value.as_deref(), Some(text));
}

#[test]
fn language_items_interpolate_directly() {
    let sum = BinaryItem {
        left: quote!(left),
        operator: "+".to_owned(),
        right: quote!(right),
    };
    let value: Tokens = quote!($sum);
    assert_eq!(value.to_string().unwrap(), "(left) + (right)");
    let branch = IfItem {
        condition: quote!(ready),
        then_body: quote!(return 1;),
        else_body: None,
    };
    let body: Tokens = quote!($branch);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parse_ok(&source);
}
