// SPDX-License-Identifier: LGPL-3.0-or-later
//! `calculateDebugFileLine` split of `AVM2Code` (see the
//! `avm2_code` module doc).

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use super::super::avm2_constant_pool::Avm2ConstantPool;
use super::super::instructions::avm2_instruction::Avm2Instruction;
use super::super::instructions::avm2_instructions;
use super::{adr2pos_of, pos2adr_of};

/// Debug file/line walk window (Java
/// `DebugFileLineWindow`).
struct DebugFileLineWindow {
    debug_file: Option<String>,
    debug_line: i32,
    pos: i32,
    seen: Rc<RefCell<HashSet<i32>>>,
    seen_methods: Rc<RefCell<HashSet<i32>>>,
}

/// Calculates debug file/line info on instructions
/// (Java `calculateDebugFileLine`); the queued windows
/// share `seen`/`seenMethods` sets exactly as in Java.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn calculate_debug_file_line(code: &mut [Avm2Instruction], abc: &Rc<Abc>) {
    let constants = Avm2ConstantPool::new(abc.clone());
    let mut queue: VecDeque<DebugFileLineWindow> = VecDeque::new();
    queue.push_back(DebugFileLineWindow {
        debug_file: None,
        debug_line: 0,
        pos: 0,
        seen: Rc::new(RefCell::new(HashSet::new())),
        seen_methods: Rc::new(RefCell::new(HashSet::new())),
    });
    while let Some(window) = queue.pop_front() {
        let mut pos = window.pos;
        let mut debug_file = window.debug_file.clone();
        let mut debug_line = window.debug_line;
        let seen = window.seen.clone();
        let seen_methods = window.seen_methods.clone();
        let size = i32::try_from(code.len()).unwrap_or(i32::MAX);
        'window: while pos < size {
            let index = usize::try_from(pos).unwrap_or(0);
            let (def_code, if_type, first_operand) = {
                let ins = &code[index];
                (
                    ins.definition.code,
                    ins.definition.if_type,
                    ins.operands.first().copied().unwrap_or(0),
                )
            };
            if seen.borrow().contains(&pos) {
                break 'window;
            }
            seen.borrow_mut().insert(pos);
            if def_code == avm2_instructions::DebugFile {
                debug_file = Some(constants.get_string(first_operand));
            }
            if def_code == avm2_instructions::DebugLine {
                debug_line = first_operand;
            }
            code[index].set_file_line(debug_file.clone(), debug_line);
            if def_code == avm2_instructions::NewFunction
                && index + 1 < code.len()
                && code[index + 1].definition.code != avm2_instructions::Pop
                && !seen_methods.borrow().contains(&first_operand)
                && abc
                    .bodies
                    .iter()
                    .any(|body| body.method.cast_signed() == first_operand)
            {
                seen_methods.borrow_mut().insert(first_operand);
                queue.push_back(DebugFileLineWindow {
                    debug_file: debug_file.clone(),
                    debug_line,
                    pos: 0,
                    seen: Rc::new(RefCell::new(HashSet::new())),
                    seen_methods: seen_methods.clone(),
                });
            }
            if def_code == avm2_instructions::ReturnValue
                || def_code == avm2_instructions::ReturnVoid
            {
                break 'window;
            }
            if def_code == avm2_instructions::Jump {
                let target = code[index].get_target_address();
                match adr2pos_of(code, target) {
                    Ok(new_pos) => {
                        pos = new_pos;
                        continue 'window;
                    }
                    Err(_) => break 'window,
                }
            } else if if_type {
                let target = code[index].get_target_address();
                if let Ok(new_pos) = adr2pos_of(code, target) {
                    queue.push_back(DebugFileLineWindow {
                        debug_file: debug_file.clone(),
                        debug_line,
                        pos: new_pos,
                        seen: seen.clone(),
                        seen_methods: seen_methods.clone(),
                    });
                } else {
                    break 'window;
                }
            }
            if def_code == avm2_instructions::LookupSwitch {
                let base = pos2adr_of(code, pos);
                let operands = code[index].operands.clone();
                for (operand_index, operand) in operands.iter().enumerate() {
                    if operand_index == 1 {
                        continue;
                    }
                    match adr2pos_of(code, base + i64::from(*operand)) {
                        Ok(new_pos) => {
                            queue.push_back(DebugFileLineWindow {
                                debug_file: debug_file.clone(),
                                debug_line,
                                pos: new_pos,
                                seen: seen.clone(),
                                seen_methods: seen_methods.clone(),
                            });
                        }
                        Err(_) => break,
                    }
                }
            }
            pos += 1;
        }
    }
}
