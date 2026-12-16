//! FLEX-30 residue (items 1, 2, 3, 6): `ModelBuilder` /
//! `ServiceRequestBuilder` scalar-content and root-count rejection,
//! the HTTPService `format="xml"` nested-declaration rejection, and
//! the `SyntaxAnalyzer` extra-attribute pass that pre-empts them
//! (Java sites in `mxml_model_checks`). Exact probe inputs from
//! `docs/workflow/grammar-error-parity.md` §6 plus nearby variants.

use flex_compiler_core::{
    CompileConfig, CompileError, Driver, MxmlAdapter, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable, mime,
};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
     xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

fn compile(body: &str) -> Result<(), (usize, String)> {
    let mxml = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let source = format!("{HEAD}{body}</s:Application>");
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source)];
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(_) => Ok(()),
        Err(CompileError::ReportedDiagnostics { body, errors, .. }) => Err((errors, body)),
        Err(other) => panic!("expected diagnostics or success, got {other:?}"),
    }
}

fn err(body: &str) -> (usize, String) {
    compile(body).expect_err("document must be rejected")
}

fn ok(body: &str) {
    if let Err((errors, body)) = compile(body) {
        panic!("document must compile ({errors} errors):\n{body}");
    }
}

fn decls(inner: &str) -> String {
    format!("<fx:Declarations>{inner}</fx:Declarations>")
}

// ---- item 1: <mx:request> scalar ---------------------------------------

#[test]
fn request_scalar_only_rejected() {
    let (errors, body) = err(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request>hello</mx:request></mx:operation></mx:WebService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Model 'request' contains only scalar content - this is currently unsupported."
        ),
        "{body}"
    );
}

#[test]
fn http_request_scalar_only_rejected() {
    let (errors, body) = err(&decls(
        "<mx:HTTPService id=\"h\"><mx:request>hello</mx:request></mx:HTTPService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Model 'request' contains only scalar content - this is currently unsupported."
        ),
        "{body}"
    );
}

#[test]
fn request_two_way_body_rejected() {
    // `ServiceRequestBuilder.java:76-85`: a two-way binding body is
    // not a legal service-request destination.
    let (errors, body) = err(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request>@{x}</mx:request></mx:operation></mx:WebService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Inline two-way data binding expression not allowed here."),
        "{body}"
    );
}

#[test]
fn request_with_element_children_accepted() {
    ok(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request><a>1</a><b>2</b></mx:request></mx:operation></mx:WebService>",
    ));
    ok(&decls(
        "<mx:HTTPService id=\"h\"><mx:request><a>1</a></mx:request></mx:HTTPService>",
    ));
    ok(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request></mx:request></mx:operation></mx:WebService>",
    ));
}

// ---- item 2: <mx:arguments> scalar -------------------------------------

#[test]
fn arguments_scalar_only_rejected() {
    let (errors, body) = err(&decls(
        "<mx:RemoteObject id=\"r\"><mx:method name=\"m\">\
         <mx:arguments>hello</mx:arguments></mx:method></mx:RemoteObject>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Model 'arguments' contains only scalar content - this is currently unsupported."
        ),
        "{body}"
    );
}

#[test]
fn arguments_with_element_children_accepted() {
    ok(&decls(
        "<mx:RemoteObject id=\"r\"><mx:method name=\"m\">\
         <mx:arguments><a>1</a><b>2</b></mx:arguments></mx:method></mx:RemoteObject>",
    ));
}

#[test]
fn arguments_unknown_attribute_rejected() {
    // `SyntaxAnalyzer.checkForExtraAttributes` (allowed set empty)
    // pre-empts the builder scalar check.
    let (errors, body) = err(&decls(
        "<mx:RemoteObject id=\"r\"><mx:method name=\"m\">\
         <mx:arguments foo=\"1\"><a>1</a></mx:arguments></mx:method></mx:RemoteObject>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Unknown attribute: foo on <mx:arguments>"),
        "{body}"
    );
}

// ---- item 3: HTTPService request format="xml" --------------------------

#[test]
fn http_request_format_xml_rejected() {
    // Both the with-child and the empty shape: `format="xml"` on an
    // HTTPService request is rejected regardless of content (FLEX-170:
    // merged pair, both inputs preserved).
    for input in [
        decls(
            "<mx:HTTPService id=\"h\" url=\"http://x\">\
             <mx:request format=\"xml\"><a>1</a></mx:request></mx:HTTPService>",
        ),
        decls("<mx:HTTPService id=\"h\"><mx:request format=\"xml\"></mx:request></mx:HTTPService>"),
    ] {
        let (errors, body) = err(&input);
        assert_eq!(errors, 1, "{body}");
        assert!(
            body.contains("Component declarations are not allowed here."),
            "{body}"
        );
    }
}

#[test]
fn http_request_other_format_attribute_rejected() {
    // `format="literal"` stays a RequestNode; the HTTP analyzer
    // rejects every attribute on it (and the builder aborts, so no
    // scalar error follows).
    let (errors, body) = err(&decls(
        "<mx:HTTPService id=\"h\">\
         <mx:request format=\"literal\">hello</mx:request></mx:HTTPService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Request may not have attributes."), "{body}");
}

#[test]
fn http_second_request_rejected() {
    let (errors, body) = err(&decls(
        "<mx:HTTPService id=\"h\">\
         <mx:request><a>1</a></mx:request><mx:request><b>2</b></mx:request>\
         </mx:HTTPService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("<mx:request> is not allowed here."), "{body}");
}

#[test]
fn ws_operation_format_xml_accepted() {
    // The same scanner split takes the XMLBuilder path under a
    // WebService operation (`WebServiceBuilder.java:158-184`).
    ok(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request format=\"xml\"><a>1</a></mx:request></mx:operation></mx:WebService>",
    ));
    ok(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request format=\"object\"><a>1</a></mx:request></mx:operation></mx:WebService>",
    ));
}

#[test]
fn ws_operation_format_xml_two_roots_rejected() {
    let (errors, body) = err(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request format=\"xml\"><a>1</a><b>2</b></mx:request>\
         </mx:operation></mx:WebService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Only one root tag is allowed."), "{body}");
}

#[test]
fn ws_operation_format_xml_text_rejected() {
    let (errors, body) = err(&decls(
        "<mx:WebService id=\"w\"><mx:operation name=\"o\">\
         <mx:request format=\"xml\">hello</mx:request></mx:operation></mx:WebService>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("XML content is required."), "{body}");
}

// ---- item 6: fx:Model root count / scalar ------------------------------

#[test]
fn model_anon_root_plus_primitive_rejected() {
    // The exact FLEX-30 probe shape (`ModelBuilder.java:108-111`).
    let (errors, body) = err(&decls(
        "<fx:Model id=\"m\"><name>bob</name><fx:String>x</fx:String></fx:Model>",
    ));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Only one root tag is allowed."), "{body}");
}

#[test]
fn model_two_roots_rejected() {
    let (errors, body) = err(&decls("<fx:Model id=\"m\"><a>1</a><b>2</b></fx:Model>"));
    assert_eq!(errors, 1, "{body}");
    assert!(body.contains("Only one root tag is allowed."), "{body}");
}

#[test]
fn model_scalar_only_rejected() {
    for (attrs, id) in [(" id=\"m\"", "m"), ("", "")] {
        let (errors, body) = err(&decls(&format!("<fx:Model{attrs}>hello</fx:Model>")));
        assert_eq!(errors, 1, "{body}");
        assert!(
            body.contains(&format!(
                "Model '{id}' contains only scalar content - this is currently unsupported."
            )),
            "{body}"
        );
    }
}

#[test]
fn model_single_root_accepted() {
    ok(&decls(
        "<fx:Model id=\"m\"><data><name>bob</name></data></fx:Model>",
    ));
    ok(&decls("<fx:Model id=\"m\"></fx:Model>"));
}
