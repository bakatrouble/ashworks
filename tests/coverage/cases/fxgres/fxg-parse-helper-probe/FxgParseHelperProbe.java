import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.List;

import com.adobe.fxg.FXGConstants;
import com.adobe.fxg.FXGVersion;
import com.adobe.internal.fxg.dom.AbstractFXGNode;
import com.adobe.internal.fxg.dom.DOMParserHelper;
import com.adobe.internal.fxg.dom.GraphicNode;
import com.adobe.internal.fxg.dom.richtext.TextHelper;
import com.adobe.internal.fxg.dom.types.FillMode;
import com.adobe.internal.fxg.dom.types.InterpolationMethod;
import com.adobe.internal.fxg.dom.types.MaskType;
import com.adobe.internal.fxg.dom.types.SpreadMethod;

/** Residual DOMParserHelper / TextHelper value arms (fxgres): valid values,
 *  invalid values, and out-of-range values under both normal and
 *  greater-than-compiler documents. */
public class FxgParseHelperProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static class BareNode extends AbstractFXGNode {
        public String getNodeName() { return "Bare"; }
    }

    static BareNode node(boolean greater) {
        GraphicNode g = new GraphicNode();
        t(() -> g.setAttribute("version", "2.0"));
        g.setVersionGreaterThanCompiler(greater);
        g.setDocumentName("probe.fxg");
        g.setCompilerVersion(FXGVersion.v2_0);
        BareNode n = new BareNode();
        n.setDocumentNode(g);
        return n;
    }

    static List<String> constantValues() {
        List<String> out = new ArrayList<String>();
        for (Field f : FXGConstants.class.getFields()) {
            if (f.getName().endsWith("_VALUE") && f.getType() == String.class) {
                try { out.add((String) f.get(null)); } catch (Throwable ignored) { }
            }
        }
        return out;
    }

    public static void main(String[] args) throws Exception {
        BareNode n = node(false);
        BareNode ng = node(true);
        List<String> values = constantValues();

        // ---- DOMParserHelper scalar parsers ----
        t(() -> DOMParserHelper.parseBoolean(n, "true", "b"));
        t(() -> DOMParserHelper.parseBoolean(n, "false", "b"));
        t(() -> DOMParserHelper.parseBoolean(n, "bogus", "b"));       // throw arm
        t(() -> DOMParserHelper.parseRGB(n, "#FF00AA", "color"));
        t(() -> DOMParserHelper.parseRGB(n, "FF00AA", "color"));      // throw arm
        t(() -> DOMParserHelper.parseRGB(n, "#GGGGGG", "color"));     // throw arm
        t(() -> DOMParserHelper.parseDouble(n, "3.5", "d"));
        t(() -> DOMParserHelper.parseDouble(n, "bogus", "d"));        // throw arm
        t(() -> DOMParserHelper.parseDouble(n, "0.5", "d", 0.0, 1.0, 0.0));
        t(() -> DOMParserHelper.parseDouble(n, "9.9", "d", 0.0, 1.0, 0.0));   // out-of-range throw
        t(() -> DOMParserHelper.parseDouble(ng, "9.9", "d", 0.0, 1.0, 0.25)); // greater -> default
        t(() -> DOMParserHelper.parseDouble(n, "bogus", "d", 0.0, 1.0, 0.0)); // NFE throw
        t(() -> DOMParserHelper.parsePercent(n, "50%", "p"));
        t(() -> DOMParserHelper.parsePercent(n, "50", "p"));
        t(() -> DOMParserHelper.parsePercent(n, "x%", "p"));          // InvalidPercent catch
        t(() -> DOMParserHelper.parsePercent(n, "x", "p"));           // plain throw
        t(() -> DOMParserHelper.parsePercent(n, "", "p"));            // empty -> parseDouble throw
        t(() -> DOMParserHelper.parseNumberPercent(n, "50%", "p", 0, 100, 0));
        t(() -> DOMParserHelper.parseNumberPercent(n, "50", "p", 0, 100, 0));
        t(() -> DOMParserHelper.parseNumberPercent(n, "150%", "p", 0, 100, 0));  // range throw
        t(() -> DOMParserHelper.parseNumberPercent(ng, "150%", "p", 0, 100, 7)); // greater default
        t(() -> DOMParserHelper.parseNumberPercent(n, "x%", "p", 0, 100, 0));    // InvalidPercent
        t(() -> DOMParserHelper.parseNumberPercentWithSeparateRange(n, "50%", "p", 0, 10, 0, 100, 0));
        t(() -> DOMParserHelper.parseNumberPercentWithSeparateRange(n, "5", "p", 0, 10, 0, 100, 0));
        t(() -> DOMParserHelper.parseNumberPercentWithSeparateRange(n, "x%", "p", 0, 10, 0, 100, 0));
        t(() -> DOMParserHelper.parseNumberPercentWithSeparateRange(ng, "50", "p", 0, 10, 0, 100, 3));
        t(() -> DOMParserHelper.parseFloat(n, "1.5"));
        t(() -> DOMParserHelper.parseFloat(n, "bogus"));              // throw arm
        t(() -> DOMParserHelper.parseInt(n, "42", "i"));
        t(() -> DOMParserHelper.parseInt(n, "bogus", "i"));           // throw arm
        t(() -> DOMParserHelper.parseInt(n, "2", "i", 1, 3, 1));
        t(() -> DOMParserHelper.parseInt(n, "99", "i", 1, 3, 1));     // out-of-range throw
        t(() -> DOMParserHelper.parseInt(ng, "99", "i", 1, 3, 2));    // greater -> default
        t(() -> DOMParserHelper.parseIdentifier(n, "abc_1", "id", "def"));
        t(() -> DOMParserHelper.parseIdentifier(n, "1bad", "id", "def"));  // throw arm
        t(() -> DOMParserHelper.parseIdentifier(ng, "1bad", "id", "def")); // greater -> default
        t(() -> DOMParserHelper.parseIdentifier(n, "", "id", "def"));      // empty throw arm

        // enum parsers: valid values (explicit) + invalid under both documents
        t(() -> DOMParserHelper.parseInterpolationMethod(n, "rgb", "m", InterpolationMethod.RGB));
        t(() -> DOMParserHelper.parseInterpolationMethod(n, "linearRGB", "m", InterpolationMethod.RGB));
        t(() -> DOMParserHelper.parseInterpolationMethod(n, "bogus", "m", InterpolationMethod.RGB));
        t(() -> DOMParserHelper.parseInterpolationMethod(ng, "bogus", "m", InterpolationMethod.RGB));
        for (String v : values) {
            t(() -> DOMParserHelper.parseMaskType(n, v, "m", MaskType.ALPHA));
            t(() -> DOMParserHelper.parseFillMode(n, v, "m", FillMode.SCALE));
            t(() -> DOMParserHelper.parseSpreadMethod(n, v, "m", SpreadMethod.PAD));
        }
        t(() -> DOMParserHelper.parseMaskType(n, "bogus", "m", MaskType.ALPHA));
        t(() -> DOMParserHelper.parseMaskType(ng, "bogus", "m", MaskType.ALPHA));
        t(() -> DOMParserHelper.parseFillMode(n, "bogus", "m", FillMode.SCALE));
        t(() -> DOMParserHelper.parseFillMode(ng, "bogus", "m", FillMode.SCALE));
        t(() -> DOMParserHelper.parseSpreadMethod(n, "bogus", "m", SpreadMethod.PAD));
        t(() -> DOMParserHelper.parseSpreadMethod(ng, "bogus", "m", SpreadMethod.PAD));

        // DOMParserHelper constructor (utility class)
        t(() -> {
            try {
                Constructor<DOMParserHelper> c = DOMParserHelper.class.getDeclaredConstructor();
                c.setAccessible(true);
                c.newInstance();
            } catch (Throwable ignored) { }
        });

        // ---- TextHelper enum getters: sweep every FXG *_VALUE constant ----
        for (Method m : TextHelper.class.getDeclaredMethods()) {
            if (!Modifier.isStatic(m.getModifiers()) || m.getParameterTypes().length != 2) {
                continue;
            }
            if (m.getReturnType() == String.class || m.getReturnType() == boolean.class) {
                continue;
            }
            m.setAccessible(true);
            for (String v : values) {
                final String val = v;
                t(() -> {
                    try { m.invoke(null, n, val); } catch (Throwable ignored) { }
                });
            }
            t(() -> {
                try { m.invoke(null, n, "bogus123"); } catch (Throwable ignored) { }
            });
        }
        t(() -> TextHelper.parseTabStops(n, "S10 E20 C30"));
        t(() -> TextHelper.parseTabStops(n, "10 20"));
        t(() -> TextHelper.parseTabStops(n, "D5|foo"));
        t(() -> TextHelper.parseTabStops(n, "bogus!!"));
        t(() -> TextHelper.parseTabStops(n, ""));
        t(() -> TextHelper.ignorableWhitespace("   "));
        t(() -> TextHelper.ignorableWhitespace(""));
        t(() -> TextHelper.ignorableWhitespace(" x "));
        t(() -> TextHelper.ignorableWhitespace("x"));
        t(() -> {
            try {
                Constructor<TextHelper> c = TextHelper.class.getDeclaredConstructor();
                c.setAccessible(true);
                c.newInstance();
            } catch (Throwable ignored) { }
        });

        System.out.println("FxgParseHelperProbe done");
    }
}
