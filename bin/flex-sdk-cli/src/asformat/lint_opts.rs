//! Typed-value option helpers for `LintOptions` (second
//! impl block, split for the line cap): integer-threshold
//! and string-enum storage synced with the enabled set,
//! plus the `--enable`/`--disable` value parser shared
//! with `lint_cli`.

use crate::asformat::lint::{LineCommentPosition, LintOptions, RuleId};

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

    /// The Royale rule-field default position for an
    /// enum rule (`LineCommentPositionRule.position =
    /// ABOVE`); `None` for other rules.
    #[must_use]
    pub fn default_enum_value(rule: RuleId) -> Option<LineCommentPosition> {
        match rule {
            RuleId::LineCommentPosition => Some(LineCommentPosition::Above),
            _ => None,
        }
    }

    /// Set (or, with `None`, clear) an enum rule's position,
    /// keeping the enabled set in sync (same convention as
    /// `set_int_rule`).
    pub fn set_enum_rule(&mut self, rule: RuleId, value: Option<LineCommentPosition>) {
        if rule == RuleId::LineCommentPosition {
            self.line_comment_position = value;
        }
        if value.is_some() {
            self.enabled.insert(rule);
        } else {
            self.enabled.remove(&rule);
        }
    }

    /// Builder form of `set_enum_rule`: this rule on with
    /// the given position.
    #[must_use]
    pub fn with_enum_rule(mut self, rule: RuleId, value: LineCommentPosition) -> Self {
        self.set_enum_rule(rule, Some(value));
        self
    }

    /// The active position for an enum rule: present only
    /// when the rule is enabled and a value is set.
    #[must_use]
    pub fn enum_value(&self, rule: RuleId) -> Option<LineCommentPosition> {
        if !self.enabled.contains(&rule) {
            return None;
        }
        match rule {
            RuleId::LineCommentPosition => self.line_comment_position,
            _ => None,
        }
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

/// One `--enable`/`--disable` value: an integer threshold
/// or a string-enum position, per the rule's option kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuleSpecValue {
    Amount(u32),
    Position(LineCommentPosition),
}

/// Parse `--enable`/`--disable` values: comma-separated rule
/// names, each optionally `name=<value>` (`max-params=2`,
/// `line-comment-position=beside`); a bare value-carrying
/// rule name takes the Royale rule-field default at apply
/// time. Malformed values report the whole segment as the
/// unknown-rule error.
pub(crate) fn parse_rule_specs(
    values: &[String],
) -> Result<Vec<(RuleId, Option<RuleSpecValue>)>, String> {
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
            let parsed = match raw_value {
                None => None,
                Some(raw) if LintOptions::default_enum_value(rule).is_some() => {
                    Some(RuleSpecValue::Position(
                        LineCommentPosition::from_name(raw).ok_or_else(|| part.to_string())?,
                    ))
                }
                Some(raw) => Some(RuleSpecValue::Amount(
                    raw.parse::<u32>().map_err(|_| part.to_string())?,
                )),
            };
            specs.push((rule, parsed));
        }
    }
    Ok(specs)
}

/// One rule's configured value: a boolean toggle, an
/// integer threshold for the integer-valued rules
/// (`max-params` / `max-block-depth`), or a string-enum
/// position for `line-comment-position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfigValue {
    Toggle(bool),
    Int(u32),
    Enum(LineCommentPosition),
}

/// One parsed config file: rule values in document order (no
/// duplicates — that is an error) plus `skip-local-config-file`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedConfig {
    pub(crate) entries: Vec<(RuleId, ConfigValue)>,
    pub(crate) skip_local: Option<bool>,
    pub(crate) ignore_parsing_problems: Option<bool>,
    pub(crate) load_configs: Vec<(String, u32)>,
    pub(crate) files: Vec<String>,
    pub(crate) files_present: bool,
    pub(crate) files_first_append: bool,
}

/// Apply one file's toggles in order: a later file replaces an
/// earlier file's value for the same rule.
pub(crate) fn apply_config(opts: &mut crate::asformat::lint::LintOptions, cfg: &ParsedConfig) {
    for (rule, value) in &cfg.entries {
        match value {
            ConfigValue::Toggle(on) => {
                if *on {
                    opts.enabled.insert(*rule);
                    let default = crate::asformat::lint::LintOptions::default_int_value(*rule);
                    if default.is_some() && opts.int_value(*rule).is_none() {
                        opts.set_int_rule(*rule, default);
                    }
                    let default = crate::asformat::lint::LintOptions::default_enum_value(*rule);
                    if default.is_some() && opts.enum_value(*rule).is_none() {
                        opts.set_enum_rule(*rule, default);
                    }
                } else {
                    opts.set_int_rule(*rule, None);
                    opts.set_enum_rule(*rule, None);
                }
            }
            ConfigValue::Int(threshold) => opts.set_int_rule(*rule, Some(*threshold)),
            ConfigValue::Enum(position) => opts.set_enum_rule(*rule, Some(*position)),
        }
    }
}

/// Typed rule value for non-boolean rules: `true`/`false`
/// shortcuts plus the rule's own spelling (enum name or
/// non-negative integer). `None` for boolean-toggle rules and
/// for malformed values (the parser's boolean path reports
/// those with its own message).
pub(crate) fn typed_value(
    rule: RuleId,
    text: &str,
    elem_name: &str,
) -> Result<Option<ConfigValue>, String> {
    let lowered = text.to_lowercase();
    if let Some(default) = LintOptions::default_enum_value(rule) {
        return Ok(Some(match lowered.as_str() {
            "true" => ConfigValue::Enum(default),
            "false" => ConfigValue::Toggle(false),
            _ => match LineCommentPosition::from_name(text) {
                Some(position) => ConfigValue::Enum(position),
                None => {
                    return Err(format!(
                        "invalid value '{text}' for '{elem_name}' (expected 'above' or 'beside')"
                    ));
                }
            },
        }));
    }
    if let Some(default) = LintOptions::default_int_value(rule) {
        return Ok(Some(match lowered.as_str() {
            "true" => ConfigValue::Int(default),
            "false" => ConfigValue::Toggle(false),
            _ => match text.parse::<i64>() {
                Ok(v) if v >= 0 => ConfigValue::Int(u32::try_from(v).unwrap_or(u32::MAX)),
                _ => {
                    return Err(format!("invalid integer value '{text}' for '{elem_name}'"));
                }
            },
        }));
    }
    Ok(None)
}
