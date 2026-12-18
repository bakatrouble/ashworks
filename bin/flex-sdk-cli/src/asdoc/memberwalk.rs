//! Member-chain resolution against the universe tables:
//! walks one selector chain from its receiver type key,
//! advancing through declared member return types. Sealed
//! (checked) receivers report missing members; dynamic or
//! open receivers stop silently but still advance through
//! found members (probed: `array.push(1).nosuch` reports at
//! `uint`, `object.toString().nosuch` does not report).

use crate::asdoc::builtins::vector_elem;
use crate::asdoc::surface::{MemberCheck, MemberRoot};
use crate::asdoc::universe::{MemberInfo, MemberKind, Universe, key_display};

impl<S: std::hash::BuildHasher> Universe<'_, S> {
    pub(crate) fn resolve_member_check(
        &mut self,
        check: &MemberCheck,
        fallback: &[(usize, String)],
    ) -> Vec<(usize, String)> {
        match &check.root {
            MemberRoot::This(owner) => {
                if check.display_class {
                    // Field initializers: `this` has static type
                    // Class (probed) — only statics are reachable;
                    // instance members report through Class.
                    return self.walk_chain(owner.clone(), "Class".to_string(), true, check);
                }
                let display = key_display(owner);
                self.walk_chain(owner.clone(), display, false, check)
            }
            MemberRoot::Typed(candidates) => {
                let Some(key) = self.key_from_candidates(candidates) else {
                    return Vec::new();
                };
                let display = key_display(&key);
                self.walk_chain(key, display, false, check)
            }
            MemberRoot::FunctionCall(candidates) => {
                for candidate in candidates {
                    let Some(ret) = self.pkg_func_returns.get(candidate).cloned() else {
                        continue;
                    };
                    let package = candidate.rsplit_once('.').map_or("", |(pkg, _)| pkg);
                    let Some(key) = self.key_from_token(&ret, package, &[]) else {
                        return Vec::new();
                    };
                    let display = key_display(&key);
                    return self.walk_chain(key, display, false, check);
                }
                fallback.to_vec()
            }
            MemberRoot::TypeName(name, simple_candidates) => {
                self.resolve_type_name(name, simple_candidates, check, fallback)
            }
        }
    }

    fn resolve_type_name(
        &mut self,
        name: &str,
        simple_candidates: &[String],
        check: &MemberCheck,
        fallback: &[(usize, String)],
    ) -> Vec<(usize, String)> {
        if let Some(key) = self.key_from_candidates(simple_candidates) {
            return self.walk_chain(key, "Class".to_string(), true, check);
        }
        // Dotted type-name prefixes (`p.Known.K`).
        let mut segments: Vec<&str> = vec![name];
        for (member, _, _) in &check.chain {
            if !member.is_empty() {
                segments.push(member);
            }
        }
        let mut swc_hit = simple_candidates
            .iter()
            .any(|candidate| self.swc.contains(candidate));
        for k in 2..=segments.len() {
            let joined = segments[..k].join(".");
            if self.infos.contains_key(&joined) {
                let sub = MemberCheck {
                    root: check.root.clone(),
                    chain: check.chain[k - 1..].to_vec(),
                    display_class: check.display_class,
                };
                return self.walk_chain(joined, "Class".to_string(), true, &sub);
            }
            if let Some(key) = self.key_from_candidates(std::slice::from_ref(&joined)) {
                let sub = MemberCheck {
                    root: check.root.clone(),
                    chain: check.chain[k - 1..].to_vec(),
                    display_class: check.display_class,
                };
                return self.walk_chain(key, "Class".to_string(), true, &sub);
            }
            if self.swc.contains(&joined) {
                swc_hit = true;
            }
        }
        if swc_hit
            || simple_candidates
                .iter()
                .any(|candidate| self.pkg_members.contains(candidate))
        {
            return Vec::new();
        }
        fallback.to_vec()
    }

    /// Walk a selector chain; `static_first` resolves the
    /// first selector against the type's own statics only
    /// (type-name receivers, static type `Class`).
    fn walk_chain(
        &mut self,
        start_key: String,
        first_display: String,
        static_first: bool,
        check: &MemberCheck,
    ) -> Vec<(usize, String)> {
        let mut key = start_key;
        let mut display = first_display;
        let (mut table, mut open) = self.instance_table(&key);
        let mut checked = self.key_checked(&key, open);
        for (index, (name, offset, called)) in check.chain.iter().enumerate() {
            if name.is_empty() {
                // Computed step: only `Vector.<T>[e]` advances
                // (to the element type); everything else is `*`.
                let Some(elem) = vector_elem(&key).map(str::to_string) else {
                    return Vec::new();
                };
                key = elem;
                display = key_display(&key);
                (table, open) = self.instance_table(&key);
                checked = self.key_checked(&key, open);
                continue;
            }
            let first_static = index == 0 && static_first;
            let class_special = key == "Class" && !first_static;
            if class_special && *called {
                return vec![(
                    *offset,
                    format!("Call to a possibly undefined method {name}."),
                )];
            }
            let found = if first_static {
                // Every class frame carries a synthetic
                // `prototype` get slot (`ClassBuilder.java:79-93`),
                // except `Class` itself; its type is `*`.
                if name == "prototype" && key != "Class" {
                    self.own_statics(&key)
                        .get(name)
                        .cloned()
                        .or(Some(MemberInfo {
                            ty: Some("*".to_string()),
                            kind: MemberKind::Getter,
                            is_static: true,
                            is_private: false,
                        }))
                } else {
                    self.own_statics(&key).get(name).cloned()
                }
            } else if class_special {
                // Class values expose the class-frame slots
                // (`length`) plus instance traits (`prototype`).
                self.own_statics(&key)
                    .get(name)
                    .cloned()
                    .or_else(|| table.get(name).cloned())
            } else {
                table.get(name).cloned()
            };
            let Some(member) = found else {
                // Type-name receivers resolve against the class
                // frame (a `TypeValue`, never dynamic), so the
                // first static step is always checked.
                if class_special || (!checked && !first_static) {
                    return Vec::new();
                }
                let body = if *called {
                    format!(
                        "Call to a possibly undefined method {name} through a reference with static type {display}."
                    )
                } else {
                    format!(
                        "Access of possibly undefined property {name} through a reference with static type {display}."
                    )
                };
                return vec![(*offset, body)];
            };
            if *called && !member.callable() {
                return vec![(
                    *offset,
                    format!(
                        "Attempted access of inaccessible method {name} through a reference with static type {display}."
                    ),
                )];
            }
            if !*called && member.kind == MemberKind::Setter {
                return vec![(
                    *offset,
                    format!(
                        "Attempted access of inaccessible property {name} through a reference with static type {display}."
                    ),
                )];
            }
            if index + 1 == check.chain.len() {
                return Vec::new();
            }
            let Some(next) = self.advance(&key, &member, *called) else {
                return Vec::new();
            };
            key = next;
            display = key_display(&key);
            (table, open) = self.instance_table(&key);
            checked = self.key_checked(&key, open);
        }
        Vec::new()
    }

    /// Next type key after reading member `member` on `key`.
    /// A method value that is not called has type `Function`
    /// (probed: `s.charAt.nosuch` reports through `Function`);
    /// a called method advances through its return type.
    fn advance(&self, key: &str, member: &MemberInfo, called: bool) -> Option<String> {
        if member.kind == MemberKind::Method && !called {
            return Some("Function".to_string());
        }
        let ty_token = member.ty.as_deref()?;
        let (package, imports) = self.context_of(key);
        self.key_from_token(ty_token, &package, &imports)
    }
}
