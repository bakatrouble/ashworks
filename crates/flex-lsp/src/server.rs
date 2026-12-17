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
        self.project.mark_opened(uri);
        self.project.mark_dirty();
        self.publish_affected(writer, uri)
    }

    fn did_change(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        let Some(changes) = params.get("contentChanges").and_then(Value::as_array) else {
            return Ok(());
        };
        if let Some(document) = self.documents.get_mut(&uri) {
            document.text = apply_content_changes(&document.text, changes, self.position_encoding);
            document.version = params
                .get("textDocument")
                .and_then(|doc| doc.get("version"))
                .and_then(Value::as_i64)
                .or(document.version);
        }
        self.project.mark_dirty();
        self.publish_affected(writer, &uri)
    }

    fn did_close(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        self.documents.remove(&uri);
        self.project.forget_loaded(&uri);
        self.project.mark_dirty();
        send_notification(
            writer,
            "textDocument/publishDiagnostics",
            &json!({"uri": uri, "diagnostics": []}),
        )?;
        // Removing a sibling can clear its diagnostics (e.g. a
        // cross-file duplicate): republish what remains.
        self.publish_affected(writer, "")
    }

    /// `textDocument/didSave`: for a client-opened document the
    /// synced text is already current (no-op); for a
    /// loader-owned disk copy the save may carry an external
    /// edit, so drop it and let the next ensure re-read, then
    /// republish the affected set.
    fn did_save(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(uri) = crate::documents::text_document_uri(params) else {
            return Ok(());
        };
        if self.project.invalidate_loaded(&mut self.documents, &uri) {
            self.project.mark_dirty();
            self.publish_affected(writer, &uri)
        } else {
            Ok(())
        }
    }

    /// `workspace/didChangeWatchedFiles`: loader-owned copies of
    /// changed/created/deleted files are invalidated (created
    /// files then load on the next ensure when referenced;
    /// deleted ones stay absent), their diagnostics cleared,
    /// and the affected set republished. Client-opened
    /// documents are never invalidated here.
    fn did_change_watched_files(
        &mut self,
        params: &Value,
        writer: &mut dyn Write,
    ) -> Result<(), framing::TransportError> {
        let Some(changes) = params.get("changes").and_then(Value::as_array) else {
            return Ok(());
        };
        if changes.is_empty() {
            return Ok(());
        }
        let mut invalidated: Vec<String> = Vec::new();
        for change in changes {
            let Some(uri) = change.get("uri").and_then(Value::as_str) else {
                continue;
            };
            if self.project.invalidate_loaded(&mut self.documents, uri) {
                invalidated.push(uri.to_string());
            }
        }
        self.project.mark_dirty();
        for uri in &invalidated {
            send_notification(
                writer,
                "textDocument/publishDiagnostics",
                &json!({"uri": uri, "diagnostics": []}),
            )?;
        }
        self.publish_affected(writer, "")
    }

    /// Publish diagnostics for `changed` (when it is open) plus
    /// every open ActionScript document, in URI order: a
    /// sibling's diagnostics can depend on this document
    /// (the semantic check runs over the whole open set), so
    /// open/change/close refreshes them all. An unknown
    /// `changed` URI publishes only its own empty array.
    fn publish_affected(
        &mut self,
        writer: &mut dyn Write,
        changed: &str,
    ) -> Result<(), framing::TransportError> {
        // Diagnostics see disk-loaded siblings too.
        self.project.ensure(&mut self.documents);
        if !changed.is_empty() && !self.documents.contains_key(changed) {
            return self.publish(writer, changed);
        }
        let mut uris: Vec<String> = self
            .documents
            .values()
            .filter(|doc| doc.kind() == crate::documents::DocumentKind::ActionScript)
            .map(|doc| doc.uri.clone())
            .collect();
        if !changed.is_empty() && !uris.iter().any(|uri| uri == changed) {
            uris.push(changed.to_string());
        }
        uris.sort();
        for uri in uris {
            self.publish(writer, &uri)?;
        }
        Ok(())
    }

    /// Publish one document's diagnostics (empty when not open).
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
        let diagnostics =
            diagnostics::to_json_array(&document, &self.documents, self.position_encoding);
        let mut params = json!({"uri": uri, "diagnostics": diagnostics});
        if let Some(version) = document.version {
            params["version"] = json!(version);
        }
        send_notification(writer, "textDocument/publishDiagnostics", &params)
    }
}

/// The `initialize` result (see `docs/workflow/lsp.md`).
fn initialize_result(encoding: crate::positions::PositionEncoding) -> Value {
    json!({
        "capabilities": {
            "positionEncoding": encoding.as_str(),
            "textDocumentSync": {"openClose": true, "change": 2},
            "hoverProvider": true,
            "definitionProvider": true,
            "referencesProvider": true,
            "documentSymbolProvider": true,
            "workspaceSymbolProvider": {"resolveProvider": false},
            "completionProvider": {"triggerCharacters": ["."], "resolveProvider": false},
            "signatureHelpProvider": {"triggerCharacters": ["(", ","], "retriggerCharacters": [","]},
            "renameProvider": {"prepareProvider": true},
            "documentFormattingProvider": true,
            "documentRangeFormattingProvider": true,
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
