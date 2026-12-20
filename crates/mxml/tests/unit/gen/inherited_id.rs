//! Inherited-property id declarations are suppressed
//! (`MxmlDocument.java:343-359` `getDeclarationIterator`): an id that
//! names a property of the root type rides the inherited slot
//! instead of redeclaring it (the `halo-mxitemrenderer`
//! `disclosureGroup` shape, `MXTreeItemRenderer.as:104,112`).

use super::label_model::LabelModel;
use flex_mxml::{GenOptions, generate, generate_interface, parse};

#[test]
fn id_naming_a_root_property_is_not_redeclared() {
    // Root `s:Label` carries the writable `text` property
    // (`LabelModel`); a child `id="text"` must not redeclare it in
    // either the implementation or the interface unit, while the
    // assignment still targets the inherited property.
    let doc = parse(
        "<s:Label xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"text\" text=\"inner\"/>\
         </s:Label>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "InheritedId");
    opts.component_model = Some(std::sync::Arc::new(LabelModel));
    let code = generate(&doc, &opts).expect("generate").code;
    assert!(
        !code.contains("public var text"),
        "root property id must not be redeclared:\n{code}"
    );
    assert!(
        code.contains("text = temp;"),
        "assignment rides the inherited property:\n{code}"
    );
    let interface = generate_interface(&doc, &opts).expect("interface");
    assert!(
        !interface.contains("public var text"),
        "interface must not redeclare it:\n{interface}"
    );
}

#[test]
fn id_without_root_property_still_declares() {
    // No component model: no root-property information, so the
    // declaration stays (unchanged legacy behavior).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"caption\" text=\"hi\"/>\
         </s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "PlainId"))
        .expect("generate")
        .code;
    assert!(
        code.contains("public var caption"),
        "ordinary id still declares:\n{code}"
    );
}
