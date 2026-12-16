import flash.css.MediaList;
import flash.css.StyleDeclaration;
import flash.css.StyleDocumentHandler;
import flash.css.StyleParser;
import flash.css.StyleSelector;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;
import java.io.StringReader;
import org.w3c.css.sac.InputSource;
import org.w3c.css.sac.SACMediaList;

/** Direct driver for flash.css.StyleDocumentHandler residual SAX branches. */
public class SweepCssHandlerProbe {
    static class Media implements SACMediaList {
        public int getLength() { return 2; }
        public String item(int i) { return i == 0 ? "screen" : "print"; }
    }

    public static void main(String[] args) {
        ThreadLocalToolkit.setLogger(new ConsoleLogger());
        StyleParser parser = new StyleParser("sweep.css", 1, new StringReader(""),
                new ConsoleLogger(), null, true);
        StyleDocumentHandler h = new StyleDocumentHandler(parser);

        h.comment("comment");
        h.ignorableAtRule("@charset");
        h.importStyle("other.css", null, null);
        h.namespaceDeclaration("mx", "http://www.adobe.com/2006/mxml");
        h.startDocument(new InputSource());
        h.endDocument(new InputSource());
        h.startPage("first", "left");
        h.endPage("first", "left");

        h.startFontFace();          // currentRule == null arm
        h.startFontFace();          // currentRule != null arm (lines 127-128)
        try { h.property("flashType", null, false); } catch (Throwable t) { }
        try { h.property("flash-type", null, true); } catch (Throwable t) { }
        h.endFontFace();

        Media media = new Media();
        h.startMedia(media);        // currentRule != null arm (lines 152-153)
        h.endMedia(media);
        h.startMedia(media);
        h.endMedia(media);

        StyleSelector sel = new StyleSelector();
        sel.setValue("Button");
        MediaList ml = new MediaList();
        ml.addQuery("screen");
        StyleDeclaration decl = new StyleDeclaration("Button", 7);
        decl.setSelector(sel);
        decl.getDeclarationBlock(sel, null);
        decl.getDeclarationBlock(sel, ml);
        if (parser.getRules() == null) throw new AssertionError();
    }
}
