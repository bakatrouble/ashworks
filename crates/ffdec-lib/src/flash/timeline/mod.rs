// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/timeline`:
//! frame/depth-state/scene model plus the
//! `Timeline.initialize` tag walk over the
//! port's resolved tags.
//!
//! Documented deviations:
//! - Rendering (`toImage`/`toSVG`/`drawDrawable`),
//!   `detectTweens` (disabled upstream),
//!   `createASPackages`, and `SceneFrame`
//!   generation are deferred.
//! - `DepthState.placeObjectTag`/`manualCharacter`
//!   hold cloned resolved tags instead of live
//!   tag references; frame back-references are
//!   frame indices.
//! - `ASMSourceContainer` detection covers
//!   DoAction/DoInitAction tags (the port has
//!   no container interface yet).
//! - `getCharacterByClass` resolves through the
//!   port `Swf` character index by class-name
//!   match over export/symbol-class data when
//!   present in the tag list.

pub mod builder;
pub mod depth_state;
pub mod frame;
pub mod place;
pub mod scene;
pub mod sound;
pub mod sound_stream_range;

pub use builder::{Timeline, build_timeline};
pub use depth_state::DepthState;
pub use frame::Frame;
pub use scene::Scene;
