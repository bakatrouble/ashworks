// SPDX-License-Identifier: LGPL-3.0-or-later
//! Heuristic naming walk (split of
//! `heuristic_names` for the layout limit).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use super::{
    construct_type_name, counter_name, following_setlocal, getlocal_reg, multiname_name,
    mutated_local_reg, name_at, pushed_int, returned_regs, setlocal_reg, type_base_name,
};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

/// Heuristic naming walk state.
pub(super) struct HeuristicWalk<'a, S: std::hash::BuildHasher> {
    pub(super) abc: &'a Rc<Abc>,
    pub(super) instructions: &'a [Avm2Instruction],
    pub(super) existing: &'a HashMap<i32, String, S>,
    pub(super) reserved: HashSet<String>,
    pub(super) assigned: HashMap<i32, String>,
}

impl<S: std::hash::BuildHasher> HeuristicWalk<'_, S> {
    /// Claims a candidate name, suffixing on collision.
    pub(super) fn claim(&mut self, candidate: &str) -> String {
        if !self.reserved.contains(candidate) {
            self.reserved.insert(candidate.to_string());
            return candidate.to_string();
        }
        let mut suffix = 2u32;
        loop {
            let numbered = format!("{candidate}{suffix}");
            if !self.reserved.contains(&numbered) {
                self.reserved.insert(numbered.clone());
                return numbered;
            }
            suffix += 1;
        }
    }

    /// Assigns a name to a register when unclaimed.
    pub(super) fn assign(&mut self, reg: i32, candidate: &str) {
        if reg <= 0 || self.assigned.contains_key(&reg) || self.existing.contains_key(&reg) {
            return;
        }
        let name = self.claim(candidate);
        self.assigned.insert(reg, name);
    }

    /// Rule 1: event-handler first parameter.
    pub(super) fn event_param_hint(&mut self, body: &MethodBody) {
        // 1. Event-handler first parameter.
        let method = self
            .abc
            .methods
            .get(usize::try_from(body.method).unwrap_or(usize::MAX));
        if let Some(method) = method
            && let Some(&param_type) = method.params.first()
            && param_type != 0
            && let Some(type_name) = multiname_name(self.abc, param_type)
        {
            let segment = type_name
                .rsplit("::")
                .next()
                .unwrap_or(&type_name)
                .rsplit('.')
                .next()
                .unwrap_or(&type_name);
            let synthetic = !self.existing.contains_key(&1)
                || self.existing.get(&1).is_some_and(|name| name == "param1");
            if synthetic && (segment == "Event" || segment.ends_with("Event")) {
                let name = self.claim("event");
                self.assigned.insert(1, name);
            }
        }
    }

    /// Rule 2: loop counters.
    pub(super) fn loop_counter_hints(&mut self) {
        // 2. Loop counters: constant-0 init (in
        // instruction order) + in-place mutation or
        // the getlocal/+1/setlocal idiom.
        let mut mutated: HashSet<i32> = HashSet::new();
        for ins in self.instructions {
            if let Some(reg) = mutated_local_reg(ins) {
                mutated.insert(reg);
            }
        }
        for window in self.instructions.windows(4) {
            if let (Some(reg), Some(1)) =
                (getlocal_reg(&window[0]), pushed_int(self.abc, &window[1]))
                && window[2].definition.name == "add"
                && setlocal_reg(&window[3]) == Some(reg)
            {
                mutated.insert(reg);
            }
        }
        let mut counter_regs: Vec<i32> = Vec::new();
        for (index, ins) in self.instructions.iter().enumerate() {
            if pushed_int(self.abc, ins) == Some(0)
                && let Some(reg) = following_setlocal(self.instructions, index)
                && reg > 0
                && mutated.contains(&reg)
                && !counter_regs.contains(&reg)
            {
                counter_regs.push(reg);
            }
        }
        for (index, &reg) in counter_regs.iter().enumerate() {
            let candidate = counter_name(index);
            self.assign(reg, &candidate);
        }
    }

    /// Rule 3: length assignments -> count.
    pub(super) fn length_hints(&mut self) {
        // 3. Length assignments -> count.
        for (index, ins) in self.instructions.iter().enumerate() {
            if ins.definition.name == "getproperty"
                && let Some(&operand) = ins.operands.first()
                && operand > 0
                && name_at(self.abc, operand).as_deref() == Some("length")
                && let Some(reg) = following_setlocal(self.instructions, index)
            {
                self.assign(reg, "count");
            }
        }
    }

    /// Rule 4: type-based definitions.
    pub(super) fn type_hints(&mut self, body: &MethodBody) {
        // 4. Type-based definitions.
        for (index, ins) in self.instructions.iter().enumerate() {
            let type_name: Option<String> = match ins.definition.name {
                "constructprop" => ins
                    .operands
                    .first()
                    .copied()
                    .filter(|operand| *operand > 0)
                    .and_then(|operand| name_at(self.abc, operand)),
                "construct" => construct_type_name(self.abc, self.instructions, index),
                "coerce" | "astype" => ins
                    .operands
                    .first()
                    .copied()
                    .filter(|operand| *operand > 0)
                    .and_then(|operand| name_at(self.abc, operand)),
                "coerce_b" => Some("Boolean".to_string()),
                "coerce_d" => Some("Number".to_string()),
                "coerce_i" => Some("int".to_string()),
                "coerce_o" => Some("Object".to_string()),
                "coerce_s" => Some("String".to_string()),
                "coerce_u" => Some("uint".to_string()),
                "newcatch" => ins
                    .operands
                    .first()
                    .copied()
                    .filter(|operand| *operand >= 0)
                    .and_then(|operand| usize::try_from(operand).ok())
                    .and_then(|idx| body.exceptions.get(idx))
                    .and_then(|entry| multiname_name(self.abc, entry.type_name)),
                _ => None,
            };
            if let Some(type_name) = type_name
                && let Some(candidate) = type_base_name(&type_name)
                && let Some(reg) = following_setlocal(self.instructions, index)
            {
                self.assign(reg, &candidate);
            }
        }
    }

    /// Rule 5: returned variable -> result.
    pub(super) fn returned_hints(&mut self) {
        // 5. Returned variable -> result (last
        // resort: rules above already claimed the
        // register when more specific evidence won).
        for reg in returned_regs(self.instructions) {
            self.assign(reg, "result");
        }
    }
}
