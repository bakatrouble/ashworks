// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-body rendering entry points (Java
//! `MethodBody.toSource` family): the source-render and
//! IR-render seams over `Avm2Code` + `ConvertData`. The
//! convert/deobfuscate driver stays in
//! `flash::abc::types::method_body`.

pub mod heuristic_names;
pub mod source;
pub mod to_source;
