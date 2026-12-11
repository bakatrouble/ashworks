//! DataBinding passes — watcher-chain extraction + setup-util codegen.
//!
//! Java: `DataBindingFirstPassEvaluator` (walks `MemberExpressionNode`
//! subtrees in `generate`, builds `Watcher` chains:
//! `PropertyWatcher`, `ArrayElementWatcher`, `FunctionReturnWatcher`,
//! `XMLWatcher`, `RepeaterItemWatcher`, …) then `DataBindingExtension`
//! emits a `_watcherSetupUtil` class (`WatcherSetupUtil.vm`).
//!
//! Spike model: each [`BindingExpr`] source string is split into
//! [`WatcherStep`]s; [`second_pass`] turns them into a setup-util
//! descriptor (class name + ordered watcher/bottom wiring).

use crate::ast::Program;
use crate::passes::Diag;

/// One link of a watcher chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatcherStep {
    /// `foo` — plain property.
    Property(String),
    /// `[expr]` index access.
    ArrayElement(String),
    /// `foo(...)` — function return value watched.
    FunctionReturn(String),
    /// `@attr` / E4X node.
    Xml(String),
}

impl WatcherStep {
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            WatcherStep::Property(_) => "Property",
            WatcherStep::ArrayElement(_) => "ArrayElement",
            WatcherStep::FunctionReturn(_) => "FunctionReturn",
            WatcherStep::Xml(_) => "XML",
        }
    }
}

/// Per-binding watcher chain. Mirrors `DataBindingInfo` + one `Watcher`
/// tree root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingPlan {
    pub binding_id: usize,
    pub source: String,
    pub steps: Vec<WatcherStep>,
    pub commit_events: Vec<String>,
}

/// Emitted setup-util descriptor. Mirrors the generated
/// `<Class>_watcherSetupUtil` class: ordered `writeWatcher` /
/// `writeWatcherBottom` pairs + `write_listeners`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatcherSetup {
    pub class_name: String,
    pub watcher_count: usize,
    pub lines: Vec<String>,
}

/// First pass: parse each binding source into watcher steps.
///
/// Grammar (subset of what the Java evaluator accepts): `.`-separated
/// segments; a segment ending in `(...)` is a function return, one
/// containing `[…]` yields a trailing `ArrayElement`, a segment
/// starting with `@` is XML.
#[must_use]
pub fn first_pass(program: &Program) -> (Vec<BindingPlan>, Vec<Diag>) {
    let mut plans = vec![];
    let diags = vec![];
    for class in &program.classes {
        for b in &class.bindings {
            plans.push(BindingPlan {
                binding_id: b.id,
                source: b.source.clone(),
                steps: parse_steps(&b.source),
                commit_events: vec!["propertyChange".into()],
            });
        }
    }
    (plans, diags)
}

fn parse_steps(source: &str) -> Vec<WatcherStep> {
    let mut steps = vec![];
    for seg in source.split('.') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        if seg.starts_with('@') {
            steps.push(WatcherStep::Xml(seg.to_string()));
        } else if seg.ends_with(')') {
            let name = seg.split('(').next().unwrap_or(seg).to_string();
            steps.push(WatcherStep::FunctionReturn(name));
        } else if let Some(bracket) = seg.find('[') {
            let base = seg[..bracket].to_string();
            if !base.is_empty() {
                steps.push(WatcherStep::Property(base));
            }
            steps.push(WatcherStep::ArrayElement(seg[bracket..].to_string()));
        } else {
            steps.push(WatcherStep::Property(seg.to_string()));
        }
    }
    steps
}

/// Second pass: build the setup-util descriptor (pre-order
/// `writeWatcher` lines + parent-linkage `bottom` lines, mirroring
/// `WatcherSetupUtil.vm`'s two-pass emission).
#[must_use]
pub fn second_pass(class_name: &str, plans: &[BindingPlan]) -> WatcherSetup {
    let setup_name = format!("{class_name}_watcherSetupUtil");
    let mut lines = vec![format!("class {setup_name} {{")];
    let mut count = 0;
    for plan in plans {
        lines.push(format!(
            "  // binding#{} {{{}}} [{}]",
            plan.binding_id,
            plan.source,
            plan.commit_events.join(",")
        ));
        for (i, step) in plan.steps.iter().enumerate() {
            lines.push(format!(
                "  writeWatcher[{count}]: {}({:?});",
                step.kind(),
                step
            ));
            if i > 0 {
                lines.push(format!(
                    "  watchers[{}].addChild(watchers[{count}]);",
                    count - 1
                ));
            }
            count += 1;
        }
    }
    lines.push("  writeWatcherBottom(parent linkage);".into());
    lines.push("}".into());
    WatcherSetup {
        class_name: setup_name,
        watcher_count: count,
        lines,
    }
}

/// Java `DataBindingExtension` (generate phase): runs the first pass
/// over the finished tree, then emits one `<Class>_watcherSetupUtil`
/// class per document (`WatcherSetupUtil.vm`).
pub struct DataBindingExtension {
    pub setups: Vec<WatcherSetup>,
}

impl DataBindingExtension {
    #[must_use]
    pub fn new() -> Self {
        Self { setups: vec![] }
    }
}

impl Default for DataBindingExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::passes::Extension for DataBindingExtension {
    fn slot(&self) -> crate::passes::Slot {
        crate::passes::Slot::DataBinding
    }
    fn generate(
        &mut self,
        program: &mut Program,
        _types: &std::collections::HashMap<String, crate::passes::ClassInfo>,
    ) -> Vec<crate::passes::Diag> {
        let mut new_classes = vec![];
        for class in &program.classes {
            let (plans, _) = first_pass_class(class);
            if plans.is_empty() {
                continue;
            }
            let setup = second_pass(&class.name, &plans);
            let setup_name = setup.class_name.clone();
            self.setups.push(setup);
            // Materialize the setup-util class with its real `setup`
            // function so later inventory (and the rewrite step) sees a
            // class with real method bodies.
            let decl = crate::codegen::setup_function(&plans);
            let body = format!(
                "var watcher0:Object = null; // {} watcher(s); writeWatcherBottom(parent linkage);",
                plans.iter().map(|p| p.steps.len()).sum::<usize>()
            );
            new_classes.push(crate::ast::ClassDef {
                name: setup_name,
                package: class.package.clone(),
                super_class: Some("mx.binding.WatcherSetupUtil".into()),
                attrs: vec!["public".to_string()],
                metadata: vec![],
                interfaces: vec![],
                imports: vec![],
                members: vec![crate::ast::Member::Method(crate::ast::MethodDef {
                    name: "setup".into(),
                    body_summary: body,
                    is_static: true,
                    generated: true,
                    decl,
                })],
                bindings: vec![],
            });
        }
        program.classes.extend(new_classes);
        vec![]
    }
}

fn first_pass_class(class: &crate::ast::ClassDef) -> (Vec<BindingPlan>, Vec<crate::passes::Diag>) {
    let mut plans = vec![];
    for b in &class.bindings {
        plans.push(BindingPlan {
            binding_id: b.id,
            source: b.source.clone(),
            steps: parse_steps(&b.source),
            commit_events: vec!["propertyChange".into()],
        });
    }
    (plans, vec![])
}

/// [`first_pass_class`] for the rewrite step: re-derive plans for a
/// (possibly materialized) class.
#[must_use]
pub fn first_pass_for_class(
    class: &crate::ast::ClassDef,
) -> (Vec<BindingPlan>, Vec<crate::passes::Diag>) {
    first_pass_class(class)
}
