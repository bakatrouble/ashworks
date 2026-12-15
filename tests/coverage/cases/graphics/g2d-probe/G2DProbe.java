import flash.graphics.g2d.GraphicContext;
import flash.graphics.g2d.SpriteGraphics2D;
import org.apache.flex.forks.batik.ext.awt.LinearGradientPaint;
import org.apache.flex.forks.batik.ext.awt.RadialGradientPaint;

import java.awt.AlphaComposite;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Component;
import java.awt.Composite;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.GraphicsConfiguration;
import java.awt.Image;
import java.awt.Paint;
import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.TexturePaint;
import java.awt.font.TextAttribute;
import java.awt.geom.AffineTransform;
import java.awt.geom.Arc2D;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Line2D;
import java.awt.geom.NoninvertibleTransformException;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.AffineTransformOp;
import java.awt.image.BufferedImage;
import java.awt.image.RenderedImage;
import java.awt.image.renderable.RenderableImage;
import java.awt.image.renderable.RenderContext;
import java.text.AttributedString;
import java.util.Hashtable;
import java.util.Map;

/** Direct exercise of the Flash AWT-to-SWF graphics stack under JaCoCo. */
public class G2DProbe {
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
        BufferedImage bi = new BufferedImage(12, 10, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < bi.getHeight(); y++)
            for (int x = 0; x < bi.getWidth(); x++)
                bi.setRGB(x, y, (x + y) % 2 == 0 ? 0xFFFF0000 : 0xFF0000FF);
        return bi;
    }

    /** Minimal RenderableImage so drawRenderableImage() reaches both branches. */
    static class RasterImage implements RenderableImage {
        private final BufferedImage bi = image();
        public float getWidth() { return bi.getWidth(); }
        public float getHeight() { return bi.getHeight(); }
        public float getMinX() { return 0f; }
        public float getMinY() { return 0f; }
        public boolean isDynamic() { return false; }
        public RenderedImage createDefaultRendering() { return bi; }
        public RenderedImage createScaledRendering(int w, int h, RenderingHints hints) { return bi; }
        public RenderedImage createRendering(RenderContext c) { return bi; }
        public java.util.Vector<RenderableImage> getSources() { return new java.util.Vector<RenderableImage>(); }
        public Object getProperty(String name) { return null; }
        public String[] getPropertyNames() { return new String[0]; }
    }

    static void primitiveDraws(Graphics2D g) {
        g.draw(new Line2D.Double(0, 0, 30, 20));
        g.fill(new Rectangle2D.Double(0, 0, 20, 15));
        g.drawLine(0, 0, 10, 10);
        g.fillRect(0, 0, 20, 20);
        g.clearRect(2, 2, 6, 6);
        g.drawRoundRect(0, 0, 20, 12, 6, 4);
        g.fillRoundRect(0, 0, 20, 12, 6, 4);
        g.drawOval(0, 0, 18, 18);
        g.fillOval(0, 0, 18, 18);
        g.drawArc(0, 0, 24, 24, 0, 90);
        g.fillArc(0, 0, 24, 24, 30, 200);
        g.drawPolyline(new int[]{0, 5, 10}, new int[]{0, 8, 2}, 3);
        g.drawPolygon(new int[]{0, 8, 4}, new int[]{0, 2, 9}, 3);
        g.fillPolygon(new int[]{0, 8, 4}, new int[]{0, 2, 9}, 3);
        g.fill(new Ellipse2D.Double(0, 0, 12, 9));
        g.draw(new RoundRectangle2D.Double(0, 0, 12, 9, 3, 3));
        g.draw(new Arc2D.Double(0, 0, 12, 9, 10, 80, Arc2D.CHORD));
    }

    public static void main(String[] args) {
        final BufferedImage bi = image();

        call("sprite-constructors", () -> {
            SpriteGraphics2D sized = new SpriteGraphics2D(120, 90);
            SpriteGraphics2D fast = new SpriteGraphics2D();
            System.out.println("sizes " + sized.getWidth() + "x" + sized.getHeight()
                + " tags=" + sized.getTags().tags.size() + " bounds=" + sized.getBounds()
                + " sprite=" + sized.defineSprite("sym").name
                + " fastTags=" + fast.getTags().tags.size());
        });

        call("graphiccontext-direct", () -> {
            GraphicContext gc = new GraphicContext();
            GraphicContext sized = new GraphicContext(24, 18);
            GraphicContext copy = (GraphicContext) sized.clone();
            gc.getColor(); gc.getComposite(); gc.getFont(); gc.getPaint();
            gc.getStroke(); gc.getBackground(); gc.getPen();
            gc.setPen(new Point2D.Double(3, 4)); gc.getPen();
            gc.getFontRenderContext(); gc.getDeviceConfiguration();
            gc.getColorModel(); sized.getColorModel();
            gc.getDefaultTransform(); gc.validateTransformStack();
            gc.isTransformStackValid();
            gc.getRenderingHints(); gc.getRenderingHint(RenderingHints.KEY_ANTIALIASING);
            gc.setRenderingHint(RenderingHints.KEY_ANTIALIASING,
                                RenderingHints.VALUE_ANTIALIAS_ON);
            gc.getFontMetrics(gc.getFont());
            gc.setFont(null); gc.setFont(new Font("Dialog", Font.BOLD, 14));
            gc.setPaint(new Color(0x112233)); gc.getPaint();
            gc.setStroke(new BasicStroke(2)); gc.getStroke();
            gc.setBackground(Color.WHITE); gc.getBackground();
            gc.setComposite(AlphaComposite.SrcAtop); gc.getComposite();
            gc.translate(0, 0); gc.translate(5, 7);
            gc.rotate(0.3); gc.rotate(0.2, 5, 6);
            gc.scale(1.2, 1.4); gc.shear(0.1, 0.2);
            gc.transform(AffineTransform.getTranslateInstance(2, 3));
            gc.setTransform(new AffineTransform());
            gc.setTransform(AffineTransform.getScaleInstance(2, 2));
            gc.getTransform(); gc.getDefaultTransform();
            gc.clip(new Rectangle2D.Double(0, 0, 8, 8));
            gc.setClip(null); gc.clip(null);
            gc.clipRect(1, 1, 4, 4); gc.setClip(0, 0, 6, 6);
            gc.setClip(new Rectangle2D.Double(1, 1, 3, 3));
            gc.getClipBounds(); gc.getClip();
            gc.setClip(null);
            Map<RenderingHints.Key, Object> hints = new Hashtable<RenderingHints.Key, Object>();
            hints.put(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_OFF);
            gc.addRenderingHints(hints);
            gc.setRenderingHints(new RenderingHints(hints));
            copy.getTransform(); copy.isTransformStackValid();
            System.out.println("gc ok");
        });

        call("primitive-draws", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(200, 160);
            primitiveDraws(g);
            System.out.println("primitive tags=" + g.getTags().tags.size());
        });

        call("text", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(180, 120);
            g.drawString("Hello", 10, 20);
            g.drawString("Hello", 10f, 20f);
            AttributedString as = new AttributedString("Styled");
            as.addAttribute(TextAttribute.FONT, new Font("Dialog", Font.PLAIN, 12));
            as.addAttribute(TextAttribute.WEIGHT, TextAttribute.WEIGHT_BOLD);
            g.drawString(as.getIterator(), 10, 40);
            g.drawString(as.getIterator(), 10f, 40f);
            java.awt.font.GlyphVector gv = g.getFont().createGlyphVector(
                    g.getFontRenderContext(), "Glyphs");
            g.drawGlyphVector(gv, 20f, 60f);
            System.out.println("text tags=" + g.getTags().tags.size());
        });

        call("images", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(100, 100);
            g.drawImage(bi, new AffineTransform(), null);
            AffineTransformOp op = new AffineTransformOp(
                    AffineTransform.getScaleInstance(1.5, 1.5), null);
            g.drawImage(bi, op, 0, 0);
            g.drawRenderedImage(bi, new AffineTransform());
            g.drawRenderableImage(new RasterImage(), new AffineTransform());
            // Non-invertible transform: drawRenderableImage catch branch.
            g.drawRenderableImage(new RasterImage(),
                    AffineTransform.getScaleInstance(0.0, 0.0));
            g.drawImage(bi, 0, 0, null);
            g.drawImage(bi, 0, 0, 12, 10, null);
            g.drawNamedImage(bi, "named");
            g.drawImage(bi, 0, 0, Color.BLACK, null);
            g.drawImage(bi, 0, 0, 12, 10, Color.WHITE, null);
            g.drawImage(bi, 0, 0, 12, 10, 2, 2, 10, 8, null);
            g.drawImage(bi, 0, 0, 12, 10, 2, 2, 10, 8, Color.GRAY, null);
            System.out.println("image tags=" + g.getTags().tags.size());
        });

        call("jpeg", () -> {
            BufferedImage rgb = new BufferedImage(bi.getWidth(), bi.getHeight(),
                    BufferedImage.TYPE_INT_RGB);
            rgb.setData(bi.getRaster());
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            javax.imageio.ImageIO.write(rgb, "jpg", out);
            SpriteGraphics2D g = new SpriteGraphics2D(100, 100);
            g.drawJPEG(new java.io.ByteArrayInputStream(out.toByteArray()),
                    out.size(), bi.getWidth(), bi.getHeight(), "jpeg");
            System.out.println("jpeg tags=" + g.getTags().tags.size());
        });

        call("gradients", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(160, 160);
            Color[] colors = {Color.RED, Color.GREEN, Color.BLUE};
            g.setPaint(new java.awt.GradientPaint(0f, 0f, Color.RED, 20f, 20f, Color.BLUE));
            g.fillOval(0, 0, 20, 20);
            g.setPaint(new LinearGradientPaint(0f, 0f, 24f, 24f,
                    new float[]{0f, 0.5f, 1f}, colors));
            g.fill(new Rectangle2D.Double(0, 0, 24, 24));
            g.setPaint(new RadialGradientPaint(12f, 12f, 12f,
                    new float[]{0f, 1f}, new Color[]{Color.YELLOW, Color.BLUE}));
            g.fillArc(0, 0, 24, 24, 0, 180);
            System.out.println("gradient tags=" + g.getTags().tags.size());
        });

        call("state-and-clips", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(120, 120);
            g.getPaint(); g.getStroke(); g.getBackground(); g.getColor();
            g.getFont(); g.getFontMetrics(g.getFont());
            g.getFontRenderContext(); g.getDeviceConfiguration();
            g.getTransform(); g.getComposite(); g.getRenderingHints();
            g.getRenderingHint(RenderingHints.KEY_ANTIALIASING);
            g.getClip(); g.getClipBounds();
            g.setPaint(new TexturePaint(bi, new Rectangle2D.Double(0, 0, 12, 10)));
            g.getColor(); // non-Color paint -> null branch
            g.setPaint(Color.CYAN); g.getColor();
            g.setStroke(new BasicStroke(3, BasicStroke.CAP_ROUND,
                    BasicStroke.JOIN_BEVEL, 4f, new float[]{2f, 1f}, 0f));
            g.setBackground(Color.DARK_GRAY); g.getBackground();
            g.setFont(new Font("Dialog", Font.ITALIC, 16));
            g.setComposite(AlphaComposite.SrcOver);
            g.setPaintMode();
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING,
                    RenderingHints.VALUE_TEXT_ANTIALIAS_OFF);
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,
                    RenderingHints.VALUE_ANTIALIAS_ON);
            g.getRenderingHint(RenderingHints.KEY_ANTIALIASING);
            Map<RenderingHints.Key, Object> h = new Hashtable<RenderingHints.Key, Object>();
            h.put(RenderingHints.KEY_FRACTIONALMETRICS,
                  RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
            g.setRenderingHints(new RenderingHints(h));
            g.addRenderingHints(h);
            g.clip(new Rectangle2D.Double(0, 0, 20, 20));
            g.clipRect(2, 2, 10, 10);
            g.setClip(new Rectangle2D.Double(1, 1, 8, 8));
            g.setClip(0, 0, 10, 10);
            g.getClip(); g.getClipBounds();
            g.hit(new Rectangle(0, 0, 10, 10), new Rectangle2D.Double(0, 0, 5, 5), false);
            g.hit(new Rectangle(0, 0, 10, 10), new Rectangle2D.Double(0, 0, 5, 5), true);
            System.out.println("state ok");
        });

        call("transforms", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(120, 120);
            g.translate(0, 0); g.translate(3, 4);
            g.translate(1.5, 2.5);
            g.rotate(0.25); g.rotate(0.1, 5, 6);
            g.scale(2, 2); g.shear(0.1, 0.2);
            g.transform(AffineTransform.getRotateInstance(0.3));
            g.setTransform(new AffineTransform());
            g.setTransform(AffineTransform.getTranslateInstance(2, 3));
            g.getTransform();
            g.drawLine(0, 0, 10, 10);
            System.out.println("transform tags=" + g.getTags().tags.size());
        });

        call("create-copy", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(80, 80);
            g.setColor(Color.MAGENTA);
            Graphics copy = g.create();
            Graphics2D g2 = (Graphics2D) copy;
            g2.fillOval(0, 0, 12, 12);
            g2.dispose();
            System.out.println("copy tags=" + g.getTags().tags.size());
        });

        call("unsupported", () -> {
            SpriteGraphics2D g = new SpriteGraphics2D(80, 80);
            try { g.setXORMode(Color.WHITE); } catch (RuntimeException e) { }
            try { g.copyArea(0, 0, 4, 4, 1, 1); } catch (RuntimeException e) { }
            try { g.drawImage((Image) null, 0, 0, null); } catch (RuntimeException e) { }
            g.dispose();
            System.out.println("unsupported ok");
        });

        System.out.println("g2d-probe ok=" + ok + " skipped=" + skipped);
    }
}
