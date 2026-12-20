use genco::quote;
use genco_lang_as3::{
    ApplyTypeItem, CommaItem, EmptyItem, ExpressionStatementItem, FunctionItem, ReturnItem,
    SequenceItem, TypeOperatorItem,
};

fn parses(source: &str) {
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("handwritten parser: {error:?}\n{source}"));
    ash_asc_parser::parser::parse(source)
        .unwrap_or_else(|error| panic!("default parser: {error:?}\n{source}"));
}

#[test]
fn type_operators_type_application_and_comma_expressions() {
    let applied = ApplyTypeItem::tokens(&quote!(Vector), &["String"]);
    let cast = TypeOperatorItem::tokens(&quote!(value), "as", "String");
    let combined = CommaItem::tokens(&[cast, quote!(value)]);
    let body = SequenceItem::tokens(&[
        ExpressionStatementItem::tokens(&applied),
        ReturnItem::tokens(Some(&combined)),
        EmptyItem::tokens(),
    ]);
    let source = FunctionItem::tokens("", "run", &[], None, &body)
        .to_file_string()
        .unwrap();
    parses(&source);
}
