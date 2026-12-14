//! Main-unit role detection for generated batches (`flex2.tools.PreLink`
//! batch selection): which synthetic units a root earns.

use super::harvest::{as_window, parse_watcher_chains, split_dotted};
use crate::codegen;
use crate::{CompilationUnit, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MainRole {
    /// `<Application>` root: FlexInit + Styles + SystemManager subclass
    /// (+ watcher setup with bindings).
    MxmlApp {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// `<Module>` root: FlexInit + Styles + FlexModuleFactory subclass
    /// (+ watcher setup with bindings).
    MxmlModule {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// Any other MXML root: bundle info (+ watcher setup with bindings).
    MxmlComponent {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// Stylesheet root: Styles + FlexModuleFactory subclass.
    Css { stem: String },
    /// ActionScript root: a FlexModuleFactory loader when the root's
    /// direct base knows a loader (`window` set), else nothing.
    As { window: Option<String> },
}

/// Locate the main unit: the `main_source` pin when set, else the first
/// preferred non-generated source (MXML loader root, then any MXML,
/// then CSS, then AS). Generated (`PreLink`-owned) sources never qualify.
pub(super) fn find_main(
    sources: &[Source],
    units: &[CompilationUnit],
    pin: Option<&str>,
    roots: &[String],
) -> Option<MainRole> {
    let unit_for = |name: &str| units.iter().find(|unit| unit.source_name == name);
    let is_generated = |source: &Source| source.owner == "PreLink";
    let mut candidates: Vec<&Source> = sources.iter().filter(|s| !is_generated(s)).collect();
    if let Some(pin) = pin {
        candidates.sort_by_key(|s| i32::from(s.name != pin));
    }
    let mut first_component: Option<MainRole> = None;
    // Pass 1: MXML roots (loader roots win immediately, in source order).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            != Some(crate::mime::MXML)
        {
            continue;
        }
        let unit = unit_for(&source.name);
        let root_local = unit
            .and_then(|unit| unit.context.get("mxml.root_local"))
            .map(str::to_string)
            .or_else(|| {
                source
                    .load_text()
                    .ok()
                    .and_then(|text| codegen::mxml_root_local(&text))
            });
        let (package, class) = unit
            .and_then(|unit| unit.context.get("mxml.class"))
            .map_or_else(
                || {
                    let (package, class) =
                        crate::adapters::derive_mxml_class_in(&source.name, roots);
                    let dotted = if package.is_empty() {
                        class.clone()
                    } else {
                        format!("{package}.{class}")
                    };
                    split_dotted(&dotted)
                },
                split_dotted,
            );
        let bindings = unit
            .and_then(|unit| unit.context.get("mxml.has_bindings"))
            .is_some_and(|flag| flag == "true");
        let watcher_chains = unit
            .and_then(|unit| unit.context.get("mxml.watcher_chains"))
            .and_then(parse_watcher_chains);
        match root_local.as_deref() {
            Some("Application") => {
                return Some(MainRole::MxmlApp {
                    package,
                    class,
                    bindings,
                    watcher_chains,
                });
            }
            Some("Module") => {
                return Some(MainRole::MxmlModule {
                    package,
                    class,
                    bindings,
                    watcher_chains,
                });
            }
            _ => {
                if first_component.is_none() {
                    first_component = Some(MainRole::MxmlComponent {
                        package,
                        class,
                        bindings,
                        watcher_chains,
                    });
                }
            }
        }
    }
    if let Some(role) = first_component {
        return Some(role);
    }
    // Pass 2: AS roots (an `.as` root is always the target).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(crate::mime::AS)
        {
            return Some(MainRole::As {
                window: as_window(unit_for(&source.name)),
            });
        }
    }
    // Pass 3: CSS roots (target stylesheets stage first).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(crate::mime::CSS)
        {
            return Some(MainRole::Css {
                stem: codegen::css_stem(&source.name),
            });
        }
    }
    None
}
