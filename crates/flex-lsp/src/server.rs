//! The language server: JSON-RPC dispatch over stdio framing
//! ([`crate::framing`]).
//!
//! Lifecycle follows the LSP base protocol: `initialize` must be
//! the first request (anything else before it is answered
//! `-32002` or, for notifications, dropped); `shutdown` answers
//! `null` and arms the success exit code; `exit` ends the loop —
//! `0` when `shutdown` was received, `1` otherwise (end-of-stream
//! without `exit` keeps the same rule, so a shutdown followed by
//! EOF also exits `0`). Requests after `shutdown` are answered
//! `-32600`. Feature requests resolve/enumerate via
//! [`crate::nav`]; every other (and unknown) request is answered
//! with a spec-shaped `null` result rather than an error, so
//! clients degrade quietly.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use crate::diagnostics;
use crate::documents::{Document, DocumentStore, apply_content_changes};
use crate::framing;

/// Server name reported in `serverInfo`.
pub const SERVER_NAME: &str = "flex-lsp";

/// JSON-RPC error code for requests before `initialize`.
const ERR_SERVER_NOT_INITIALIZED: i64 = -32002;
/// JSON-RPC error code for requests after `shutdown`.
const ERR_INVALID_REQUEST: i64 = -32600;
/// JSON-RPC error code for unparsable message payloads.
const ERR_PARSE_ERROR: i64 = -32700;

/// Run the server loop until `exit` or end-of-stream and return
/// the process exit code (`0` after `shutdown`, else `1`). A
/// framing failure ends the loop the same way EOF does; a write
/// failure to the client exits `1` immediately.
#[must_use]
pub fn run<R: BufRead + ?Sized, W: Write>(reader: &mut R, writer: &mut W) -> u8 {
    let mut server = Server::default();
    while let Ok(Some(payload)) = framing::read_message(reader) {
        let Ok(message) = serde_json::from_str::<Value>(&payload) else {
            if send_error(writer, &Value::Null, ERR_PARSE_ERROR, "Parse error").is_err() {
                return 1;
            }
            continue;
        };
        match server.handle(&message, writer) {
            Ok(LoopFlow::Continue) => {}
            Ok(LoopFlow::Exit) => break,
            Err(_) => return 1,
        }
    }
    u8::from(!server.shutdown_received)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoopFlow {
    Continue,
    Exit,
}

/// Server state: the document store plus lifecycle flags.
#[derive(Debug, Default)]
pub struct Server {
    documents: DocumentStore,
    initialize_received: bool,
    shutdown_received: bool,
    /// Client `hierarchicalDocumentSymbolSupport` from
    /// `initialize` params (absent = flat `SymbolInformation[]`).
    hierarchical_document_symbols: bool,
}

impl Server {
    /// A fresh server with no open documents.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of currently open documents.
    #[must_use]
    pub fn open_document_count(&self) -> usize {
        self.documents.len()
    }

    fn handle(
        &mut self,
        message: &Value,
        writer: &mut dyn Write,
    ) -> Result<LoopFlow, framing::TransportError> {
        let Some(object) = message.as_object() else {
            send_error(writer, &Value::Null, ERR_INVALID_REQUEST, "Invalid Request")?;
            return Ok(LoopFlow::Continue);
        };
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Ok(LoopFlow::Continue);
        };
        let method = method.to_string();
        let id = object.get("id").filter(|value| !value.is_null()).cloned();
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        if method == "exit" && id.is_none() {
            return Ok(LoopFlow::Exit);
        }
        if self.shutdown_received {
            if let Some(id) = id {
                send_error(writer, &id, ERR_INVALID_REQUEST, "Invalid Request")?;
            }
            return Ok(LoopFlow::Continue);
        }
        if !self.initialize_received && method != "initialize" {
            if let Some(id) = id {
                send_error(
                    writer,
                    &id,
                    ERR_SERVER_NOT_INITIALIZED,
                    "Server not initialized",
                )?;
            }
            return Ok(LoopFlow::Continue);
        }
        match id {
            Some(id) => self.handle_request(&method, &id, &params, writer)?,
            None => self.handle_notification(&method, &params, writer)?,
        }
        Ok(LoopFlow::Continue)
    }

    fn handle_request(
        &mut self,
        method: &str,
        id: &Value,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        match method {
            "initialize" => {
                if self.initialize_received {
                    return send_error(writer, id, ERR_INVALID_REQUEST, "Invalid Request");
                }
                self.initialize_received = true;
                self.hierarchical_document_symbols =
                    crate::documents::hierarchical_document_symbols(params);
                send_result(writer, id, &initialize_result())
            }
            "shutdown" => {
                self.shutdown_received = true;
                send_result(writer, id, &Value::Null)
            }
            // Hover/definition resolve through `asc-frontend`
            // semantics (see `nav`); unresolvable positions and
            // malformed params answer null, never an error.
            "textDocument/hover" | "textDocument/definition" => {
                let result = self.navigate(method, params);
                send_result(writer, id, &result)
            }
            "textDocument/references" => {
                let result = self.references(params);
                send_result(writer, id, &result)
            }
            "textDocument/documentSymbol" => {
                let result = self.document_symbols(params);
                send_result(writer, id, &result)
            }
            "workspace/symbol" => {
                let result =
                    crate::nav::workspace_symbols(&self.documents, params).unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/completion" => {
                let result = crate::nav::completion(&self.documents, params).unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            // Every other request (completion/…) still
            // gets a null result in this slice.
            _ => send_result(writer, id, &Value::Null),
        }
    }

    /// Resolve a hover/definition request against the open
    /// documents; `null` when the params do not name an open
    /// document position or nothing resolves there.
    fn navigate(&self, method: &str, params: &Value) -> Value {
        let Some((uri, position)) = crate::documents::text_position(params) else {
            return Value::Null;
        };
        let Some(document) = self.documents.get(&uri) else {
            return Value::Null;
        };
        let found = if method == "textDocument/hover" {
            crate::nav::hover(document, &self.documents, position)
        } else {
            crate::nav::definition(document, &self.documents, position)
        };
        found.unwrap_or(Value::Null)
    }

    /// Resolve a `textDocument/references` request; `null` when
    /// the params do not name an open document position or
    /// nothing resolves there. `context.includeDeclaration`
    /// defaults to `true` when absent (the LSP default shape
    /// always sends it; absent means "do not opt out").
    fn references(&self, params: &Value) -> Value {
        let Some((uri, position)) = crate::documents::text_position(params) else {
            return Value::Null;
        };
        let Some(document) = self.documents.get(&uri) else {
            return Value::Null;
        };
        let include_declaration = params
            .get("context")
            .and_then(|ctx| ctx.get("includeDeclaration"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        crate::nav::references(document, &self.documents, position, include_declaration)
            .unwrap_or(Value::Null)
    }

    /// Resolve a `textDocument/documentSymbol` request in the
    /// negotiated shape; `null` when the params do not name an
    /// open ActionScript document or it does not parse.
    fn document_symbols(&self, params: &Value) -> Value {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Value::Null;
        };
        let Some(document) = self.documents.get(&uri) else {
            return Value::Null;
        };
        crate::nav::document_symbols(document, self.hierarchical_document_symbols)
            .unwrap_or(Value::Null)
    }

    fn handle_notification(
        &mut self,
        method: &str,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        match method {
            "textDocument/didOpen" => self.did_open(params, writer),
            "textDocument/didChange" => self.did_change(params, writer),
            "textDocument/didClose" => self.did_close(params, writer),
            // `initialized` lands here too: accepted as the
            // lifecycle no-op it is — after `initialize` the
            // server already processes requests and notifications
            // (lenient ordering, see lsp.md).
            _ => Ok(()),
        }
    }

    fn did_open(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(document) = params.get("textDocument") else {
            return Ok(());
        };
        let Some(uri) = document.get("uri").and_then(Value::as_str) else {
            return Ok(());
        };
        let Some(text) = document.get("text").and_then(Value::as_str) else {
            return Ok(());
        };
        let language_id = document
            .get("languageId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let version = document.get("version").and_then(Value::as_i64);
        let document = Document::new(uri.to_string(), language_id, version, text.to_string());
        self.documents.insert(document.uri.clone(), document);
        self.publish(writer, uri)
    }

    fn did_change(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Value::as_str)
            .map(str::to_string)
        else {
            return Ok(());
        };
        let Some(changes) = params.get("contentChanges").and_then(Value::as_array) else {
            return Ok(());
        };
        if let Some(document) = self.documents.get_mut(&uri) {
            document.text = apply_content_changes(&document.text, changes);
            document.version = params
                .get("textDocument")
                .and_then(|doc| doc.get("version"))
                .and_then(Value::as_i64)
                .or(document.version);
        }
        self.publish(writer, &uri)
    }

    fn did_close(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Value::as_str)
            .map(str::to_string)
        else {
            return Ok(());
        };
        self.documents.remove(&uri);
        send_notification(
            writer,
            "textDocument/publishDiagnostics",
            &json!({"uri": uri, "diagnostics": []}),
        )
    }

    /// Publish the current diagnostics for one open document
    /// (an empty array when the URI is not open).
    fn publish(
        &mut self,
        writer: &mut dyn Write,
        uri: &str,
    ) -> Result<(), framing::TransportError> {
        let Some(document) = self.documents.get(uri).cloned() else {
            return send_notification(
                writer,
                "textDocument/publishDiagnostics",
                &json!({"uri": uri, "diagnostics": []}),
            );
        };
        let diagnostics = diagnostics::to_json_array(&document, &self.documents);
        let mut params = json!({"uri": uri, "diagnostics": diagnostics});
        if let Some(version) = document.version {
            params["version"] = json!(version);
        }
        send_notification(writer, "textDocument/publishDiagnostics", &params)
    }
}

/// The `initialize` result: incremental sync, UTF-16 positions
/// (the LSP default, always used here), and the feature
/// providers added since slice 2 (see `docs/workflow/lsp.md`).
fn initialize_result() -> Value {
    json!({
        "capabilities": {
            "textDocumentSync": {"openClose": true, "change": 2},
            "hoverProvider": true,
            "definitionProvider": true,
            "referencesProvider": true,
            "documentSymbolProvider": true,
            "workspaceSymbolProvider": {"resolveProvider": false},
            "completionProvider": {"triggerCharacters": ["."], "resolveProvider": false},
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        },
    })
}

fn send_result(
    writer: &mut dyn Write,
    id: &Value,
    result: &Value,
) -> Result<(), framing::TransportError> {
    let message = json!({"jsonrpc": "2.0", "id": id, "result": result});
    framing::write_message(writer, &message.to_string())
}

fn send_error(
    writer: &mut dyn Write,
    id: &Value,
    code: i64,
    text: &str,
) -> Result<(), framing::TransportError> {
    let message = json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": text},
    });
    framing::write_message(writer, &message.to_string())
}

fn send_notification(
    writer: &mut dyn Write,
    method: &str,
    params: &Value,
) -> Result<(), framing::TransportError> {
    let message = json!({"jsonrpc": "2.0", "method": method, "params": params});
    framing::write_message(writer, &message.to_string())
}
