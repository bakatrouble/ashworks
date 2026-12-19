//! `flex debug --ws` integration flows (FLEX-312): real WS
//! server on an ephemeral loopback port, raw-socket WS
//! client, scripted fake player (`ws_player.rs`).

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flex_fdb::protocol::ids;
use flex_fdb::ws_server::{WsConfig, WsServer};

use super::ws_client::RawWsClient;
use super::ws_player::{FRAME_LINE, FakePlayer, SCRIPT_MODULE, spawn_fake_player};

struct TestServer {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

fn start_server(token: Option<&str>) -> TestServer {
    let config = WsConfig::loopback(0, token.map(str::to_string), ".".to_string());
    let server = WsServer::bind(config).expect("bind ws server");
    let addr = server.local_addr().expect("ws server addr");
    let shutdown = server.shutdown_handle();
    let handle = std::thread::spawn(move || server.serve());
    TestServer {
        addr,
        shutdown,
        handle: Some(handle),
    }
}

impl TestServer {
    fn stop(mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            handle.join().expect("ws server thread");
        }
    }
}

fn json(value: &str) -> serde_json::Value {
    serde_json::from_str(value).expect("literal json")
}

#[test]
fn non_loopback_bind_is_rejected() {
    let mut config = WsConfig::loopback(0, None, ".".to_string());
    config.bind = "0.0.0.0:7937".parse().expect("addr");
    assert!(config.validate().is_err());
    assert!(WsServer::bind(config).is_err());
}

#[test]
fn token_matches_semantics() {
    assert!(flex_fdb::ws_server::token_matches("sekret", "sekret"));
    assert!(!flex_fdb::ws_server::token_matches("sekre", "sekret"));
    assert!(!flex_fdb::ws_server::token_matches("sekretx", "sekret"));
    assert!(!flex_fdb::ws_server::token_matches("", "sekret"));
    assert!(flex_fdb::ws_server::token_matches("", ""));
}

#[test]
fn ws_attach_flow_events_and_requests() {
    let player = spawn_fake_player();
    let server = start_server(None);
    let (status, client) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 101);
    let mut client = client.expect("upgraded client");

    attach_and_collect_halt(&mut client, player.port);
    exercise_inspection(&mut client);
    exercise_breakpoints_and_control(&mut client, &player);
    let quit = client.request(15, "quit", &json("{}"));
    assert!(quit.get("result").is_some(), "quit: {quit}");
    client.wait_event("player.exited");
    client.close();
    // The fake player records OUT_EXIT on receipt, just before
    // its thread ends; poll briefly to avoid a scheduling race.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !player.received_commands().contains(&ids::OUT_EXIT)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        player.received_commands().contains(&ids::OUT_EXIT),
        "fake player never saw OUT_EXIT"
    );
    player.join();
    server.stop();
}

fn attach_and_collect_halt(client: &mut RawWsClient, player_port: u16) {
    let started = client.wait_event("session.started");
    assert!(
        started
            .get("seq")
            .and_then(serde_json::Value::as_u64)
            .is_some()
    );

    let attach = client.request(1, "attach", &json(&format!(r#"{{"port":{player_port}}}"#)));
    assert_eq!(attach["type"], "response");
    assert_eq!(attach["result"]["status"], "connecting");

    let connecting = client.wait_event("player.connecting");
    assert_eq!(connecting["payload"]["mode"], "connect");
    assert_eq!(connecting["payload"]["port"], player_port);
    client.wait_event("player.connected");

    let script = client.wait_event("script.loaded");
    assert_eq!(script["payload"]["script"]["module"], SCRIPT_MODULE);
    assert!(
        script["payload"]["script"]["text"]
            .as_str()
            .is_some_and(|text| text.contains("function run"))
    );

    let trace = client.wait_event("trace");
    assert_eq!(trace["payload"]["message"], "hello from player");

    let hit = client.wait_event("breakpoint.hit");
    assert_eq!(hit["payload"]["reason"], "halted");
    assert_eq!(hit["payload"]["frames"][0]["module"], SCRIPT_MODULE);
    assert_eq!(hit["payload"]["frames"][0]["line"], FRAME_LINE);
    assert_eq!(hit["payload"]["frames"][0]["function"], "run");
}

fn exercise_inspection(client: &mut RawWsClient) {
    let stack = client.request(2, "getStack", &json("{}"));
    assert_eq!(
        stack["result"]["frames"].as_array().expect("frames").len(),
        1
    );

    let locals_resp = client.request(3, "getVariables", &json(r#"{"scope":"locals"}"#));
    let locals = locals_resp["result"]["variables"]
        .as_array()
        .unwrap_or_else(|| panic!("getVariables response: {locals_resp}"));
    assert!(
        locals
            .iter()
            .any(|v| v["name"] == "count" && v["value"]["kind"] == "number"),
        "locals: {locals:?}"
    );

    let arguments = client.request(4, "getVariables", &json(r#"{"scope":"arguments"}"#));
    let arguments = arguments["result"]["variables"].as_array().expect("args");
    assert!(
        arguments
            .iter()
            .any(|v| v["name"] == "who" && v["value"]["text"] == "\"bob\""),
        "arguments: {arguments:?}"
    );

    let scopechain = client.request(5, "getVariables", &json(r#"{"scope":"scopechain"}"#));
    assert_eq!(scopechain["error"]["code"], "unsupported");

    let evaluate = client.request(6, "evaluate", &json(r#"{"expression":"count"}"#));
    assert_eq!(evaluate["result"]["variable"]["name"], "count");
    assert_eq!(evaluate["result"]["variable"]["value"]["kind"], "number");

    let complex = client.request(7, "evaluate", &json(r#"{"expression":"count + 1"}"#));
    assert_eq!(complex["error"]["code"], "unsupported_expression");
}

fn assert_wire_commands(player: &FakePlayer) {
    let commands = player.received_commands();
    assert!(commands.contains(&ids::OUT_SET_BREAKPOINTS), "{commands:?}");
    assert!(
        commands.contains(&ids::OUT_REMOVE_BREAKPOINTS),
        "{commands:?}"
    );
    assert!(commands.contains(&ids::OUT_GET_FRAME), "{commands:?}");
    assert!(commands.contains(&ids::OUT_GET_VARIABLE), "{commands:?}");
    assert!(commands.contains(&ids::OUT_SET_VARIABLE), "{commands:?}");
    assert!(commands.contains(&ids::OUT_CONTINUE), "{commands:?}");
    assert!(commands.contains(&ids::OUT_STEP_INTO), "{commands:?}");
}

fn exercise_breakpoints_and_control(client: &mut RawWsClient, player: &FakePlayer) {
    let bp1 = client.request(
        8,
        "setBreakpoint",
        &json(&format!(r#"{{"module":{SCRIPT_MODULE},"line":30}}"#)),
    );
    assert_eq!(bp1["result"]["number"], 1);
    assert_eq!(bp1["result"]["file"], "Main.as");

    let bp2 = client.request(9, "setBreakpoint", &json(r#"{"file":"Main.as","line":31}"#));
    assert_eq!(bp2["result"]["number"], 2);

    let missing = client.request(
        10,
        "setBreakpoint",
        &json(r#"{"file":"NoSuchFile.as","line":1}"#),
    );
    assert_eq!(missing["error"]["code"], "file_not_found");

    let removed = client.request(11, "removeBreakpoint", &json(r#"{"number":1}"#));
    assert_eq!(removed["result"]["removed"], true);

    let set_var = client.request(12, "setVariable", &json(r#"{"name":"count","value":"7"}"#));
    assert!(set_var.get("result").is_some(), "setVariable: {set_var}");

    let cont = client.request(13, "continue", &json("{}"));
    assert!(cont.get("result").is_some(), "continue: {cont}");
    client.wait_event("execution.resumed");
    client.wait_event("breakpoint.hit");

    let step = client.request(14, "step", &json(r#"{"direction":"in"}"#));
    assert!(step.get("result").is_some(), "step: {step}");
    client.wait_event("breakpoint.hit");

    assert_wire_commands(player);
}

#[test]
fn ws_no_session_and_unknown_method_errors() {
    let server = start_server(None);
    let (status, client) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 101);
    let mut client = client.expect("client");
    client.wait_event("session.started");

    let no_session = client.request(1, "getStack", &json("{}"));
    assert_eq!(no_session["error"]["code"], "no_session");
    assert!(
        no_session["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("Command not valid without a session."))
    );

    let cont = client.request(2, "continue", &json("{}"));
    assert_eq!(cont["error"]["code"], "no_session");

    let bogus = client.request(3, "bogusMethod", &json("{}"));
    assert_eq!(bogus["method"], "bogusMethod");
    assert_eq!(bogus["error"]["code"], "unknown_method");

    client.close();
    server.stop();
}

#[test]
fn ws_auth_token_header_and_query() {
    let server = start_server(Some("sekret"));
    let (status, _) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 401);
    let (status, _) =
        RawWsClient::handshake(server.addr, "/", &[("Authorization", "Bearer wrong")]);
    assert_eq!(status, 401);
    let (status, client) =
        RawWsClient::handshake(server.addr, "/", &[("Authorization", "Bearer sekret")]);
    assert_eq!(status, 101);
    client.expect("header-auth client").close();

    let (status, client) = RawWsClient::handshake(server.addr, "/?token=sekret", &[]);
    assert_eq!(status, 101);
    client.expect("query-auth client").close();

    let (status, _) = RawWsClient::handshake(server.addr, "/?token=nope", &[]);
    assert_eq!(status, 401);
    server.stop();
}

#[test]
fn ws_second_connection_gets_conflict() {
    let server = start_server(None);
    let (status, first) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 101);
    let mut first = first.expect("first client");
    first.wait_event("session.started");

    // Give the serve loop a moment to register the slot.
    std::thread::sleep(Duration::from_millis(50));
    let (status, second) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 409);
    assert!(second.is_none());

    // First connection still served.
    let resp = first.request(1, "getStack", &json("{}"));
    assert_eq!(resp["error"]["code"], "no_session");
    first.close();
    server.stop();
}

#[test]
fn ws_replay_after_disconnect_keeps_session() {
    let player = spawn_fake_player();
    let server = start_server(None);
    let (status, client) = RawWsClient::handshake(server.addr, "/", &[]);
    assert_eq!(status, 101);
    let mut client = client.expect("first client");
    let attach = client.request(
        1,
        "attach",
        &json(&format!(r#"{{"port":{}}}"#, player.port)),
    );
    assert_eq!(attach["result"]["status"], "connecting");
    client.wait_event("breakpoint.hit");
    let evaluate = client.request(2, "evaluate", &json(r#"{"expression":"count"}"#));
    assert!(evaluate.get("result").is_some(), "evaluate: {evaluate}");
    let second_trace = client.wait_event("trace");
    // The second trace is the one queued by OUT_GET_VARIABLE.
    let mut trace = second_trace;
    if trace["payload"]["message"] != "second trace" {
        trace = client.wait_event("trace");
    }
    assert_eq!(trace["payload"]["message"], "second trace");
    let last_seq = trace["seq"].as_u64().expect("trace seq");
    drop(client);

    std::thread::sleep(Duration::from_millis(50));
    let (status, client) =
        RawWsClient::handshake(server.addr, &format!("/?lastSeq={last_seq}"), &[]);
    assert_eq!(status, 101);
    let mut client = client.expect("reconnected client");
    // Replayed session.started? No: replay is empty at exactly
    // last_seq, then a fresh session.started with a higher seq.
    let started = client.wait_event("session.started");
    assert!(started["seq"].as_u64().expect("seq") > last_seq);

    // Session persisted across the disconnect: no re-attach.
    let stack = client.request(1, "getStack", &json("{}"));
    assert_eq!(
        stack["result"]["frames"].as_array().expect("frames").len(),
        1,
        "getStack after reconnect: {stack}"
    );

    let quit = client.request(2, "quit", &json("{}"));
    assert!(quit.get("result").is_some(), "quit: {quit}");
    client.wait_event("player.exited");
    client.close();
    player.join();
    server.stop();
}
