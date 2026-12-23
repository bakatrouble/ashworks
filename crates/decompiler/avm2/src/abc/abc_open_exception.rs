// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ABCOpenException.java`
//! (flash/abc/ABCOpenException.java:21-47; Java
//! `IOException` subclass).

/// ABC open failure (Java `ABCOpenException`).
#[derive(Debug)]
pub struct AbcOpenException {
    /// Message (Java `super(message)`).
    pub message: String,
    /// Cause chain (Java `super(message, cause)`).
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl AbcOpenException {
    /// Constructs with a message (Java constructor).
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// Constructs with a cause (Java constructor).
    pub fn with_cause(
        message: impl Into<String>,
        cause: Box<dyn std::error::Error + Send + Sync>,
    ) -> Self {
        Self {
            message: message.into(),
            source: Some(cause),
        }
    }
}

impl std::fmt::Display for AbcOpenException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AbcOpenException {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|cause| cause as &(dyn std::error::Error + 'static))
    }
}
