import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;

import com.adobe.internal.fxg.dom.RectNode;
import com.adobe.internal.fxg.sax.FXGSAXParser;
import com.adobe.internal.fxg.sax.FXGSAXScanner;

/** FXG document parses (fxgres): library/definition instances, filters,
 *  gradient fills/strokes, richtext leaf elements, Private/unknown-element
 *  skipping, custom element registration, and error documents. The profile
 *  argument selects the desktop handler (default) or the mobile handler. */
public class FxgParseProbe {
    static final String NS = "http://ns.adobe.com/fxg/2008";

    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void parse(String profile, String doc) {
        t(() -> {
            try {
                FXGSAXParser p = new FXGSAXParser(profile);
                try {
                p.parse(new ByteArrayInputStream(doc.getBytes(StandardCharsets.UTF_8)), "probe.fxg");
            } catch (Throwable ignored) { }
            } catch (Throwable ignored) { }
        });
    }

    static String graphic(String version, String body) {
        return "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
            + "<Graphic version=\"" + version + "\" xmlns=\"" + NS + "\">" + body + "</Graphic>";
    }

    public static void main(String[] args) {
        final String profile = args.length > 0 ? args[0] : "desktop";

        // Library with two definitions (GroupDefinition child) + instances.
        parse(profile, graphic("2.0",
            "<Library>"
            + "<Definition name=\"myRect\"><Group scaleGridLeft=\"2\" scaleGridTop=\"2\">"
            + "<Rect width=\"20\" height=\"10\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect>"
            + "</Group></Definition>"
            + "<Definition name=\"myGrad\"><Group>"
            + "<Rect width=\"30\" height=\"30\"><fill>"
            + "<LinearGradient rotation=\"20\"><GradientEntry color=\"#FFFFFF\" ratio=\"0\"/>"
            + "<GradientEntry color=\"#000000\" ratio=\"1\"/></LinearGradient>"
            + "</fill></Rect></Group></Definition>"
            + "</Library>"
            + "<myRect x=\"5\" y=\"6\"/>"
            + "<myGrad x=\"40\" y=\"6\"/>"));

        // Filters incl. ColorMatrixFilter + transforms (Matrix + ColorTransform).
        parse(profile, graphic("2.0",
            "<Group x=\"10\" y=\"10\"><transform>"
            + "<Matrix a=\"1\" b=\"0.1\" c=\"-0.1\" d=\"1\" tx=\"5\" ty=\"6\"/></transform>"
            + "<Rect width=\"40\" height=\"30\">"
            + "<transform><ColorTransform alphaMultiplier=\"0.5\" redOffset=\"10\"/></transform>"
            + "<filters>"
            + "<ColorMatrixFilter matrix=\"1,0,0,0,0,0,1,0,0,0,0,0,1,0,0,0,0,0,1,0\"/>"
            + "<BevelFilter blurX=\"2\" blurY=\"2\" type=\"inner\" highlightAlpha=\"0.5\" shadowAlpha=\"0.25\"/>"
            + "<BlurFilter blurX=\"3\" blurY=\"3\" quality=\"2\"/>"
            + "<GlowFilter blurX=\"4\" blurY=\"4\" alpha=\"0.7\" color=\"#FFCC00\" inner=\"true\" knockout=\"false\" quality=\"2\" strength=\"2\"/>"
            + "<DropShadowFilter angle=\"90\" distance=\"3\" alpha=\"0.5\" color=\"#000000\" hideObject=\"false\"/>"
            + "<GradientGlowFilter angle=\"45\" inner=\"true\"><GradientEntry color=\"#FF0000\" ratio=\"0\"/></GradientGlowFilter>"
            + "<GradientBevelFilter angle=\"45\" type=\"outer\"><GradientEntry color=\"#00FF00\" ratio=\"1\"/></GradientBevelFilter>"
            + "</filters></Rect></Group>"));

        // Gradient fills/strokes with entries + direct Matrix child, winding.
        parse(profile, graphic("2.0",
            "<Path x=\"0\" y=\"0\" data=\"M 0 0 L 40 40 L 0 40 Z\" winding=\"nonZero\">"
            + "<fill><LinearGradient x=\"5\" y=\"6\" rotation=\"30\" scaleX=\"1.5\" spreadMethod=\"reflect\" interpolationMethod=\"rgb\">"
            + "<GradientEntry color=\"#FFFFFF\" ratio=\"0\" alpha=\"0.5\"/>"
            + "<GradientEntry color=\"#000000\" ratio=\"1\"/>"
            + "<Matrix a=\"1\" b=\"0\" c=\"0\" d=\"1\" tx=\"2\" ty=\"3\"/></LinearGradient></fill>"
            + "<stroke><RadialGradientStroke weight=\"3\" caps=\"round\" joints=\"round\" scaleMode=\"vertical\" focalPointRatio=\"0.5\">"
            + "<GradientEntry color=\"#FF0000\" ratio=\"0\"/></RadialGradientStroke></stroke></Path>"
            + "<Rect x=\"60\" width=\"20\" height=\"20\">"
            + "<fill><RadialGradient scaleY=\"2\" focalPointRatio=\"0.6\" spreadMethod=\"pad\">"
            + "<GradientEntry color=\"#00FF00\" ratio=\"0\"/></RadialGradient></fill>"
            + "<stroke><LinearGradientStroke weight=\"2\" caps=\"none\" joints=\"bevel\" scaleMode=\"horizontal\" pixelHinting=\"true\" miterLimit=\"4\">"
            + "<GradientEntry color=\"#0000FF\" ratio=\"1\"/></LinearGradientStroke></stroke></Rect>"
            + "<BitmapImage x=\"90\" source=\"pixel.png\" width=\"20\" height=\"20\"/>"));

        // RichText: div/p/span/br/tab/a/tcy/img + link format property.
        parse(profile, graphic("2.0",
            "<RichText x=\"0\" y=\"0\" width=\"360\" height=\"120\" fontFamily=\"Arial\" fontSize=\"12\">"
            + "<content><div blockProgression=\"tb\" paddingLeft=\"2\">"
            + "<p textAlign=\"center\" direction=\"ltr\">"
            + "lead <span fontStyle=\"italic\" fontWeight=\"bold\" color=\"#FF0000\">span<br/>break<tab/>tab</span>"
            + "<a href=\"http://example.com\" target=\"blank\">link"
            + "<linkNormalFormat fontFamily=\"Courier\" fontSize=\"14\"/><linkHoverFormat fontStyle=\"italic\"/>"
            + "</a><tcy>42</tcy><img source=\"pixel.png\" width=\"12\" height=\"50%\"/>"
            + "</p></div></content></RichText>"));

        // Private elements are skipped; following content still parses.
        parse(profile, graphic("2.0",
            "<Private><Rect width=\"10\" height=\"10\"/></Private>"
            + "<Rect width=\"60\" height=\"40\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect>"));

        // Unknown element: scanner marks it unknown and skips its subtree.
        parse(profile, graphic("2.0",
            "<BogusFoo><Rect width=\"10\" height=\"10\"/></BogusFoo>"
            + "<Rect width=\"20\" height=\"20\"/>"));

        // Error documents (each parse wrapped; intended branches throw).
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\"><filters><BevelFilter type=\"bogus\"/></filters></Rect>"));
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\"><filters>"
            + "<ColorMatrixFilter matrix=\"1,2,bogus\"/></filters></Rect>"));
        parse(profile, graphic("2.0",
            "<Path data=\"M 0 0 Z\" winding=\"bogus\"/>"));
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\" radiusX=\"-1\"/>"));
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\" bogusAttr=\"x\"/>"));
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\"><stroke>"
            + "<SolidColorStroke color=\"#000000\" caps=\"bogus\" joints=\"bogus\"/></stroke></Rect>"));
        parse(profile, graphic("2.0",
            "<Rect width=\"10\" height=\"10\"><fill>"
            + "<LinearGradient spreadMethod=\"bogus\"><GradientEntry color=\"#FFFFFF\" ratio=\"0\"/>"
            + "</LinearGradient></fill></Rect>"));

        // Custom element registration + skipped element registration.
        t(() -> {
            FXGSAXParser p = new FXGSAXParser(profile);
            p.registerElementNode(2.0, NS, "CustomRect", RectNode.class);
            p.skipElement(2.0, NS, "SkipMe");
            String doc = graphic("2.0",
                "<CustomRect width=\"33\" height=\"22\"/>"
                + "<SkipMe><Rect width=\"5\" height=\"5\"/></SkipMe>");
            try {
                p.parse(new ByteArrayInputStream(doc.getBytes(StandardCharsets.UTF_8)), "probe.fxg");
            } catch (Throwable ignored) { }
        });

        // Direct scanner surface (fresh JVM per case: mobile profile registers
        // the mobile handlers here when profile=mobile).
        t(() -> {
            FXGSAXScanner s = new FXGSAXScanner(profile);
            s.setDocumentName("direct.fxg");
            s.getDocumentName();
            s.getRootNode();
            s.getStartLine();
            s.getStartColumn();
            s.setDocumentLocator(null);
            try { s.startDocument(); } catch (Throwable ignored) { }
        });

        if ("mobile".equals(profile)) {
            // FXG 1.0 mobile document (BitmapImage repeat arm, Private skip).
            parse(profile, graphic("1.0",
                "<Private><Rect width=\"5\" height=\"5\"/></Private>"
                + "<Rect x=\"0\" y=\"0\" width=\"40\" height=\"30\">"
                + "<fill><SolidColor color=\"#336699\" alpha=\"0.8\"/></fill>"
                + "<stroke><SolidColorStroke color=\"#101010\" weight=\"2\"/></stroke></Rect>"
                + "<BitmapImage x=\"50\" y=\"0\" source=\"pixel.png\" width=\"20\" height=\"20\" repeat=\"true\"/>"
                + "<Path data=\"M 0 0 L 10 10 Z\" winding=\"evenOdd\"/>"));
            parse(profile, graphic("2.0",
                "<Rect width=\"10\" height=\"10\"><filters>"
                + "<ColorMatrixFilter matrix=\"1,0,0,0,0,0,1,0,0,0,0,0,1,0,0,0,0,0,1,0\"/>"
                + "</filters></Rect>"));
        }

        System.out.println("FxgParseProbe done");
    }
}
