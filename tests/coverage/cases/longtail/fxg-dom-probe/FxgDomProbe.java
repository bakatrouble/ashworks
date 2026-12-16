import com.adobe.internal.fxg.dom.AbstractFXGNode;
import com.adobe.internal.fxg.dom.CDATANode;
import com.adobe.internal.fxg.dom.GradientEntryNode;
import com.adobe.internal.fxg.dom.fills.RadialGradientFillNode;
import com.adobe.internal.fxg.dom.filters.DropShadowFilterNode;
import com.adobe.internal.fxg.dom.strokes.AbstractStrokeNode;
import com.adobe.internal.fxg.dom.strokes.LinearGradientStrokeNode;
import com.adobe.internal.fxg.dom.strokes.RadialGradientStrokeNode;
import com.adobe.internal.fxg.dom.transforms.ColorTransformNode;
import com.adobe.internal.fxg.dom.transforms.MatrixNode;
import com.adobe.internal.fxg.dom.types.NumberAuto;
import com.adobe.internal.fxg.dom.types.NumberPercentAuto;

/** Cover residual FXG DOM node attribute/addChild/getter/clone methods. */
public class FxgDomProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void stroke(String label, AbstractStrokeNode node) {
        t(() -> node.setAttribute("scaleMode", "none"));
        t(() -> node.setAttribute("scaleMode", "horizontal"));
        t(() -> node.setAttribute("scaleMode", "vertical"));
        t(() -> node.setAttribute("caps", "round"));
        t(() -> node.setAttribute("caps", "square"));
        t(() -> node.setAttribute("joints", "round"));
        t(() -> node.setAttribute("joints", "bevel"));
        t(() -> node.setAttribute("weight", "2"));
        t(() -> node.setAttribute("pixelHinting", "true"));
        t(() -> node.setAttribute("miterLimit", "3"));
        t(() -> node.setAttribute("id", "s1"));
        t(node::getWeight);
        t(node::getScaleX);
        t(node::getScaleY);
        t(node::getId);
        t(node::getNodeName);
        t(() -> node.addChild(new MatrixNode()));
        t(() -> node.addChild(new GradientEntryNode()));
    }

    static void gradientAttrs(AbstractFXGNode node) {
        t(() -> node.setAttribute("x", "1"));
        t(() -> node.setAttribute("y", "2"));
        t(() -> node.setAttribute("rotation", "45"));
        t(() -> node.setAttribute("scaleX", "1"));
        t(() -> node.setAttribute("scaleY", "1"));
        t(() -> node.setAttribute("spreadMethod", "reflect"));
        t(() -> node.setAttribute("spreadMethod", "repeat"));
        t(() -> node.setAttribute("interpolationMethod", "linearRGB"));
        t(() -> node.setAttribute("focalPointRatio", "0.5"));
    }

    public static void main(String[] args) {
        RadialGradientStrokeNode rs = new RadialGradientStrokeNode();
        gradientAttrs(rs); stroke("radial-stroke", rs);
        LinearGradientStrokeNode ls = new LinearGradientStrokeNode();
        gradientAttrs(ls); stroke("linear-stroke", ls);
        t(ls::getScaleY);

        RadialGradientFillNode rf = new RadialGradientFillNode();
        gradientAttrs(rf);
        t(rf::getNodeName);
        t(() -> rf.addChild(new MatrixNode()));
        t(() -> rf.addChild(new GradientEntryNode()));

        ColorTransformNode ct = new ColorTransformNode();
        t(ct::getNodeName);
        t(() -> { Object c = ct.clone(); if (c == null) throw new IllegalStateException(); });
        t(() -> ct.setAttribute("redMultiplier", "1"));
        t(() -> ct.setAttribute("alphaOffset", "0"));

        DropShadowFilterNode ds = new DropShadowFilterNode();
        t(ds::getNodeName);
        t(() -> ds.setAttribute("alpha", "0.5"));
        t(() -> ds.setAttribute("angle", "45"));
        t(() -> ds.setAttribute("blurX", "2"));
        t(() -> ds.setAttribute("blurY", "2"));
        t(() -> ds.setAttribute("color", "#ff0000"));
        t(() -> ds.setAttribute("distance", "3"));
        t(() -> ds.setAttribute("hideObject", "true"));
        t(() -> ds.setAttribute("inner", "true"));
        t(() -> ds.setAttribute("knockout", "false"));
        t(() -> ds.setAttribute("quality", "2"));
        t(() -> ds.setAttribute("strength", "1"));

        CDATANode cd = new CDATANode();
        t(cd::getId);
        t(cd::getNodeName);
        t(cd::getTextAttributes);
        t(cd::getTextChildren);
        t(cd::getTextProperties);
        t(() -> cd.setAttribute("someAttr", "value"));
        t(() -> cd.addTextProperty("p", new CDATANode()));

        // Value types: all factory overloads
        for (NumberAuto.NumberAutoAsEnum e : NumberAuto.NumberAutoAsEnum.values())
            t(() -> NumberAuto.newInstance(e));
        t(() -> NumberAuto.newInstance(1.5));
        t(() -> NumberAuto.newInstance(3));
        NumberAuto na = NumberAuto.newInstance(2);
        t(na::getType);
        t(na::getNumberAutoAsDbl);
        t(na::getNumberAutoAsInt);
        t(na::getNumberAutoAsEnum);

        for (NumberPercentAuto.NumberPercentAutoAsEnum e : NumberPercentAuto.NumberPercentAutoAsEnum.values())
            t(() -> NumberPercentAuto.newInstance(e));
        t(() -> NumberPercentAuto.newInstance(50.0));
        NumberPercentAuto npa = NumberPercentAuto.newInstance(25.0);
        t(npa::getNumberPercentAutoAsDbl);
        t(npa::getNumberPercentAutoAsEnum);

        System.out.println("FxgDomProbe done");
    }
}
