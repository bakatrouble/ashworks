//! Client-render views for `flex debug --ws` (FLEX-312):
//! stack frames, loaded scripts, and variables, converted
//! from the `flex-fdb` session/variable types. `text` fields
//! reuse the REPL renderings (`variables::format_value`,
//! `halted::extract_function_name`) so WS clients and the
//! `(fdb)` prompt show the same values.

use serde::{Deserialize, Serialize};

use crate::session::{FrameInfo, ScriptInfo};
use crate::variables::{AtomValue, Variable};

/// One loaded source file (`InScript`).
/// @openapi
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptView {
    pub module: u32,
    pub bitmap: u32,
    pub name: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swf_index: Option<u32>,
}

impl From<&ScriptInfo> for ScriptView {
    fn from(info: &ScriptInfo) -> Self {
        Self {
            module: info.module,
            bitmap: info.bitmap,
            name: info.name.clone(),
            text: info.text.clone(),
            swf_index: info.swf_index,
        }
    }
}

/// One stack frame as clients render it. `module` is the
/// DJAPI file id (`#n` in REPL output); `file` is the script
/// filename label for it when known.
/// @openapi
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameView {
    pub depth: usize,
    pub module: u32,
    pub file: String,
    pub line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    pub this_id: u64,
}

impl FrameView {
    /// View of one halted frame; `file_label` resolves the
    /// script filename (REPL `module_label`).
    #[must_use]
    pub fn new(depth: usize, frame: &FrameInfo, file_label: &str) -> Self {
        Self {
            depth,
            module: frame.file,
            file: file_label.to_string(),
            line: frame.line,
            function: crate::halted::extract_function_name(&frame.stack)
                .filter(|name| !name.is_empty()),
            this_id: frame.this_id,
        }
    }
}

/// One variable as clients render it (`name` + typed value).
/// @openapi
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariableView {
    pub name: String,
    pub value: ValueView,
}

/// Typed atom rendering; `text` is the REPL `format_value`
/// rendering of the same atom.
/// @openapi
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueView {
    pub kind: ValueKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_name: Option<String>,
}

/// Atom kind tag (`number`, `boolean`, …).
/// @openapi
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueKind {
    Number,
    Boolean,
    String,
    Object,
    Null,
    Undefined,
    Unknown,
}

impl From<&Variable> for VariableView {
    fn from(variable: &Variable) -> Self {
        let text = crate::variables::format_value(&variable.value);
        let (kind, id, type_name) = match &variable.value {
            AtomValue::Number(_) => (ValueKind::Number, None, None),
            AtomValue::Boolean(_) => (ValueKind::Boolean, None, None),
            AtomValue::Str(_) => (ValueKind::String, None, None),
            AtomValue::Object { id, type_name, .. } => {
                (ValueKind::Object, Some(*id), Some(type_name.clone()))
            }
            AtomValue::Null => (ValueKind::Null, None, None),
            AtomValue::Undefined => (ValueKind::Undefined, None, None),
            AtomValue::Unknown => (ValueKind::Unknown, None, None),
        };
        Self {
            name: variable.name.clone(),
            value: ValueView {
                kind,
                text,
                id,
                type_name,
            },
        }
    }
}
