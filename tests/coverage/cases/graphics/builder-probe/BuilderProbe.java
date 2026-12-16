import flash.graphics.g2d.GraphicContext;
import flash.swf.builder.types.FillStyleBuilder;
import flash.swf.builder.types.LineStyleBuilder;
import flash.swf.builder.types.MatrixBuilder;
import flash.swf.builder.types.PathIteratorWrapper;
import flash.swf.builder.types.Point;
import flash.swf.builder.types.RectBuilder;
import flash.swf.builder.types.ShapeBuilder;
import flash.swf.builder.types.ShapeIterator;
import flash.swf.builder.types.ShapeWithStyleBuilder;
import flash.swf.types.FillStyle;
import flash.swf.types.LineStyle;
import org.apache.flex.forks.batik.ext.awt.LinearGradientPaint;
import org.apache.flex.forks.batik.ext.awt.RadialGradientPaint;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.GradientPaint;
import java.awt.Paint;
import java.awt.TexturePaint;
import java.awt.geom.AffineTransform;
import java.awt.geom.GeneralPath;
import java.awt.geom.PathIterator;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;

/** Direct exercise of the SWF shape/style builder helpers under JaCoCo. */
public class BuilderProbe {
    interface Op { void run() throws Exception; }

    static int ok = 0, skipped = 0;

    static void call(String name, Op op) {
        try { op.run(); ok++; }
        catch (Throwable t) {
            skipped++;
            System.out.println("skip " + name + " " + t.getClass().getSimpleName());
        }
    }

    static BufferedImage image() {
        BufferedImage bi = new BufferedImage(6, 6, BufferedImage.TYPE_INT_ARGB);
        bi.setRGB(0, 0, 0xFFCC0000);
        return bi;
    }

    static class Segments implements ShapeIterator {
        private final short[] codes;
        private final double[][] coords;
        private int i = 0;
        Segments(short[] codes, double[][] coords) { this.codes = codes; this.coords = coords; }
        public boolean isDone() { return i >= codes.length; }
        public short currentSegment(double[] c) {
            System.arraycopy(coords[i], 0, c, 0, c.length);
            return codes[i];
        }
        public void next() { i++; }
    }

    public static void main(String[] args) {
        Rectangle2D bounds = new Rectangle2D.Double(0, 0, 40, 30);
        AffineTransform tx = AffineTransform.getTranslateInstance(3, 5);

        call("shape-builder-segments", () -> {
            ShapeBuilder sb = new ShapeBuilder();
            sb.processShape(new Segments(
                new short[]{ShapeIterator.MOVE_TO, ShapeIterator.LINE_TO,
                            ShapeIterator.QUAD_TO, ShapeIterator.CUBIC_TO,
                            ShapeIterator.CLOSE, ShapeIterator.MOVE_TO,
                            ShapeIterator.LINE_TO, ShapeIterator.CLOSE},
                new double[][]{
                    {0, 0, 0, 0, 0, 0},
                    {20, 10, 0, 0, 0, 0},
                    {30, 0, 25, 20, 40, 10},
                    {0, 0, 10, 20, 30, 20, 40, 0},
                    {0, 0, 0, 0, 0, 0},
                    {60, 0, 0, 0, 0, 0},
                    {60, 0, 0, 0, 0, 0}, // zero-length straight
                    {0, 0, 0, 0, 0, 0}}));
            System.out.println("segments records=" + sb.build().shapeRecords.size());
        });

        call("shape-builder-subdivide", () -> {
            ShapeBuilder sb = new ShapeBuilder(new Point(1, 2));
            // Deltas beyond EdgeRecord.MAX_DELTA_IN_TWIPS force recursive subdivision.
            sb.processShape(new Segments(
                new short[]{ShapeIterator.MOVE_TO, ShapeIterator.LINE_TO,
                            ShapeIterator.QUAD_TO, ShapeIterator.CUBIC_TO,
                            ShapeIterator.CLOSE},
                new double[][]{
                    {0, 0, 0, 0, 0, 0},
                    {300000, 250000, 0, 0, 0, 0},
                    {0, 0, 90000, 180000, 300000, 0},
                    {0, 0, 200000, 400000, 400000, 100000, 600000, 0},
                    {0, 0, 0, 0, 0, 0}}));
            System.out.println("subdivide records=" + sb.build().shapeRecords.size());
        });

        call("shape-builder-styles", () -> {
            ShapeBuilder sb = new ShapeBuilder(false);
            sb.setCurrentLineStyle(0);
            sb.setCurrentLineStyle(2);
            sb.setCurrentLineStyle(2);
            sb.setCurrentFillStyle0(0);
            sb.setCurrentFillStyle0(1);
            sb.setCurrentFillStyle1(0);
            sb.setCurrentFillStyle1(3);
            sb.setUseFillStyle0(true);
            sb.setUseFillStyle1(false);
            sb.getUseFillStyle1();
            sb.getCurrentLineStyle(); sb.getCurrentFillStyle0(); sb.getCurrentFillStyle1();
            sb.move(0, 0);
            sb.straight(5, 5);
            sb.straight(5, 5); // zero length
            sb.curved(10, 0, 12, 5);
            sb.correctRoundingErrors();
            sb.close(); // back to move point -> zero delta
            sb.move(20, 20);
            sb.close();
            sb.correctRoundingErrors();
            System.out.println("styles records=" + sb.build().shapeRecords.size());
        });

        call("shape-builder-static", () -> {
            double[] src = {0, 0, 10, 20, 20, 0};
            double[] left = new double[6], right = new double[6];
            ShapeBuilder.divideQuad(src, 0, left, 0, right, 0);
            ShapeBuilder.divideQuad(src, 0, null, 0, right, 0);
            ShapeBuilder.divideQuad(src, 0, left, 0, null, 0);
            Point p = ShapeBuilder.getPointOnSegment(new Point(0, 0), new Point(10, 20), 0.25);
            System.out.println("static point=" + p.x + "," + p.y);
        });

        call("path-iterator-wrapper", () -> {
            GeneralPath gp = new GeneralPath();
            gp.moveTo(0, 0);
            gp.lineTo(10, 10);
            gp.quadTo(15, 0, 20, 10);
            gp.curveTo(25, 15, 30, 5, 40, 10);
            gp.closePath();
            PathIteratorWrapper w = new PathIteratorWrapper(gp.getPathIterator(null));
            ShapeBuilder sb = new ShapeBuilder();
            sb.processShape(w);
            System.out.println("wrapper records=" + sb.build().shapeRecords.size());
        });

        call("fill-styles", () -> {
            FillStyle nullFs = FillStyleBuilder.build(null, bounds, tx);
            FillStyle color = FillStyleBuilder.build(Color.RED, bounds, tx);
            FillStyle grad = FillStyleBuilder.build(
                    new GradientPaint(0f, 0f, Color.RED, 30f, 20f, Color.BLUE), bounds, tx);
            Color[] many = new Color[10];
            float[] ratios = new float[10];
            for (int i = 0; i < 10; i++) { many[i] = new Color(i * 0x111111); ratios[i] = i / 9f; }
            FillStyle linear9 = FillStyleBuilder.build(
                    new LinearGradientPaint(-10f, 20f, 30f, -5f, ratios, many), bounds, tx);
            FillStyle linear1 = null;
            try {
                linear1 = FillStyleBuilder.build(
                        new LinearGradientPaint(0f, 0f, 30f, 20f, new float[]{0f},
                                new Color[]{Color.GREEN}), bounds, tx);
            } catch (Throwable t) {
                System.out.println("skip linear1 " + t.getClass().getSimpleName());
            }
            FillStyle radial = FillStyleBuilder.build(
                    new RadialGradientPaint(15f, 12f, 10f,
                            new float[]{0f, 0.5f, 1f},
                            new Color[]{Color.RED, Color.GREEN, Color.BLUE}), bounds, tx);
            FillStyle texture = FillStyleBuilder.build(
                    new TexturePaint(image(), new Rectangle2D.Double(0, 0, 6, 6)), bounds, tx);
            System.out.println("fills=" + color + " " + grad + " " + linear9 + " "
                    + linear1 + " " + radial + " " + texture + " null=" + nullFs);
        });

        call("line-styles", () -> {
            LineStyle ls1 = LineStyleBuilder.build(Color.BLACK, new BasicStroke(1));
            LineStyle ls2 = LineStyleBuilder.build(Color.RED, new BasicStroke(3,
                    BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND, 4f, new float[]{2f, 1f}, 0f));
            LineStyle ls3 = LineStyleBuilder.build(
                    new GradientPaint(0f, 0f, Color.RED, 20f, 20f, Color.BLUE),
                    new BasicStroke(2));
            LineStyle ls4 = LineStyleBuilder.build(null, null);
            System.out.println("lines=" + ls1 + " " + ls2 + " " + ls3 + " " + ls4);
        });

        call("matrix-and-rect", () -> {
            MatrixBuilder.build(AffineTransform.getTranslateInstance(2, 3));
            MatrixBuilder.build(AffineTransform.getScaleInstance(2, 3));
            MatrixBuilder.build(AffineTransform.getRotateInstance(0.4));
            MatrixBuilder.build(AffineTransform.getShearInstance(0.1, 0.2));
            MatrixBuilder.getTranslateInstance(4, 5);
            RectBuilder.build(new Rectangle2D.Double(-1, -2, 30, 40));
            Point p = new Point(); p = new Point(3, 4);
            System.out.println("point=" + p.x + "," + p.y);
        });

        call("shape-with-style", () -> {
            Rectangle2D rect = new Rectangle2D.Double(0, 0, 20, 16);
            FillStyle fill = FillStyleBuilder.build(Color.BLUE, rect, new AffineTransform());
            LineStyle line = LineStyleBuilder.build(Color.BLACK, new BasicStroke(1));
            ShapeWithStyleBuilder sw = new ShapeWithStyleBuilder(
                    rect, new Point(0, 0), fill, line, true);
            sw.build();
            sw.join(new Rectangle2D.Double(20, 0, 10, 10));
            System.out.println("fill idx=" + sw.addFillStyle(fill)
                    + " line idx=" + sw.addLineStyle(line));

            ShapeWithStyleBuilder gcsw = new ShapeWithStyleBuilder(
                    rect, new GraphicContext(40, 30), false, true);
            gcsw.build();
            gcsw.join(new Rectangle2D.Double(20, 0, 10, 10));
            gcsw.addFillStyle(fill);
            gcsw.addLineStyle(line);
            System.out.println("sws ok");
        });

        System.out.println("builder-probe ok=" + ok + " skipped=" + skipped);
    }
}
