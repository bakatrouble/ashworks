import flash.svg.SpriteTranscoder;
import org.apache.flex.forks.batik.bridge.BridgeExtension;
import org.apache.flex.forks.batik.bridge.UserAgent;
import org.apache.flex.forks.batik.transcoder.TranscoderException;
import org.apache.flex.forks.batik.transcoder.XMLAbstractTranscoder;
import org.apache.flex.forks.batik.util.ParsedURL;
import org.w3c.dom.Document;

import javax.xml.parsers.DocumentBuilderFactory;
import java.awt.Cursor;
import java.awt.geom.AffineTransform;
import java.util.Arrays;
import java.util.Iterator;
import java.util.Map;

/** Direct probe of the SpriteTranscoder paths that SVG embedding leaves cold. */
public class SvgProbe extends SpriteTranscoder {
    interface Op { void run() throws Exception; }

    static int ok = 0, skipped = 0;

    static void call(String name, Op op) {
        try { op.run(); ok++; }
        catch (Throwable t) {
            skipped++;
            System.out.println("skip " + name + " " + t.getClass().getSimpleName());
        }
    }

    static class Ext implements BridgeExtension {
        public float getPriority() { return 0f; }
        public Iterator getImplementedExtensions() {
            return Arrays.asList("ext.one", "ext.two").iterator();
        }
        public String getAuthor() { return "probe"; }
        public String getContactAddress() { return "probe@example.com"; }
        public String getURL() { return "http://example.com/"; }
        public String getDescription() { return "probe extension"; }
        public void registerTags(org.apache.flex.forks.batik.bridge.BridgeContext ctx) { }
        public boolean isDynamicElement(org.w3c.dom.Element e) { return false; }
    }

    public static void main(String[] args) {
        final SvgProbe p = new SvgProbe();
        final UserAgent ua = p.userAgent;

        call("metadata", () -> {
            System.out.println("tags=" + p.getTags() + " w=" + p.getWidth()
                    + " h=" + p.getHeight());
            System.out.println("viewport=" + ua.getViewportSize()
                    + " pixelmm=" + ua.getPixelToMM()
                    + " unitmm=" + ua.getPixelUnitToMillimeter()
                    + " lang=" + ua.getLanguages()
                    + " media=" + ua.getMedia()
                    + " stylesheet=" + ua.getUserStyleSheetURI()
                    + " alt=" + ua.getAlternateStyleSheet()
                    + " parser=" + ua.getXMLParserClassName()
                    + " validating=" + ua.isXMLParserValidating());
        });

        call("hinted-useragent", () -> {
            p.hints.put(KEY_PIXEL_TO_MM, Float.valueOf(0.35f));
            p.hints.put(KEY_LANGUAGE, "fr");
            p.hints.put(KEY_USER_STYLESHEET_URI, "user.css");
            p.hints.put(KEY_ALTERNATE_STYLESHEET, "alt.css");
            p.hints.put(XMLAbstractTranscoder.KEY_XML_PARSER_CLASSNAME, "org.xml.sax.helpers.XMLReaderFactory");
            p.hints.put(XMLAbstractTranscoder.KEY_XML_PARSER_VALIDATING, Boolean.FALSE);
            System.out.println("pixelmm=" + ua.getPixelToMM()
                    + " unitmm=" + ua.getPixelUnitToMillimeter()
                    + " lang=" + ua.getLanguages()
                    + " style=" + ua.getUserStyleSheetURI()
                    + " alt=" + ua.getAlternateStyleSheet()
                    + " parser=" + ua.getXMLParserClassName()
                    + " validating=" + ua.isXMLParserValidating());
        });

        call("display", () -> {
            ua.displayError(new Exception("probe error"));
            ua.displayMessage("probe message");
            ua.showAlert("probe alert");
        });

        call("prompts", () -> {
            ua.deselectAll();
            System.out.println("prompt=" + ua.showPrompt("q")
                    + " default=" + ua.showPrompt("q", "d")
                    + " confirm=" + ua.showConfirm("q"));
        });

        call("unsupported", () -> {
            System.out.println("dispatcher=" + ua.getEventDispatcher()
                    + " transform=" + ua.getTransform()
                    + " screen=" + ua.getClientAreaLocationOnScreen()
                    + " font=" + ua.getDefaultFontFamily()
                    + " medium=" + ua.getMediumFontSize()
                    + " lighter=" + ua.getLighterFontWeight(1f)
                    + " bolder=" + ua.getBolderFontWeight(1f));
            ua.openLink(null);
            ua.setSVGCursor(Cursor.getPredefinedCursor(Cursor.DEFAULT_CURSOR));
            ua.setTransform(new AffineTransform());
            ua.setTextSelection(null, null);
            ua.checkLoadScript("text/ecmascript", null, null);
            ua.checkLoadExternalResource(null, null);
            ua.getExternalResourceSecurity(null, null);
            ua.handleElement(null, null);
            ua.getBrokenLinkDocument(null, "http://example.com/", "missing");
        });

        call("features", () -> {
            System.out.println("feature=" + ua.hasFeature("org.w3c.svg")
                    + " unknown=" + ua.hasFeature("no.such.feature")
                    + " ext=" + ua.supportExtension("ext.one"));
            ua.registerExtension(new Ext());
            System.out.println("ext-after=" + ua.supportExtension("ext.one"));
        });

        call("script-security", () -> {
            ParsedURL script = new ParsedURL("http://example.com/a.js");
            ParsedURL doc = new ParsedURL("http://example.com/a.svg");
            System.out.println("allowed=" + ua.getScriptSecurity(
                    "text/ecmascript", script, doc));
            System.out.println("disallowed=" + ua.getScriptSecurity(
                    "text/bogus", script, doc));
            p.hints.put(KEY_CONSTRAIN_SCRIPT_ORIGIN, Boolean.FALSE);
            System.out.println("relaxed=" + ua.getScriptSecurity(
                    "application/java-archive", script, doc));
            p.hints.remove(KEY_ALLOWED_SCRIPT_TYPES);
            System.out.println("no-hint=" + ua.getScriptSecurity(
                    "text/ecmascript", script, doc));
        });

        call("transcode-notsvg", () -> {
            Document plain = DocumentBuilderFactory.newInstance()
                    .newDocumentBuilder().newDocument();
            try {
                p.transcode(plain, "plain.xml", null);
            } catch (TranscoderException expected) {
                System.out.println("notsvg=" + expected.getMessage());
            }
        });

        call("document-factory", () -> {
            Object f = p.createDocumentFactory(null, "org.apache.xerces.parsers.SAXParser");
            System.out.println("factory=" + (f == null ? "null" : f.getClass().getName()));
        });

        System.out.println("svg-probe ok=" + ok + " skipped=" + skipped);
    }
}
