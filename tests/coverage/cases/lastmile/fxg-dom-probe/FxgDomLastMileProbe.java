import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.HashMap;

import com.adobe.fxg.FXGVersion;
import com.adobe.internal.fxg.dom.AbstractFXGNode;
import com.adobe.internal.fxg.dom.BitmapGraphicNode;
import com.adobe.internal.fxg.dom.CDATANode;
import com.adobe.internal.fxg.dom.DefinitionNode;
import com.adobe.internal.fxg.dom.GraphicNode;
import com.adobe.internal.fxg.dom.GroupDefinitionNode;
import com.adobe.internal.fxg.dom.TextNode;
import com.adobe.internal.fxg.dom.fills.AbstractFillNode;
import com.adobe.internal.fxg.dom.fills.BitmapFillNode;
import com.adobe.internal.fxg.dom.filters.BevelFilterNode;
import com.adobe.internal.fxg.dom.filters.GradientBevelFilterNode;
import com.adobe.internal.fxg.dom.filters.GradientGlowFilterNode;
import com.adobe.internal.fxg.dom.GradientEntryNode;
import com.adobe.internal.fxg.dom.richtext.AbstractRichTextNode;
import com.adobe.internal.fxg.dom.text.AbstractTextNode;
import com.adobe.internal.fxg.dom.transforms.AbstractTransformNode;
import com.adobe.internal.fxg.dom.transforms.MatrixNode;
import com.adobe.internal.fxg.dom.types.ResizeMode;
import com.adobe.internal.fxg.util.FileResolver;

/** Cover residual FXG DOM abstract-node branches and value types via synthetic subclasses. */
public class FxgDomLastMileProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void setField(Object target, Class<?> cls, String name, Object value) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    static GraphicNode graphicDoc(String version, boolean greater) {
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

    static class BareRichNode extends AbstractRichTextNode {
        public String getNodeName() { return "BareRich"; }
    }

    static class BareTextNode extends AbstractTextNode {
        public String getNodeName() { return "BareText"; }
    }

    static class BareFillNode extends AbstractFillNode {
        public String getNodeName() { return "BareFill"; }
    }

    static class BareTransformNode extends AbstractTransformNode {
        public String getNodeName() { return "BareTransform"; }
    }

    public static void main(String[] args) throws Exception {
        // ---- AbstractFXGNode addChild / setAttribute / version + document accessors ----
        BareNode bare = new BareNode();
        bare.setDocumentNode(graphicDoc("2.0", false));
        t(() -> bare.addChild(null));
        t(() -> bare.addChild(new BareNode()));
        t(() -> bare.setAttribute("bogus", "x")); // version not greater -> throw (line 110)
        t(bare::getCompilerVersion);
        t(bare::getDocumentName);
        BareNode bareGreater = new BareNode();
        bareGreater.setDocumentNode(graphicDoc("2.0", true));
        t(() -> bareGreater.setAttribute("bogus", "x")); // greater -> log warn (line 103)

        // ---- AbstractRichTextNode ----
        BareRichNode rich = new BareRichNode();
        rich.setDocumentNode(graphicDoc("2.0", false));
        CDATANode ws = new CDATANode();
        ws.content = "   ";
        CDATANode text = new CDATANode();
        text.content = "hello";
        t(() -> rich.addChild(ws));            // content==null + ignorable -> return
        t(() -> rich.addChild(text));          // content==null + non-ignorable -> super.addChild throws
        setField(rich, AbstractRichTextNode.class, "content", new ArrayList<TextNode>());
        t(() -> rich.addChild(text));          // content!=null -> super.addChild throws
        t(() -> rich.setAttribute("id", "rich1"));
        t(rich::getId);
        rich.setDocumentNode(graphicDoc("2.0", true));
        t(() -> rich.setAttribute("bogus", "x")); // super.setAttribute logs+returns (greater version)
        t(() -> rich.addTextProperty("p", text)); // throws FXGException

        // ---- AbstractTextNode ----
        BareTextNode txt = new BareTextNode();
        txt.setDocumentNode(graphicDoc("2.0", false));
        t(() -> txt.addChild(ws));             // ignorable -> return
        t(() -> txt.addChild(text));           // content==null, non-ignorable -> falls through (no throw)
        t(() -> txt.addTextProperty("p", ws)); // addChild(node) with ignorable CDATA, returns normally
        t(() -> txt.addTextProperty("p", text)); // addChild(node) non-ignorable falls through
        setField(txt, AbstractTextNode.class, "content", new ArrayList<TextNode>());
        t(() -> txt.addChild(text));           // content!=null -> super.addChild throws
        t(() -> txt.setAttribute("id", "txt1"));
        t(txt::getId);
        txt.setDocumentNode(graphicDoc("2.0", true));
        t(() -> txt.setAttribute("bogus", "x")); // super.setAttribute logs+returns

        // ---- AbstractFillNode / AbstractTransformNode ----
        BareFillNode fill = new BareFillNode();
        fill.setDocumentNode(graphicDoc("2.0", false));
        t(() -> fill.setAttribute("id", "fill1"));
        t(fill::getId);
        fill.setDocumentNode(graphicDoc("2.0", true));
        t(() -> fill.setAttribute("bogus", "x"));
        BareTransformNode tr = new BareTransformNode();
        tr.setDocumentNode(graphicDoc("2.0", false));
        t(() -> tr.setAttribute("id", "tr1"));
        t(tr::getId);
        tr.setDocumentNode(graphicDoc("2.0", true));
        t(() -> tr.setAttribute("bogus", "x"));

        // ---- ResizeMode enum (<clinit> / values) ----
        t(() -> ResizeMode.values());
        t(() -> ResizeMode.valueOf("SCALE"));
        t(() -> ResizeMode.NOSCALE.ordinal());

        // ---- BitmapFillNode ----
        BitmapFillNode bf = new BitmapFillNode();
        bf.setDocumentNode(graphicDoc("1.0", false));
        t(bf::getNodeName);
        t(() -> bf.setAttribute("x", "10"));
        t(() -> bf.setAttribute("y", "20"));
        t(() -> bf.setAttribute("repeat", "true"));   // v1 arm
        t(() -> bf.setAttribute("rotation", "45"));
        t(() -> bf.setAttribute("scaleX", "1"));
        t(() -> bf.setAttribute("scaleY", "2"));
        t(() -> bf.setAttribute("source", "img.png"));
        t(() -> bf.addChild(new MatrixNode()));
        t(() -> bf.addChild(new BareNode()));          // super.addChild arm
        bf.setDocumentNode(graphicDoc("1.0", true));
        t(() -> bf.setAttribute("bogus", "x"));        // super.setAttribute arm (logs+returns)
        BitmapFillNode bf2 = new BitmapFillNode();
        bf2.setDocumentNode(graphicDoc("2.0", false));
        t(() -> bf2.setAttribute("fillMode", "repeat")); // v2 fillMode arm

        // ---- BitmapGraphicNode ----
        BitmapGraphicNode bg1 = new BitmapGraphicNode();
        bg1.setDocumentNode(graphicDoc("1.0", false));
        t(bg1::getNodeName);                            // v1 element name
        BitmapGraphicNode bg2 = new BitmapGraphicNode();
        bg2.setDocumentNode(graphicDoc("2.0", false));
        t(bg2::getNodeName);                            // v2 element name
        t(() -> bg2.setAttribute("width", "100"));
        t(() -> bg2.setAttribute("height", "50"));
        t(() -> bg2.setAttribute("source", "a.png"));
        t(() -> bg2.setAttribute("fillMode", "clip"));
        t(() -> bg1.setAttribute("repeat", "false"));   // v1 repeat arm
        bg2.setDocumentNode(graphicDoc("2.0", true));
        t(() -> bg2.setAttribute("bogus", "x"));        // super arm (logs+returns)

        // ---- DefinitionNode ----
        DefinitionNode def = new DefinitionNode();
        GraphicNode defDoc = graphicDoc("2.0", false);
        defDoc.reservedNodes = new HashMap<String, Class<? extends com.adobe.fxg.dom.FXGNode>>();
        def.setDocumentNode(defDoc);
        t(def::getNodeName);
        t(() -> def.addChild(new GroupDefinitionNode()));
        t(() -> def.addChild(new GroupDefinitionNode())); // second group -> throw
        t(() -> def.addChild(new BareNode()));            // super arm
        t(() -> def.setAttribute("name", "myDef"));
        defDoc.reservedNodes.put("reservedDef", GroupDefinitionNode.class);
        t(() -> def.setAttribute("name", "reservedDef")); // reserved-name throw arm
        def.setDocumentNode(graphicDoc("2.0", true));
        t(() -> def.setAttribute("bogus", "x"));          // super arm (logs+returns)

        // ---- BevelFilterNode ----
        BevelFilterNode bev = new BevelFilterNode();
        bev.setDocumentNode(graphicDoc("2.0", false));
        t(bev::getNodeName);
        t(() -> bev.setAttribute("blurX", "2"));
        t(() -> bev.setAttribute("highlightAlpha", "0.5"));
        t(() -> bev.setAttribute("shadowAlpha", "0.25"));
        t(() -> bev.setAttribute("highlightColor", "#ffffff"));
        t(() -> bev.setAttribute("type", "outer"));
        t(() -> bev.setAttribute("quality", "2"));
        t(() -> bev.setAttribute("knockout", "true"));
        t(() -> bev.setAttribute("strength", "1.5"));
        bev.setDocumentNode(graphicDoc("2.0", true));
        t(() -> bev.setAttribute("bogus", "x"));          // super arm (logs+returns)

        // ---- GradientGlowFilterNode ----
        GradientGlowFilterNode gg = new GradientGlowFilterNode();
        gg.setDocumentNode(graphicDoc("2.0", false));
        t(gg::getNodeName);
        t(() -> gg.setAttribute("angle", "30"));
        t(() -> gg.setAttribute("inner", "true"));
        t(() -> gg.setAttribute("knockout", "false"));
        gg.setDocumentNode(graphicDoc("2.0", true));
        t(() -> gg.setAttribute("bogus", "x"));           // super arm (logs+returns)
        for (int i = 0; i < 16; i++) {
            GradientEntryNode e = new GradientEntryNode();
            t(() -> gg.addChild(e));                      // 16th hits the >=15 log+return arm
        }
        t(() -> gg.addChild(new BareNode()));             // super arm

        // ---- GradientBevelFilterNode ----
        GradientBevelFilterNode gb = new GradientBevelFilterNode();
        gb.setDocumentNode(graphicDoc("2.0", false));
        t(gb::getNodeName);
        t(() -> gb.setAttribute("type", "full"));
        t(() -> gb.setAttribute("knockout", "true"));
        gb.setDocumentNode(graphicDoc("2.0", true));
        t(() -> gb.setAttribute("bogus", "x"));           // super arm (logs+returns)
        for (int i = 0; i < 16; i++) {
            GradientEntryNode e = new GradientEntryNode();
            t(() -> gb.addChild(e));
        }
        t(() -> gb.addChild(new BareNode()));

        // ---- FXGVersion ----
        t(() -> FXGVersion.newInstance(Double.NaN));
        t(() -> FXGVersion.newInstance(0.5));
        t(() -> FXGVersion.v1_0.equalTo(FXGVersion.v1_0));       // compareTo this==version arm
        t(() -> FXGVersion.v1_0.equalTo(null));                  // compareTo null arm (throws)
        t(() -> FXGVersion.v1_0.equals("1.0"));                  // equals non-FXGVersion arm
        t(() -> FXGVersion.v1_0.equals(FXGVersion.newInstance(1.0)));
        t(() -> FXGVersion.v2_0.greaterThan(FXGVersion.v1_0));
        t(() -> FXGVersion.v1_0.greaterThan(FXGVersion.v2_0));
        t(() -> FXGVersion.newInstance(1.5).asString());

        // ---- FileResolver (fxg util) ----
        FileResolver noArg = new FileResolver();
        t(noArg::getRootPath);
        t(() -> noArg.resolve("/abs/path.fxg"));
        noArg.setRootPath(".");
        t(() -> noArg.resolve("rel/path.fxg"));
        t(() -> { try { noArg.openStream("rel/path.fxg"); } catch (Exception ignored) { } }); // missing -> IOException, relative arm covered
        FileResolver rooted = new FileResolver(".");
        t(() -> rooted.resolve("probe.fxg"));
        // a real relative file for the success arm
        try {
            java.io.FileOutputStream fos = new java.io.FileOutputStream("probe-res.fxg");
            fos.write("x".getBytes("UTF-8"));
            fos.close();
            t(() -> {
                try {
                    java.io.InputStream in = rooted.openStream("probe-res.fxg");
                    in.close();
                } catch (Exception ignored) { }
            });
            t(() -> {
                try {
                    java.io.InputStream in = rooted.openStream(new java.io.File("probe-res.fxg").toURI().toURL());
                    in.close();
                } catch (Exception ignored) { }
            });
        } catch (Exception ignored) { }

        System.out.println("FxgDomLastMileProbe done");
    }
}
