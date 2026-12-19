//! Compile/SWF option types for program building.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/program.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): extracted from
//! `program.rs` for the 400-line layout gate; bodies unchanged.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SwfOptions {
    pub(crate) frame_rate: f32,
    pub(crate) stage_x_min: f64,
    pub(crate) stage_y_min: f64,
    pub(crate) stage_x_max: f64,
    pub(crate) stage_y_max: f64,
    pub(crate) use_network_sandbox: bool,
}

impl Default for SwfOptions {
    fn default() -> Self {
        Self {
            frame_rate: 24.0,
            stage_x_min: 0.0,
            stage_y_min: 0.0,
            stage_x_max: 100.0,
            stage_y_max: 100.0,
            use_network_sandbox: false,
        }
    }
}

impl SwfOptions {
    #[must_use]
    pub fn with_frame_rate(mut self, frame_rate: f32) -> Self {
        self.frame_rate = frame_rate;
        self
    }

    #[expect(
        clippy::similar_names,
        reason = "stage rectangle field names mirror upstream SwfOptions"
    )]
    #[must_use]
    pub fn with_stage_size(
        mut self,
        stage_x_min: f64,
        stage_y_min: f64,
        stage_x_max: f64,
        stage_y_max: f64,
    ) -> Self {
        self.stage_x_min = stage_x_min;
        self.stage_y_min = stage_y_min;
        self.stage_x_max = stage_x_max;
        self.stage_y_max = stage_y_max;
        self
    }

    #[must_use]
    pub fn with_network_sandbox(mut self, use_network_sandbox: bool) -> Self {
        self.use_network_sandbox = use_network_sandbox;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CompileOptions {
    pub(crate) swf_version: u8,
    pub(crate) optimizations: OptimizationOptions,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            swf_version: 15,
            optimizations: OptimizationOptions::full(),
        }
    }
}

impl CompileOptions {
    #[must_use]
    pub fn with_swf_version(mut self, swf_version: u8) -> Self {
        self.swf_version = swf_version;
        self
    }

    #[must_use]
    pub fn with_optimizations(mut self, optimizations: OptimizationOptions) -> Self {
        self.optimizations = optimizations;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OptimizationOptions {
    fold_constants: bool,
    promote_variables_to_registers: bool,
}

impl OptimizationOptions {
    #[must_use]
    pub fn full() -> Self {
        Self {
            fold_constants: true,
            promote_variables_to_registers: true,
        }
    }

    #[must_use]
    pub fn none() -> Self {
        Self {
            fold_constants: false,
            promote_variables_to_registers: false,
        }
    }

    #[must_use]
    pub fn with_fold_constants(mut self, fold_constants: bool) -> Self {
        self.fold_constants = fold_constants;
        self
    }

    #[must_use]
    pub fn fold_constants(&self) -> bool {
        self.fold_constants
    }

    #[must_use]
    pub fn with_promote_variables_to_registers(
        mut self,
        promote_variables_to_registers: bool,
    ) -> Self {
        self.promote_variables_to_registers = promote_variables_to_registers;
        self
    }

    #[must_use]
    pub fn promote_variables_to_registers(&self) -> bool {
        self.promote_variables_to_registers
    }
}
