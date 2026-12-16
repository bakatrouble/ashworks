import java.awt.Font;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.geom.AffineTransform;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.util.HashMap;
import java.util.Map;

import flash.graphics.g2d.GraphicContext;

/**
 * GraphicContext residuals (GraphicContext.java) not reached by the
 * graphics lane's SpriteGraphics2D-driven cases: the (width,height)
 * constructor, getFontRenderContext hint matrix (text-antialiasing x
 * antialiasing x fractional-metrics), addRenderingHints,
 * getClipBounds null/non-null arms, getDeviceConfiguration and
 * getFontMetrics with/without a buffered image, setPen/getPen, and the
 * rotate/translate/shear/scale overloads (double vs int translate,
 * rotate-about-point) on both constructor forms.
 */
public class GraphicCtxProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void exercise(GraphicContext gc) {
        // transform overloads
        t(() -> gc.rotate(0.5));
        t(() -> gc.rotate(0.5, 10, 20));
        t(() -> gc.shear(0.1, 0.2));
        t(() -> gc.translate(3.5, 4.5));
        t(() -> gc.translate(0, 0));
        t(() -> gc.translate(5, 6));
        t(() -> gc.scale(2, 3));
        t(() -> gc.transform(new AffineTransform()));
        t(() -> gc.setTransform(new AffineTransform()));
        t(() -> gc.getTransform());
        // pen
        t(() -> gc.setPen(new Point2D.Double(1, 2)));
        t(() -> gc.getPen());
        t(() -> gc.setPen(null));
        t(() -> gc.getPen());
        // rendering hints
        Map<Object, Object> hints = new HashMap<Object, Object>();
        hints.put(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        t(() -> gc.addRenderingHints(hints));
        t(() -> gc.setRenderingHints(hints));
        t(() -> gc.getRenderingHint(RenderingHints.KEY_ANTIALIASING));
        t(() -> gc.getRenderingHints());
        t(() -> gc.setRenderingHint(RenderingHints.KEY_RENDERING,
                RenderingHints.VALUE_RENDER_SPEED));
        // clip surface
        t(() -> gc.getClipBounds());
        t(() -> gc.setClip(new Rectangle2D.Double(0, 0, 30, 40)));
        t(() -> gc.getClipBounds());
        t(() -> gc.clip(new Rectangle2D.Double(5, 5, 10, 10)));
        t(() -> gc.getClipBounds());
        t(() -> gc.clipRect(1, 1, 5, 5));
        t(() -> gc.setClip(0, 0, 9, 9));
        t(() -> gc.setClip((Shape) null));
        t(() -> gc.getClipBounds());
        t(() -> gc.getClip());
        // device/font surface (buffered-image arms depend on the ctor)
        t(() -> gc.getDeviceConfiguration());
        t(() -> gc.getFontMetrics(new Font("Serif", Font.PLAIN, 12)));
        t(() -> gc.getFontMetrics(null));
        t(() -> gc.getFontRenderContext());
        t(() -> gc.getColorModel());
    }

    static void hintMatrix() {
        Object[] textAa = { RenderingHints.VALUE_TEXT_ANTIALIAS_ON,
            RenderingHints.VALUE_TEXT_ANTIALIAS_OFF,
            RenderingHints.VALUE_TEXT_ANTIALIAS_DEFAULT,
            RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_HRGB };
        Object[] genAa = { RenderingHints.VALUE_ANTIALIAS_ON,
            RenderingHints.VALUE_ANTIALIAS_OFF,
            RenderingHints.VALUE_ANTIALIAS_DEFAULT, null };
        for (Object t : textAa) {
            for (Object g : genAa) {
                GraphicContext plain = new GraphicContext();
                t(() -> plain.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, t));
                if (g != null) {
                    final Object gv = g;
                    t(() -> plain.setRenderingHint(RenderingHints.KEY_ANTIALIASING, gv));
                }
                t(plain::getFontRenderContext);
                GraphicContext buffered = new GraphicContext(16, 16);
                t(() -> buffered.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, t));
                if (g != null) {
                    final Object gv2 = g;
                    t(() -> buffered.setRenderingHint(RenderingHints.KEY_ANTIALIASING, gv2));
                }
                t(buffered::getFontRenderContext);
            }
        }
        // explicit fractional metrics off/on, and text-aa unset entirely
        GraphicContext a = new GraphicContext();
        a.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS,
            RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
        t(a::getFontRenderContext);
        GraphicContext b = new GraphicContext(8, 8);
        b.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS,
            RenderingHints.VALUE_FRACTIONALMETRICS_ON);
        t(b::getFontRenderContext);
        GraphicContext c = new GraphicContext();
        t(c::getFontRenderContext);
    }

    public static void main(String[] args) {
        exercise(new GraphicContext());
        exercise(new GraphicContext(24, 24));
        hintMatrix();
        System.out.println("GraphicCtxProbe done");
    }
}
