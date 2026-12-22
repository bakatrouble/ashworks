// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/pcode/ASMParser.java`:
//! the ActionScript 1-2 pcode parser driver (`parseAction`
//! dispatch in `dispatch`, per-action FlasmLexer
//! constructors in `field_ctors`/`complex_ctors`).
//!
//! Documented deviations:
//! - Container/size validation via `Action.getBytes`
//!   (`ValueTooLargeException` -> "Action is too large" /
//!   "Action container is too large",
//!   `ASMParser.java:395-398,410,478,503`) is deferred
//!   with the byte-serialization slice (sibling action
//!   model); `updateLength` via `content_bytes_length`
//!   stands in, as in the reader.
//! - Java `lineMap` is keyed by action identity; the port
//!   keys by list index (only ASMParser's own jump-error
//!   line reporting consumes it).
//! - The SEVERE log lines for unresolved/out-of-range
//!   jumps when `throwOnError` is false are dropped (no
//!   logger port), as in other slices; the control flow
//!   (offset still set / not found) matches Java.
//! - `ActionDeobfuscateJump` (a Java `ActionJump`
//!   subclass) resolves through its wrapped jump here.

use std::collections::HashMap;

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::special::{ActionDeobfuscateJump, ActionEnd, ActionNop};
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_source_item_container::{is_container_action, parse_division_for_action};

use super::action_parse_exception::ActionParseException;
use super::asm_parsed_symbol::ASMParsedSymbol;
use super::flasm_lexer::FlasmLexer;
use super::label::Label;

pub mod complex_ctors;
pub mod dispatch;
pub mod field_ctors;
pub mod swf_profile;

pub use swf_profile::SwfProfile;

/// ActionScript 1-2 pcode parser (Java `ASMParser`, all
/// entry points static).
pub struct ASMParser;

impl ASMParser {
    /// First pass over the source (Java
    /// `parseAllActions`, `ASMParser.java:382-420`):
    /// parses with an empty constant pool to collect any
    /// `ConstantPool` actions; labels/comments/EOLs are
    /// ignored by falling through the loop.
    fn parse_all_actions(
        lexer: &mut FlasmLexer,
        version: i32,
        charset: &str,
        profile: Option<&dyn SwfProfile>,
    ) -> Result<Vec<Box<dyn Action>>, ActionParseException> {
        let mut list: Vec<Box<dyn Action>> = Vec::new();
        let mut containers: Vec<usize> = Vec::new();
        let empty_pool: Vec<String> = Vec::new();
        loop {
            let symb = lexer.lex()?;
            if symb.typ == ASMParsedSymbol::TYPE_BLOCK_END {
                let Some(&top) = containers.last() else {
                    return Err(ActionParseException::new(
                        "Block end without start",
                        lexer.yyline(),
                    ));
                };
                if !parse_division_for_action(&mut *list[top], 0, lexer) {
                    containers.pop();
                }
            } else if symb.typ == ASMParsedSymbol::TYPE_INSTRUCTION_NAME {
                let instruction_name = symb.as_str().unwrap_or_default().to_string();
                let action = dispatch::parse_action(
                    &instruction_name,
                    lexer,
                    &empty_pool,
                    version,
                    charset,
                    profile,
                )?;
                if is_container_action(&*action) {
                    containers.push(list.len());
                }
                list.push(action);
            } else if symb.typ == ASMParsedSymbol::TYPE_EOF {
                return Ok(list);
            }
            // Java's second BLOCK_END/EOF branch is
            // unreachable for BLOCK_END (handled above);
            // LABEL/COMMENT/EOL tokens fall through.
        }
    }

    /// Full parse with out-params (Java
    /// `parse(ignoreNops, labels, lineMap, address, lexer,
    /// constantPool, version, charset, profile)`,
    /// `ASMParser.java:437-518`).
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub fn parse_with_labels(
        ignore_nops: bool,
        labels: &mut Vec<Label>,
        line_map: &mut HashMap<usize, i32>,
        address: i64,
        lexer: &mut FlasmLexer,
        constant_pool: &[String],
        version: i32,
        charset: &str,
        profile: Option<&dyn SwfProfile>,
    ) -> Result<ActionList, ActionParseException> {
        let mut list = ActionList::new(charset, version);
        let mut containers: Vec<usize> = Vec::new();
        let mut address = address;

        if !constant_pool.is_empty() {
            let mut cpool = ActionConstantPool::new(constant_pool.to_vec(), charset);
            cpool.set_address(address);
            address += i64::from(cpool.get_total_action_length());
            list.actions.push(Box::new(cpool));
        }

        loop {
            let symb = lexer.lex()?;
            match symb.typ {
                ASMParsedSymbol::TYPE_LABEL => {
                    labels.push(Label::new(symb.as_str().unwrap_or_default(), address));
                }
                ASMParsedSymbol::TYPE_COMMENT => {
                    if !list.actions.is_empty() {
                        let comment = symb.as_str().unwrap_or_default().to_string();
                        let tail_index = list.actions.len() - 1;
                        if let Some(if_action) = list.actions[tail_index]
                            .as_any_mut()
                            .downcast_mut::<ActionIf>()
                        {
                            if comment == "compileTimeJump" {
                                if_action.ignore_used = false;
                            } else if comment == "compileTimeIgnore" {
                                if_action.jump_used = false;
                            }
                        }
                    }
                }
                ASMParsedSymbol::TYPE_BLOCK_END => {
                    let Some(&top) = containers.last() else {
                        return Err(ActionParseException::new(
                            "Block end without start",
                            lexer.yyline(),
                        ));
                    };
                    let container_address = list.actions[top].get_address();
                    if !parse_division_for_action(
                        &mut *list.actions[top],
                        address - container_address,
                        lexer,
                    ) {
                        containers.pop();
                    }
                }
                ASMParsedSymbol::TYPE_INSTRUCTION_NAME => {
                    let instruction_name = symb.as_str().unwrap_or_default().to_string();
                    let mut action = dispatch::parse_action(
                        &instruction_name,
                        lexer,
                        constant_pool,
                        version,
                        charset,
                        profile,
                    )?;
                    let is_nop = action.as_any().downcast_ref::<ActionNop>().is_some();
                    if ignore_nops && is_nop {
                        continue;
                    }
                    if action
                        .as_any()
                        .downcast_ref::<ActionConstantPool>()
                        .is_some()
                    {
                        continue;
                    }
                    if is_nop {
                        action.set_address(address);
                        address += 1;
                    } else {
                        action.set_address(address);
                        address += i64::from(action.get_total_action_length());
                    }
                    let is_container = is_container_action(&*action);
                    let index = list.actions.len();
                    list.actions.push(action);
                    if is_container {
                        containers.push(index);
                    }
                    let line = i32::try_from(lexer.yyline()).unwrap_or(i32::MAX);
                    line_map.insert(index, line);
                }
                ASMParsedSymbol::TYPE_EOL => {}
                ASMParsedSymbol::TYPE_EOF => return Ok(list),
                other => {
                    return Err(ActionParseException::new(
                        format!(
                            "Label or Instruction name expected, found:{} {}",
                            other,
                            symb.value.java_to_string()
                        ),
                        lexer.yyline(),
                    ));
                }
            }
        }
    }

    /// Parses ActionScript 1-2 pcode source (Java
    /// `parse(address, ignoreNops, source, version,
    /// throwOnError, charset, profile)`,
    /// `ASMParser.java:533-631`): two passes (collect the
    /// constant pool, then parse with it), Jump/If label
    /// resolution, trailing `End` appended when missing.
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    pub fn parse(
        address: i64,
        ignore_nops: bool,
        source: &str,
        version: i32,
        throw_on_error: bool,
        charset: &str,
        profile: Option<&dyn SwfProfile>,
    ) -> Result<ActionList, ActionParseException> {
        let mut lexer = FlasmLexer::with_input(source);
        let first_pass = Self::parse_all_actions(&mut lexer, version, charset, profile)?;

        let mut constant_pool: Vec<String> = Vec::new();
        for action in &first_pass {
            if let Some(cpool) = action.as_any().downcast_ref::<ActionConstantPool>() {
                constant_pool.extend(cpool.constant_pool.iter().cloned());
            }
        }

        let mut lexer = FlasmLexer::with_input(source);
        let mut labels: Vec<Label> = Vec::new();
        let mut line_map: HashMap<usize, i32> = HashMap::new();
        let mut ret = Self::parse_with_labels(
            ignore_nops,
            &mut labels,
            &mut line_map,
            address,
            &mut lexer,
            &constant_pool,
            version,
            charset,
            profile,
        )?;

        for index in 0..ret.actions.len() {
            // Java instanceof ActionJump (incl. the
            // DeobfuscateJump subclass) / ActionIf scan.
            #[derive(PartialEq)]
            enum JumpKind {
                Jump,
                If,
            }
            let (kind, identifier, link_address, total_length) = {
                let action: &dyn Action = &*ret.actions[index];
                if let Some(jump) = action.as_any().downcast_ref::<ActionJump>() {
                    (
                        JumpKind::Jump,
                        jump.identifier.clone(),
                        action.get_address(),
                        action.get_total_action_length(),
                    )
                } else if let Some(deobf) = action.as_any().downcast_ref::<ActionDeobfuscateJump>()
                {
                    (
                        JumpKind::Jump,
                        deobf.jump.identifier.clone(),
                        action.get_address(),
                        action.get_total_action_length(),
                    )
                } else if let Some(if_action) = action.as_any().downcast_ref::<ActionIf>() {
                    (
                        JumpKind::If,
                        if_action.identifier.clone(),
                        action.get_address(),
                        action.get_total_action_length(),
                    )
                } else {
                    continue;
                }
            };

            let line_of = |line_map: &HashMap<usize, i32>| -> i64 {
                i64::from(line_map.get(&index).copied().unwrap_or(-1))
            };
            let mut found = false;
            if let Some(identifier_name) = &identifier {
                for label in &labels {
                    if identifier_name != &label.name {
                        continue;
                    }
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "(int) cast of the label offset"
                    )]
                    let offset = (label.address - (link_address + i64::from(total_length))) as i32;
                    if !(-0x8000..=0x7FFF).contains(&offset) {
                        let kind_name = if kind == JumpKind::Jump {
                            "ActionJump"
                        } else {
                            "ActionIf"
                        };
                        let message = format!(
                            "{kind_name} offset is too large. offset: {offset}, jump action addr: ofs{}, target label: {}",
                            format_address(link_address),
                            label.name
                        );
                        if throw_on_error {
                            return Err(ActionParseException::new(message, line_of(&line_map)));
                        }
                        // Java logs SEVERE here when not
                        // throwing (dropped, see module doc).
                    }
                    // setJumpOffset (also when out of range
                    // and not throwing, as upstream).
                    let action: &mut dyn Action = &mut *ret.actions[index];
                    if let Some(jump) = action.as_any_mut().downcast_mut::<ActionJump>() {
                        jump.set_jump_offset(offset);
                    } else if let Some(deobf) =
                        action.as_any_mut().downcast_mut::<ActionDeobfuscateJump>()
                    {
                        deobf.jump.set_jump_offset(offset);
                    } else if let Some(if_action) = action.as_any_mut().downcast_mut::<ActionIf>() {
                        if_action.set_jump_offset(offset);
                    }
                    found = true;
                    break;
                }
            }
            if !found {
                let message = format!(
                    "TARGET NOT FOUND - identifier:{} addr: ofs{}",
                    identifier.as_deref().unwrap_or("null"),
                    format_address(link_address)
                );
                if throw_on_error {
                    return Err(ActionParseException::new(message, line_of(&line_map)));
                }
            }
        }

        let needs_end = ret.actions.is_empty()
            || ret
                .actions
                .last()
                .is_none_or(|last| last.as_any().downcast_ref::<ActionEnd>().is_none());
        if needs_end {
            ret.actions.push(Box::new(ActionEnd::new()));
        }

        Ok(ret)
    }
}
