//! Outbound DJAPI request builders for
//! [`crate::fdb::session::Session`]: breakpoint set/remove,
//! variable get/set, frame fetch. Payload shapes mirror
//! `PlayerSession` (SDK 4.16.1); responses are awaited by the
//! REPL pump (`Other` events), not here.

use crate::fdb::protocol::ids;
use crate::fdb::protocol::{Message, PayloadWriter};
use crate::fdb::session::Session;
use std::io;

impl Session {
    /// `OutSetBreakpoints`: dword count + packed `file:line` dwords
    /// (reference `setBreakpointWorker`; caller awaits
    /// `InSetBreakpoint`).
    pub fn send_set_breakpoints(&self, locations: &[(u32, u32)]) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.dword(u32::try_from(locations.len()).unwrap_or(u32::MAX));
        for &(file, line) in locations {
            payload.dword(crate::fdb::protocol::encode_location(file, line));
        }
        self.send_message(&Message {
            command: ids::OUT_SET_BREAKPOINTS,
            payload: payload.into_bytes(),
        })
    }

    /// `OutRemoveBreakpoints`: same shape, fire-and-forget
    /// (reference `clearBreakpoint` sends no request/response).
    pub fn send_remove_breakpoints(&self, locations: &[(u32, u32)]) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.dword(u32::try_from(locations.len()).unwrap_or(u32::MAX));
        for &(file, line) in locations {
            payload.dword(crate::fdb::protocol::encode_location(file, line));
        }
        self.send_message(&Message {
            command: ids::OUT_REMOVE_BREAKPOINTS,
            payload: payload.into_bytes(),
        })
    }

    /// `OutGetVariable` (or getter-invoking variant): ptr id,
    /// string name, dword flags. `DONT_GET_FUNCTIONS` always; the
    /// caller awaits `InGetVariable`.
    pub fn send_get_variable(&self, id: u64, name: &str, also_children: bool) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.ptr(id);
        payload.string(name);
        let mut flags: u32 = 0x4; // DONT_GET_FUNCTIONS
        if also_children {
            flags |= 0x2 | 0x8; // ALSO_GET_CHILDREN | GET_CLASS_HIERARCHY
        }
        payload.dword(flags);
        self.send_message(&Message {
            command: ids::OUT_GET_VARIABLE,
            payload: payload.into_bytes(),
        })
    }

    /// `OutGetFrame(depth)`; caller awaits `InFrame`.
    pub fn send_get_frame(&self, depth: u32) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.dword(depth);
        self.send_message(&Message {
            command: ids::OUT_GET_FRAME,
            payload: payload.into_bytes(),
        })
    }

    /// `OutSetVariable`: ptr id, name, typeName, value strings
    /// (reference `buildOutSetMessage`).
    pub fn send_set_variable(
        &self,
        id: u64,
        name: &str,
        type_name: &str,
        value: &str,
    ) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.ptr(id);
        payload.string(name);
        payload.string(type_name);
        payload.string(value);
        self.send_message(&Message {
            command: ids::OUT_SET_VARIABLE,
            payload: payload.into_bytes(),
        })
    }

    /// `OutAddWatch2`: ptr id, string name, word kind, word tag
    /// (reference `addWatch` AS3 path; caller awaits `InWatch2`).
    pub fn send_add_watch2(&self, id: u64, name: &str, kind: u16, tag: u16) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.ptr(id);
        payload.string(name);
        payload.word(kind);
        payload.word(tag);
        self.send_message(&Message {
            command: ids::OUT_ADD_WATCH2,
            payload: payload.into_bytes(),
        })
    }

    /// `OutSetExceptionBreakpoint`: class-name string; caller
    /// awaits `InSetExceptionBreakpoint`.
    pub fn send_set_exception_breakpoint(&self, exception_class: &str) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.string(exception_class);
        self.send_message(&Message {
            command: ids::OUT_SET_EXCEPTION_BREAKPOINT,
            payload: payload.into_bytes(),
        })
    }

    /// `OutPassAllExceptionsToDebugger`: 1-byte flag; caller awaits
    /// `InPassAllExceptionsToDebugger`.
    pub fn send_pass_all_exceptions(&self, on: bool) -> io::Result<()> {
        let mut payload = PayloadWriter::new(self.ptr_size());
        payload.byte(u8::from(on));
        self.send_message(&Message {
            command: ids::OUT_PASS_ALL_EXCEPTIONS,
            payload: payload.into_bytes(),
        })
    }
}
