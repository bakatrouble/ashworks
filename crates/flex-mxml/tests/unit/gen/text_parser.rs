//! `TextParser.parseValue` typed dispatch
//! (`TextParser.java:386-473`) through the public API: Object array
//! syntax, leading-zero/octal rejection, canonical numeric forms,
//! percent rules, `@`-escape cleanups, and scoped-name splitting.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, GenError, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct TypedModel;

fn prop(ty: &str) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: true,
        ..Default::default()
    }
}

impl ComponentModel for TypedModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Button"
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Button" {
            return None;
        }
        let mut info = ComponentInfo::default();
        for (name, ty) in [
            ("label", "String"),
            ("flag", "Boolean"),
            ("count", "int"),
            ("total", "uint"),
            ("ratio", "Number"),
            ("pattern", "RegExp"),
            ("handler", "Function"),
            ("iconClass", "Class"),
            ("items", "Array"),
        ] {
            info.properties.insert(name.to_string(), prop(ty));
        }
        let mut width = prop("Number");
        width.percent_proxy = true;
        width.percent_proxy_name = Some("percentWidth".to_string());
        info.properties.insert("width".to_string(), width);
        Some(info)
    }
}

fn opts() -> GenOptions {
    let mut opts = GenOptions::new("", "Typed");
    opts.component_model = Some(std::sync::Arc::new(TypedModel));
    opts
}

fn doc(body: &str) -> flex_mxml::dom::Document {
    parse(&format!(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:fx=\"http://ns.adobe.com/mxml/2009\">{body}</s:Application>"
    ))
    .unwrap()
}

fn code(body: &str) -> String {
    generate(&doc(body), &opts()).unwrap().code
}

fn errors(body: &str) -> Vec<String> {
    match generate(&doc(body), &opts()) {
        Err(GenError::Validation { errors }) => errors.iter().map(|e| e.message.clone()).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    }
}

#[test]
fn object_array_text_parses_elements() {
    // `parseObject` Array branch (`TextParser.java:495-500`) over
    // `parseArray` (`:514-606`): quote-aware elements, recursive
    // Object parsing (`02127` leading-zero stays a string).
    let code = code(
        "<fx:Declarations><fx:Object id=\"o\">\
         <fx:p>[1, 'a,b', true, 02127]</fx:p></fx:Object></fx:Declarations>",
    );
    assert!(code.contains("p: [1, \"a,b\", true, \"02127\"]"), "{code}");
}

#[test]
fn object_null_text_stays_string() {
    // `parseObject` fallthrough returns the raw text; formatExpr's
    // Object branch literalizes it (`ValueInitializer.java:1561-1567`).
    let code = code(
        "<fx:Declarations><fx:Object id=\"o\"><fx:p>null</fx:p></fx:Object></fx:Declarations>",
    );
    assert!(code.contains("p: \"null\""), "{code}");
}

#[test]
fn int_leading_zero_rejected() {
    // `parseInt` hasLeadingZeros rejection (`TextParser.java:611-654`)
    // surfaces InvalidTextForType, not a quoted string.
    let messages = errors("<s:Button count=\"02127\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m
                == "Initializer for 'count': cannot parse value of type int from text '02127'."),
        "{messages:?}"
    );
}

#[test]
fn uint_range_enforced() {
    for value in ["4294967296", "-1"] {
        let messages = errors(&format!("<s:Button total=\"{value}\"/>"));
        assert!(
            messages
                .iter()
                .any(|m| m.contains("cannot parse value of type uint")),
            "{value}: {messages:?}"
        );
    }
}

#[test]
fn boolean_canonical_and_invalid() {
    // `parseBoolean` collapses whitespace then case-insensitive
    // `true` (`TextParser.java:820-825`); anything else errors.
    assert!(code("<s:Button flag=\"TRUE\"/>").contains("temp.flag = true;"));
    let messages = errors("<s:Button flag=\"yes\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m
                == "Initializer for 'flag': cannot parse value of type Boolean from text 'yes'."),
        "{messages:?}"
    );
}

#[test]
fn regexp_typed_emits_bare_literal() {
    assert!(code("<s:Button pattern=\"/a+b/gi\"/>").contains("temp.pattern = /a+b/gi;"));
    let messages = errors("<s:Button pattern=\"abc\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m.contains("cannot parse value of type RegExp")),
        "{messages:?}"
    );
}

#[test]
fn class_name_must_be_qualified_and_unreserved() {
    // `parseClassName` (`TextParser.java:856-860,1166-1169`).
    assert!(
        code("<s:Button iconClass=\"spark.components.Button\"/>")
            .contains("temp.iconClass = spark.components.Button;")
    );
    for value in ["9bad", "class"] {
        let messages = errors(&format!("<s:Button iconClass=\"{value}\"/>"));
        assert!(
            messages
                .iter()
                .any(|m| m.contains("cannot parse value of type Class")),
            "{value}: {messages:?}"
        );
    }
}

#[test]
fn function_text_trimmed_bare() {
    // `parseFunction` trims (`TextParser.java:848-851`).
    assert!(code("<s:Button handler=\"  fmt  \"/>").contains("temp.handler = fmt;"));
}

#[test]
fn number_canonical_forms() {
    // `Integer.decode`/`Double.valueOf` results render via Java
    // `toString` (`ValueInitializer.java:1554-1560`): hex and signed
    // octal become decimal ints, exponents become `Double` text.
    assert!(code("<s:Button count=\"0xFF\"/>").contains("temp.count = 255;"));
    assert!(code("<s:Button count=\"-021\"/>").contains("temp.count = -17;"));
    assert!(code("<s:Button ratio=\"1e3\"/>").contains("temp.ratio = 1000.0;"));
}

#[test]
fn decimal_percent_with_proxy_accepted() {
    assert!(code("<s:Button width=\"50.5%\"/>").contains("temp.percentWidth = 50.5;"));
    let messages = errors("<s:Button width=\"-5%\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m == "Initializer for 'width': invalid percentage expression: -5%."),
        "{messages:?}"
    );
}

#[test]
fn string_percent_is_literal_text() {
    // Percentages only exist in the numeric branch
    // (`TextParser.java:400-427`); String values keep `%` as text.
    assert!(code("<s:Button label=\"50%\"/>").contains("temp.label = \"50%\";"));
}

#[test]
fn string_escapes_cleaned_not_bindings() {
    // `parse()` cleanups (`TextParser.java:197,217`): `\@` and `\{`
    // lose the backslash and never start a binding/at-function —
    // `isBindingExpression` needs an *unescaped* `{`
    // (`TextParser.java:931-946`).
    assert!(code("<s:Button label=\"\\@home\"/>").contains("temp.label = \"@home\";"));
    let code = code("<s:Button label=\"\\{x}\"/>");
    assert!(code.contains("temp.label = \"{x}\";"), "{code}");
}

#[test]
fn array_typed_attr_coerces_singleton_and_brackets() {
    // `parseArray` with singleton coercion (`TextParser.java:437-441,514-528`).
    assert!(code("<s:Button items=\"solo\"/>").contains("temp.items = [\"solo\"];"));
    assert!(
        code("<s:Button items=\"[a, 'b,c', 2]\"/>").contains("temp.items = [\"a\", \"b,c\", 2];")
    );
}

#[test]
fn scoped_trailing_dot_rejected() {
    // Java `String.split` drops the trailing empty, so `label.`
    // analyzes to one part (null) and stays a full-name attribute
    // (`TextParser.java:1141-1145`).
    let messages = errors("<s:Button label.=\"x\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m.contains("Cannot resolve attribute 'label.'")),
        "{messages:?}"
    );
}

#[test]
fn scoped_name_trailing_dot_accepted_as_state_override() {
    // `label.a.` splits to `["label", "a"]` in Java (trailing empty
    // discarded): a state-specific initializer, not an assignment
    // to a dotted property.
    let code = code(
        "<s:states><s:State name=\"a\"/></s:states>\
         <s:Button label=\"x\" label.a.=\"y\"/>",
    );
    assert!(code.contains("SetProperty"), "{code}");
    assert!(!code.contains("label.a."), "{code}");
}

#[test]
fn primitive_text_uses_typed_dispatch() {
    // `PrimitiveBuilder` (`PrimitiveBuilder.java:214-230`): desc is
    // the type name, numeric text goes through parseInt/parseNumber.
    let messages = errors("<fx:Declarations><fx:int id=\"n\">02127</fx:int></fx:Declarations>");
    assert!(
        messages.iter().any(
            |m| m == "Initializer for 'int': cannot parse value of type int from text '02127'."
        ),
        "{messages:?}"
    );
    assert!(
        code("<fx:Declarations><fx:Boolean id=\"b\">TRUE</fx:Boolean></fx:Declarations>")
            .contains("= true;")
    );
    assert!(
        code("<fx:Declarations><fx:Number id=\"f\">1e3</fx:Number></fx:Declarations>")
            .contains("= 1000.0;")
    );
}
