// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-5b tests: ASM source export
//! (`toStringNoAddress` params + `toASMSource`).

use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;

use crate::avm2_property_fixture::make_abc;

#[test]
fn asm_source_straight_line() {
    let bytes = [
        u8::try_from(op::PushByte).unwrap_or(0),
        5,
        u8::try_from(op::SetLocal1).unwrap_or(0),
        u8::try_from(op::ReturnVoid).unwrap_or(0),
    ];
    let code = Avm2Code::from_code_bytes(&bytes, None);
    let source = code.to_asm_source(&Rc::new(make_abc()));
    assert!(source.contains("code"), "code header: {source}");
    assert!(source.contains("pushbyte 5"), "pushbyte rendered: {source}");
    assert!(source.contains("setlocal1"), "setlocal rendered: {source}");
    assert!(source.contains("returnvoid"), "return rendered: {source}");
    assert!(source.contains("end ; code"), "code footer: {source}");
}

#[test]
fn asm_params_multiname_rendering() {
    let constants = Avm2ConstantPool::new(Rc::new(make_abc()));
    let ins = Avm2Instruction::new_with_code(0, op::GetProperty, vec![1]);
    let rendered = ins.to_string_no_address(&constants, &[]);
    assert!(
        rendered.starts_with("getproperty QName("),
        "multiname operand rendered: {rendered}"
    );
    assert!(rendered.contains("\"myProp\""), "name rendered: {rendered}");
    assert!(
        rendered.contains("PackageNamespace(\"com.example\")"),
        "namespace rendered: {rendered}"
    );
}

#[test]
fn asm_lookupswitch_params() {
    let constants = Avm2ConstantPool::new(Rc::new(make_abc()));
    let ins = Avm2Instruction::new_with_code(0, op::LookupSwitch, vec![11, 1, 11, 11]);
    let rendered = ins.to_string_no_address(&constants, &[]);
    assert!(
        rendered.contains("ofs"),
        "case offsets rendered: {rendered}"
    );
    assert!(rendered.contains('['), "case list rendered: {rendered}");
}

#[test]
fn asm_string_operand_escaping() {
    let constants = Avm2ConstantPool::new(Rc::new(make_abc()));
    // pushstring 1 -> "myProp" from the fixture pool.
    let ins = Avm2Instruction::new_with_code(0, op::PushString, vec![1]);
    let rendered = ins.to_string_no_address(&constants, &[]);
    assert!(
        rendered.contains("\"myProp\""),
        "string operand quoted: {rendered}"
    );
}
