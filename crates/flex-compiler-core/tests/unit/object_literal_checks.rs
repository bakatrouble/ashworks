//! `fx:Object` literal child rules (`ComponentBuilder` dynamic
//! routing): attribute-free same-namespace children are dynamic
//! properties; everything else resolves as a nested declaration or
//! fails (`ChildNodeHandler.java:115-152`,
//! `ComponentBuilder.java:665-708`, `AbstractBuilder.java:792-821`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompileError, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    NullBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

fn compile_mxml(body: &str) -> Result<(), (usize, String)> {
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = format!("{HEAD}{body}</s:Application>");
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(_) => Ok(()),
        Err(CompileError::ReportedDiagnostics { body, errors, .. }) => Err((errors, body)),
        Err(other) => Err((0, other.to_string())),
    }
}

fn object_err(inner: &str) -> (usize, String) {
    compile_mxml(&format!(
        "<fx:Declarations><fx:Object id='o'>{inner}</fx:Object></fx:Declarations>"
    ))
    .expect_err("fx:Object shape must be rejected")
}

#[test]
fn unqualified_object_child_rejected() {
    // `<a>` is not in the parent's namespace: it routes unknown and
    // resolves to no component (`InterfaceCompiler.java:1861-1876`).
    let (errors, body) = object_err("<a>hello</a>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Could not resolve <a> to a component implementation."),
        "{body}"
    );
}

#[test]
fn attributed_fx_child_rejected() {
    // Any attribute routes a same-namespace child unknown
    // (`ChildNodeHandler.java:124-151`); `fx:a` resolves to nothing.
    let (errors, body) = object_err("<fx:a x='1'>hello</fx:a>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Could not resolve <fx:a> to a component implementation."),
        "{body}"
    );
}

#[test]
fn nested_unresolved_grandchild_rejected() {
    // Element grandchildren are rvalues and must resolve
    // (`processRValueNodes`, `AbstractBuilder.java:917-1050`).
    let (errors, body) = object_err("<fx:a><fx:b>deep</fx:b></fx:a>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Could not resolve <fx:b> to a component implementation."),
        "{body}"
    );
}

#[test]
fn duplicate_dynamic_property_rejected() {
    let (errors, body) = object_err("<fx:a>1</fx:a><fx:a>2</fx:a>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Multiple initializers for property 'a'."),
        "{body}"
    );
}

#[test]
fn mixed_text_and_element_rejected() {
    let (errors, body) = object_err("stray<fx:a>1</fx:a>");
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Mixed content not allowed here."), "{body}");
}

#[test]
fn text_with_attributes_rejected() {
    let (errors, body) = compile_mxml(
        "<fx:Declarations><fx:Object id='o' a='1'>hello</fx:Object></fx:Declarations>",
    )
    .expect_err("text plus attributes must be rejected");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Component may not have both a text initializer and attributes."),
        "{body}"
    );
}

#[test]
fn state_filter_on_object_child_is_not_processed() {
    // `includeIn` makes the child route unknown (CouldNotResolve);
    // the state census never sees it, so no second state error.
    let (errors, body) = object_err("<fx:a includeIn='ghost'>1</fx:a>");
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Could not resolve <fx:a> to a component implementation."),
        "{body}"
    );
    assert!(
        !body.contains("was referenced without being declared"),
        "{body}"
    );
}

#[test]
fn fx_child_text_and_component_grandchild_accepted() {
    // Dynamic-property text leaves and resolvable component rvalues
    // are the Java-valid shapes.
    compile_mxml(
        "<fx:Declarations><fx:Object id='o'><fx:a>hello</fx:a>\
         <fx:b><s:Button label='x'/></fx:b></fx:Object></fx:Declarations>",
    )
    .expect("valid fx:Object shapes must compile");
}

#[test]
fn model_unqualified_children_stay_accepted() {
    // `fx:Model` is an anonymous graph
    // (`AnonymousObjectGraphBuilder.java:60-213`), not a component:
    // element children in any namespace fold as properties.
    compile_mxml(
        "<fx:Declarations><fx:Model id='m'><data><a>1</a></data></fx:Model></fx:Declarations>",
    )
    .expect("model data must compile");
}
