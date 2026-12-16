//! `flex-as3`: `As3Compiler` + extensions (`binding`, `managed`,
//! `genext`, `StyleEvaluator`, `EmbedExtension`, `SignatureEvaluator`, …).
//!
//! Status: all eight extension passes in Java registration order are
//! implemented (see `docs/workflow/spike-as3-ext.md`); binding was done
//! first, the remaining six land here. Pass order mirrors
//! `ImplementationCompiler`'s `addCompilerExtension` sequence.

pub mod ast;
pub mod binding;
pub mod codegen;
pub mod databinding;
pub mod dependencies;
pub mod embed;
pub mod host_component;
pub mod lowering;
pub(crate) mod lowering_iface;
pub mod managed;
pub mod metadata;
pub mod method_calls;
pub mod passes;
pub mod rewrite;
pub mod signature;
pub mod skin_part;
pub mod style;

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-as3";

/// Placeholder entry point for future AS3 compilation.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}

/// The eight extension states after a full pipeline run: plans the
/// rewrite step mirrors onto the real tree.
#[derive(Default)]
pub struct PipeState {
    pub signature: signature::SignatureExtension,
    pub embed: embed::EmbedExtension,
    pub style: style::StyleExtension,
    pub host: host_component::HostComponentExtension,
    pub skin_part: skin_part::SkinPartExtension,
    pub bindable: binding::BindableExtension,
    pub databinding: databinding::DataBindingExtension,
    pub managed: managed::ManagedExtension,
}

/// Run all eight passes in canonical slot order (`parse1`, `parse2`,
/// `generate`) over a lowered mini program, collecting diagnostics.
/// Mirrors the `As3Compiler` phase driver; the caller then hands the
/// state to [`rewrite::apply`] to mirror the outcome onto the real tree.
///
/// The `parse2` phase splits around HostComponent (slot 3): its
/// injection lands before Bindable (slot 5) wraps, and the injected
/// vars register straight into Bindable's plan (mirrors
/// `BindableFirstPassEvaluator.registerBindableVariable`, which the
/// reference calls from `HostComponentExtension.parse2` because
/// Bindable's own parse1 already ran).
#[allow(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn run_all_phases(
    program: &mut ast::Program,
    types: &std::collections::HashMap<String, passes::ClassInfo>,
) -> (PipeState, Vec<passes::Diag>) {
    use passes::Extension;
    let mut state = PipeState::default();
    let mut diags = vec![];
    {
        let mut refs: [&mut dyn Extension; 8] = [
            &mut state.signature,
            &mut state.embed,
            &mut state.style,
            &mut state.host,
            &mut state.skin_part,
            &mut state.bindable,
            &mut state.databinding,
            &mut state.managed,
        ];
        diags.extend(passes::run_phase(
            &mut refs,
            passes::Phase::Parse1,
            program,
            types,
        ));
    }
    run_parse2_before_bindable(&mut state, program, types, &mut diags);
    register_host_bindables(&mut state);
    run_parse2_from_bindable(&mut state, program, types, &mut diags);
    {
        let mut refs: [&mut dyn Extension; 8] = [
            &mut state.signature,
            &mut state.embed,
            &mut state.style,
            &mut state.host,
            &mut state.skin_part,
            &mut state.bindable,
            &mut state.databinding,
            &mut state.managed,
        ];
        diags.extend(passes::run_phase(
            &mut refs,
            passes::Phase::Generate,
            program,
            types,
        ));
    }
    (state, diags)
}

/// `parse2` for slots 0–4 (Signature has none, Embed, Style has none,
/// HostComponent injects, SkinPart synthesizes).
fn run_parse2_before_bindable(
    state: &mut PipeState,
    program: &mut ast::Program,
    types: &std::collections::HashMap<String, passes::ClassInfo>,
    diags: &mut Vec<passes::Diag>,
) {
    use passes::Extension;
    diags.extend(state.signature.parse2(program, types));
    diags.extend(state.embed.parse2(program, types));
    diags.extend(state.style.parse2(program, types));
    diags.extend(state.host.parse2(program, types));
    diags.extend(state.skin_part.parse2(program, types));
}

/// `parse2` for slots 5–7 (Bindable wraps — including injected host
/// vars — DataBinding has none, Managed wraps).
fn run_parse2_from_bindable(
    state: &mut PipeState,
    program: &mut ast::Program,
    types: &std::collections::HashMap<String, passes::ClassInfo>,
    diags: &mut Vec<passes::Diag>,
) {
    use passes::Extension;
    diags.extend(state.bindable.parse2(program, types));
    diags.extend(state.databinding.parse2(program, types));
    diags.extend(state.managed.parse2(program, types));
}

/// Register HostComponent-injected vars into Bindable's parse1 plan so
/// the wrap sees them (the plan predates the injection).
fn register_host_bindables(state: &mut PipeState) {
    for (class_name, name, ty) in state.host.injected.clone() {
        let info = state
            .bindable
            .plan
            .entry(class_name.clone())
            .or_insert_with(|| binding::BindableInfo {
                class_name: class_name.clone(),
                ..Default::default()
            });
        if info.accessors.iter().any(|a| a.name == name) {
            continue;
        }
        info.accessors.push(binding::Accessor {
            name: name.clone(),
            ty,
            is_static: false,
            vis: crate::ast::Visibility::Public,
            prop_level: true,
            is_getter_setter: false,
            user_managed: false,
            backing_name: binding::BindableInfo::backing(&name),
            definition_is_getter: false,
        });
    }
}

/// [`rewrite::Plans`] view over a finished [`PipeState`].
#[must_use]
pub fn plans_of(state: &PipeState) -> rewrite::Plans<'_> {
    rewrite::Plans {
        bindable: Some(&state.bindable),
        managed: Some(&state.managed),
        embed: Some(&state.embed),
        host: Some(&state.host),
        databinding: Some(&state.databinding),
    }
}
