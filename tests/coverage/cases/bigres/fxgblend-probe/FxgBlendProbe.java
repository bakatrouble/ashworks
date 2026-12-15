import com.adobe.internal.fxg.dom.GroupNode;
import com.adobe.internal.fxg.dom.RectNode;
import com.adobe.internal.fxg.dom.types.BlendMode;

/** Direct probe: GraphicContentNode.parseBlendMode switch (every FXG blend
 * mode value, case variants, whitespace, unknown value, empty value) via the
 * public setAttribute("blendMode", ...) entry on concrete FXG nodes. */
public class FxgBlendProbe
{
    public static void main(String[] args)
    {
        String[] modes = {
            // exact FXGConstants FXG_BLENDMODE_*_VALUE strings
            "add", "alpha", "auto", "darken", "difference", "erase",
            "hardlight", "invert", "layer", "lighten", "multiply", "normal",
            "subtract", "screen", "overlay", "colordodge", "colorburn",
            "exclusion", "softlight", "hue", "saturation", "color",
            "luminosity",
            // miss variants: camelCase, upper case, padded, empty, unknown
            "colorDodge", "hardLight", "NORMAL", "Multiply", "SCREEN",
            " colorDodge ", "", "unknownMode",
        };
        for (String m : modes)
        {
            GroupNode g = new GroupNode();
            try { g.setAttribute("blendMode", m); }
            catch (Exception ex) { System.out.println("group " + m + " ex=" + ex.getClass().getSimpleName()); }
            RectNode r = new RectNode();
            try { r.setAttribute("blendMode", m); }
            catch (Exception ex) { System.out.println("rect " + m + " ex=" + ex.getClass().getSimpleName()); }
        }
        System.out.println("modes=" + BlendMode.class.getEnumConstants().length);
    }
}
