//! Extension-pass framework.
//!
//! Java counterpart: `flex2.compiler.as3.Extension` (7 hooks) driven by
//! `As3Compiler.{parse1,parse2,analyze1..4,generate}`, with extensions
//! registered in `ImplementationCompiler` in canonical order.

use crate::ast::Program;
use std::collections::HashMap;

/// Compiler phase a pass slot belongs to. Mirrors the `Extension`
/// interface method + the `As3Compiler` driver that calls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Parse1,
    Parse2,
    Analyze1,
    Analyze2,
    Analyze3,
    Analyze4,
    Generate,
}

/// Pass-order slot in the canonical `ImplementationCompiler` wiring.
/// `order()` is the position Java registers the extension in; the
/// pipeline executes slots sorted by it, mirroring
/// `compilerExtensions[i].{parse1,…}` iteration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Signature,
    Embed,
    Style,
    HostComponent,
    SkinPart,
    Bindable,
    DataBinding,
    Managed,
}

impl Slot {
    #[must_use]
    pub fn order(&self) -> u8 {
        match self {
            Slot::Signature => 0,
            Slot::Embed => 1,
            Slot::Style => 2,
            Slot::HostComponent => 3,
            Slot::SkinPart => 4,
            Slot::Bindable => 5,
            Slot::DataBinding => 6,
            Slot::Managed => 7,
        }
    }

    /// Phase(s) where the Java extension does real work; other hooks
    /// are no-ops. Documented per extension in the spike doc §4.
    #[must_use]
    pub fn active_phases(&self) -> &'static [Phase] {
        match self {
            Slot::Signature => &[Phase::Parse1, Phase::Generate],
            Slot::Embed | Slot::HostComponent => &[Phase::Parse1, Phase::Parse2, Phase::Generate],
            Slot::Style => &[Phase::Parse1],
            Slot::SkinPart => &[Phase::Parse2],
            Slot::Bindable | Slot::Managed => &[Phase::Parse1, Phase::Parse2],
            Slot::DataBinding => &[Phase::Generate],
        }
    }

    #[must_use]
    pub fn java_extension(&self) -> &'static str {
        match self {
            Slot::Signature => "SignatureExtension",
            Slot::Embed => "EmbedExtension(+EmbedEvaluator)",
            Slot::Style => "StyleExtension(StyleEvaluator)",
            Slot::HostComponent => "HostComponentExtension",
            Slot::SkinPart => "SkinPartExtension(SkinPartEvaluator)",
            Slot::Bindable => "BindableExtension(BindableFirst/SecondPassEvaluator)",
            Slot::DataBinding => "DataBindingExtension(DataBindingFirstPassEvaluator)",
            Slot::Managed => "ManagedExtension(ManagedFirst/SecondPassEvaluator)",
        }
    }
}

/// Canonical pipeline order. Signature first (must run before any tree
/// touch), HostComponent before Bindable (HostComponent injects a
/// bindable `hostComponent` var Bindable must see), Bindable before
/// DataBinding/Managed.
#[must_use]
pub fn canonical_order() -> Vec<Slot> {
    let mut slots = vec![
        Slot::Signature,
        Slot::Embed,
        Slot::Style,
        Slot::HostComponent,
        Slot::SkinPart,
        Slot::Bindable,
        Slot::DataBinding,
        Slot::Managed,
    ];
    slots.sort_by_key(Slot::order);
    slots
}

/// Diagnostic emitted by a pass (error or warning).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub level: Level,
    pub msg: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

impl Diag {
    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            msg: msg.into(),
        }
    }
    pub fn warn(msg: impl Into<String>) -> Self {
        Self {
            level: Level::Warning,
            msg: msg.into(),
        }
    }
}

/// Minimal reflection info the second passes need. Stand-in for
/// `TypeAnalyzer`/`ClassInfo`: which interfaces exist and which
/// methods are already defined (used to skip IEventDispatcher
/// generation when already present).
#[derive(Debug, Clone, Default)]
pub struct ClassInfo {
    pub interfaces: Vec<String>,
    pub methods: Vec<String>,
    /// Getter names (`Info.getters`, Java `Info.java:179-198`), kept
    /// distinct from functions/vars: `SkinTranscoder.generateSource`
    /// asks `definesGetter(name, true)` for `borderMetrics` /
    /// `measuredWidth` / `measuredHeight`
    /// (`SkinTranscoder.java:93-97`), and a var or plain function of
    /// the same name does not satisfy it.
    pub getters: Vec<String>,
    /// Function names (`Info.functions`, `Info.java:158-177`):
    /// `move` / `setActualSize` are judged by
    /// `definesFunction(name, true)` (`SkinTranscoder.java:98-99`).
    pub functions: Vec<String>,
    /// Setter names (`Info.setters`, `Info.java:200-219`).
    pub setters: Vec<String>,
    /// `[SkinPart]` members of this class including inherited ones
    /// (driver-augmented with compiled-library parts; see
    /// `skin_part::SkinPartExtension`).
    pub skin_parts: Vec<crate::skin_part::SkinPart>,
}

impl ClassInfo {
    #[must_use]
    pub fn implements(&self, iface: &str) -> bool {
        self.interfaces.iter().any(|i| i == iface)
    }
    #[must_use]
    pub fn defines_method(&self, name: &str) -> bool {
        self.methods.iter().any(|m| m == name)
    }
    /// Java `Info.definesGetter` (`Info.java:179-198`): getters only.
    /// Inheritance is flattened by `build_class_infos`, mirroring
    /// `ClassInfo.definesGetter(name, true)` (`ClassInfo.java:99-109`).
    #[must_use]
    pub fn defines_getter(&self, name: &str) -> bool {
        self.getters.iter().any(|m| m == name)
    }
    /// Java `Info.definesFunction` (`Info.java:158-177`): functions only.
    #[must_use]
    pub fn defines_function(&self, name: &str) -> bool {
        self.functions.iter().any(|m| m == name)
    }
    /// Java `Info.definesSetter` (`Info.java:200-219`): setters only.
    #[must_use]
    pub fn defines_setter(&self, name: &str) -> bool {
        self.setters.iter().any(|m| m == name)
    }
}

/// A compiler extension pass. Default hooks are no-ops, matching the
/// Java `Extension` impls that leave most phases empty.
pub trait Extension {
    fn slot(&self) -> Slot;
    fn parse1(&mut self, _program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        vec![]
    }
    fn parse2(&mut self, _program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        vec![]
    }
    fn generate(
        &mut self,
        _program: &mut Program,
        _types: &HashMap<String, ClassInfo>,
    ) -> Vec<Diag> {
        vec![]
    }
}

/// Runs registered extensions in canonical slot order for one phase,
/// collecting diagnostics. Mirrors the `for (ext : compilerExtensions)`
/// loops in `As3Compiler`.
#[expect(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn run_phase(
    extensions: &mut [&mut dyn Extension],
    phase: Phase,
    program: &mut Program,
    types: &HashMap<String, ClassInfo>,
) -> Vec<Diag> {
    extensions.sort_by_key(|e| e.slot().order());
    let mut out = vec![];
    for ext in extensions.iter_mut() {
        let diags = match phase {
            Phase::Parse1 => ext.parse1(program, types),
            Phase::Parse2 => ext.parse2(program, types),
            Phase::Generate => ext.generate(program, types),
            _ => vec![],
        };
        out.extend(diags);
    }
    out
}
