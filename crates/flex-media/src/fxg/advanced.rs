//! FXG advanced-graphics symbol classes (Java
//! `FlexFXG2SWFTranscoder.advancedGraphics`, `:221-287,350-452`).
//! Split from `emit::mod` for the layout/clippy line caps.

use super::emit::FxgSwfSprite;

/// One advanced-graphics generated class: Java `FXGSymbolClass` from
/// `FlexFXG2SWFTranscoder.mask`/`advancedGraphics`.
#[derive(Debug, Clone)]
pub struct FxgAdvancedClass {
    /// `Maskee` for masked nodes, `Mask` for luminosity masks.
    pub kind: AdvancedKind,

    /// Fully-qualified generated class name (`fxg.views.x_Maskee<draw>`).
    pub qualified_name: String,
    /// Index into `FxgSwf::main.groups` of the sprite this class binds.
    pub group_index: usize,
    /// Generated AS3 source.
    pub source: String,
}

use super::text::AdvancedKind;
use super::tree::{FxgNode, parse_fxg_tree};

/// Java `FlexFXG2SWFTranscoder.mask`/`advancedGraphics`
/// (`:221-287`, `:350-452`): nodes with alpha/luminosity masks or
/// PixelBender blends get an extra generated symbol class bound to
/// their sprite. The sprite ids are the group sprites emitted by
/// `emit_node`; this walk returns them by group index in document
/// order so the linker can bind `SymbolClass` entries.
pub(super) fn advanced_classes(
    bytes: &[u8],
    main: &FxgSwfSprite,
    package: &str,
    class_name: &str,
) -> Vec<FxgAdvancedClass> {
    use super::blend::is_pixel_bender;
    use super::text::{AdvancedKind, JavaRandom, create_unique_name};
    let Ok(root) = parse_fxg_tree(bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut rng = JavaRandom::new(0xA5A5_5A5A);
    let mut group_index = 0usize;
    // Walk main art in emit order (the depth-first order emit_node
    // pushes groups). Every node that produces a group is visited.
    fn walk(
        node: &FxgNode,
        group_index: &mut usize,
        out: &mut Vec<FxgAdvancedClass>,
        rng: &mut JavaRandom,
        package: &str,
        class_name: &str,
    ) {
        // Reference evidence (fxg2 package-form link report): the
        // generated Maskee classes correspond to the three non-clip
        // mask nodes only; the PixelBender blend nodes emit their
        // shader classes separately (documented residue).
        let node_group = *group_index;
        if matches!(node.name.as_str(), "Group" | "RichText" | "TextGraphic") {
            *group_index += 1;
        }
        let advanced = matches!(
            node.name.as_str(),
            "Group" | "Rect" | "Ellipse" | "Path" | "Line" | "RichText" | "TextGraphic"
        ) && matches!(node.attr("maskType"), Some("alpha" | "luminosity"));
        if is_pixel_bender(node.attr("blendMode")) {
            // FlexFXG2SWFTranscoder.graphicContentNode sends non-text
            // nodes with PixelBender blends to advancedGraphics with
            // SymbolClassType.SHAPE (`:309-315`): a `Shape` subclass
            // assigning `this.blendShader`.
            let simple = create_unique_name(class_name, rng);
            let qualified = if package.is_empty() {
                simple.clone()
            } else {
                format!("{package}.{simple}")
            };
            let shader = node.attr("blendMode").unwrap_or("").to_lowercase();
            let shader_class = match shader.as_str() {
                "colordodge" => "ColorDodgeShader",
                "colorburn" => "ColorBurnShader",
                "exclusion" => "ExclusionShader",
                "softlight" => "SoftLightShader",
                "hue" => "HueShader",
                "saturation" => "SaturationShader",
                "color" => "ColorShader",
                "luminosity" => "LuminosityShader",
                _ => "",
            };
            let source = format!(
                "package {package}\n{{\n\nimport flash.display.Shape;\n\
                 import mx.graphics.shaderClasses.{shader_class};\n\n\
                 public class {simple} extends Shape\n{{\n    public function {simple}()\n\
                 {{\n        super();\n        this.cacheAsBitmap = true;\n\
                 this.blendShader = new {shader_class}();\n    }}\n}}\n}}\n"
            );
            out.push(FxgAdvancedClass {
                kind: AdvancedKind::Blend,
                qualified_name: qualified,
                group_index: node_group,
                source,
            });
        }
        if advanced {
            let base = format!("{class_name}_Maskee");
            let simple = create_unique_name(&base, rng);
            let qualified = if package.is_empty() {
                simple.clone()
            } else {
                format!("{package}.{simple}")
            };
            // Java advancedGraphics (`:419-431`): group/sprite maskees
            // mask `getChildAt(maskIndex)`; shape maskees use
            // `this.parent.getChildAt(maskIndex)`. The mask is placed
            // first in its parent's display list, so index 0 for
            // group-form masks (the common case).
            let mask_line = if node.name == "Group" {
                "        this.mask = this.getChildAt(0);\n"
            } else {
                "        this.mask = this.parent.getChildAt(0);\n"
            };
            let source = format!(
                "package {package}\n{{\n\nimport flash.display.Sprite;\n\
                 public class {simple} extends Sprite\n{{\n    public function {simple}()\n\
                 {{\n        super();\n        this.cacheAsBitmap = true;\n{mask_line}    }}\n}}\n}}\n"
            );
            out.push(FxgAdvancedClass {
                kind: AdvancedKind::Maskee,
                qualified_name: qualified,
                group_index: node_group,
                source,
            });
        }
        for child in &node.children {
            walk(child, group_index, out, rng, package, class_name);
        }
    }
    for child in &root.children {
        walk(
            child,
            &mut group_index,
            &mut out,
            &mut rng,
            package,
            class_name,
        );
    }
    // Luminosity masks get the ShaderFilter class bound to the mask
    // sprite (FlexFXG2SWFTranscoder.java:239-283); alpha masks only get
    // the Maskee class above. Count the luminosity-masked nodes in the
    // tree, not all advanced nodes.
    fn count_lum(node: &FxgNode) -> usize {
        let own = usize::from(matches!(node.attr("maskType"), Some("luminosity")));
        own + node.children.iter().map(count_lum).sum::<usize>()
    }
    let lum = root.children.iter().map(count_lum).sum::<usize>();
    for _ in 0..lum {
        let simple = create_unique_name(&format!("{class_name}_Mask"), &mut rng);
        let qualified = if package.is_empty() {
            simple.clone()
        } else {
            format!("{package}.{simple}")
        };
        let source = format!(
            "package {package}\n{{\n\nimport flash.display.Sprite;\n\
             import spark.filters.ShaderFilter;\n\
             import mx.graphics.shaderClasses.LuminosityMaskShader;\n\n\
             public class {simple} extends Sprite\n{{\n    public function {simple}()\n\
             {{\n        super();\n        this.cacheAsBitmap = true;\n\
             var shader:LuminosityMaskShader = new LuminosityMaskShader();\n\
             shader.mode = 0;\n\
             var filter:ShaderFilter = new ShaderFilter(shader);\n\
             this.filters = [filter.clone()];\n    }}\n}}\n}}\n"
        );
        out.push(FxgAdvancedClass {
            kind: AdvancedKind::Mask,
            qualified_name: qualified,
            group_index: 0,
            source,
        });
    }
    // The group indexing above only advances for group-producing nodes;
    // clamp to the emitted sprite count (synthetic fixtures where the
    // walker and emitter disagree degrade safely rather than panic).
    let count = main.groups.len();
    out.retain(|c| c.group_index < count || c.kind == AdvancedKind::Mask);
    out
}
