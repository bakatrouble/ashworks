//! Outbound wire encoding: the `initialize` result and the
//! JSON-RPC response/notification senders.

use std::io::Write;

use serde_json::{Value, json};

use crate::framing;

use super::SERVER_NAME;

/// The `initialize` result (see `docs/workflow/lsp.md`).
pub(super) fn initialize_result(encoding: crate::positions::PositionEncoding) -> Value {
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

pub(super) fn send_result(
    writer: &mut dyn Write,
    id: &Value,
    result: &Value,
) -> Result<(), framing::TransportError> {
    let message = json!({"jsonrpc": "2.0", "id": id, "result": result});
    framing::write_message(writer, &message.to_string())
}

pub(super) fn send_error(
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

pub(super) fn send_notification(
    writer: &mut dyn Write,
    method: &str,
    params: &Value,
) -> Result<(), framing::TransportError> {
    let message = json!({"jsonrpc": "2.0", "method": method, "params": params});
    framing::write_message(writer, &message.to_string())
}
