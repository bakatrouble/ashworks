// SPDX-License-Identifier: LGPL-3.0-or-later
//! `--replace` spec parsing: SWF path plus optional expected class.
//!
//! Split out of the binary so integration tests can cover it; the logic is
//! verbatim the CLI's (no behavior change).
/// One `--replace` spec: recompiled SWF plus the class it defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replace {
    pub swf: String,
    pub class: Option<String>,
}

/// Parse `SWF[:CLASS]`. The class is everything after the last `:` (class
/// names never contain one); a path with no colon means "no expected class"
/// (the last ABC in the file is used).
pub fn parse_replace_spec(spec: &str) -> Result<Replace, String> {
    if let Some((path, class)) = spec.rsplit_once(':') {
        if path.is_empty() {
            return Err(format!("empty SWF path in {spec:?}"));
        }
        if class.is_empty() {
            return Err(format!(
                "empty class in {spec:?} (drop the ':' for no expected class)"
            ));
        }
        Ok(Replace {
            swf: path.to_string(),
            class: Some(class.to_string()),
        })
    } else {
        if spec.is_empty() {
            return Err("empty --replace spec".to_string());
        }
        Ok(Replace {
            swf: spec.to_string(),
            class: None,
        })
    }
}
