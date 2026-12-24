// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-merge segment of `AVM2Graph.finalProcess` on
//! the IR (D3): folds a popped-object switch
//! into the preceding switch when case bodies are
//! push-int/break stubs. The legacy values/mapping
//! arrays are reconstructed from the grouped IR cases,
//! mutated exactly as upstream, then regrouped.

use crate::ir::final_process::breaks::fix_switch_end;
use crate::ir::{Expr, ExprKind, Lit, Stmt, SwitchCase};

use super::switch_helpers::{int_value_of, merge_switch_no_case, prev_loop_id_of, remove_value};

/// Flattened legacy view of a switch statement.
pub(super) struct FlatSwitch {
    pub(super) values: Vec<super::ExprRef>,
    pub(super) mapping: Vec<i32>,
    pub(super) bodies: Vec<Vec<Stmt>>,
    pub(super) additional_position: i32,
    pub(super) additional_values: Vec<super::ExprRef>,
}

impl FlatSwitch {
    fn from_stmt(stmt: &Stmt) -> Option<FlatSwitch> {
        let Stmt::Switch {
            cases,
            additional_default_position,
            additional_default_values,
            ..
        } = stmt
        else {
            return None;
        };
        let mut flat = FlatSwitch {
            values: Vec::new(),
            mapping: Vec::new(),
            bodies: Vec::new(),
            additional_position: *additional_default_position,
            additional_values: additional_default_values.clone(),
        };
        for (ci, case) in cases.iter().enumerate() {
            flat.bodies.push(case.body.clone());
            for v in &case.values {
                flat.values.push(v.clone());
                flat.mapping.push(i32::try_from(ci).unwrap_or(-1));
            }
        }
        Some(flat)
    }

    fn write_back(&self, stmt: &mut Stmt) {
        let Stmt::Switch {
            cases,
            additional_default_position,
            additional_default_values,
            ..
        } = stmt
        else {
            return;
        };
        let mut grouped: Vec<SwitchCase> = Vec::new();
        for (ci, body) in self.bodies.iter().enumerate() {
            let ci = i32::try_from(ci).unwrap_or(-1);
            let values: Vec<super::ExprRef> = self
                .values
                .iter()
                .zip(self.mapping.iter())
                .filter(|(_, m)| **m == ci)
                .map(|(v, _)| v.clone())
                .collect();
            grouped.push(SwitchCase {
                values,
                body: body.clone(),
            });
        }
        *cases = grouped;
        *additional_default_position = self.additional_position;
        additional_default_values.clone_from(&self.additional_values);
    }
}

/// Java `finalProcess` switch-merge segment (`loopi:`
/// loop over adjacent switch items).
pub fn merge_switches(list: &mut Vec<Stmt>) {
    let mut i = 1usize;
    while i < list.len() {
        let (prev, mut this) = {
            let (Some(prev), Some(this)) = (
                FlatSwitch::from_stmt(&list[i - 1]),
                FlatSwitch::from_stmt(&list[i]),
            ) else {
                i += 1;
                continue;
            };
            let this_is_pop = matches!(&list[i], Stmt::Switch { scrutinee, .. } if matches!(scrutinee.kind, ExprKind::Pop(_, _)));
            if !this_is_pop {
                i += 1;
                continue;
            }
            (prev, this)
        };
        let prev_loop_id = prev_loop_id_of(&list[i - 1]);
        // Expressions map from prev stub bodies.
        let Some(expressions_map) = merge_switch_expressions_map(&prev, &this.values, prev_loop_id)
        else {
            i += 1;
            continue;
        };

        // Additional-default relocation on this switch.
        if !merge_switch_relocate_default(&mut this, &list[i]) {
            i += 1;
            continue;
        }

        // Relocation mutations persist even on later
        // bail-outs (Java live-list mutation).
        this.write_back(&mut list[i]);

        // This switch's int expressions (live flat view).
        let Some(no_case_expressions) = merge_switch_no_case(&this, &expressions_map) else {
            i += 1;
            continue;
        };

        // Rewrite this switch cases against the map.
        merge_switch_rewrite_cases(&mut this, &expressions_map, &no_case_expressions);

        // Install: this switch takes prev's scrutinee, prev
        // is removed, then fix the merged switch end.
        this.write_back(&mut list[i]);
        let Stmt::Switch { scrutinee, .. } = &list[i - 1] else {
            i += 1;
            continue;
        };
        let prev_scrutinee = scrutinee.clone();
        if let Stmt::Switch { scrutinee, .. } = &mut list[i] {
            *scrutinee = prev_scrutinee;
        }
        list.remove(i - 1);
        i -= 1;
        fix_switch_end(&mut list[i]);
        i += 1;
    }
}

/// Expressions map from prev stub bodies of
/// [`merge_switches`]; `None` skips the pair.
fn merge_switch_expressions_map(
    prev: &FlatSwitch,
    this_values: &[super::ExprRef],
    prev_loop_id: i64,
) -> Option<Vec<(i32, super::ExprRef)>> {
    let mut expressions_map: Vec<(i32, super::ExprRef)> = Vec::new();
    for case_value in this_values {
        if matches!(case_value.kind, ExprKind::Default) {
            continue;
        }
        int_value_of(case_value)?;
    }
    for j in 0..prev.bodies.len() {
        let j_i32 = i32::try_from(j).unwrap_or(-1);
        let value_index = prev.mapping.iter().position(|m| *m == j_i32)?;
        let current_expression = prev.values[value_index].clone();
        let commands = &prev.bodies[j];
        if commands.len() > 2 {
            return None;
        }
        let mut delta = 0usize;
        if matches!(current_expression.kind, ExprKind::Default)
            && prev.bodies.len() >= 2
            && let Some(Stmt::If { cond, .. }) = commands.first()
            && matches!(cond.kind, ExprKind::Lit(Lit::Bool(false)))
        {
            delta += 1;
        }
        let is_last = j + 1 == prev.bodies.len();
        if !(is_last && commands.len() == delta + 1) {
            if commands.len() != 2 + delta {
                return None;
            }
            let Some(Stmt::Break { loop_id, .. }) = commands.get(delta + 1) else {
                return None;
            };
            if *loop_id != prev_loop_id {
                return None;
            }
        }
        let Some(Stmt::Push {
            value: Some(pushed),
            ..
        }) = commands.get(delta)
        else {
            return None;
        };
        let pushed_int = int_value_of(pushed)?;
        expressions_map.push((pushed_int, current_expression));
    }
    Some(expressions_map)
}

/// Additional-default relocation of [`merge_switches`];
/// `false` skips the pair.
fn merge_switch_relocate_default(this: &mut FlatSwitch, stmt: &Stmt) -> bool {
    let mut default_index: i32 = -1;
    for (k, case_value) in this.values.iter().enumerate() {
        if matches!(case_value.kind, ExprKind::Default) {
            default_index = i32::try_from(k).unwrap_or(-1);
            continue;
        }
        if int_value_of(case_value).is_none() {
            return false;
        }
    }
    if default_index > -1 && !this.additional_values.is_empty() && this.additional_position > -1 {
        let in_range = |pos: usize| pos < this.mapping.len() && pos < this.values.len();
        let (Some(default_pos), Some(add_pos)) = (
            usize::try_from(default_index).ok().filter(|p| in_range(*p)),
            usize::try_from(this.additional_position)
                .ok()
                .filter(|p| in_range(*p)),
        ) else {
            return false;
        };
        let mut default_body_index = this.mapping[default_pos];
        if this.additional_position != default_index {
            let previous_body_index = this.mapping[add_pos];
            let new_default_body_index = if previous_body_index > default_body_index {
                previous_body_index - 1
            } else {
                previous_body_index
            };
            let (Some(old_index), Some(new_index)) = (
                usize::try_from(default_body_index)
                    .ok()
                    .filter(|p| *p < this.bodies.len()),
                usize::try_from(new_default_body_index)
                    .ok()
                    .filter(|p| *p < this.bodies.len()),
            ) else {
                return false;
            };
            let default_body = this.bodies.remove(old_index);
            this.bodies.insert(new_index, default_body);
            for mapped in &mut this.mapping {
                let mut body_index = *mapped;
                if body_index == default_body_index {
                    body_index = new_default_body_index;
                } else {
                    if body_index > default_body_index {
                        body_index -= 1;
                    }
                    if body_index >= new_default_body_index {
                        body_index += 1;
                    }
                }
                *mapped = body_index;
            }
            let last_is_breakable = this
                .bodies
                .get(new_index)
                .and_then(|commands| commands.last())
                .is_some_and(|last_cmd| {
                    !super::super::after::is_exit_stmt(last_cmd)
                        && !matches!(last_cmd, Stmt::Break { .. } | Stmt::Continue { .. })
                });
            if last_is_breakable && let Some(body) = this.bodies.get_mut(new_index) {
                body.push(Stmt::Break {
                    label: None,
                    script_end_return: false,
                    loop_id: prev_loop_id_of(stmt),
                });
            }
            default_body_index = new_default_body_index;
        }
        this.values.remove(default_pos);
        this.mapping.remove(default_pos);
        this.values.insert(add_pos, Expr::new(ExprKind::Default));
        this.mapping.insert(add_pos, default_body_index);
        for value in this.additional_values.iter().rev() {
            this.values.insert(add_pos, value.clone());
            this.mapping.insert(add_pos, default_body_index);
        }
        // Relocation consumed the additional defaults.
        this.additional_values.clear();
        this.additional_position = -1;
    }
    true
}

/// Case rewrite of [`merge_switches`].
fn merge_switch_rewrite_cases(
    this: &mut FlatSwitch,
    expressions_map: &[(i32, super::ExprRef)],
    no_case_expressions: &[i32],
) {
    let mut k = 0usize;
    while k < this.values.len() {
        let is_default = matches!(this.values[k].kind, ExprKind::Default);
        if is_default {
            let m = this.mapping[k];
            this.values.remove(k);
            this.mapping.remove(k);
            for e in no_case_expressions {
                let Some((_, value)) = expressions_map.iter().find(|(key, _)| key == e) else {
                    continue;
                };
                let expr = value.clone();
                this.values.insert(k, expr);
                this.mapping.insert(k, m);
                k += 1;
            }
            k = k.saturating_sub(1);
            let found_elsewhere = this.mapping.contains(&m);
            if !found_elsewhere
                && let Ok(old_index) = usize::try_from(m)
                && old_index < this.bodies.len()
            {
                this.bodies.remove(old_index);
                for mapped in &mut this.mapping {
                    if *mapped > m {
                        *mapped -= 1;
                    }
                }
            }
        } else {
            let Some(cv) = int_value_of(&this.values[k]) else {
                remove_value(this, k);
                continue;
            };
            let mapped_expr = expressions_map
                .iter()
                .find(|(key, _)| *key == cv)
                .map(|(_, value)| value.clone());
            if let Some(expr) = mapped_expr {
                this.values[k] = expr;
            } else {
                remove_value(this, k);
                k = k.saturating_sub(1);
            }
        }
        k += 1;
    }
}
