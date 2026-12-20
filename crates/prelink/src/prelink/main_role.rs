//! Main-unit role detection for generated batches (`flex2.tools.PreLink`
//! batch selection): which synthetic units a root earns.

use super::harvest::{as_window, parse_watcher_chains};
use crate::codegen;
use flex_resolve::{CompilationUnit, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MainRole {
    /// Loader root: the superclass carries `[Frame(factoryClass=…)]`
    /// (`TypeTable.getLoaderClass`, `TypeTable.java:654-664`), recorded
    /// at parse time as `mxml.frame_factory`. FlexInit + Styles +
    /// a loader subclass extending that factory class (+ watcher
    /// setup with bindings).
    MxmlLoader {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
        /// The `[Frame(factoryClass)]` value naming the loader base.
        factory_class: String,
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
        if flex_resolve::resolve::mime_for_path(std::path::Path::new(&source.name))
            != Some(flex_resolve::mime::MXML)
        {
            continue;
        }
        let unit = unit_for(&source.name);
        // Loader roots are decided by the superclass's harvested
        // `[Frame(factoryClass=…)]` value (recorded at parse time),
        // never by the root tag's local name.
        let factory_class = unit
            .and_then(|unit| unit.context.get("mxml.frame_factory"))
            .map(str::to_string)
            .filter(|value| !value.is_empty());
        let (package, class) = unit
            .and_then(|unit| unit.context.get("mxml.class"))
            .map_or_else(
                || {
                    let (package, class) =
                        crate::mxml_class::derive_mxml_class_in(&source.name, roots);
                    let dotted = if package.is_empty() {
                        class.clone()
                    } else {
                        format!("{package}.{class}")
                    };
                    let qname = flex_ids::QName::parse_dotted(&dotted);
                    (
                        qname.package().as_str().to_string(),
                        qname.local().as_str().to_string(),
                    )
                },
                |raw: &str| {
                    let qname = flex_ids::QName::parse_dotted(raw);
                    (
                        qname.package().as_str().to_string(),
                        qname.local().as_str().to_string(),
                    )
                },
            );
        let bindings = unit
            .and_then(|unit| unit.context.get("mxml.has_bindings"))
            .is_some_and(|flag| flag == "true");
        let watcher_chains = unit
            .and_then(|unit| unit.context.get("mxml.watcher_chains"))
            .and_then(parse_watcher_chains);
        match factory_class {
            Some(factory_class) => {
                return Some(MainRole::MxmlLoader {
                    package,
                    class,
                    bindings,
                    watcher_chains,
                    factory_class,
                });
            }
            None => {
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
        if flex_resolve::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(flex_resolve::mime::AS)
        {
            return Some(MainRole::As {
                window: as_window(unit_for(&source.name)),
            });
        }
    }
    // Pass 3: CSS roots (target stylesheets stage first).
    for source in &candidates {
        if flex_resolve::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(flex_resolve::mime::CSS)
        {
            return Some(MainRole::Css {
                stem: codegen::css_stem(&source.name),
            });
        }
    }
    None
}
