import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.List;

import com.adobe.fxg.FXGConstants;
import com.adobe.fxg.FXGVersion;
import com.adobe.internal.fxg.dom.AbstractFXGNode;
import com.adobe.internal.fxg.dom.CDATANode;
import com.adobe.internal.fxg.dom.ContentPropertyNode;
import com.adobe.internal.fxg.dom.DefinitionNode;
import com.adobe.internal.fxg.dom.EllipseNode;
import com.adobe.internal.fxg.dom.GradientEntryNode;
import com.adobe.internal.fxg.dom.GraphicContext;
import com.adobe.internal.fxg.dom.GraphicNode;
import com.adobe.internal.fxg.dom.GroupDefinitionNode;
import com.adobe.internal.fxg.dom.GroupNode;
import com.adobe.internal.fxg.dom.LibraryNode;
import com.adobe.internal.fxg.dom.LineNode;
import com.adobe.internal.fxg.dom.MaskPropertyNode;
import com.adobe.internal.fxg.dom.PathNode;
import com.adobe.internal.fxg.dom.PlaceObjectNode;
import com.adobe.internal.fxg.dom.RectNode;
import com.adobe.internal.fxg.dom.TextGraphicNode;
import com.adobe.internal.fxg.dom.TextNode;
import com.adobe.internal.fxg.dom.fills.BitmapFillNode;
import com.adobe.internal.fxg.dom.fills.LinearGradientFillNode;
import com.adobe.internal.fxg.dom.fills.RadialGradientFillNode;
import com.adobe.internal.fxg.dom.fills.SolidColorFillNode;
import com.adobe.internal.fxg.dom.filters.BevelFilterNode;
import com.adobe.internal.fxg.dom.filters.BlurFilterNode;
import com.adobe.internal.fxg.dom.filters.ColorMatrixFilterNode;
import com.adobe.internal.fxg.dom.filters.DropShadowFilterNode;
import com.adobe.internal.fxg.dom.filters.GlowFilterNode;
import com.adobe.internal.fxg.dom.richtext.DivNode;
import com.adobe.internal.fxg.dom.richtext.ImgNode;
import com.adobe.internal.fxg.dom.richtext.LinkNode;
import com.adobe.internal.fxg.dom.richtext.BRNode;
import com.adobe.internal.fxg.dom.richtext.ParagraphNode;
import com.adobe.internal.fxg.dom.richtext.SpanNode;
import com.adobe.internal.fxg.dom.richtext.TabNode;
import com.adobe.internal.fxg.dom.richtext.TCYNode;
import com.adobe.internal.fxg.dom.richtext.TextLayoutFormatNode;
import com.adobe.internal.fxg.dom.richtext.TextPropertyNode;
import com.adobe.internal.fxg.dom.strokes.LinearGradientStrokeNode;
import com.adobe.internal.fxg.dom.strokes.RadialGradientStrokeNode;
import com.adobe.internal.fxg.dom.strokes.SolidColorStrokeNode;
import com.adobe.internal.fxg.dom.transforms.ColorTransformNode;
import com.adobe.internal.fxg.dom.transforms.MatrixNode;
import flex2.compiler.fxg.FlexSpanNode;

/** Residual FXG DOM probes: filters, library/place-object, fills/strokes,
 *  transforms, richtext/text leaf nodes, content/delegate nodes (fxgres). */
public class FxgDomResProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static GraphicNode doc(String version, boolean greater) {
        GraphicNode g = new GraphicNode();
        t(() -> g.setAttribute("version", version));
        g.setVersionGreaterThanCompiler(greater);
        g.setDocumentName("probe.fxg");
        g.setCompilerVersion(FXGVersion.v2_0);
        return g;
    }

    static class BareNode extends AbstractFXGNode {
        public String getNodeName() { return "Bare"; }
    }

    static List<String> attributeNames() {
        List<String> out = new ArrayList<String>();
        for (Field f : FXGConstants.class.getFields()) {
            if (f.getName().endsWith("_ATTRIBUTE") && f.getType() == String.class) {
                try { out.add((String) f.get(null)); } catch (Throwable ignored) { }
            }
        }
        return out;
    }

    static final String[] VALUE_POOL = {
        "1", "true", "false", "#FF0000", "normal", "italic", "bold", "auto",
        "0", "left", "round", "10%", "en-US", "square", "reflect", "pad"
    };

    /** Sweep every FXG attribute name (from FXGConstants) over a node with a
     *  small value pool; matching branches parse with one pooled value. */
    static void sweep(AbstractFXGNode node, List<String> attrs) {
        for (String attr : attrs) {
            for (String v : VALUE_POOL) {
                t(() -> node.setAttribute(attr, v));
            }
        }
    }

    static void attrs(AbstractFXGNode node, String[][] pairs) {
        for (String[] p : pairs) {
            t(() -> node.setAttribute(p[0], p[1]));
        }
    }

    static void setField(Object target, Class<?> cls, String name, Object value) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    static Object getField(Object target, Class<?> cls, String name) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(target);
    }

    public static void main(String[] args) throws Exception {
        List<String> allAttrs = attributeNames();

        // ---- ColorMatrixFilterNode ----
        ColorMatrixFilterNode cm = new ColorMatrixFilterNode();
        cm.setDocumentNode(doc("2.0", false));
        t(cm::getNodeName);
        t(cm::getId);
        t(() -> cm.setAttribute("matrix",
            "1,0,0,0,0,0,1,0,0,0,0,0,1,0,0,0,0,0,1,0"));   // valid 20-value matrix
        t(() -> cm.setAttribute("matrix", "1,2,3"));          // short token list
        t(() -> cm.setAttribute("matrix", "1,2,bogus"));      // InvalidColorMatrix catch
        t(() -> cm.setAttribute("id", "cm1"));                // super arm
        cm.setDocumentNode(doc("2.0", true));
        t(() -> cm.setAttribute("bogus", "x"));               // super logs+returns

        // ---- AbstractFilterNode.getBevelType via BevelFilterNode.type ----
        BevelFilterNode bev = new BevelFilterNode();
        bev.setDocumentNode(doc("2.0", false));
        t(bev::getNodeName);
        t(() -> bev.setAttribute("blurX", "2"));
        t(() -> bev.setAttribute("blurY", "2"));
        t(() -> bev.setAttribute("angle", "45"));
        t(() -> bev.setAttribute("distance", "2"));
        t(() -> bev.setAttribute("type", "inner"));           // INNER arm
        t(() -> bev.setAttribute("type", "outer"));           // OUTER arm
        t(() -> bev.setAttribute("type", "full"));            // FULL arm
        t(() -> bev.setAttribute("type", "bogus"));           // UnknownBevelType throw
        attrs(bev, new String[][]{
            {"highlightAlpha", "0.5"}, {"shadowAlpha", "0.25"},
            {"highlightColor", "#FFFFFF"}, {"shadowColor", "#000000"},
            {"quality", "2"}, {"knockout", "true"}, {"strength", "1.5"}});
        bev.setDocumentNode(doc("2.0", true));
        t(() -> bev.setAttribute("bogus", "x"));

        // ---- Blur / Glow / DropShadow filters ----
        BlurFilterNode blur = new BlurFilterNode();
        blur.setDocumentNode(doc("2.0", false));
        t(blur::getNodeName);
        t(blur::getId);
        t(() -> blur.setId("b1"));
        t(blur::getId);
        attrs(blur, new String[][]{{"blurX", "3"}, {"blurY", "3"}, {"quality", "3"}});
        blur.setDocumentNode(doc("2.0", true));
        t(() -> blur.setAttribute("bogus", "x"));

        GlowFilterNode glow = new GlowFilterNode();
        glow.setDocumentNode(doc("2.0", false));
        t(glow::getNodeName);
        attrs(glow, new String[][]{
            {"alpha", "0.7"}, {"blurX", "4"}, {"blurY", "4"}, {"color", "#FFCC00"},
            {"inner", "true"}, {"knockout", "false"}, {"quality", "2"}, {"strength", "2"}});
        glow.setDocumentNode(doc("2.0", true));
        t(() -> glow.setAttribute("bogus", "x"));

        DropShadowFilterNode ds = new DropShadowFilterNode();
        ds.setDocumentNode(doc("2.0", false));
        t(ds::getNodeName);
        attrs(ds, new String[][]{
            {"alpha", "0.5"}, {"angle", "90"}, {"blurX", "4"}, {"blurY", "4"},
            {"color", "#000000"}, {"distance", "3"}, {"hideObject", "false"},
            {"inner", "true"}, {"knockout", "false"}, {"quality", "2"}});
        ds.setDocumentNode(doc("2.0", true));
        t(() -> ds.setAttribute("bogus", "x"));

        // ---- LibraryNode ----
        LibraryNode lib = new LibraryNode();
        lib.setDocumentNode(doc("2.0", false));
        t(lib::getNodeName);
        t(() -> lib.getDefinition("missing"));                // definitions==null arm
        DefinitionNode named = new DefinitionNode();
        named.setDocumentNode(doc("2.0", false));
        t(() -> named.setAttribute("name", "myDef"));
        t(() -> lib.addChild(named));                         // init map + put arm
        t(() -> lib.getDefinition("myDef"));                  // present arm
        t(() -> lib.getDefinition("nope"));                   // absent in map arm
        DefinitionNode unnamed = new DefinitionNode();
        t(() -> lib.addChild(unnamed));                       // MissingDefinitionName throw
        t(() -> lib.addChild(new BareNode()));                // super.addChild arm

        // ---- PlaceObjectNode ----
        PlaceObjectNode po = new PlaceObjectNode();
        po.setDocumentNode(doc("2.0", false));
        t(po::getNodeName);                                   // definition==null arm
        t(po::getMaskIndex);
        t(() -> po.setMaskIndex(7));
        t(po::getMaskIndex);
        po.definition = named;
        t(po::getNodeName);                                   // definition.name arm

        // ---- GroupDefinitionNode ----
        GroupDefinitionNode gd = new GroupDefinitionNode();
        gd.setDocumentNode(doc("2.0", false));
        t(gd::getNodeName);
        t(gd::getScalingGrid);                                // not defined arm
        attrs(gd, new String[][]{
            {"scaleGridLeft", "2"}, {"scaleGridTop", "2"},
            {"scaleGridRight", "8"}, {"scaleGridBottom", "8"}});
        t(gd::getScalingGrid);                                // defined arm
        t(() -> gd.setAttribute("id", "nope"));               // InvalidGroupIDAttribute throw
        t(() -> gd.addChild(new RectNode()));                 // GraphicContentNode arm
        t(() -> gd.addChild(new GroupNode()));                // + scale-grid throw arm
        t(() -> gd.addChild(new BareNode()));                 // super arm

        // ---- ContentPropertyNode ----
        ContentPropertyNode cp = new ContentPropertyNode();
        cp.setDocumentNode(doc("2.0", false));
        t(() -> cp.setDelegate(new BareNode()));              // non-Text throw arm
        TextGraphicNode tgn = new TextGraphicNode();
        tgn.setDocumentNode(doc("2.0", false));
        t(() -> cp.setDelegate(tgn));                         // valid Text delegate arm
        t(() -> cp.addChild(new com.adobe.internal.fxg.dom.text.SpanNode())); // TextGraphic arm
        setField(cp, com.adobe.internal.fxg.dom.DelegateNode.class, "delegate", new BareNode());
        t(() -> cp.addChild(new BareNode()));                 // else-throw arm

        // ---- CDATANode ----
        CDATANode cdata = new CDATANode();
        cdata.setDocumentNode(doc("2.0", false));
        t(cdata::getNodeName);
        t(cdata::getId);
        t(() -> cdata.setId("c1"));
        t(cdata::getId);
        t(cdata::getTextAttributes);
        t(cdata::getTextChildren);
        t(cdata::getTextProperties);
        t(() -> cdata.addTextProperty("p", new CDATANode()));
        t(() -> cdata.setAttribute("id", "c2"));
        cdata.setDocumentNode(doc("2.0", true));
        t(() -> cdata.setAttribute("bogus", "x"));            // super logs+returns

        // ---- GradientEntryNode / PathNode ----
        GradientEntryNode ge = new GradientEntryNode();
        ge.setDocumentNode(doc("2.0", false));
        t(ge::getNodeName);
        attrs(ge, new String[][]{{"color", "#FF0000"}, {"alpha", "0.5"}, {"ratio", "0.25"}});
        ge.setDocumentNode(doc("2.0", true));
        t(() -> ge.setAttribute("bogus", "x"));

        PathNode path = new PathNode();
        path.setDocumentNode(doc("2.0", false));
        t(path::getNodeName);
        t(() -> path.setAttribute("winding", "evenOdd"));
        t(() -> path.setAttribute("winding", "nonZero"));
        t(() -> path.setAttribute("winding", "bogus"));       // UnknownWindingValue throw
        t(() -> path.setAttribute("data", "M 0 0 L 10 10 Z"));

        // ---- Rect / Ellipse / Line / MaskProperty names + Rect attrs ----
        RectNode rect = new RectNode();
        rect.setDocumentNode(doc("2.0", false));
        t(rect::getNodeName);
        attrs(rect, new String[][]{
            {"x", "1"}, {"y", "2"}, {"width", "30"}, {"height", "40"},
            {"radiusX", "5"}, {"radiusY", "6"}, {"radius", "7"},
            {"topLeftRadiusX", "1"}, {"topLeftRadiusY", "2"},
            {"topRightRadiusX", "3"}, {"topRightRadiusY", "4"},
            {"bottomRightRadiusX", "5"}, {"bottomRightRadiusY", "6"},
            {"bottomLeftRadiusX", "7"}, {"bottomLeftRadiusY", "8"}});
        t(() -> rect.setAttribute("radiusX", "-1"));          // negative radius throw
        for (String rattr : new String[]{"radiusY", "topLeftRadiusX", "topLeftRadiusY",
                "topRightRadiusX", "topRightRadiusY", "bottomRightRadiusX",
                "bottomRightRadiusY", "bottomLeftRadiusX", "bottomLeftRadiusY"}) {
            final String ra = rattr;
            t(() -> rect.setAttribute(ra, "-1"));             // per-attr negative throw
        }
        t(() -> new EllipseNode().getNodeName());
        t(() -> new LineNode().getNodeName());
        t(() -> new MaskPropertyNode().getNodeName());

        // ---- Fills: Solid / Linear / Radial / Bitmap ----
        SolidColorFillNode solid = new SolidColorFillNode();
        solid.setDocumentNode(doc("2.0", false));
        t(solid::getNodeName);
        attrs(solid, new String[][]{{"color", "#336699"}, {"alpha", "0.85"}});
        solid.setDocumentNode(doc("2.0", true));
        t(() -> solid.setAttribute("bogus", "x"));

        LinearGradientFillNode lgf = new LinearGradientFillNode();
        lgf.setDocumentNode(doc("2.0", false));
        t(lgf::getNodeName);
        t(lgf::getScaleY);
        t(lgf::getX); t(lgf::getY); t(lgf::getScaleX); t(lgf::getRotation);
        t(lgf::getMatrixNode); t(lgf::isLinear);
        attrs(lgf, new String[][]{
            {"x", "10"}, {"y", "20"}, {"rotation", "30"}, {"scaleX", "1.5"},
            {"spreadMethod", "reflect"}, {"interpolationMethod", "rgb"}});
        t(() -> lgf.addChild(new GradientEntryNode()));
        t(() -> lgf.addChild(new MatrixNode()));              // InvalidChildMatrixNode (x already set)
        t(() -> lgf.addChild(new BareNode()));                // super arm
        LinearGradientFillNode lgf2 = new LinearGradientFillNode();
        lgf2.setDocumentNode(doc("2.0", false));
        t(() -> lgf2.setAttribute("rotation", "15"));
        t(() -> lgf2.addChild(new MatrixNode()));             // transform-attr set -> throw arm
        t(() -> lgf2.addChild(new MatrixNode()));
        for (int i = 0; i < 16; i++) {
            t(() -> lgf2.addChild(new GradientEntryNode()));  // 16th hits entries-max log+return
        }
        sweep(lgf, allAttrs);

        RadialGradientFillNode rgf = new RadialGradientFillNode();
        rgf.setDocumentNode(doc("2.0", false));
        t(rgf::getNodeName);
        t(rgf::getScaleY);
        attrs(rgf, new String[][]{
            {"x", "10"}, {"y", "20"}, {"rotation", "-45"}, {"scaleX", "2"},
            {"scaleY", "3"}, {"spreadMethod", "pad"},
            {"interpolationMethod", "linearRGB"}, {"focalPointRatio", "0.6"}});
        t(() -> rgf.addChild(new GradientEntryNode()));
        t(() -> rgf.addChild(new MatrixNode()));
        t(() -> rgf.addChild(new BareNode()));
        RadialGradientFillNode rgf2 = new RadialGradientFillNode();
        rgf2.setDocumentNode(doc("2.0", false));
        t(() -> rgf2.setAttribute("scaleX", "2"));
        t(() -> rgf2.addChild(new MatrixNode()));             // transform-attr set -> throw arm
        for (int i = 0; i < 16; i++) {
            t(() -> rgf2.addChild(new GradientEntryNode()));
        }
        sweep(rgf, allAttrs);

        BitmapFillNode bf = new BitmapFillNode();
        bf.setDocumentNode(doc("2.0", false));
        t(() -> bf.addChild(new GradientEntryNode()));        // non-Matrix super arm

        // ---- Strokes: Solid (+ AbstractStroke helpers) / Linear / Radial ----
        SolidColorStrokeNode scs = new SolidColorStrokeNode();
        scs.setDocumentNode(doc("2.0", false));
        t(scs::getNodeName);
        t(scs::getWeight);
        t(scs::getId);
        attrs(scs, new String[][]{
            {"color", "#101010"}, {"alpha", "0.9"},
            {"scaleMode", "none"}, {"scaleMode", "vertical"},
            {"scaleMode", "normal"}, {"scaleMode", "horizontal"},
            {"scaleMode", "bogus"},                            // UnsupportedScaleMode
            {"caps", "round"}, {"caps", "square"}, {"caps", "none"}, {"caps", "bogus"},
            {"weight", "2"}, {"pixelHinting", "true"},
            {"joints", "round"}, {"joints", "miter"}, {"joints", "bevel"}, {"joints", "bogus"},
            {"miterLimit", "4"}, {"id", "stroke1"}});
        t(scs::getWeight);
        t(scs::getScaleX); t(scs::getScaleY);
        scs.setDocumentNode(doc("2.0", true));
        t(() -> scs.setAttribute("bogus", "x"));               // super logs+returns

        LinearGradientStrokeNode lgs = new LinearGradientStrokeNode();
        lgs.setDocumentNode(doc("2.0", false));
        t(lgs::getNodeName);
        t(lgs::getScaleY);
        t(lgs::isLinear); t(lgs::getMatrixNode);
        attrs(lgs, new String[][]{
            {"x", "5"}, {"y", "6"}, {"rotation", "10"}, {"scaleX", "1"},
            {"spreadMethod", "repeat"}, {"interpolationMethod", "linearRGB"},
            {"weight", "3"}, {"caps", "round"}, {"joints", "round"}});
        t(() -> lgs.addChild(new GradientEntryNode()));
        t(() -> lgs.addChild(new MatrixNode()));
        t(() -> lgs.addChild(new BareNode()));
        LinearGradientStrokeNode lgs2 = new LinearGradientStrokeNode();
        lgs2.setDocumentNode(doc("2.0", false));
        t(() -> lgs2.setAttribute("rotation", "10"));
        t(() -> lgs2.addChild(new MatrixNode()));             // transform-attr set -> throw arm
        for (int i = 0; i < 16; i++) {
            t(() -> lgs2.addChild(new GradientEntryNode()));
        }
        sweep(lgs, allAttrs);

        RadialGradientStrokeNode rgs = new RadialGradientStrokeNode();
        rgs.setDocumentNode(doc("2.0", false));
        t(rgs::getNodeName);
        t(rgs::getScaleY);
        attrs(rgs, new String[][]{
            {"x", "5"}, {"y", "6"}, {"rotation", "10"}, {"scaleX", "1"},
            {"scaleY", "2"}, {"spreadMethod", "reflect"},
            {"interpolationMethod", "rgb"}, {"focalPointRatio", "0.5"},
            {"weight", "4"}, {"caps", "square"}, {"joints", "bevel"}});
        t(() -> rgs.addChild(new GradientEntryNode()));
        t(() -> rgs.addChild(new MatrixNode()));
        t(() -> rgs.addChild(new BareNode()));
        RadialGradientStrokeNode rgs2 = new RadialGradientStrokeNode();
        rgs2.setDocumentNode(doc("2.0", false));
        t(() -> rgs2.setAttribute("scaleY", "2"));
        t(() -> rgs2.addChild(new MatrixNode()));             // transform-attr set -> throw arm
        for (int i = 0; i < 16; i++) {
            t(() -> rgs2.addChild(new GradientEntryNode()));
        }
        sweep(rgs, allAttrs);

        // ---- Transforms: ColorTransform (clone) / Matrix ----
        ColorTransformNode ct = new ColorTransformNode();
        ct.setDocumentNode(doc("2.0", false));
        t(ct::getNodeName);
        attrs(ct, new String[][]{
            {"alphaMultiplier", "0.5"}, {"redMultiplier", "0.6"},
            {"blueMultiplier", "0.7"}, {"greenMultiplier", "0.8"},
            {"alphaOffset", "10"}, {"redOffset", "20"},
            {"blueOffset", "-30"}, {"greenOffset", "40"}});
        t(() -> ct.clone());
        t(() -> ct.setAttribute("alphaOffset", "9999"));      // out-of-range throw

        MatrixNode mx = new MatrixNode();
        mx.setDocumentNode(doc("2.0", false));
        t(mx::getNodeName);
        attrs(mx, new String[][]{
            {"a", "1"}, {"b", "0.1"}, {"c", "-0.1"}, {"d", "1"}, {"tx", "5"}, {"ty", "6"}});
        mx.setDocumentNode(doc("2.0", true));
        t(() -> mx.setAttribute("bogus", "x"));

        sweep(ct, allAttrs);

        // ---- GraphicContext: transform init, addFilters both arms, clone ----
        GraphicContext gc = new GraphicContext();
        t(gc::getTransform);                                  // null-init arm
        t(gc::getTransform);                                  // existing arm
        t(() -> gc.setTransform(null));
        List<com.adobe.internal.fxg.dom.FilterNode> flist = new ArrayList<>();
        flist.add(blur);
        t(() -> gc.addFilters(flist));                        // filters==null arm
        t(() -> gc.addFilters(flist));                        // addAll arm
        t(gc::clone);                                         // colorTransform==null arm
        gc.colorTransform = ct;
        t(gc::clone);                                         // colorTransform.clone arm

        // ---- Richtext leaf nodes ----
        SpanNode rspan = new SpanNode();
        rspan.setDocumentNode(doc("2.0", false));
        t(rspan::getNodeName);
        t(() -> rspan.addChild(new BRNode()));                // content init arm
        t(() -> rspan.addChild(new TabNode()));               // content exists arm
        CDATANode rtext = new CDATANode(); rtext.content = "hi";
        t(() -> rspan.addChild(rtext));
        t(() -> rspan.addChild(new BareNode()));              // super arm
        sweep(rspan, allAttrs);

        TabNode tab = new TabNode();
        tab.setDocumentNode(doc("2.0", false));
        t(tab::getNodeName);
        t(() -> tab.addChild(new CDATANode()));               // super arm (throws wrapped)

        BRNode rbr = new BRNode();
        rbr.setDocumentNode(doc("2.0", false));
        t(rbr::getNodeName);
        t(() -> rbr.addChild(new CDATANode()));

        // addTextProperty arms (Link/Div/Paragraph/TCY share the pattern)
        addTextPropertyArms(LinkNode.class);
        addTextPropertyArms(DivNode.class);
        addTextPropertyArms(ParagraphNode.class);
        addTextPropertyArms(TCYNode.class);
        t(() -> new LinkNode().getNodeName());
        t(() -> new DivNode().getNodeName());
        t(() -> new ParagraphNode().getNodeName());
        t(() -> new TCYNode().getNodeName());
        t(() -> new TextLayoutFormatNode().getNodeName());

        ImgNode img = new ImgNode();
        img.setDocumentNode(doc("2.0", false));
        t(img::getNodeName);
        attrs(img, new String[][]{{"width", "10"}, {"height", "20"}, {"source", "a.png"}});
        // ImgNode.getNumberPercentAuto (protected helper) via reflection
        t(() -> {
            try {
                java.lang.reflect.Method m = ImgNode.class.getDeclaredMethod(
                    "getNumberPercentAuto", com.adobe.fxg.dom.FXGNode.class,
                    String.class, String.class, String.class);
                m.setAccessible(true);
                m.invoke(img, img, "10", "width", "10%");
                m.invoke(img, img, "auto", "width", "10%");
                m.invoke(img, img, null, "width", "10%");
            } catch (Throwable ignored) { }
        });
        sweep(new LinkNode(), allAttrs);
        sweep(new DivNode(), allAttrs);
        sweep(new ParagraphNode(), allAttrs);
        sweep(new TCYNode(), allAttrs);

        // TextPropertyNode delegate arms
        TextPropertyNode tpn = new TextPropertyNode();
        tpn.setDocumentNode(doc("2.0", false));
        setField(tpn, com.adobe.internal.fxg.dom.DelegateNode.class, "delegate", new BareNode());
        t(() -> tpn.addChild(rtext));                         // delegate-not-Text throw
        setField(tpn, com.adobe.internal.fxg.dom.DelegateNode.class, "delegate", new CDATANode());
        t(() -> tpn.addChild(rtext));                         // both Text arm
        t(() -> tpn.addChild(new BareNode()));                // else-throw arm

        // ---- Legacy text nodes ----
        com.adobe.internal.fxg.dom.text.SpanNode tspan =
            new com.adobe.internal.fxg.dom.text.SpanNode();
        tspan.setDocumentNode(doc("2.0", false));
        t(tspan::getNodeName);
        t(() -> tspan.addChild(new com.adobe.internal.fxg.dom.text.BRNode()));
        t(() -> tspan.addChild(new CDATANode()));
        t(() -> tspan.addChild(new BareNode()));              // super arm
        t(() -> new com.adobe.internal.fxg.dom.text.BRNode().getNodeName());
        sweep(tspan, allAttrs);

        com.adobe.internal.fxg.dom.text.ParagraphNode tpara =
            new com.adobe.internal.fxg.dom.text.ParagraphNode();
        tpara.setDocumentNode(doc("2.0", false));
        t(tpara::getNodeName);
        t(() -> tpara.addChild(new com.adobe.internal.fxg.dom.text.BRNode()));
        t(() -> tpara.addChild(tspan));
        t(() -> tpara.addChild(new CDATANode()));
        t(() -> tpara.addChild(new BareNode()));              // super arm
        attrs(tpara, new String[][]{
            {"textAlign", "center"}, {"textAlignLast", "justify"},
            {"textIndent", "5"}, {"marginLeft", "1"}, {"marginRight", "2"},
            {"marginTop", "3"}, {"marginBottom", "4"},
            {"direction", "rtl"}, {"blockProgression", "rl"}});
        sweep(tpara, allAttrs);

        // ---- FlexSpanNode attribute translation ----
        FlexSpanNode fspan = new FlexSpanNode();
        fspan.setDocumentNode(doc("2.0", false));
        t(() -> fspan.setAttribute("fontFamily", "Arial"));   // no-translate arm
        t(() -> fspan.setAttribute("tracking", "2"));         // translate arm
        t(() -> fspan.setAttribute("fontSize", "12"));

        System.out.println("FxgDomResProbe done");
    }

    static TextNode freshTextNode(Class<? extends TextNode> cls) {
        try {
            TextNode n = cls.getDeclaredConstructor().newInstance();
            ((AbstractFXGNode) n).setDocumentNode(doc("2.0", false));
            return n;
        } catch (Throwable e) {
            throw new RuntimeException(e);
        }
    }

    static void addTextPropertyArms(Class<? extends TextNode> cls) {
        // fresh instance per format: first-assign (properties==null) arm,
        // then a repeat on the same instance hits the multiple-format throw
        for (String fmtName : new String[]{
                "linkActiveFormat", "linkHoverFormat", "linkNormalFormat"}) {
            TextNode node = freshTextNode(cls);
            t(() -> node.addTextProperty(fmtName, new TextLayoutFormatNode()));
            t(() -> node.addTextProperty(fmtName, new TextLayoutFormatNode())); // multiple throw
        }
        TextNode unknown = freshTextNode(cls);
        t(() -> unknown.addTextProperty("bogusFormat", new TextLayoutFormatNode())); // unknown throw
        CDATANode cd = new CDATANode(); cd.content = "x";
        t(() -> unknown.addTextProperty("fontFamily", cd));      // super arm
    }
}
