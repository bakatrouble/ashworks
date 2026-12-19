//! The language server: JSON-RPC dispatch over stdio framing
//! ([`crate::framing`]).
//!
//! Lifecycle follows the LSP base protocol (see
//! `docs/workflow/lsp.md` for the full table): `initialize`
//! first (else `-32002`/dropped), `shutdown` answers `null`
//! and arms exit `0`, `exit`/EOF ends the loop (`0` iff
//! shutdown was received), requests after `shutdown` get
//! `-32600`. Feature requests resolve/enumerate via
//! [`crate::nav`]; every other request is answered with a
//! spec-shaped `null` result rather than an error.

use std::io::{BufRead, Write};

use serde_json::Value;

use crate::documents::DocumentStore;
use crate::framing;

mod sync;
mod wire;

use wire::{initialize_result, send_error, send_result};

/// Server name reported in `serverInfo`.
pub const SERVER_NAME: &str = "flex-lsp";

/// JSON-RPC error code for requests before `initialize`.
const ERR_SERVER_NOT_INITIALIZED: i64 = -32002;
/// JSON-RPC error code for requests after `shutdown`.
const ERR_INVALID_REQUEST: i64 = -32600;
/// JSON-RPC error code for unparsable message payloads.
const ERR_PARSE_ERROR: i64 = -32700;

/// Run the loop until `exit`/EOF; return `0` after `shutdown`, else `1`.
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
    /// Client hierarchical-document-symbol support (absent = flat).
    hierarchical_document_symbols: bool,
    /// Negotiated at `initialize`; UTF-16 until then.
    position_encoding: crate::positions::PositionEncoding,
    /// SWC-backed symbols from `initializationOptions.swcPaths`
    /// (empty until `initialize` loads them).
    swc: crate::swc::SwcIndex,
    /// On-disk project context (`initializationOptions.sourcePaths`).
    project: crate::project::Project,
    /// Opt-in save-time full compile (`initializationOptions
    /// .projectCheck` + `flexlib`); `None` keeps parse-only checks.
    project_check: Option<crate::project_check::ProjectCheckConfig>,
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
        if method != "initialize" {
            // Requests see the full project file set (the flag
            // makes this a no-op unless the store changed).
            self.project.ensure(&mut self.documents);
        }
        match method {
            "initialize" => {
                if self.initialize_received {
                    return send_error(writer, id, ERR_INVALID_REQUEST, "Invalid Request");
                }
                self.initialize_received = true;
                self.hierarchical_document_symbols =
                    crate::documents::hierarchical_document_symbols(params);
                self.position_encoding = crate::positions::negotiate_position_encoding(params);
                self.swc = crate::swc::SwcIndex::load(params);
                self.project = crate::project::Project::load(params);
                self.project_check = crate::project_check::ProjectCheckConfig::load(params);
                send_result(writer, id, &initialize_result(self.position_encoding))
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
                    crate::nav::workspace_symbols(&self.documents, params, self.position_encoding)
                        .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/completion" => {
                let result = crate::nav::completion(
                    &self.documents,
                    &self.swc,
                    params,
                    self.position_encoding,
                )
                .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/prepareRename" => {
                let result =
                    crate::nav::prepare_rename(&self.documents, params, self.position_encoding)
                        .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/rename" => {
                let result = crate::nav::rename(&self.documents, params, self.position_encoding)
                    .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/signatureHelp" => {
                let result =
                    crate::nav::signature_help(&self.documents, params, self.position_encoding)
                        .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/formatting" => {
                let result =
                    crate::formatting::formatting(&self.documents, params, self.position_encoding)
                        .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            "textDocument/rangeFormatting" => {
                let result = crate::formatting::range_formatting(
                    &self.documents,
                    params,
                    self.position_encoding,
                )
                .unwrap_or(Value::Null);
                send_result(writer, id, &result)
            }
            // Every other request still gets a null result.
            _ => send_result(writer, id, &Value::Null),
        }
    }

    /// Resolve a hover/definition request (`null` when unresolvable).
    fn navigate(&self, method: &str, params: &Value) -> Value {
        let Some((uri, position)) = crate::documents::text_position(params) else {
            return Value::Null;
        };
        let Some(document) = self.documents.get(&uri) else {
            return Value::Null;
        };
        let found = if method == "textDocument/hover" {
            crate::nav::hover(
                document,
                &self.documents,
                &self.swc,
                position,
                self.position_encoding,
            )
        } else {
            crate::nav::definition(document, &self.documents, position, self.position_encoding)
        };
        found.unwrap_or(Value::Null)
    }

    /// Resolve `textDocument/references` (`includeDeclaration` defaults true).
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
        crate::nav::references(
            document,
            &self.documents,
            position,
            include_declaration,
            self.position_encoding,
        )
        .unwrap_or(Value::Null)
    }

    /// Resolve `textDocument/documentSymbol` in the negotiated shape.
    fn document_symbols(&self, params: &Value) -> Value {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Value::Null;
        };
        let Some(document) = self.documents.get(&uri) else {
            return Value::Null;
        };
        crate::nav::document_symbols(
            document,
            self.hierarchical_document_symbols,
            self.position_encoding,
        )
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
            "textDocument/didSave" => self.did_save(params, writer),
            "workspace/didChangeWatchedFiles" => self.did_change_watched_files(params, writer),
            // `initialized` lands here too: accepted as the
            // lifecycle no-op it is — after `initialize` the
            // server already processes requests and notifications
            // (lenient ordering, see lsp.md).
            _ => Ok(()),
        }
    }
}
