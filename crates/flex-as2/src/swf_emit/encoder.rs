//! AVM1 action encoder core: label patching and primitive writers.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/swf.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports; `OpCode` table lives here.

use crate::pcode::Actions;
use indexmap::IndexMap;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Result, Write};
use swf::SwfStr;
use swf::write::SwfWriteExt;

pub(super) struct PendingLabelWrite<'a> {
    pub(super) label: &'a str,
    pub(super) offset_pos: usize,
}

pub(super) struct ActionEncoder<'a> {
    pub(super) output: Vec<u8>,
    pub(super) pending_label_writes: Vec<PendingLabelWrite<'a>>,
    pub(super) label_positions: HashMap<&'a str, usize>,
}

impl SwfWriteExt for ActionEncoder<'_> {
    fn as_writer(&mut self) -> &mut impl Write {
        &mut self.output
    }
}

#[derive(Debug)]
pub(super) enum EncoderError {
    TooManyModules,
    JumpOffsetOverflow(isize),
    ActionLenOverflow(usize),
    BlockLenOverflow(usize),
}

impl fmt::Display for EncoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyModules => write!(f, "too many modules"),
            Self::JumpOffsetOverflow(off) => {
                write!(f, "jump offset ({off} bytes) cannot fit in i16")
            }
            Self::ActionLenOverflow(size) => {
                write!(f, "action length ({size} bytes) cannot fit in u16")
            }
            Self::BlockLenOverflow(size) => {
                write!(f, "block length ({size} bytes) cannot fit in u16")
            }
        }
    }
}

impl std::error::Error for EncoderError {}

impl From<EncoderError> for io::Error {
    fn from(e: EncoderError) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, e)
    }
}

impl<'a> ActionEncoder<'a> {
    pub(super) fn new() -> Self {
        Self {
            output: Vec::new(),
            pending_label_writes: Vec::new(),
            label_positions: HashMap::new(),
        }
    }

    pub(super) fn patch_labels(&mut self) -> Result<()> {
        for write in &self.pending_label_writes {
            if let Some(position) = self.label_positions.get(write.label) {
                let offset = (*position).cast_signed() - (write.offset_pos + 2).cast_signed();
                let offset =
                    i16::try_from(offset).map_err(|_| EncoderError::JumpOffsetOverflow(offset))?;
                self.output[write.offset_pos..write.offset_pos + 2]
                    .copy_from_slice(&offset.to_le_bytes());
            }
        }
        Ok(())
    }

    #[inline]
    pub(super) fn write_f64_me(&mut self, n: f64) -> Result<()> {
        // Flash weirdly stores f64 as two LE 32-bit chunks.
        // First word is the hi-word, second word is the lo-word.
        self.write_u64(n.to_bits().rotate_left(32))
    }

    pub(super) fn write_actions(&mut self, actions: &'a Actions) -> Result<()> {
        let mut labels_per_pos: IndexMap<usize, Vec<&str>> = IndexMap::new();
        for (label, &pos) in &actions.label_positions {
            labels_per_pos.entry(pos).or_default().push(label);
        }
        for (i, action) in actions.actions.iter().enumerate() {
            if let Some(labels) = labels_per_pos.get(&i) {
                for label in labels {
                    self.label_positions.insert(label, self.output.len());
                }
            }
            self.write_action(action)?;
        }
        if let Some(labels) = labels_per_pos.get(&actions.actions.len()) {
            for label in labels {
                self.label_positions.insert(label, self.output.len());
            }
        }
        Ok(())
    }

    pub(super) fn write_action_header(&mut self, opcode: OpCode, length: usize) -> Result<()> {
        self.write_opcode_and_length(opcode as u8, length)
    }

    pub(super) fn write_opcode_and_length(&mut self, opcode: u8, length: usize) -> Result<()> {
        self.write_u8(opcode)?;
        assert!(
            opcode >= 0x80 || length == 0,
            "Opcodes less than 0x80 must have length 0"
        );
        if opcode >= 0x80 {
            let len = u16::try_from(length).map_err(|_| EncoderError::ActionLenOverflow(length))?;
            self.write_u16(len)?;
        }
        Ok(())
    }

    /// Writes an action that has no payload.
    pub(super) fn write_small_action(&mut self, opcode: OpCode) -> Result<()> {
        self.write_action_header(opcode, 0)
    }

    pub(super) fn write_goto_frame(&mut self, frame: u16) -> Result<()> {
        self.write_action_header(OpCode::GotoFrame, 2)?;
        self.write_u16(frame)?;
        Ok(())
    }

    pub(super) fn write_goto_frame_2(&mut self, scene_bias: u16, play: bool) -> Result<()> {
        if scene_bias != 0 {
            self.write_action_header(OpCode::GotoFrame2, 3)?;
            self.write_u8(if play { 0b11 } else { 0b10 })?;
            self.write_u16(scene_bias)?;
        } else {
            self.write_action_header(OpCode::GotoFrame2, 1)?;
            self.write_u8(u8::from(play))?;
        }
        Ok(())
    }

    pub(super) fn write_goto_label(&mut self, label: &'a str) -> Result<()> {
        self.write_action_header(OpCode::GotoLabel, label.len() + 1)?;
        self.write_string(SwfStr::from_utf8_str(label))?;
        Ok(())
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "pool count is length-checked by the block writer (upstream)"
    )]
    pub(super) fn write_constant_pool(&mut self, strings: &'a [String]) -> Result<()> {
        let len = strings
            .iter()
            .fold(2usize, |sum, c| sum.saturating_add(c.len() + 1));
        self.write_action_header(OpCode::ConstantPool, len)?;
        // The potential overflow is already caught by the action length
        self.write_u16(strings.len() as u16)?;
        for string in strings {
            self.write_string(SwfStr::from_utf8_str(string))?;
        }
        Ok(())
    }

    pub(super) fn write_block_length_at(
        &mut self,
        at: usize,
        block_start: usize,
        block_end: usize,
    ) -> Result<()> {
        let len = block_end - block_start;
        let len = u16::try_from(len).map_err(|_| EncoderError::BlockLenOverflow(len))?;
        self.output[at..(at + 2)].copy_from_slice(&len.to_le_bytes());
        Ok(())
    }
}

pub(super) enum OpCode {
    End = 0x00,

    NextFrame = 0x04,
    PreviousFrame = 0x05,
    Play = 0x06,
    Stop = 0x07,
    ToggleQuality = 0x08,
    StopSounds = 0x09,
    Add = 0x0A,
    Subtract = 0x0B,
    Multiply = 0x0C,
    Divide = 0x0D,
    Equals = 0x0E,
    Less = 0x0F,
    And = 0x10,
    Or = 0x11,
    Not = 0x12,
    StringEquals = 0x13,
    StringLength = 0x14,
    StringExtract = 0x15,

    Pop = 0x17,
    ToInteger = 0x18,

    GetVariable = 0x1C,
    SetVariable = 0x1D,

    SetTarget2 = 0x20,
    StringAdd = 0x21,
    GetProperty = 0x22,
    SetProperty = 0x23,
    CloneSprite = 0x24,
    RemoveSprite = 0x25,
    Trace = 0x26,
    StartDrag = 0x27,
    EndDrag = 0x28,
    StringLess = 0x29,
    Throw = 0x2A,
    CastOp = 0x2B,
    ImplementsOp = 0x2C,

    RandomNumber = 0x30,
    MBStringLength = 0x31,
    CharToAscii = 0x32,
    AsciiToChar = 0x33,
    GetTime = 0x34,
    MBStringExtract = 0x35,
    MBCharToAscii = 0x36,
    MBAsciiToChar = 0x37,

    Delete = 0x3A,
    Delete2 = 0x3B,
    DefineLocal = 0x3C,
    CallFunction = 0x3D,
    Return = 0x3E,
    Modulo = 0x3F,
    NewObject = 0x40,
    DefineLocal2 = 0x41,
    InitArray = 0x42,
    InitObject = 0x43,
    TypeOf = 0x44,
    TargetPath = 0x45,
    Enumerate = 0x46,
    Add2 = 0x47,
    Less2 = 0x48,
    Equals2 = 0x49,
    ToNumber = 0x4A,
    ToString = 0x4B,
    PushDuplicate = 0x4C,
    StackSwap = 0x4D,
    GetMember = 0x4E,
    SetMember = 0x4F,
    Increment = 0x50,
    Decrement = 0x51,
    CallMethod = 0x52,
    NewMethod = 0x53,
    InstanceOf = 0x54,
    Enumerate2 = 0x55,

    BitAnd = 0x60,
    BitOr = 0x61,
    BitXor = 0x62,
    BitLShift = 0x63,
    BitRShift = 0x64,
    BitURShift = 0x65,
    StrictEquals = 0x66,
    Greater = 0x67,
    StringGreater = 0x68,
    Extends = 0x69,

    GotoFrame = 0x81,

    GetUrl = 0x83,

    StoreRegister = 0x87,
    ConstantPool = 0x88,

    WaitForFrame = 0x8A,
    SetTarget = 0x8B,
    GotoLabel = 0x8C,
    WaitForFrame2 = 0x8D,
    DefineFunction2 = 0x8E,
    Try = 0x8F,

    With = 0x94,

    Push = 0x96,

    Jump = 0x99,
    GetUrl2 = 0x9A,
    DefineFunction = 0x9B,
    If = 0x9D,
    Call = 0x9E,
    GotoFrame2 = 0x9F,
}
