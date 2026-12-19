//! SWF emission: compiled program → SWF bytes (the swf-crate seam).
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/swf.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split into encoder/actions/writers submodules; error type is this crate's `SwfError` over `swf` 0.5 (workspace version) instead of upstream's `swf` 0.3 error; tag/header construction adapted to swf 0.5 types.

mod actions;
mod encoder;
mod writers;
mod writers2;

use crate::program::{CompiledProgram, SwfOptions};
use encoder::{ActionEncoder, EncoderError, OpCode};
use swf::{CharacterId, ExportedAsset, FileAttributes, Fixed8, Sprite, SwfStr, Tag, Twips};

/// SWF emission errors (the seam type: callers depend on this,
/// not on `swf` crate error types directly).
#[derive(Debug, thiserror::Error)]
pub enum SwfError {
    #[error(transparent)]
    Swf(#[from] swf::error::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Encoder(String),
}

impl From<EncoderError> for SwfError {
    fn from(error: EncoderError) -> Self {
        Self::Encoder(error.to_string())
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "module count is bounds-checked above (CharacterId::MAX)"
)]
pub(crate) fn pcode_to_swf(
    program: &CompiledProgram,
    swf_options: &SwfOptions,
) -> Result<Vec<u8>, SwfError> {
    let mut initializers = vec![];
    for actions in &program.custom_pcodes {
        let mut result = ActionEncoder::new();
        result.write_actions(actions)?;
        result.write_small_action(OpCode::End)?;
        result.patch_labels()?;
        initializers.push(result.output);
    }
    if let Some(initializer) = &program.initializer {
        let mut result = ActionEncoder::new();
        result.write_actions(initializer)?;
        result.write_small_action(OpCode::End)?;
        result.patch_labels()?;
        initializers.push(result.output);
    }
    let mut modules = vec![];
    for (name, actions) in &program.extra_modules {
        let mut result = ActionEncoder::new();
        result.write_actions(actions)?;
        result.write_small_action(OpCode::End)?;
        result.patch_labels()?;
        modules.push((format!("__Packages.{name}"), result.output));
    }

    let mut file_attributes = FileAttributes::empty();
    file_attributes.set(
        FileAttributes::USE_NETWORK_SANDBOX,
        swf_options.use_network_sandbox,
    );

    let mut tags = vec![
        Tag::FileAttributes(file_attributes),
        Tag::SetBackgroundColor(swf::Color::WHITE),
    ];
    for initializer in &initializers {
        tags.push(Tag::DoAction(initializer));
    }

    if (modules.len() + 1) > CharacterId::MAX as usize {
        return Err(EncoderError::TooManyModules.into());
    }

    for (i, (name, module)) in modules.iter().enumerate() {
        let id = (i + 1) as CharacterId;
        tags.push(Tag::DefineSprite(Sprite {
            id,
            num_frames: 0,
            tags: vec![Tag::End],
        }));
        tags.push(Tag::ExportAssets(vec![ExportedAsset {
            id,
            name: SwfStr::from_utf8_str(name),
        }]));
        tags.push(Tag::DoInitAction {
            id,
            action_data: module,
        });
    }
    tags.push(Tag::ShowFrame);

    let mut swf = Vec::new();
    swf::write::write_swf(
        &swf::Header {
            compression: swf::Compression::None,
            version: program.compile_options.swf_version,
            stage_size: swf::Rectangle {
                x_min: Twips::from_pixels(swf_options.stage_x_min),
                x_max: Twips::from_pixels(swf_options.stage_x_max),
                y_min: Twips::from_pixels(swf_options.stage_y_min),
                y_max: Twips::from_pixels(swf_options.stage_y_max),
            },
            frame_rate: Fixed8::from_f32(swf_options.frame_rate),
            num_frames: 1,
        },
        &tags,
        &mut swf,
    )?;
    Ok(swf)
}
