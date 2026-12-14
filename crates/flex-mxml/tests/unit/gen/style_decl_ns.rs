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
