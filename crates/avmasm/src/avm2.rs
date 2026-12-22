//! AVM2 (ABC) disassembly: instructions decoded with the `swf`
//! crate's opcode reader, operands resolved against the constant
//! pool into `genco-lang-avmasm` items, branch targets rendered
//! as `ofs…` labels, then composed with plain `format!` columns
//! (address, raw-bytes cell padded to 30, mnemonic + operands).
//!
//! Opcodes the `swf` reader does not model decode as single bare
//! bytes; a truncated final instruction ends the stream as tail
//! bytes. Neither case fails the render.

use crate::pool_text::{
    class_text, double_at, int_at, multiname_text, namespace_text, string_at, uint_at,
};
use genco_lang_avmasm::{InstructionItem, Operand};
use std::collections::HashSet;
use swf::avm2::types::ConstantPool;
use swf::avm2::types::Index;
use swf::avm2::types::{AbcFile, Multiname, Op};
use swf::error::AbcParseError;
use swf::extensions::ReadSwfExt as _;

/// One decoded instruction: wire byte, address, decoded op when
/// the `swf` reader models it, and total encoded width.
pub(crate) struct Insn {
    pub byte: u8,
    pub addr: usize,
    pub width: usize,
    pub op: Option<Op>,
}

/// Decode a code buffer instruction by instruction. Unknown
/// opcode bytes decode bare (width 1, `op: None`) and decoding
/// continues; a truncated final instruction ends the stream.
pub(crate) fn decode(code: &[u8]) -> (Vec<Insn>, usize) {
    let mut insns = Vec::new();
    let mut pos = 0usize;
    while pos < code.len() {
        let suffix = &code[pos..];
        let mut reader = swf::avm2::read::Reader::new(suffix);
        match reader.read_op() {
            Ok(op) => {
                let consumed = suffix.len() - reader.as_slice().len();
                if consumed == 0 {
                    break;
                }
                insns.push(Insn {
                    byte: suffix[0],
                    addr: pos,
                    width: consumed,
                    op: Some(op),
                });
                pos += consumed;
            }
            Err(AbcParseError::IllegalOpcode { opcode }) => {
                insns.push(Insn {
                    byte: opcode,
                    addr: pos,
                    width: 1,
                    op: None,
                });
                pos += 1;
            }
            Err(_) => break,
        }
    }
    (insns, code.len() - pos)
}

pub(crate) fn label_of(target: i64, addrs: &HashSet<usize>, code_len: usize) -> String {
    let Ok(t) = usize::try_from(target) else {
        return format!("@{target}");
    };
    if t == code_len {
        return "end".to_owned();
    }
    if addrs.contains(&t) {
        format!("ofs{t:04x}")
    } else {
        format!("@{t}")
    }
}

pub(crate) fn branch_targets(op: &Op, ins: &Insn) -> Vec<i64> {
    let base = i64::try_from(ins.addr + ins.width).unwrap_or(i64::MAX);
    let switch_base = i64::try_from(ins.addr).unwrap_or(i64::MAX);
    match op {
        Op::Jump { offset }
        | Op::IfEq { offset }
        | Op::IfFalse { offset }
        | Op::IfGe { offset }
        | Op::IfGt { offset }
        | Op::IfLe { offset }
        | Op::IfLt { offset }
        | Op::IfNe { offset }
        | Op::IfNge { offset }
        | Op::IfNgt { offset }
        | Op::IfNle { offset }
        | Op::IfNlt { offset }
        | Op::IfStrictEq { offset }
        | Op::IfStrictNe { offset }
        | Op::IfTrue { offset } => vec![base + i64::from(*offset)],
        Op::LookupSwitch(switch) => {
            let mut targets = vec![switch_base + i64::from(switch.default_offset)];
            targets.extend(
                switch
                    .case_offsets
                    .iter()
                    .map(|o| switch_base + i64::from(*o)),
            );
            targets
        }
        _ => Vec::new(),
    }
}

fn mnemonic_of(op: &Op) -> String {
    let dbg = format!("{op:?}");
    dbg.split([' ', '{', '('])
        .next()
        .unwrap_or("op")
        .to_lowercase()
}

fn branch_operand(ins: &Insn, offset: i32, addrs: &HashSet<usize>, code_len: usize) -> Operand {
    let base = i64::try_from(ins.addr + ins.width).unwrap_or(i64::MAX);
    Operand::Label(label_of(base + i64::from(offset), addrs, code_len))
}

fn branch_item(
    op: &Op,
    ins: &Insn,
    addrs: &HashSet<usize>,
    code_len: usize,
) -> Option<InstructionItem> {
    let branch = |offset: i32| branch_operand(ins, offset, addrs, code_len);
    let item = match op {
        Op::Jump { offset } => InstructionItem::new("jump", vec![branch(*offset)]),
        Op::IfEq { offset } => InstructionItem::new("ifeq", vec![branch(*offset)]),
        Op::IfFalse { offset } => InstructionItem::new("iffalse", vec![branch(*offset)]),
        Op::IfGe { offset } => InstructionItem::new("ifge", vec![branch(*offset)]),
        Op::IfGt { offset } => InstructionItem::new("ifgt", vec![branch(*offset)]),
        Op::IfLe { offset } => InstructionItem::new("ifle", vec![branch(*offset)]),
        Op::IfLt { offset } => InstructionItem::new("iflt", vec![branch(*offset)]),
        Op::IfNe { offset } => InstructionItem::new("ifne", vec![branch(*offset)]),
        Op::IfNge { offset } => InstructionItem::new("ifnge", vec![branch(*offset)]),
        Op::IfNgt { offset } => InstructionItem::new("ifngt", vec![branch(*offset)]),
        Op::IfNle { offset } => InstructionItem::new("ifnle", vec![branch(*offset)]),
        Op::IfNlt { offset } => InstructionItem::new("ifnlt", vec![branch(*offset)]),
        Op::IfStrictEq { offset } => InstructionItem::new("ifstricteq", vec![branch(*offset)]),
        Op::IfStrictNe { offset } => InstructionItem::new("ifstrictne", vec![branch(*offset)]),
        Op::IfTrue { offset } => InstructionItem::new("iftrue", vec![branch(*offset)]),
        Op::LookupSwitch(switch) => {
            let base = i64::try_from(ins.addr).unwrap_or(i64::MAX);
            let target = |o: i32| label_of(base + i64::from(o), addrs, code_len);
            InstructionItem::new(
                "lookupswitch",
                vec![
                    Operand::Label(target(switch.default_offset)),
                    Operand::CaseLabels(switch.case_offsets.iter().map(|o| target(*o)).collect()),
                ],
            )
        }
        _ => return None,
    };
    Some(item)
}

fn push_item(pool: &ConstantPool, op: &Op) -> Option<InstructionItem> {
    let item = match op {
        Op::PushByte { value } => {
            InstructionItem::new("pushbyte", vec![Operand::Integer(i64::from(*value))])
        }
        Op::PushShort { value } => {
            InstructionItem::new("pushshort", vec![Operand::Integer(i64::from(*value))])
        }
        Op::PushString { value } => InstructionItem::new(
            "pushstring",
            vec![Operand::Str(string_at(pool, value.as_u30()))],
        ),
        Op::PushInt { value } => InstructionItem::new(
            "pushint",
            vec![Operand::Integer(i64::from(int_at(pool, value.as_u30())))],
        ),
        Op::PushUint { value } => InstructionItem::new(
            "pushuint",
            vec![Operand::Raw(format!("{}u", uint_at(pool, value.as_u30())))],
        ),
        Op::PushDouble { value } => InstructionItem::new(
            "pushdouble",
            vec![Operand::Double(double_at(pool, value.as_u30()))],
        ),
        Op::PushNamespace { value } => InstructionItem::new(
            "pushnamespace",
            vec![Operand::Raw(namespace_text(pool, value.as_u30()))],
        ),
        _ => return None,
    };
    Some(item)
}

fn multiname_item(abc: &AbcFile, op: &Op) -> Option<InstructionItem> {
    let pool = &abc.constant_pool;
    let mn = |index: Index<Multiname>| Operand::Raw(multiname_text(pool, index.as_u30()));
    let item = match op {
        Op::GetSuper { index }
        | Op::SetSuper { index }
        | Op::GetDescendants { index }
        | Op::DeleteProperty { index }
        | Op::FindDef { index }
        | Op::FindProperty { index }
        | Op::FindPropStrict { index }
        | Op::GetLex { index }
        | Op::GetProperty { index }
        | Op::InitProperty { index }
        | Op::SetProperty { index }
        | Op::IsType { index }
        | Op::Coerce { index } => {
            let index = *index;
            InstructionItem::new(&mnemonic_of(op), vec![mn(index)])
        }
        Op::AsType { type_name } => InstructionItem::new("astype", vec![mn(*type_name)]),
        Op::CallSuper { index, num_args }
        | Op::CallProperty { index, num_args }
        | Op::CallPropLex { index, num_args }
        | Op::CallPropVoid { index, num_args }
        | Op::ConstructProp { index, num_args }
        | Op::CallSuperVoid { index, num_args } => {
            let index = *index;
            InstructionItem::new(
                &mnemonic_of(op),
                vec![mn(index), Operand::Index(u64::from(*num_args))],
            )
        }
        Op::NewClass { index } => InstructionItem::new(
            "newclass",
            vec![Operand::Raw(class_text(abc, index.as_u30()))],
        ),
        _ => return None,
    };
    Some(item)
}

pub(crate) fn insn_item(
    abc: &AbcFile,
    ins: &Insn,
    addrs: &HashSet<usize>,
    code_len: usize,
) -> InstructionItem {
    let pool = &abc.constant_pool;
    let Some(op) = &ins.op else {
        return InstructionItem::new(&format!(".byte{:02x}", ins.byte), vec![]);
    };
    if let Some(item) = branch_item(op, ins, addrs, code_len) {
        return item;
    }
    if let Some(item) = push_item(pool, op) {
        return item;
    }
    if let Some(item) = multiname_item(abc, op) {
        return item;
    }
    match op {
        Op::GetLocal { index } if *index < 4 => {
            InstructionItem::new(&format!("getlocal{index}"), vec![])
        }
        Op::SetLocal { index } if *index < 4 => {
            InstructionItem::new(&format!("setlocal{index}"), vec![])
        }
        Op::GetLocal { index } => {
            InstructionItem::new("getlocal", vec![Operand::Index(u64::from(*index))])
        }
        Op::SetLocal { index } => {
            InstructionItem::new("setlocal", vec![Operand::Index(u64::from(*index))])
        }
        Op::ConstructSuper { num_args } => {
            InstructionItem::new("constructsuper", vec![Operand::Index(u64::from(*num_args))])
        }
        Op::CallStatic { index, num_args } => InstructionItem::new(
            "callstatic",
            vec![
                Operand::Raw(format!("#{}", index.as_u30())),
                Operand::Index(u64::from(*num_args)),
            ],
        ),
        Op::CallMethod { index, num_args } => InstructionItem::new(
            "callmethod",
            vec![
                Operand::Raw(format!("#{index}")),
                Operand::Index(u64::from(*num_args)),
            ],
        ),
        Op::NewFunction { index } => InstructionItem::new(
            "newfunction",
            vec![Operand::Index(u64::from(index.as_u30()))],
        ),
        Op::NewCatch { index } => InstructionItem::new(
            "newcatch",
            vec![Operand::Raw(format!("#{}", index.as_u30()))],
        ),
        Op::Dxns { index } => {
            InstructionItem::new("dxns", vec![Operand::Str(string_at(pool, index.as_u30()))])
        }
        Op::DebugFile { file_name } => InstructionItem::new(
            "debugfile",
            vec![Operand::Str(string_at(pool, file_name.as_u30()))],
        ),
        Op::Debug {
            is_local_register,
            register_name,
            register,
            extra,
        } => InstructionItem::new(
            "debug",
            vec![Operand::Raw(format!(
                "local={is_local_register} name={:?} reg={register} extra={extra}",
                string_at(pool, register_name.as_u30())
            ))],
        ),
        Op::GetScopeObject { index } => {
            InstructionItem::new("getscopeobject", vec![Operand::Index(u64::from(*index))])
        }
        Op::Kill { index } => InstructionItem::new("kill", vec![Operand::Index(u64::from(*index))]),
        Op::HasNext2 {
            object_register,
            index_register,
        } => InstructionItem::new(
            "hasnext2",
            vec![
                Operand::Index(u64::from(*object_register)),
                Operand::Index(u64::from(*index_register)),
            ],
        ),
        Op::GetSlot { index } => {
            InstructionItem::new("getslot", vec![Operand::Index(u64::from(*index))])
        }
        Op::SetSlot { index } => {
            InstructionItem::new("setslot", vec![Operand::Index(u64::from(*index))])
        }
        other => InstructionItem::new(&mnemonic_of(other), vec![]),
    }
}
