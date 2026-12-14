//! The document-class `styleDeclaration` guard constructs
//! `CSSStyleDeclaration` through a string-qualified identifier.
//! Java's `ImplementationGenerator.generateStyleDeclarationIfStatement`
//! builds that identifier with
//! `AbstractSyntaxTreeUtil.generateResolvedIdentifier`
//! (`ImplementationGenerator.java:2685-2686`,
//! `AbstractSyntaxTreeUtil.java:922-937`): a hand-made
//! `NamespaceValue` (`NamespaceValue.java:27-32`, `NS_PUBLIC`, package
//! flag never set), which `ActionBlockEmitter.addNamespace`
//! (`ActionBlockEmitter.java:583-605`) emits as a plain
//! `ConstantNamespace` — not the `PackageNamespace` an imported bare
//! identifier resolves to. The string qualifier is the generated
//! source form that carries that provenance through the ASC parse.

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn module_factory_style_declaration_uses_literal_qualifier() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" backgroundColor=\"#AA8BA3\">\
         <s:Label text=\"hi\"/></s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "StyleDeclNs"))
        .expect("root style attribute must generate")
        .code;
    assert!(
        code.contains(
            "this.styleDeclaration = new \"mx.styles\"::CSSStyleDeclaration(null, styleManager);"
        ),
        "moduleFactory styleDeclaration guard must use the literal-qualified \
         (plain-Namespace) constructor form:\n{code}"
    );
}

/// `_StylesInit` mirrors `ImplementationGenerator.generateStylesInitFunction`
/// (`ImplementationGenerator.java:2799-2938`): StyleDefs in subject-bucket
/// order (descendant declarations file under their rightmost subject),
/// per declaration `selector = null; conditions = null;` then the
/// ancestor chain (`conditions = null` per typeless node, `[]` + pushes
/// per conditioned node), `getStyleDeclaration("<qualified text>")`,
/// and a `this.<prop> = <value>` factory.
#[test]
fn styles_init_emits_selector_chains_in_subject_bucket_order() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Style>\
         @namespace s \"library://ns.adobe.com/flex/spark\";\
         s|Button { color: #123456; font-size: 13px; }\
         .mxmlClass { background-color: white; }\
         s|Panel s|Button { font-weight: bold; }\
         </fx:Style>\
         <s:Button label=\"Hi\"/>\
         </s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "Main"))
        .expect("fx:Style must generate")
        .code;
    let pos = |needle: &str| {
        code.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}:\n{code}"))
    };
    let button = pos("getStyleDeclaration(\"spark.components.Button\")");
    let descendant =
        pos("getStyleDeclaration(\"spark.components.Panel spark.components.Button\")");
    let clazz = pos("getStyleDeclaration(\".mxmlClass\")");
    assert!(
        button < descendant && descendant < clazz,
        "bucket order Button < Panel-Button descendant < class:\n{code}"
    );
    assert!(
        code.contains("conditions = null;\n        conditions = null;"),
        "typeless node resets conditions:\n{code}"
    );
    assert!(
        code.contains(
            "selector = new \"mx.styles\"::CSSSelector(\"spark.components.Panel\", conditions, selector);"
        ),
        "descendant ancestor node:\n{code}"
    );
    assert!(
        code.contains("new \"mx.styles\"::CSSCondition(\"class\", \"mxmlClass\")"),
        "class condition:\n{code}"
    );
    assert!(
        code.contains("selector = new \"mx.styles\"::CSSSelector(\"\", conditions, selector);"),
        "conditional node value:\n{code}"
    );
    assert!(code.contains("this.color = 0x123456;"), "{code}");
    assert!(code.contains("this.fontWeight = \"bold\";"), "{code}");
}
