//! State-filter and reparent rules (`MxmlDocument.validateStateFilters`
//! / `StatesModel` parity): declared-state resolution, state-group
//! expansion (explicit `stateGroups=` only — `basedOn` does not form
//! groups), first-unresolved filter errors, and reparent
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
    /// Declared state names in declaration order.
    pub(crate) declared: Vec<String>,
    /// State-group name -> member state names (from `stateGroups=`).
    pub(crate) groups: HashMap<String, Vec<String>>,
    /// `(line, includeIn list, excludeFrom list)` per filtered element.
    pub(crate) filters: Vec<(u32, Vec<String>, Vec<String>)>,
    /// `(target, include list, exclude list, line)` per `fx:Reparent`, doc order.
    pub(crate) reparents: Vec<ReparentRec>,
    /// `id -> (state-specific, include list, exclude list)` for reparent targets.
    pub(crate) targets: HashMap<String, (bool, Vec<String>, Vec<String>)>,
}

/// Whether an element carries a state filter naming a declared
/// state (`includeIn`/`excludeFrom` values are whitespace-split
/// state lists, `AbstractBuilder.processStateAttributes`).
pub(crate) fn has_declared_state_filter(attributes: &[Attribute], declared: &[String]) -> bool {
    ["includeIn", "excludeFrom"].iter().any(|name| {
        attributes.iter().any(|a| {
            a.name == *name
                && a.value
                    .split_whitespace()
                    .any(|s| declared.iter().any(|d| d == s))
        })
    })
}

/// `DeclaredAndProceduralWithinRepeater` context for one element
/// (`ValueInitializer.java:612-618,1040-1046`): pushes the error
/// when a declared-state-filtered element sits at repeater
/// `level` > 0 (its model is declaration-ensured for the
/// procedural state factory, `StatesModel.java:222-238`), and
/// returns the level for its children (+1 when the element
/// itself is a repeater, `Model.getRepeaterParents`,
/// `rep/Model.java:289-305`).
pub(crate) fn repeater_context(
    attributes: &[Attribute],
    declared: &[String],
    level: usize,
    line: u32,
    info: Option<&(String, flex_mxml::r#gen::ComponentInfo)>,
    out: &mut Vec<ValidationError>,
) -> usize {
    if level > 0 && has_declared_state_filter(attributes, declared) {
        out.push(ValidationError {
            line,
            message: "Unable to generate initialization code within Repeater, due to id or data binding on a component that is not a visual child.".to_string(),
        });
    }
    match info {
        Some((class, info))
            if flex_mxml::r#gen::is_assignable_to(class, Some(info), "mx.core.Repeater") =>
        {
            level + 1
        }
        _ => level,
    }
}

/// `processStateNode` gathering for one `<State>` element:
/// declared name plus `stateGroups=` membership (only source of
/// groups; `basedOn` never groups).
pub(crate) fn gather_state_node(attributes: &[Attribute], gathered: &mut Gathered) {
    if let Some(name) = attr_value(attributes, "name") {
        gathered.declared.push(name.to_string());
        for group in parse_string_list(attr_value(attributes, "stateGroups")) {
            gathered
                .groups
                .entry(group)
                .or_default()
                .push(name.to_string());
        }
    }
}

pub(crate) fn attr_value<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

/// `TextParser.parseStringList` (`TextParser.java:746-815`, the port
/// in `flex-mxml::gen`): quote/bracket-aware comma split; empty
/// elements (and a lone empty element for empty text) survive,
/// exactly as the Java loop emits them.
pub(crate) fn parse_string_list(value: Option<&str>) -> Vec<String> {
    flex_mxml::r#gen::parse_string_list(value)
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

/// `expandStateList`: group names expand to their member states,
/// anything else passes through (order-preserving, de-duplicated).
fn expand(groups: &HashMap<String, Vec<String>>, states: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for state in states {
        match groups.get(state) {
            Some(members) => {
                for member in members {
                    if !out.contains(member) {
                        out.push(member.clone());
                    }
                }
            }
            None => {
                if !out.contains(state) {
                    out.push(state.clone());
                }
            }
        }
    }
    out
}

/// `consolidateStateNames` + `inverseOf`: include list, else every
/// declared state not in the expanded exclude list; group-expanded.
fn consolidate(
    declared: &[String],
    groups: &HashMap<String, Vec<String>>,
    include: &[String],
    exclude: &[String],
) -> Vec<String> {
    if !include.is_empty() {
        return expand(groups, include);
    }
    let excluded = expand(groups, exclude);
    let base: Vec<String> = declared
        .iter()
        .filter(|name| !excluded.contains(name))
        .cloned()
        .collect();
    expand(groups, &base)
}

/// `MxmlDocument.validateStateFilters`: both lists specified is
/// ambiguous (checked first, unresolved names then skipped); else the
/// first unresolved name in the include list wins, and the exclude
/// list is only checked when the include list fully resolves. Group
/// names count as declared (`StatesModel.validateState`).
pub(crate) fn check_state_filters(gathered: &Gathered, out: &mut Vec<ValidationError>) {
    let resolves = |name: &str| {
        gathered.declared.iter().any(|n| n == name) || gathered.groups.contains_key(name)
    };
    for (line, include, exclude) in &gathered.filters {
        if !include.is_empty() && !exclude.is_empty() {
            out.push(ValidationError {
                line: *line,
                message: "The includeIn and excludeFrom keywords may not be specified \
                          concurrently."
                    .to_string(),
            });
            continue;
        }
        let unresolved = include
            .iter()
            .find(|name| !resolves(name))
            .or_else(|| exclude.iter().find(|name| !resolves(name)));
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
                consolidate(declared, &gathered.groups, include, exclude),
                *line,
            )
        })
        .collect();
    for (index, (target, states, line)) in expanded.iter().enumerate() {
        let Some((specific, t_include, t_exclude)) = gathered.targets.get(target) else {
            continue;
        };
        let target_states = consolidate(declared, &gathered.groups, t_include, t_exclude);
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

/// `RepeatersRequireHaloContainerParent`
/// (`ComponentBuilder.java:569-572,1063-1065`): a repeater
/// visual child needs `isContainer(parent)`
/// (`StandardDefs.java:762-767`: `IContainer` or a repeater
/// itself).
pub(crate) fn check_repeater_halo_parent(
    line: u32,
    parent: Option<&(String, flex_mxml::r#gen::ComponentInfo)>,
    info_pair: Option<&(String, flex_mxml::r#gen::ComponentInfo)>,
    out: &mut Vec<ValidationError>,
) {
    if let (Some((pclass, pinfo)), Some((class, info))) = (parent, info_pair)
        && flex_mxml::r#gen::is_assignable_to(class, Some(info), "mx.core.Repeater")
        && !flex_mxml::r#gen::is_assignable_to(pclass, Some(pinfo), "mx.core.IContainer")
        && !flex_mxml::r#gen::is_assignable_to(pclass, Some(pinfo), "mx.core.Repeater")
    {
        out.push(ValidationError {
            line,
            message: "Repeaters require a Halo container based parent.".to_string(),
        });
    }
}
