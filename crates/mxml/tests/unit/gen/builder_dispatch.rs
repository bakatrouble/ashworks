//! Builder dispatch fidelity (`AbstractBuilder` /
//! `DeclarationHandler` / `ComponentAttributeHandler` parity):
//! unified `processPropertyText` usage checks, `processRValueNodes`
//! type compatibility, `processStateAttributes`, and scoped-name
//! dispatch errors. Public API only, synthetic inputs.

use super::builder_stub::{StubModel, code, doc, messages, opts};
use flex_mxml::{generate, parse};

#[test]
fn at_clear_on_property_rejected() {
    let msgs = messages(&doc("<s:Button id=\"b1\" label=\"@Clear()\"/>"));
    assert_eq!(
        msgs,
        ["@Clear may only be used with state-specific properties."]
    );
}

#[test]
fn at_clear_on_style_rejected() {
    let msgs = messages(&doc("<s:Button id=\"b1\" color=\"@Clear()\"/>"));
    assert_eq!(
        msgs,
        ["@Clear directive may only be used for state-specific style properties."]
    );
}

#[test]
fn at_clear_on_scoped_property_allowed() {
    let generated = code(&doc("<s:states><s:State name=\"a\"/></s:states>\
         <s:Button id=\"b1\" label.a=\"@Clear()\"/>"));
    assert!(generated.contains("SetProperty"), "{generated}");
}

#[test]
fn readonly_check_applies_to_binding_values() {
    let msgs = messages(&doc("<s:Button id=\"b1\" numChildren=\"{x}\"/>"));
    assert_eq!(msgs, ["Property 'numChildren' is read-only."]);
}

#[test]
fn int_uint_boolean_text_checks() {
    assert_eq!(
        messages(&doc("<s:Button id=\"b1\" count=\"wide\"/>")),
        ["Initializer for 'count': cannot parse value of type int from text 'wide'."]
    );
    assert_eq!(
        messages(&doc("<s:Button id=\"b1\" small=\"007\"/>")),
        ["Initializer for 'small': cannot parse value of type uint from text '007'."]
    );
    assert_eq!(
        messages(&doc("<s:Button id=\"b1\" flag=\"yes\"/>")),
        ["Initializer for 'flag': cannot parse value of type Boolean from text 'yes'."]
    );
}

#[test]
fn file_svg_check() {
    let msgs = messages(&doc("<s:Button id=\"b1\" source=\"pic.svg\"/>"));
    assert_eq!(msgs.len(), 1);
    assert!(
        msgs[0].starts_with("The Flash player does not support loading SVG at runtime."),
        "{msgs:?}"
    );
}

#[test]
fn decimal_percent_redispatches_to_proxy() {
    let generated = code(&doc("<s:Button id=\"b1\" width=\"12.5%\"/>"));
    assert!(generated.contains("percentWidth = 12.5"), "{generated}");
}

#[test]
fn negative_percent_rejected_and_malformed_beats_proxy_order() {
    assert_eq!(
        messages(&doc("<s:Button id=\"b1\" width=\"-12.5%\"/>")),
        ["Initializer for 'width': invalid percentage expression: -12.5%."]
    );
    assert_eq!(
        messages(&doc("<s:Button id=\"b1\" alpha=\"12%%x\"/>")),
        ["Initializer for 'alpha': percentages are not allowed here."]
    );
}

#[test]
fn named_text_value_checked() {
    let msgs = messages(&doc(
        "<s:Button id=\"b1\"><s:width>wide</s:width></s:Button>",
    ));
    assert_eq!(
        msgs,
        ["Initializer for 'width': cannot parse value of type Number from text 'wide'."]
    );
}

#[test]
fn named_multiple_values_rejected() {
    let msgs = messages(&doc(
        "<s:Button id=\"b1\"><s:width><s:Label/><s:Label/></s:width></s:Button>",
    ));
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(
        msgs.iter()
            .all(|m| m.contains("multiple initializer values for target type Number")),
        "{msgs:?}"
    );
}

#[test]
fn vector_single_rvalue_message() {
    let msgs = messages(&doc(
        "<s:Button id=\"b1\"><s:items><s:Label/></s:items></s:Button>",
    ));
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(
        msgs[0].contains(
            "type spark.components.Label is not assignable to target type Vector.<String> \
         or target element type String"
        ),
        "{msgs:?}"
    );
}

#[test]
fn state_filter_resolution_and_ambiguity() {
    assert_eq!(
        messages(&doc(
            "<s:Button id=\"b1\" label=\"x\" includeIn=\"ghost\"/>"
        )),
        ["State 'ghost' was referenced without being declared."]
    );
    let msgs = messages(&doc("<s:states><s:State name=\"a\"/></s:states>\
         <s:Button id=\"b1\" label=\"x\" includeIn=\"a\" excludeFrom=\"a\"/>"));
    assert_eq!(
        msgs,
        ["The includeIn and excludeFrom keywords may not be specified concurrently."]
    );
}

#[test]
fn binding_in_state_filter_rejected() {
    let msgs = messages(&doc(
        "<s:Button id=\"b1\" label=\"x\" includeIn=\"{which}\"/>",
    ));
    assert!(
        msgs.iter()
            .any(|m| m == "Initializer for 'includeIn': data binding expression not allowed here."),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("State '{which}' was referenced without being declared")),
        "{msgs:?}"
    );
}

#[test]
fn item_policy_value_and_usage_checks() {
    let msgs = messages(&doc("<s:states><s:State name=\"a\"/></s:states>\
         <s:Button id=\"b1\" label=\"x\" includeIn=\"a\" itemCreationPolicy=\"bogus\"/>"));
    assert!(
        msgs.iter()
            .any(|m| m.starts_with("Invalid value for itemCreationPolicy attribute.")),
        "{msgs:?}"
    );
    let msgs = messages(&doc(
        "<s:Button id=\"b1\" label=\"x\" itemCreationPolicy=\"deferred\"/>",
    ));
    assert_eq!(
        msgs,
        [
            "itemCreationPolicy and itemDestructionPolicy attributes must accompany either the includeIn or excludeFrom attribute."
        ]
    );
    let msgs = messages(&doc(
        "<s:Button id=\"b1\" label=\"x\" itemDestructionPolicy=\"auto\"/>",
    ));
    assert_eq!(
        msgs,
        ["itemDestructionPolicy must accompany either the includeIn or excludeFrom attribute."]
    );
}

#[test]
fn scoped_special_and_malformed_names() {
    let msgs = messages(&doc(
        "<s:states><s:State name=\"a\"/></s:states><s:Button id=\"b1\" id.a=\"x\"/>",
    ));
    assert_eq!(
        msgs,
        ["Cannot specify state-specific value for MXML language attribute 'id'."]
    );
    let msgs = messages(&doc("<s:Button id=\"b1\" width.a.b=\"1\"/>"));
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(
        msgs[0].contains("Cannot resolve attribute 'width.a.b'"),
        "{msgs:?}"
    );
}

#[test]
fn scoped_2006_syntax_rejected() {
    let doc = parse(
        "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\">\
         <mx:states><mx:State name=\"a\"/></mx:states>\
         <mx:Button id=\"b1\" width.a=\"80\"/></mx:Application>",
    )
    .unwrap();
    let msgs = match generate(&doc, &opts(StubModel::plain(), "Dispatch")) {
        Err(flex_mxml::r#gen::GenError::Validation { errors }) => {
            errors.into_iter().map(|e| e.message).collect::<Vec<_>>()
        }
        other => panic!("expected validation errors, got {other:?}"),
    };
    assert!(msgs.iter().any(|m| m.contains(
        "State-specific property syntax 'width.a' is unsupported for MXML language versions earlier than 2009"
    )), "{msgs:?}");
}
