//! State-filter and reparent rules (`MxmlDocument.validateStateFilters`
//! / `StatesModel` parity): declared-state resolution along `basedOn`
//! chains, first-unresolved filter errors, and reparent
//! invalid/conflict detection in document order.

use std::collections::HashMap;

use flex_mxml::dom::{Attribute, Tag};
use flex_mxml::r#gen::ValidationError;

/// State/Reparent facts gathered during the walk (validated after, so
/// `<s:states>` order does not matter).
/// `(target, include list, exclude list, line)` for one `fx:Reparent`.
type ReparentRec = (String, (Vec<String>, Vec<String>, u32));

#[derive(Default)]
pub(crate) struct Gathered {
    /// `(name, explicit basedOn)` in declaration order.
    pub(crate) declared: Vec<(String, Option<String>)>,
    /// `(line, includeIn list, excludeFrom list)` per filtered element.
    pub(crate) filters: Vec<(u32, Vec<String>, Vec<String>)>,
    /// `(target, include list, exclude list, line)` per `fx:Reparent`, doc order.
    pub(crate) reparents: Vec<ReparentRec>,
    /// `id -> (state-specific, include list, exclude list)` for reparent targets.
    pub(crate) targets: HashMap<String, (bool, Vec<String>, Vec<String>)>,
}

pub(crate) fn attr_value<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

/// `TextParser.parseStringList`: comma-separated, trimmed, no empties.
pub(crate) fn parse_string_list(value: Option<&str>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn gather_filters(attributes: &[Attribute], line: u32, gathered: &mut Gathered) {
    let include = attr_value(attributes, "includeIn");
    let exclude = attr_value(attributes, "excludeFrom");
    if include.is_some() || exclude.is_some() {
        gathered
            .filters
            .push((line, parse_string_list(include), parse_string_list(exclude)));
    }
}

pub(crate) fn gather_element(tag: &Tag, attributes: &[Attribute], gathered: &mut Gathered) {
    gather_filters(attributes, tag.line, gathered);
    if let Some(id) = attr_value(attributes, "id") {
        let specific = attributes
            .iter()
            .any(|a| a.name == "includeIn" || a.name == "excludeFrom");
        gathered.targets.insert(
            id.to_string(),
            (
                specific,
                parse_string_list(attr_value(attributes, "includeIn")),
                parse_string_list(attr_value(attributes, "excludeFrom")),
            ),
        );
    }
}

/// Explicit `basedOn`, else the previous declared state (Flex default).
fn based_on_of<'a>(declared: &'a [(String, Option<String>)], name: &str) -> Option<&'a str> {
    let index = declared.iter().position(|(n, _)| n == name)?;
    let (explicit, previous) = (&declared[index].1, index.checked_sub(1));
    explicit
        .as_deref()
        .or_else(|| previous.map(|prev| declared[prev].0.as_str()))
}

/// `[state, basedOn, …]` ancestor chain, cycle-safe.
fn expand_state(declared: &[(String, Option<String>)], name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = Some(name.to_string());
    while let Some(state) = current {
        if out.contains(&state) {
            break;
        }
        current = based_on_of(declared, &state).map(str::to_string);
        out.push(state);
    }
    out
}

/// `consolidateStateNames`: include list, else all-but-excluded, each
/// expanded along `basedOn` chains (order-preserving, de-duplicated).
fn consolidate(
    declared: &[(String, Option<String>)],
    include: &[String],
    exclude: &[String],
) -> Vec<String> {
    let base: Vec<String> = if include.is_empty() {
        declared
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !exclude.contains(name))
            .collect()
    } else {
        include.to_vec()
    };
    let mut out: Vec<String> = Vec::new();
    for state in &base {
        for expanded in expand_state(declared, state) {
            if !out.contains(&expanded) {
                out.push(expanded);
            }
        }
    }
    out
}

/// `MxmlDocument.validateStateFilters`: first unresolved name in the
/// include list wins; the exclude list is only checked when the
/// include list fully resolves.
pub(crate) fn check_state_filters(gathered: &Gathered, out: &mut Vec<ValidationError>) {
    let declared: Vec<&str> = gathered
        .declared
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    for (line, include, exclude) in &gathered.filters {
        let unresolved = include
            .iter()
            .find(|name| !declared.contains(&name.as_str()))
            .or_else(|| {
                exclude
                    .iter()
                    .find(|name| !declared.contains(&name.as_str()))
            });
        if let Some(name) = unresolved {
            out.push(ValidationError {
                line: *line,
                message: format!("State '{name}' was referenced without being declared."),
            });
        }
    }
}

/// `StatesModel.validateReparentStates` + `processReparents` stop rule:
/// reparents process in document order; the first failure is the only
/// error. Invalid (target already in the state) is checked before
/// conflict (another reparent of the same target shares the state).
pub(crate) fn check_reparents(gathered: &Gathered, out: &mut Vec<ValidationError>) {
    let declared = &gathered.declared;
    let expanded: Vec<(String, Vec<String>, u32)> = gathered
        .reparents
        .iter()
        .map(|(target, (include, exclude, line))| {
            (
                target.clone(),
                consolidate(declared, include, exclude),
                *line,
            )
        })
        .collect();
    for (index, (target, states, line)) in expanded.iter().enumerate() {
        let Some((specific, t_include, t_exclude)) = gathered.targets.get(target) else {
            continue;
        };
        let target_states = consolidate(declared, t_include, t_exclude);
        for state in states {
            if !specific || target_states.contains(state) {
                out.push(ValidationError {
                    line: *line,
                    message: format!(
                        "Cannot reparent target '{target}'.  It already exists in state ('{state}')."
                    ),
                });
                return;
            }
            let conflict =
                expanded
                    .iter()
                    .enumerate()
                    .any(|(other_index, (o_target, o_states, _))| {
                        other_index != index && o_target == target && o_states.contains(state)
                    });
            if conflict {
                out.push(ValidationError {
                    line: *line,
                    message: format!(
                        "Cannot reparent the same target '{target}' to multiple destinations within the same state ('{state}')."
                    ),
                });
                return;
            }
        }
    }
}
