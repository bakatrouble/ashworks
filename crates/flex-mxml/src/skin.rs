//! Skin-class emitter (hand-rolled port of `media/SkinClass.vm`).
//!
//! The `.vm` template takes ~10 scalar booleans plus
//! `(packageName, className, baseClassName)` and gates small fixed code
//! blocks on them. This module is the same shape as an emitter: the
//! [`SkinFlags`] struct is the template context, [`generate_skin`] the
//! template body, owning every byte — no template engine (see
//! `docs/workflow/spike-templates.md`).
//!
//! The flags come from the `SkinExtension`/`HostComponent` analysis phase
//! in the full port; here they are supplied directly, exactly as the
//! `.vm` receives them pre-computed.

use crate::r#gen::{Emitter, GenOptions};

/// Template context for `SkinClass.vm`: scalar flags gating fixed blocks.
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the SkinClass.vm template context: one boolean per gated code block"
)]
#[derive(Debug, Clone)]
pub struct SkinFlags {
    /// `packageName` — empty for the top-level package.
    pub package: String,
    /// `className` of the generated skin.
    pub class_name: String,
    /// `baseClassName` the skin extends.
    pub base_class: String,
    /// `needsName`: wrap `name = createUniqueName(this)` in try/catch.
    pub needs_name: bool,
    /// `needsMeasuredWidth`: cache `_measuredWidth`.
    pub needs_measured_width: bool,
    /// `needsMeasuredHeight`: cache `_measuredHeight`.
    pub needs_measured_height: bool,
    /// `needsIBorder` + `needsBorderMetrics`: `borderMetrics` getter.
    pub needs_iborder: bool,
    pub needs_border_metrics: bool,
    /// `needsIFlexDisplayObject`: `measuredWidth/Height` accessors,
    /// `move`, `setActualSize`.
    pub needs_iflexdisplayobject: bool,
    /// `needsMove`: inside the `IFlexDisplayObject` block.
    pub needs_move: bool,
    /// `needsSetActualSize`: inside the `IFlexDisplayObject` block.
    pub needs_set_actual_size: bool,
    /// `needsToString`: `displayObjectToString` override.
    pub needs_to_string: bool,
}

impl SkinFlags {
    /// Minimal skin: plain class shell implementing the skin interfaces.
    #[must_use]
    pub fn minimal(package: &str, class_name: &str, base_class: &str) -> Self {
        SkinFlags {
            package: package.to_string(),
            class_name: class_name.to_string(),
            base_class: base_class.to_string(),
            needs_name: false,
            needs_measured_width: false,
            needs_measured_height: false,
            needs_iborder: false,
            needs_border_metrics: false,
            needs_iflexdisplayobject: false,
            needs_move: false,
            needs_set_actual_size: false,
            needs_to_string: false,
        }
    }
}

/// `GenOptions` view of the flags (package + class name only; the base
/// class and feature flags have no `GenOptions` counterpart).
#[must_use]
pub fn skin_options(flags: &SkinFlags) -> GenOptions {
    GenOptions::new(&flags.package, &flags.class_name)
}

/// Render the skin class (`SkinClass.vm` body) to AS3 text.
#[must_use]
pub fn generate_skin(flags: &SkinFlags) -> String {
    let mut e = Emitter::new();
    emit_skin_head(&mut e, flags);
    emit_skin_ctor(&mut e, flags);
    emit_skin_border(&mut e, flags);
    emit_skin_display(&mut e, flags);
    emit_skin_to_string(&mut e, flags);
    e.push_line("}");
    e.push_line("}");
    e.finish_code()
}

/// Package, imports, and class declaration (`SkinClass.vm` header).
fn emit_skin_head(e: &mut Emitter, flags: &SkinFlags) {
    if flags.package.is_empty() {
        e.push_line("package");
    } else {
        e.push_line(&format!("package {}", flags.package));
    }
    e.push_line("{");
    e.push_line(&format!("import {};", flags.base_class));
    if flags.needs_iborder && flags.needs_border_metrics {
        e.push_line("import mx.core.EdgeMetrics;");
    }
    e.push_line("import mx.core.IBorder;");
    e.push_line("import mx.core.IFlexAsset;");
    e.push_line("import mx.core.IFlexDisplayObject;");
    e.push_line("import mx.utils.NameUtil;");
    e.push_blank();
    e.push_line("[ExcludeClass]");
    e.push_line(&format!(
        "public class {} extends {}",
        flags.class_name, flags.base_class
    ));
    e.push_line("    implements IBorder, IFlexAsset, IFlexDisplayObject");
    e.push_line("{");
}

/// Constructor with the `needsName` try/catch and the measured-size cache.
fn emit_skin_ctor(e: &mut Emitter, flags: &SkinFlags) {
    e.push_line(&format!("    public function {}()", flags.class_name));
    e.push_line("    {");
    e.push_line("        super();");
    e.push_blank();
    if flags.needs_name {
        e.push_line("        try");
        e.push_line("        {");
        e.push_line("            name = NameUtil.createUniqueName(this);");
        e.push_line("        }");
        e.push_line("        catch(e:Error)");
        e.push_line("        {");
        e.push_line("        }");
        e.push_blank();
    }
    if flags.needs_measured_width {
        e.push_line("        _measuredWidth = width;");
    }
    if flags.needs_measured_height {
        e.push_line("        _measuredHeight = height;");
    }
    if flags.needs_measured_width || flags.needs_measured_height {
        e.push_blank();
    }
    e.push_line("    }");
    e.push_blank();
}

/// `borderMetrics` getter (`needsIBorder` + `needsBorderMetrics`).
fn emit_skin_border(e: &mut Emitter, flags: &SkinFlags) {
    if !(flags.needs_iborder && flags.needs_border_metrics) {
        return;
    }
    e.push_line("    public function get borderMetrics():EdgeMetrics");
    e.push_line("    {");
    e.push_line("        if (scale9Grid == null)");
    e.push_line("        {");
    e.push_line("            return EdgeMetrics.EMPTY;");
    e.push_line("        }");
    e.push_line("        else");
    e.push_line("        {");
    e.push_line("            return new EdgeMetrics(scale9Grid.left,");
    e.push_line("                                   scale9Grid.top,");
    e.push_line("                                   Math.ceil(measuredWidth - scale9Grid.right),");
    e.push_line(
        "                                   Math.ceil(measuredHeight - scale9Grid.bottom));",
    );
    e.push_line("        }");
    e.push_line("    }");
    e.push_blank();
}

/// `IFlexDisplayObject` block: measured accessors, `move`,
/// `setActualSize`.
fn emit_skin_display(e: &mut Emitter, flags: &SkinFlags) {
    if !flags.needs_iflexdisplayobject {
        return;
    }
    if flags.needs_measured_height {
        e.push_line("    private var _measuredHeight:Number;");
        e.push_blank();
        e.push_line("    public function get measuredHeight():Number");
        e.push_line("    {");
        e.push_line("        return _measuredHeight;");
        e.push_line("    }");
        e.push_blank();
    }
    if flags.needs_measured_width {
        e.push_line("    private var _measuredWidth:Number;");
        e.push_blank();
        e.push_line("    public function get measuredWidth():Number");
        e.push_line("    {");
        e.push_line("        return _measuredWidth;");
        e.push_line("    }");
        e.push_blank();
    }
    if flags.needs_move {
        e.push_line("    public function move(x:Number, y:Number):void");
        e.push_line("    {");
        e.push_line("        this.x = x;");
        e.push_line("        this.y = y;");
        e.push_line("    }");
        e.push_blank();
    }
    if flags.needs_set_actual_size {
        e.push_line("    public function setActualSize(newWidth:Number, newHeight:Number):void");
        e.push_line("    {");
        e.push_line("        if (width != newWidth)");
        e.push_line("        {");
        e.push_line("            width = newWidth;");
        e.push_line("        }");
        e.push_blank();
        e.push_line("        if (height != newHeight)");
        e.push_line("        {");
        e.push_line("            height = newHeight;");
        e.push_line("        }");
        e.push_line("    }");
        e.push_blank();
    }
}

/// `toString` override (`needsToString`).
fn emit_skin_to_string(e: &mut Emitter, flags: &SkinFlags) {
    if !flags.needs_to_string {
        return;
    }
    e.push_line("    override public function toString():String");
    e.push_line("    {");
    e.push_line("        return NameUtil.displayObjectToString(this);");
    e.push_line("    }");
    e.push_blank();
}
