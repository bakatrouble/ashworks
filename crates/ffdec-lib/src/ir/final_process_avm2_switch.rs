// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-merge segment of `AVM2Graph.finalProcess` on
//! the IR (D3): folds a popped-object switch
//! into the preceding switch when case bodies are
//! push-int/break stubs. The legacy values/mapping
//! arrays are reconstructed from the grouped IR cases,
//! mutated exactly as upstream, then regrouped.

use super::final_process_breaks::fix_switch_end;
use super::{ExprKind, Lit, Stmt};

/// Integer value of a case/push expression (Java
/// `intValue()` over integer items; IR literals).
fn int_value_of(expr: &super::ExprRef) -> Option<i32> {
    match &expr.kind {
        ExprKind::Lit(Lit::Int(v, _, _)) => Some(*v),
        _ => None,
    }
}

/// Flattened legacy view of a switch statement.
struct FlatSwitch {
    values: Vec<super::ExprRef>,
    mapping: Vec<i32>,
    bodies: Vec<Vec<Stmt>>,
    additional_position: i32,
    additional_values: Vec<super::ExprRef>,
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
        let mut grouped: Vec<super::SwitchCase> = Vec::new();
        for (ci, body) in self.bodies.iter().enumerate() {
            let ci = i32::try_from(ci).unwrap_or(-1);
            let values: Vec<super::ExprRef> = self
                .values
                .iter()
                .zip(self.mapping.iter())
                .filter(|(_, m)| **m == ci)
                .map(|(v, _)| v.clone())
                .collect();
            grouped.push(super::SwitchCase {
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
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "faithful port of the Java switch-merge segment; expect guards the just-checked switch shapes"
)]
pub fn merge_switches(list: &mut Vec<Stmt>) {
    let mut i = 1usize;
    'outer: while i < list.len() {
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
        let prev_loop_id = match &list[i - 1] {
            Stmt::Switch { loop_id, .. } => *loop_id,
            _ => unreachable!("checked above"),
        };
        // Expressions map from prev stub bodies.
        let mut expressions_map: Vec<(i32, super::ExprRef)> = Vec::new();
        for case_value in &this.values {
            if matches!(case_value.kind, ExprKind::Default) {
                continue;
            }
            if int_value_of(case_value).is_none() {
                i += 1;
                continue 'outer;
            }
        }
        for j in 0..prev.bodies.len() {
            let j_i32 = i32::try_from(j).unwrap_or(-1);
            let Some(value_index) = prev.mapping.iter().position(|m| *m == j_i32) else {
                i += 1;
                continue 'outer;
            };
            let current_expression = prev.values[value_index].clone();
            let commands = &prev.bodies[j];
            if commands.len() > 2 {
                i += 1;
                continue 'outer;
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
                    i += 1;
                    continue 'outer;
                }
                let Some(Stmt::Break { loop_id, .. }) = commands.get(delta + 1) else {
                    i += 1;
                    continue 'outer;
                };
                if *loop_id != prev_loop_id {
                    i += 1;
                    continue 'outer;
                }
            }
            let Some(Stmt::Push {
                value: Some(pushed),
                ..
            }) = commands.get(delta)
            else {
                i += 1;
                continue 'outer;
            };
            let Some(pushed_int) = int_value_of(pushed) else {
                i += 1;
                continue 'outer;
            };
            expressions_map.push((pushed_int, current_expression));
        }

        // Additional-default relocation on this switch.
        let mut default_index: i32 = -1;
        for (k, case_value) in this.values.iter().enumerate() {
            if matches!(case_value.kind, ExprKind::Default) {
                default_index = i32::try_from(k).unwrap_or(-1);
                continue;
            }
            if int_value_of(case_value).is_none() {
                i += 1;
                continue 'outer;
            }
        }
        if default_index > -1 && !this.additional_values.is_empty() && this.additional_position > -1
        {
            let default_pos = usize::try_from(default_index)
                .unwrap_or_else(|e| panic!("{}: {e:?}", "default index"));
            let mut default_body_index = this.mapping[default_pos];
            if this.additional_position != default_index {
                let previous_body_index = this.mapping[usize::try_from(this.additional_position)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", "additional default position"))];
                let old_index = usize::try_from(default_body_index)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", "default body index"));
                let default_body = this.bodies.remove(old_index);
                let new_default_body_index = if previous_body_index > default_body_index {
                    previous_body_index - 1
                } else {
                    previous_body_index
                };
                this.bodies.insert(
                    usize::try_from(new_default_body_index)
                        .unwrap_or_else(|e| panic!("{}: {e:?}", "new body index")),
                    default_body,
                );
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
                let new_index = usize::try_from(new_default_body_index)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", "new body index"));
                let last_is_breakable = this
                    .bodies
                    .get(new_index)
                    .and_then(|commands| commands.last())
                    .is_some_and(|last_cmd| {
                        !super::final_process_after::is_exit_stmt(last_cmd)
                            && !matches!(last_cmd, Stmt::Break { .. } | Stmt::Continue { .. })
                    });
                if last_is_breakable {
                    this.bodies[new_index].push(Stmt::Break {
                        label: None,
                        script_end_return: false,
                        loop_id: prev_loop_id_of(&list[i]),
                    });
                }
                default_body_index = new_default_body_index;
            }
            this.values.remove(default_pos);
            this.mapping.remove(default_pos);
            let add_pos = usize::try_from(this.additional_position)
                .unwrap_or_else(|e| panic!("{}: {e:?}", "additional default position"));
            this.values
                .insert(add_pos, super::Expr::new(ExprKind::Default));
            this.mapping.insert(add_pos, default_body_index);
            for value in this.additional_values.iter().rev() {
                this.values.insert(add_pos, value.clone());
                this.mapping.insert(add_pos, default_body_index);
            }
            // Relocation consumed the additional defaults.
            this.additional_values.clear();
            this.additional_position = -1;
        }

        // Relocation mutations persist even on later
        // bail-outs (Java live-list mutation).
        this.write_back(&mut list[i]);

        // This switch's int expressions (live flat view).
        let mut this_expressions: Vec<i32> = Vec::new();
        for case_value in &this.values {
            if matches!(case_value.kind, ExprKind::Default) {
                continue;
            }
            let Some(cv) = int_value_of(case_value) else {
                i += 1;
                continue 'outer;
            };
            this_expressions.push(cv);
        }
        let mut no_case_expressions: Vec<i32> = expressions_map
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| !this_expressions.contains(key))
            .collect();
        no_case_expressions.sort_unstable();

        // Rewrite this switch cases against the map.
        let mut k = 0usize;
        while k < this.values.len() {
            let is_default = matches!(this.values[k].kind, ExprKind::Default);
            if is_default {
                let m = this.mapping[k];
                this.values.remove(k);
                this.mapping.remove(k);
                for e in &no_case_expressions {
                    let expr = expressions_map
                        .iter()
                        .find(|(key, _)| key == e)
                        .map_or_else(
                            || panic!("{}", "expression mapped"),
                            |(_, value)| value.clone(),
                        );
                    this.values.insert(k, expr);
                    this.mapping.insert(k, m);
                    k += 1;
                }
                k = k.saturating_sub(1);
                let found_elsewhere = this.mapping.contains(&m);
                if !found_elsewhere {
                    this.bodies.remove(
                        usize::try_from(m)
                            .unwrap_or_else(|e| panic!("{}: {e:?}", "case body index")),
                    );
                    for mapped in &mut this.mapping {
                        if *mapped > m {
                            *mapped -= 1;
                        }
                    }
                }
            } else {
                let cv =
                    int_value_of(&this.values[k]).unwrap_or_else(|| panic!("{}", "int case value"));
                let mapped_expr = expressions_map
                    .iter()
                    .find(|(key, _)| *key == cv)
                    .map(|(_, value)| value.clone());
                if let Some(expr) = mapped_expr {
                    this.values[k] = expr;
                } else {
                    remove_value(&mut this, k);
                    k = k.saturating_sub(1);
                }
            }
            k += 1;
        }

        // Install: this switch takes prev's scrutinee, prev
        // is removed, then fix the merged switch end.
        this.write_back(&mut list[i]);
        let prev_scrutinee = match &list[i - 1] {
            Stmt::Switch { scrutinee, .. } => scrutinee.clone(),
            _ => unreachable!("checked above"),
        };
        if let Stmt::Switch { scrutinee, .. } = &mut list[i] {
            *scrutinee = prev_scrutinee;
        }
        list.remove(i - 1);
        i -= 1;
        fix_switch_end(&mut list[i]);
        i += 1;
    }
}

fn prev_loop_id_of(stmt: &Stmt) -> i64 {
    match stmt {
        Stmt::Switch { loop_id, .. } => *loop_id,
        _ => 0,
    }
}

/// Java `SwitchItem.removeValue`.
fn remove_value(flat: &mut FlatSwitch, index: usize) {
    let m = flat.mapping[index];
    flat.values.remove(index);
    flat.mapping.remove(index);
    if flat.mapping.contains(&m) {
        return;
    }
    flat.bodies.remove(
        usize::try_from(m).unwrap_or_else(|e| panic!("{}: {e:?}", "values mapping case index")),
    );
    for mapped in &mut flat.mapping {
        if *mapped > m {
            *mapped -= 1;
        }
    }
}
