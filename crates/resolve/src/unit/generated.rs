//! Typed generated-output state (S5 `Generated` group): the
//! creation-site role plus whichever outputs exist so far —
//! generated AS3 text (diagnostic copy), compiled ABC bytes (link
//! input), or both.

use serde::{Deserialize, Serialize};

use crate::GeneratedKind;

/// Lifecycle of a unit's generated output. The creation-site
/// [`GeneratedKind`] is fixed at unit creation (copied from the
/// `Source`); text arrives at `generate` prepare, bytes at emit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeneratedArtifact {
    /// Nothing generated yet.
    None { kind: GeneratedKind },
    /// Generated source text only (link input not yet emitted).
    Source { kind: GeneratedKind, text: String },
    /// Compiled ABC bytes, with the generated text retained when
    /// the producing pass emitted one.
    Bytes {
        kind: GeneratedKind,
        bytes: Vec<u8>,
        text: Option<String>,
    },
}

impl GeneratedArtifact {
    #[must_use]
    pub fn new(kind: GeneratedKind) -> Self {
        Self::None { kind }
    }

    /// Creation-site role (post-compile consumers branch on this,
    /// never on the source name).
    #[must_use]
    pub fn kind(&self) -> GeneratedKind {
        match self {
            Self::None { kind } | Self::Source { kind, .. } | Self::Bytes { kind, .. } => *kind,
        }
    }

    /// Generated ActionScript text, when produced.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::None { .. } => None,
            Self::Source { text, .. } => Some(text),
            Self::Bytes { text, .. } => text.as_deref(),
        }
    }

    /// Compiled ABC bytes (`None` until `generate` emits).
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes { bytes, .. } => Some(bytes),
            Self::None { .. } | Self::Source { .. } => None,
        }
    }

    #[must_use]
    pub fn has_bytes(&self) -> bool {
        matches!(self, Self::Bytes { .. })
    }

    /// Record generated source text (diagnostic copy; link input
    /// stays the bytes).
    pub fn set_text(&mut self, text: String) {
        let kind = self.kind();
        *self = match std::mem::replace(self, Self::None { kind }) {
            Self::Bytes { bytes, .. } => Self::Bytes {
                kind,
                bytes,
                text: Some(text),
            },
            _ => Self::Source { kind, text },
        };
    }

    /// Drop generated text (prologue replay clearing a clone diff).
    pub fn clear_text(&mut self) {
        let kind = self.kind();
        *self = match std::mem::replace(self, Self::None { kind }) {
            Self::Bytes { bytes, .. } => Self::Bytes {
                kind,
                bytes,
                text: None,
            },
            _ => Self::None { kind },
        };
    }

    /// Record compiled ABC bytes, retaining any generated text.
    pub fn set_bytes(&mut self, bytes: Vec<u8>) {
        let kind = self.kind();
        let text = self.text().map(str::to_string);
        *self = Self::Bytes { kind, bytes, text };
    }

    /// Drop compiled bytes (payload restore replaying a pre-emit
    /// snapshot), retaining text/kind.
    pub fn clear_bytes(&mut self) {
        let kind = self.kind();
        *self = match std::mem::replace(self, Self::None { kind }) {
            Self::Bytes {
                text: Some(text), ..
            } => Self::Source { kind, text },
            _ => Self::None { kind },
        };
    }
}
