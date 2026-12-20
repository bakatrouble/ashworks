//! Java-derived `WebServiceBuilder` request attachment
//! (longtail probe adaptation for the `WebServiceBuilder` arm
//! of `as3-probe`).
//!
//! Java reference (`WebServiceBuilder.java:69-70,175-208`):
//! the builder registers the `operations` object-model property
//! on the service before processing children, and
//! `addRequest(op, node)` attaches the request model as the
//! operation's `request` property (`op.setProperty(REQUEST,
//! request)`, parent index and parent set): a `RequestNode`
//! child goes through `ServiceRequestBuilder`, an `XMLNode`
//! child (format literal/xml) through `XMLBuilder`. Only the
//! first request child is taken (`RequestChildNodeHandler`
//! `requestCount` gate, `:141-161`).

use flex_mxml::{GenOptions, generate, parse};

const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";

#[test]
fn webservice_operation_request_attaches_to_operation() {
    let doc = parse(&format!(
        "<mx:Application {MX} {FX}><fx:Declarations>\
         <mx:WebService id=\"svc\" wsdl=\"http://example.com/svc?wsdl\">\
         <mx:operation name=\"getUser\" resultFormat=\"object\">\
         <mx:request><userId>42</userId></mx:request>\
         </mx:operation></mx:WebService></fx:Declarations></mx:Application>"
    ))
    .expect("webservice doc parses");
    let code = generate(&doc, &GenOptions::new("", "SvcApp"))
        .expect("webservice doc generates")
        .code;
    // operations registered on the service (builder :69-70) …
    assert!(code.contains(".operations = {"), "operations map:\n{code}");
    assert!(code.contains("getUser:"), "operation entry:\n{code}");
    // … and addRequest attaches the request object to the op.
    assert!(code.contains(".request = {"), "request object:\n{code}");
    assert!(code.contains("userId"), "request child value:\n{code}");
}
