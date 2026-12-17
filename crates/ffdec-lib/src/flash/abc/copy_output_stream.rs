// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `CopyOutputStream.java`
//! (flash/abc/CopyOutputStream.java:26-117):
//! writes bytes through while comparing them
//! against an expected stream.
//!
//! Documented deviation: Java's diagnostic dump to
//! stdout on mismatch is dropped (the typed
//! `NotSame` error carries the position).

use std::io::{Error as IoError, Read, Write};

use super::not_same_exception::NotSameException;

const TEMP_SIZE: usize = 5;

/// Copy-output failure (Java `IOException` throws
/// plus `NotSameException`).
#[derive(Debug)]
pub enum CopyOutputStreamError {
    /// Expected-stream mismatch.
    NotSame(NotSameException),
    /// Underlying IO failure.
    Io(IoError),
}

impl From<IoError> for CopyOutputStreamError {
    fn from(error: IoError) -> Self {
        Self::Io(error)
    }
}

impl From<NotSameException> for CopyOutputStreamError {
    fn from(error: NotSameException) -> Self {
        Self::NotSame(error)
    }
}

impl std::fmt::Display for CopyOutputStreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSame(error) => write!(f, "{error}"),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CopyOutputStreamError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotSame(error) => Some(error),
            Self::Io(error) => Some(error),
        }
    }
}

/// Comparing copy output stream (Java
/// `CopyOutputStream`).
pub struct CopyOutputStream<'a> {
    os: &'a mut (dyn Write + 'a),
    is: &'a mut (dyn Read + 'a),
    pos: i64,
    temp: [i32; TEMP_SIZE],
    temp_pos: usize,
    /// Bytes still ignored before mismatches throw
    /// (Java `ignoreFirst`).
    pub ignore_first: i32,
}

impl<'a> CopyOutputStream<'a> {
    /// Constructs over output/expected streams (Java
    /// constructor).
    pub fn new(os: &'a mut (dyn Write + 'a), is: &'a mut (dyn Read + 'a)) -> Self {
        Self {
            os,
            is,
            pos: 0,
            temp: [0; TEMP_SIZE],
            temp_pos: 0,
            ignore_first: 0,
        }
    }

    /// Current position (Java `pos`).
    #[must_use]
    pub const fn pos(&self) -> i64 {
        self.pos
    }

    /// Writes one byte (Java `write(int)`).
    pub fn write(&mut self, b: i32) -> Result<(), CopyOutputStreamError> {
        self.temp[self.temp_pos] = b;
        self.temp_pos = (self.temp_pos + 1) % TEMP_SIZE;
        self.pos += 1;
        let mut buf = [0_u8; 1];
        let read = self.is.read(&mut buf)?;
        let expected: i32 = if read == 0 { -1 } else { i32::from(buf[0]) };
        #[allow(clippy::cast_sign_loss, reason = "Java (b & 0xff) byte comparison")]
        let written = b & 0xff;
        if written != expected {
            if self.ignore_first <= 0 {
                self.os.flush()?;
                return Err(NotSameException::new(self.pos).into());
            }
            self.ignore_first -= 1;
        }
        #[allow(
            clippy::cast_sign_loss,
            reason = "Java OutputStream.write(int) emits the low byte"
        )]
        self.os.write_all(&[(written as u8)])?;
        Ok(())
    }
}
