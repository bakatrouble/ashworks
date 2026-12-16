//! Java-derived `StringUtils` token-scanner behavior (swfmodel
//! util-probe slice) through the public `flex-mxml` generation
//! API.
//!
//! Java references (`modules/swfutils/src/java/flash/util/
//! StringUtils.java`):
//! - `cleanupEscapedChar` (:198-216): drop a backslash immediately
//!   before the escaped char. `TextParser.cleanupBindingEscapes`
//!   runs it for `{` and `}`; the `\{` arm is already pinned in
//!   `gen/text_parser.rs`, this file pins the `\}` arm.
//! - `findClosingToken` (:250-271) / `findNthUnescaped`
//!   (:151-168): nested pairs count, backslash-escaped tokens are
//!   skipped. Backing `isBindingExpression` /
//!   `isTwoWayBindingExpression` (`TextParser.java:931-976`).
//! - `collapseWhitespace` (:560-585) inside `parseBoolean`
//!   (`TextParser.java:820-825`): the *collapsed* text decides
//!   `true`, but the raw text must equal `false` — the asymmetry
//!   is Java's and the port keeps it.
//! - `unformatString` (:498-549): `\uXXXX` decodes; any other
//!   `\x` pair keeps both characters. Reached through
//!   `ValueInitializer.literalString` (`:1548-1551`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::r#gen::{
    ComponentInfo, ComponentModel, GenError, PropertyInfo, is_binding_expression,
    is_two_way_binding_expression,
};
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
        for (name, ty) in [("label", "String"), ("flag", "Boolean")] {
            info.properties.insert(name.to_string(), prop(ty));
        }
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

fn gen_code(body: &str) -> String {
    generate(&doc(body), &opts()).unwrap().code
}

fn errors(body: &str) -> Vec<String> {
    match generate(&doc(body), &opts()) {
        Err(GenError::Validation { errors }) => errors.iter().map(|e| e.message.clone()).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    }
}

/// `cleanupEscapedChar('}', …)`: a backslash before `}` is dropped
/// and the brace never closes a binding (`StringUtils.java:
/// 198-216`; the escaped-open arm is pinned in
/// `gen/text_parser.rs`).
#[test]
fn escaped_close_brace_is_literal_text() {
    let code = gen_code(r#"<s:Button label="a\}b"/>"#);
    assert!(code.contains(r#"temp.label = "a}b";"#), "{code}");
    // The unescaped close brace stays ordinary text too when no
    // binding opens (cleanup only removes the backslash pair).
    let code = gen_code(r#"<s:Button label="a}b"/>"#);
    assert!(code.contains(r#"temp.label = "a}b";"#), "{code}");
}

/// `unformatString` (`StringUtils.java:498-549`): valid `\uXXXX`
/// sequences decode to the named character; an unknown escape
/// keeps its backslash (which the AS string literal then doubles).
#[test]
fn unicode_escapes_decode_in_string_values() {
    let code = gen_code(r#"<s:Button label="\u0041-\u0043"/>"#);
    assert!(code.contains(r#"temp.label = "A-C";"#), "{code}");
    let code = gen_code(r#"<s:Button label="x\qy"/>"#);
    assert!(code.contains(r#"temp.label = "x\\qy";"#), "{code}");
}

/// `parseBoolean` (`TextParser.java:820-825` over
/// `collapseWhitespace`, `StringUtils.java:560-585`): the
/// collapsed text decides `true` (`Boolean.valueOf` of the
/// collapsed text), so surrounding whitespace and case are
/// ignored for true; `false` (any case) parses via the raw-text
/// `equalsIgnoreCase("false")` arm. The isolated asymmetry
/// (whitespace-padded `false` rejected by `parseBoolean` alone)
/// is masked at the attribute pipeline by the trimmed
/// `parseObject` fallback — see the gap ledger.
#[test]
fn boolean_text_collapses_whitespace_for_true_only() {
    let code = gen_code("<s:Button flag=\"  TRUE  \"/>");
    assert!(code.contains("temp.flag = true;"), "{code}");
    let code = gen_code("<s:Button flag=\"FaLsE\"/>");
    assert!(code.contains("temp.flag = false;"), "{code}");
    // Interior whitespace collapses before the true test but a
    // two-word value is neither true nor raw false: rejected.
    let messages = errors("<s:Button flag=\"tr ue\"/>");
    assert!(
        messages
            .iter()
            .any(|m| m.contains("cannot parse value of type Boolean")),
        "{messages:?}"
    );
}

/// `findClosingToken` nesting (`StringUtils.java:250-271`): an
/// inner pair must close before the outer one counts; an
/// unmatched opener has no closing token. `findNthUnescaped`
/// (`:151-168`): a backslash-escaped opener never opens.
#[test]
fn binding_expression_nesting_and_escapes() {
    assert!(is_binding_expression("{a{b}c}"));
    assert!(!is_binding_expression("{a{b}"));
    assert!(!is_binding_expression("{a"));
    assert!(!is_binding_expression(r"\{x}"));
    assert!(!is_binding_expression("{x\\}"));
    assert!(is_binding_expression("pre{x}post"));
}

/// Two-way binding needs `@` immediately before the unescaped
/// `{` (`TextParser.java:955-976` over `findNthUnescaped('@',
/// …)`): a leading `{…}` and a dangling `@{` are not two-way.
#[test]
fn two_way_binding_requires_at_before_brace() {
    assert!(is_two_way_binding_expression("@{x}"));
    assert!(!is_two_way_binding_expression("@{x"));
    assert!(!is_two_way_binding_expression("{x}"));
    assert!(!is_two_way_binding_expression(r"\@{x}"));
    // The predicate only checks `@` immediately before `{`
    // (`TextParser.java:959-976`); leading text makes it an
    // *illegal* two-way bind, which `parseBindingExpression`
    // rejects later (:298-306) — the predicate itself is true.
    assert!(is_two_way_binding_expression("x@{x}"));
}
