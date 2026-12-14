//! RPC service creator generation: `operations` property-phase
//! ordering and `argumentNames` anon consumption.

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

/// Synthetic type table for the RPC creator test: the two service
/// classes carry a `result` event (`mx.rpc.events.ResultEvent`)
/// and writable `destination`/`wsdl` string properties; the
/// application root defers content through a factory
/// (`SkinnableContainer.as:231` `[DefaultProperty("mxmlContentFactory")]`).
#[derive(Debug)]
struct RpcServiceModel;

impl ComponentModel for RpcServiceModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.rpc.remoting.mxml.RemoteObject"
                | "mx.rpc.soap.mxml.WebService"
                | "mx.rpc.remoting.mxml.Operation"
                | "mx.rpc.soap.mxml.Operation"
                | "spark.components.Application"
        )
    }
    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        let string_prop = |info: &mut ComponentInfo, name: &str| {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some("String".into()),
                    writable: true,
                    ..Default::default()
                },
            );
        };
        match q {
            "mx.rpc.remoting.mxml.RemoteObject" => {
                string_prop(&mut info, "destination");
                info.events.insert("result".into());
                info.event_types
                    .insert("result".into(), "mx.rpc.events.ResultEvent".into());
            }
            "mx.rpc.soap.mxml.WebService" => {
                string_prop(&mut info, "wsdl");
                info.events.insert("result".into());
                info.event_types
                    .insert("result".into(), "mx.rpc.events.ResultEvent".into());
            }
            "mx.rpc.remoting.mxml.Operation" | "mx.rpc.soap.mxml.Operation" => {
                string_prop(&mut info, "name");
            }
            "spark.components.Application" => {
                info.default_property = Some("mxmlContentFactory".into());
            }
            _ => return None,
        }
        Some(info)
    }
}

#[test]
fn rpc_operations_emit_as_property_and_argument_names_consume_array_number() {
    // The builders register the operations object as a property of
    // the service model before processing children and events
    // (`RemoteObjectBuilder.java:71-74`, `WebServiceBuilder.java:69-70`;
    // creator order `ValueInitializer.java:804-821`), so the
    // `operations` assignment precedes the `result` listener wiring
    // in the creator body. The remoting `argumentNames` array is an
    // `Array` model (`RemoteObjectBuilder.java:174-176`) and consumes
    // an `Array` anon index, so the root content factory is
    // `Array2`, not `Array1` (`Model.java:146-147`,
    // `MxmlDocument.java:814-817`).
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[\
         import mx.rpc.events.ResultEvent;\
         protected function onResult(e:ResultEvent):void {}\
         ]]></fx:Script>\
         <fx:Declarations>\
         <mx:WebService id=\"ws\" wsdl=\"http://localhost/svc?wsdl\" result=\"onResult(event)\">\
         <mx:operation name=\"getPrice\">\
         <mx:request><sym>A</sym></mx:request>\
         </mx:operation></mx:WebService>\
         <mx:RemoteObject id=\"ro\" destination=\"svc\" result=\"onResult(event)\">\
         <mx:method name=\"ping\">\
         <mx:arguments><x>1</x></mx:arguments>\
         </mx:method></mx:RemoteObject>\
         </fx:Declarations><s:Button id=\"b1\" label=\"go\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "SvcRpc");
    opts.component_model = Some(std::sync::Arc::new(RpcServiceModel));
    let code = generate(&doc, &opts)
        .expect("rpc services with handlers must generate")
        .code;
    // RemoteObject creator: destination, then operations, then the
    // result listener.
    let dest = code
        .find("temp.destination = \"svc\";")
        .expect("destination assignment emitted");
    let operations_at = code
        .find(".operations = {ping:")
        .expect("operations assignment emitted");
    let listener = match code[operations_at..].find("addEventListener(\"result\"") {
        Some(i) => operations_at + i,
        None => panic!("result listener emitted:\n{code}"),
    };
    assert!(
        dest < operations_at && operations_at < listener,
        "operations must emit in property order, before the result \
         listener:\n{code}"
    );
    // WebService creator: same ordering.
    let wsdl = code
        .find("temp.wsdl = \"http://localhost/svc?wsdl\";")
        .expect("wsdl assignment emitted");
    let ws_ops = code
        .find(".operations = {getPrice:")
        .expect("ws operations assignment emitted");
    let ws_listener = code[ws_ops..]
        .find("addEventListener(\"result\"")
        .map(|i| ws_ops + i)
        .expect("ws result listener emitted");
    assert!(
        wsdl < ws_ops && ws_ops < ws_listener,
        "ws operations must emit before the result listener:\n{code}"
    );
    assert!(
        code.contains("temp.arguments = {x: 1};") && code.contains("temp.argumentNames = [\"x\"];"),
        "remoting arguments and names emitted:\n{code}"
    );
    assert!(
        code.contains("_SvcRpc_Array2_c"),
        "argumentNames consumes Array1, so the content factory is \
         Array2:\n{code}"
    );
    assert!(
        !code.contains("_SvcRpc_Array1_c"),
        "no Array1 creator may survive:\n{code}"
    );
}
