//! Event-handler bodies containing `{…}` are ActionScript, never
//! bindings: `DeclarationHandler.invoke` resolves `type.getEvent`
//! before property handling (`DeclarationHandler.java:81-89`) and
//! `processEventText` explicitly skips the binding check
//! (`AbstractBuilder.java:616-621`).

#![allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use std::sync::Arc;

use flex_mxml::{GenOptions, generate, parse};

use super::label_model::LabelModel;

const HANDLER: &str = "var f:Function = function():Boolean { return true; }; var ok:Boolean = f();";

#[test]
fn spark_factory_handler_braces_stay_an_event() {
    let doc = parse(&format!(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label click=\"{HANDLER}\"/></s:Application>"
    ))
    .unwrap();
    let mut opts = GenOptions::new("", "EvtBraces");
    opts.component_model = Some(Arc::new(LabelModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("temp.addEventListener(\"click\", ___EvtBraces_Label1_click);"),
        "handler must wire as an event:\n{code}"
    );
    assert!(
        code.contains("function():Boolean { return true; }"),
        "handler body must be emitted verbatim:\n{code}"
    );
    assert!(
        !code.contains("temp.click") && !code.contains("return (return"),
        "handler braces must not become a binding:\n{code}"
    );
}

#[test]
fn halo_descriptor_handler_braces_stay_an_event() {
    let doc = parse(&format!(
        "<mx:VBox xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Button id=\"b\" label=\"x\" click=\"{HANDLER}\"/></mx:VBox>"
    ))
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "HaloEvtBraces"))
        .unwrap()
        .code;
    assert!(
        code.contains("click: \"__b_click\""),
        "descriptor must wire the click event:\n{code}"
    );
    assert!(
        code.contains("function():Boolean { return true; }"),
        "handler body must be emitted verbatim:\n{code}"
    );
    assert!(
        !code.contains("b.click") && !code.contains("return (return"),
        "handler braces must not become a binding:\n{code}"
    );
}

#[test]
fn halo_root_handler_braces_stay_an_event() {
    let doc = parse(&format!(
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\" \
         creationComplete=\"{HANDLER}\"><mx:Label text=\"hi\"/></mx:Application>"
    ))
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "RootEvtBraces"))
        .unwrap()
        .code;
    assert!(
        code.contains("addEventListener(\"creationComplete\""),
        "root handler must wire as an event:\n{code}"
    );
    assert!(
        code.contains("function():Boolean { return true; }"),
        "handler body must be emitted verbatim:\n{code}"
    );
    assert!(
        !code.contains("this.creationComplete") && !code.contains("return (return"),
        "handler braces must not become a binding:\n{code}"
    );
}
