//! The one exit-code vocabulary for kit-based tools: the
//! Java-compatible numbers in a single place (0 success,
//! 1 failure — `ThreadLocalToolkit.errorCount()` clamped to
//! a process code — 2 usage), plus arbitrary codes for tools
//! whose diagnostics carry them.

/// Process exit code of a kit-based tool run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExitCode {
    /// `0`: success (or a handled help/version request).
    Success,
    /// `1`: any handled failure.
    Failure,
    /// `2`: usage errors (unknown tool name at dispatch,
    /// malformed invocation shapes).
    Usage,
    /// Any other process code, carried verbatim.
    Code(u8),
}

impl ExitCode {
    /// The numeric process code.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Failure => 1,
            Self::Usage => 2,
            Self::Code(code) => code,
        }
    }

    /// The numeric process code as an `i32` (the legacy
    /// `i32`-returning tools' shape).
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self.as_u8() as i32
    }

    /// Map a raw process code onto the vocabulary (`0`/`1`/`2`
    /// become the named variants, everything else `Code`).
    #[must_use]
    pub const fn from_u8(code: u8) -> Self {
        match code {
            0 => Self::Success,
            1 => Self::Failure,
            2 => Self::Usage,
            code => Self::Code(code),
        }
    }

    /// The pre-kit conversion the legacy dispatch applied to
    /// `i32` tool results: a value that fits in a `u8` is the
    /// process code, anything else (negative, > 255) is 1.
    #[must_use]
    pub fn from_i32(code: i32) -> Self {
        match u8::try_from(code) {
            Ok(value) => Self::from_u8(value),
            Err(_) => Self::Failure,
        }
    }
}

impl From<ExitCode> for std::process::ExitCode {
    fn from(code: ExitCode) -> Self {
        Self::from(code.as_u8())
    }
}

impl std::fmt::Display for ExitCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}
