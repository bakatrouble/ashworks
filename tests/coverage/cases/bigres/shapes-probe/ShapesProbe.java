import java.awt.*;
import java.awt.geom.*;
import java.util.List;
import flash.swf.builder.types.FillStyleBuilder;
import flash.swf.builder.types.ShapeBuilder;
import flash.swf.types.FillStyle;

/** Direct probe: ShapeBuilder.divideQuad (static De Casteljau split incl.
 * degenerate/tiny/large curves) and FillStyleBuilder.build paint dispatch
 * (solid, gradient, texture, unknown paint). */
public class ShapesProbe
{
    public static void main(String[] args)
    {
        double[][] curves = {
            {0, 0, 10, 20, 30, 0},
            {0, 0, 0, 0, 0, 0},
            {5, 5, 5, 5, 5, 6},
            {-1000, -1000, 1000, 1000, -1000, 1000},
            {0.001, 0.002, 0.003, 0.004, 0.005, 0.006},
            {100000, 200000, 300000, 400000, 500000, 600000},
            {0, 10, 0, -10, 0, 10},
        };
        for (double[] c : curves)
        {
            double[] left = new double[6];
            double[] right = new double[6];
            ShapeBuilder.divideQuad(c, 0, left, 0, right, 0);
            // offset variant: embed in larger arrays
            double[] big = new double[12];
            double[] bl = new double[12];
            double[] br = new double[12];
            System.arraycopy(c, 0, big, 3, 6);
            ShapeBuilder.divideQuad(big, 3, bl, 2, br, 5);
        }
        System.out.println("divideQuad done");

        Rectangle2D bounds = new Rectangle2D.Double(0, 0, 100, 80);
        AffineTransform tx = new AffineTransform();
        Paint[] paints = {
            Color.RED,
            Color.BLACK,
            new GradientPaint(0f, 0f, Color.WHITE, 100f, 80f, Color.BLUE),
            new GradientPaint(0f, 0f, Color.WHITE, 100f, 80f, Color.BLUE, true),
            new RadialGradientPaint(50f, 40f, 60f,
                    new float[] {0f, 1f}, new Color[] {Color.WHITE, Color.BLUE}),
            new LinearGradientPaint(0f, 0f, 100f, 80f,
                    new float[] {0f, 0.5f, 1f},
                    new Color[] {Color.RED, Color.GREEN, Color.BLUE}),
        };
        for (Paint paint : paints)
        {
            FillStyle fs = FillStyleBuilder.build(paint, bounds, tx);
            System.out.println("fill=" + (fs == null ? "null" : fs.getClass().getSimpleName()));
        }
        // null transform / degenerate bounds variants of the solid path
        FillStyleBuilder.build(Color.GREEN, new Rectangle2D.Double(0, 0, 0, 0), null);
        System.out.println("done");
    }
}
