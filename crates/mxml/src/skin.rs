//! Skin-class emitter (hand-rolled port of `media/SkinClass.vm`).
//!
//! The `.vm` template takes ~10 scalar booleans plus
//! `(packageName, className, baseClassName)` and gates small fixed code
//! blocks on them. This module is the same shape as an emitter: the
//! [`SkinFlags`] struct is the template context, [`generate_skin`] the
//! template body, owning every byte — no template engine (see
//!).
//!
//! The flags come from the `SkinExtension`/`HostComponent` analysis phase
//! in the full port; here they are supplied directly, exactly as the
//! `.vm` receives them pre-computed.

use crate::r#gen::GenOptions;

/// Template context for `SkinClass.vm`: scalar flags gating fixed blocks.
#[expect(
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

/// Render the skin class (`SkinClass.vm` body) to AS3 text,
/// composed from genco-as3 items (round 3): `PackageItem`
/// plus `ClassItem` plus member items, rendered once. The deltas
/// vs the manual line emitter are formatting-only (verified by
/// whitespace-stripped snapshot equality): `implements` shares the
/// class-declaration line, the `EdgeMetrics` return wraps to one
/// line, and blank separator lines render as single-space lines.
#[must_use]
pub fn generate_skin(flags: &SkinFlags) -> String {
    use genco_lang_as3::{ClassItem, MetadataItem, PackageItem, Tokens};

    let mut members = Tokens::new();
    member_line(&mut members, ctor_tokens(flags));
    blank_line(&mut members);
    if flags.needs_iborder && flags.needs_border_metrics {
        member_line(&mut members, border_member());
        blank_line(&mut members);
    }
    if flags.needs_iflexdisplayobject {
        display_members(flags, &mut members);
    }
    if flags.needs_to_string {
        member_line(&mut members, to_string_member());
        blank_line(&mut members);
    }
    let class = ClassItem::tokens(
        "public",
        &flags.class_name,
        Some(&flags.base_class),
        &["IBorder", "IFlexAsset", "IFlexDisplayObject"],
        &members,
    );
    let mut body = Tokens::new();
    body.append(" ");
    body.push();
    body.append(MetadataItem::tokens("ExcludeClass", &[], &Tokens::new()));
    body.push();
    body.append(class);
    let mut imports: Vec<&str> = vec![&flags.base_class];
    if flags.needs_iborder && flags.needs_border_metrics {
        imports.push("mx.core.EdgeMetrics");
    }
    imports.extend([
        "mx.core.IBorder",
        "mx.core.IFlexAsset",
        "mx.core.IFlexDisplayObject",
        "mx.utils.NameUtil",
    ]);
    let tokens = PackageItem::tokens(&flags.package, &imports, &body);
    skin_format_options()
        .format_file(&tokens)
        .unwrap_or_default()
}

fn skin_format_options() -> genco_lang_as3::FormatOptions {
    genco_lang_as3::FormatOptions {
        insert_spaces: true,
        tab_size: 4,
        open_brace_new_line: true,
        indent_package_contents: false,
        insert_space_after_type_colon: false,
        // Royale/Flex reference style keeps `else` on its
        // own line (goldens).
        insert_new_line_else: true,
        ..genco_lang_as3::FormatOptions::default()
    }
}

fn blank_line(tokens: &mut genco_lang_as3::Tokens) {
    tokens.push();
    tokens.append(" ");
}

fn member_line(tokens: &mut genco_lang_as3::Tokens, item: genco_lang_as3::Tokens) {
    tokens.push();
    tokens.append(item);
}

fn params<'a>(pairs: &[(&'a str, &'a str)]) -> Vec<genco_lang_as3::Parameter<'a>> {
    pairs
        .iter()
        .map(|(name, ty)| genco_lang_as3::Parameter {
            name,
            ty: Some(ty),
            default: None,
        })
        .collect()
}

/// Constructor (`needsName` try/catch, measured-size cache).
fn ctor_tokens(flags: &SkinFlags) -> genco_lang_as3::Tokens {
    use genco::quote;
    use genco_lang_as3::{FunctionItem, Tokens, TryItem};

    let mut body = Tokens::new();
    body.append(quote!(super();));
    body.push();
    body.append(" ");
    if flags.needs_name {
        let catch_body = Tokens::new();
        body.push();
        body.append(TryItem::tokens(
            &quote!(name = NameUtil.createUniqueName(this);),
            &[genco_lang_as3::Catch {
                ty: "Error",
                name: "e",
                body: &catch_body,
            }],
            None,
        ));
        body.push();
        body.append(" ");
    }
    if flags.needs_measured_width {
        body.push();
        body.append(quote!(_measuredWidth = width;));
    }
    if flags.needs_measured_height {
        body.push();
        body.append(quote!(_measuredHeight = height;));
    }
    if flags.needs_measured_width || flags.needs_measured_height {
        body.push();
        body.append(" ");
    }
    FunctionItem::tokens("public", &flags.class_name, &[], None, &body)
}

/// `borderMetrics` getter (`needsIBorder` + `needsBorderMetrics`).
fn border_member() -> genco_lang_as3::Tokens {
    use genco::quote;
    use genco_lang_as3::{FunctionItem, Tokens};

    let else_body: Tokens = quote!(return new EdgeMetrics(scale9Grid.left, scale9Grid.top, Math.ceil(measuredWidth - scale9Grid.right), Math.ceil(measuredHeight - scale9Grid.bottom)););
    let if_item = genco_lang_as3::IfItem::tokens(
        &quote!(scale9Grid == null),
        &quote!(return EdgeMetrics.EMPTY;),
        Some(&else_body),
    );
    FunctionItem::tokens(
        "public",
        "get borderMetrics",
        &[],
        Some("EdgeMetrics"),
        &if_item,
    )
}

/// `IFlexDisplayObject` block: measured accessors (height first),
/// `move`, `setActualSize` — appended in emission order.
fn display_members(flags: &SkinFlags, members: &mut genco_lang_as3::Tokens) {
    use genco::quote;
    use genco_lang_as3::{FunctionItem, SequenceItem, VariableItem};

    if flags.needs_measured_height {
        member_line(
            members,
            VariableItem::tokens("private", false, "_measuredHeight", Some("Number"), None),
        );
        blank_line(members);
        member_line(
            members,
            FunctionItem::tokens(
                "public",
                "get measuredHeight",
                &[],
                Some("Number"),
                &quote!(return _measuredHeight;),
            ),
        );
        blank_line(members);
    }
    if flags.needs_measured_width {
        member_line(
            members,
            VariableItem::tokens("private", false, "_measuredWidth", Some("Number"), None),
        );
        blank_line(members);
        member_line(
            members,
            FunctionItem::tokens(
                "public",
                "get measuredWidth",
                &[],
                Some("Number"),
                &quote!(return _measuredWidth;),
            ),
        );
        blank_line(members);
    }
    if flags.needs_move {
        let body = SequenceItem::tokens(&[quote!(this.x = x;), quote!(this.y = y;)]);
        member_line(
            members,
            FunctionItem::tokens(
                "public",
                "move",
                &params(&[("x", "Number"), ("y", "Number")]),
                Some("void"),
                &body,
            ),
        );
        blank_line(members);
    }
    if flags.needs_set_actual_size {
        let width_if = genco_lang_as3::IfItem::tokens(
            &quote!(width != newWidth),
            &quote!(width = newWidth;),
            None,
        );
        let height_if = genco_lang_as3::IfItem::tokens(
            &quote!(height != newHeight),
            &quote!(height = newHeight;),
            None,
        );
        let body = SequenceItem::tokens(&[width_if, height_if]);
        member_line(
            members,
            FunctionItem::tokens(
                "public",
                "setActualSize",
                &params(&[("newWidth", "Number"), ("newHeight", "Number")]),
                Some("void"),
                &body,
            ),
        );
        blank_line(members);
    }
}

/// `toString` override (`needsToString`).
fn to_string_member() -> genco_lang_as3::Tokens {
    genco_lang_as3::FunctionItem::tokens(
        "override public",
        "toString",
        &[],
        Some("String"),
        &genco::quote!(return NameUtil.displayObjectToString(this);),
    )
}
