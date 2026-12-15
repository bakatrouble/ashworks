import com.adobe.internal.fxg.dom.GroupDefinitionNode;
import com.adobe.internal.fxg.dom.GroupNode;
import com.adobe.internal.fxg.dom.RectNode;
import java.util.ArrayList;

/** Residual FXG DOM node attribute/helper paths. */
public class FxgDomProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        call("rectnode-valid", () -> {
            RectNode n = new RectNode();
            String[] attrs = {"width", "height", "radiusX", "radiusY",
                "topLeftRadiusX", "topLeftRadiusY", "topRightRadiusX", "topRightRadiusY",
                "bottomLeftRadiusX", "bottomLeftRadiusY", "bottomRightRadiusX", "bottomRightRadiusY"};
            for (String a : attrs) n.setAttribute(a, "10");
            n.getNodeName();
            n.getBounds(new ArrayList<>(), null);
            n.setAttribute("unknown", "x");
        });

        call("rectnode-negative", () -> {
            String[] attrs = {"radiusX", "radiusY", "topLeftRadiusX", "topLeftRadiusY",
                "topRightRadiusX", "topRightRadiusY", "bottomLeftRadiusX", "bottomLeftRadiusY",
                "bottomRightRadiusX", "bottomRightRadiusY"};
            for (String a : attrs) {
                RectNode n = new RectNode();
                n.setAttribute(a, "-1");
            }
        });

        call("groupnode", () -> {
            GroupNode n = new GroupNode();
            String[] attrs = {"scaleGridLeft", "scaleGridTop", "scaleGridRight", "scaleGridBottom"};
            for (String a : attrs) n.setAttribute(a, "5");
            n.getNodeName(); n.definesScaleGrid(); n.isInsideScaleGrid();
            n.setInsideScaleGrid(true); n.isInsideScaleGrid();
            n.getMaskIndex(); n.setMaskIndex(3); n.getMaskIndex();
            n.createGraphicContext();
            n.addChild(new GroupNode());
        });

        call("groupnode-rotation", () -> {
            GroupNode n = new GroupNode();
            n.setAttribute("rotation", "45");
            n.setAttribute("scaleGridLeft", "5");
            n.createGraphicContext();
        });

        call("groupdef", () -> {
            GroupDefinitionNode n = new GroupDefinitionNode();
            String[] attrs = {"scaleGridLeft", "scaleGridTop", "scaleGridRight", "scaleGridBottom"};
            for (String a : attrs) n.setAttribute(a, "5");
            n.getNodeName(); n.definesScaleGrid(); n.getScalingGrid();
            n.getTextCount(); n.addChild(new GroupNode());
            n.setAttribute("unknown", "x");
        });

        call("groupdef-id", () -> {
            new GroupDefinitionNode().setAttribute("id", "bad");
        });

        System.out.println("fxg dom probe done");
    }
}
