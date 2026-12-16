//! Integer-rule option helpers for `LintOptions` (second
//! impl block, split for the line cap): threshold storage
//! synced with the enabled set, plus the `--enable`/
//! `--disable` value parser shared with `lint_cli`.

use crate::lint::{LintOptions, RuleId};

impl LintOptions {
    /// The Royale rule-field default threshold for an
    /// integer rule (`MaxParametersRule.maximum = 6`,
    /// `MaxBlockDepthRule.maximum = 4`); `None` for boolean
    /// rules.
    #[must_use]
    pub fn default_int_value(rule: RuleId) -> Option<u32> {
        match rule {
            RuleId::MaxParams => Some(6),
            RuleId::MaxBlockDepth => Some(4),
            _ => None,
        }
    }

    /// Set (or, with `None`, clear) an integer rule's
    /// threshold, keeping the enabled set in sync: a value
    /// enables the rule, clearing disables it. Non-integer
    /// rules ignore the value (`None` just disables).
    pub fn set_int_rule(&mut self, rule: RuleId, value: Option<u32>) {
        match (rule, value) {
            (RuleId::MaxParams, v) => self.max_params = v,
            (RuleId::MaxBlockDepth, v) => self.max_block_depth = v,
            _ => {}
        }
        if value.is_some() {
            self.enabled.insert(rule);
        } else {
            self.enabled.remove(&rule);
        }
    }

    /// Builder form of `set_int_rule`: this rule on with the
    /// given threshold.
    #[must_use]
    pub fn with_int_rule(mut self, rule: RuleId, value: u32) -> Self {
        self.set_int_rule(rule, Some(value));
        self
    }

    /// The active threshold for an integer rule: present
    /// only when the rule is enabled and a value is set.
    #[must_use]
    pub fn int_value(&self, rule: RuleId) -> Option<u32> {
        if !self.enabled.contains(&rule) {
            return None;
        }
        match rule {
            RuleId::MaxParams => self.max_params,
            RuleId::MaxBlockDepth => self.max_block_depth,
            _ => None,
        }
    }
}

/// Parse `--enable`/`--disable` values: comma-separated rule
/// names, each optionally `name=<int>` for the integer rules
/// (`max-params=2`); a bare integer-rule name takes the
/// Royale rule-field default at apply time. Malformed values
/// report the whole segment as the unknown-rule error.
pub(crate) fn parse_rule_specs(values: &[String]) -> Result<Vec<(RuleId, Option<u32>)>, String> {
    let mut specs = Vec::new();
    for value in values {
        for part in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (name, raw_value) = match part.split_once('=') {
                Some((name, value)) => (name.trim(), Some(value.trim())),
                None => (part, None),
            };
            let Some(rule) = RuleId::from_name(name) else {
                return Err(part.to_string());
            };
            let threshold = match raw_value {
                None => None,
                Some(raw) => match raw.parse::<u32>() {
                    Ok(v) => Some(v),
                    Err(_) => return Err(part.to_string()),
                },
            };
            specs.push((rule, threshold));
        }
    }
    Ok(specs)
}
