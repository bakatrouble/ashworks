//! Codegen helper: builder.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/builder.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

use crate::pcode::{Action, Actions, PushValue};

#[derive(Debug)]
pub(crate) struct CodeBuilder {
    actions: Actions,
    stack_size: u32,
}

impl CodeBuilder {
    pub fn new() -> Self {
        Self {
            actions: Actions::empty(),
            stack_size: 0,
        }
    }

    pub fn into_actions(self) -> Actions {
        self.actions
    }

    pub fn stack_size(&self) -> u32 {
        self.stack_size
    }

    pub fn truncate_stack(&mut self, stack_size: u32) {
        let delta = self.stack_size.saturating_sub(stack_size);
        for _ in 0..delta {
            self.action(Action::Pop);
        }
    }

    #[expect(
        clippy::cast_possible_wrap,
        reason = "stack size accounting mirrors upstream builder"
    )]
    #[expect(
        clippy::cast_sign_loss,
        reason = "stack size accounting mirrors upstream builder"
    )]
    pub fn assume_stack_delta(&mut self, delta: i32) {
        // It's fine for stack to go negative - flash does this too. It's weird, though.
        let stack_size = ((self.stack_size as i32) + delta).max(0);
        self.stack_size = stack_size as u32;
    }

    pub fn mark_label(&mut self, label: String) {
        assert!(
            !self.actions.label_positions().contains_key(&label),
            "Label already exists"
        );
        self.actions.push_label(label);
    }

    pub fn action(&mut self, action: Action) {
        let delta = action.stack_delta();
        self.action_with_stack_delta(action, delta);
    }

    pub fn action_with_stack_delta(&mut self, action: Action, stack_delta: i32) {
        self.assume_stack_delta(stack_delta);
        self.actions.push(action);
    }

    pub fn push<V>(&mut self, value: V)
    where
        V: Into<PushValue>,
    {
        if !self.actions.has_dangling_label()
            && let Some(Action::Push(values)) = self.actions.last_mut()
        {
            values.push(value.into());
            self.assume_stack_delta(1);
        } else {
            self.action(Action::Push(vec![value.into()]));
        }
    }

    pub fn append(&mut self, actions: Actions) {
        self.actions.append(actions);
    }
}
