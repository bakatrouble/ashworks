use flex_fdb::session::FrameInfo;
use flex_fdb::variables::{AtomValue, Variable};
use flex_fdb::ws_params::{
    EvaluateParams, LaunchParams, RemoveBreakpointParams, ScopeKind, SetBreakpointParams,
    StepDirection, StepParams,
};
use flex_fdb::ws_types::{
    EnvelopeKind, EventEnvelope, EventName, EventPayload, Method, RequestEnvelope, ResponseEnvelope,
};
use flex_fdb::ws_views::{FrameView, ValueKind, VariableView};

#[test]
fn method_wire_names_roundtrip() {
    for method in [
        Method::Launch,
        Method::Attach,
        Method::SetBreakpoint,
        Method::RemoveBreakpoint,
        Method::Continue,
        Method::Step,
        Method::Halt,
        Method::GetStack,
        Method::GetVariables,
        Method::Evaluate,
        Method::SetVariable,
        Method::Quit,
    ] {
        assert_eq!(Method::from_wire(method.wire_name()), Some(method));
    }
    assert_eq!(Method::wire_name(Method::SetBreakpoint), "setBreakpoint");
    assert_eq!(Method::from_wire("bogus"), None);
    assert_eq!(Method::from_wire("set_breakpoint"), None);
}

#[test]
fn request_envelope_roundtrip_and_params_decode() {
    let text =
        r#"{"type":"request","id":7,"method":"setBreakpoint","params":{"module":3,"line":29}}"#;
    let envelope: RequestEnvelope = serde_json::from_str(text).expect("parse request");
    assert_eq!(envelope.kind, EnvelopeKind::Request);
    assert_eq!(envelope.id, 7);
    assert_eq!(envelope.method, Method::SetBreakpoint);
    let params_value = serde_json::to_value(&envelope.params).expect("params value");
    let params: SetBreakpointParams =
        RequestEnvelope::decode_params(&params_value).expect("params");
    assert_eq!(params.module, Some(3));
    assert_eq!(params.file, None);
    assert_eq!(params.line, 29);
    let encoded = serde_json::to_string(&envelope).expect("encode");
    // Key order inside `params` is not significant (serde_json
    // sorts object keys without preserve_order).
    let encoded_value: serde_json::Value = serde_json::from_str(&encoded).expect("reparse");
    let original_value: serde_json::Value = serde_json::from_str(text).expect("original");
    assert_eq!(encoded_value, original_value);
}

#[test]
fn request_without_params_defaults_to_null_value() {
    let text = r#"{"type":"request","id":1,"method":"continue"}"#;
    let _envelope: RequestEnvelope = serde_json::from_str(text).expect("parse");
    let params: LaunchParams =
        RequestEnvelope::decode_params(&serde_json::json!({})).expect("empty params");
    assert_eq!(params, LaunchParams::default());
    let remove: RemoveBreakpointParams =
        RequestEnvelope::decode_params(&serde_json::json!({"number": 2})).expect("remove");
    assert_eq!(remove.number, Some(2));
}

#[test]
fn step_direction_wire_values() {
    let params: StepParams =
        serde_json::from_value(serde_json::json!({"direction":"over"})).expect("step params");
    assert_eq!(params.direction, StepDirection::Over);
    let scope: ScopeKind = serde_json::from_value(serde_json::json!("arguments")).expect("scope");
    assert_eq!(scope, ScopeKind::Arguments);
}

#[test]
fn response_envelopes_serialize_one_of_result_error() {
    let ok = ResponseEnvelope::ok(
        7,
        Method::SetBreakpoint,
        flex_fdb::ws_params::ResponseResult::SetBreakpoint(
            flex_fdb::ws_params::SetBreakpointResult {
                number: 1,
                module: 3,
                file: "Main.as".to_string(),
                line: 29,
            },
        ),
    );
    let text = serde_json::to_string(&ok).expect("encode ok");
    assert_eq!(
        text,
        r#"{"type":"response","id":7,"method":"setBreakpoint","result":{"number":1,"module":3,"file":"Main.as","line":29}}"#
    );
    let err = ResponseEnvelope::err(
        8,
        Method::Evaluate,
        flex_fdb::ws_types::ErrorBody::new("no_session", "Command not valid without a session."),
    );
    let text = serde_json::to_string(&err).expect("encode err");
    assert!(
        text.contains(r#""code":"no_session""#),
        "error body present: {text}"
    );
    assert!(!text.contains("result"), "no result key: {text}");
}

#[test]
fn event_envelope_uses_dotted_names_and_payload() {
    let event = EventEnvelope {
        kind: EnvelopeKind::Event,
        seq: 12,
        name: EventName::Trace,
        payload: Some(EventPayload::Trace(flex_fdb::ws_types::TracePayload {
            message: "hello".to_string(),
        })),
    };
    let text = serde_json::to_string(&event).expect("encode event");
    assert_eq!(
        text,
        r#"{"type":"event","seq":12,"name":"trace","payload":{"message":"hello"}}"#
    );
    let connected: EventEnvelope =
        serde_json::from_str(r#"{"type":"event","seq":3,"name":"player.connected","payload":{}}"#)
            .expect("parse connected");
    assert_eq!(connected.name, EventName::PlayerConnected);
}

#[test]
fn frame_and_variable_views_convert() {
    let frame = FrameInfo {
        file: 3,
        line: 29,
        this_id: 0x1234,
        stack: "pkg::run()".to_string(),
    };
    let view = FrameView::new(0, &frame, "Main.as");
    assert_eq!(view.module, 3);
    assert_eq!(view.file, "Main.as");
    assert_eq!(view.function.as_deref(), Some("run"));
    let variable = Variable {
        name: "count".to_string(),
        flags: 0,
        value: AtomValue::Number(42.0),
    };
    let view: VariableView = (&variable).into();
    assert_eq!(view.value.kind, ValueKind::Number);
    assert_eq!(view.value.text, "42 (0x2a)");
    let object = Variable {
        name: "this".to_string(),
        flags: 0,
        value: AtomValue::Object {
            id: 7,
            type_name: "com.example::Main".to_string(),
            class_name: "Object".to_string(),
            is_function: false,
        },
    };
    let view: VariableView = (&object).into();
    assert_eq!(view.value.kind, ValueKind::Object);
    assert_eq!(view.value.id, Some(7));
    assert_eq!(view.value.type_name.as_deref(), Some("com.example::Main"));
}

#[test]
fn evaluate_params_require_expression() {
    assert!(serde_json::from_value::<EvaluateParams>(serde_json::json!({"frame":1})).is_err());
    let params: EvaluateParams =
        serde_json::from_value(serde_json::json!({"expression":"count"})).expect("params");
    assert_eq!(params.expression, "count");
    assert_eq!(params.frame, None);
}
