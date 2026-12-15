package flex2.compiler.mxml.dom;

import java.io.ByteArrayInputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.AttributesImpl;

/** Direct exercise of the SAX-based MXML token scanner and its lexical handler. */
public class MxmlScannerProbe {
    static void attempt(Runnable r) {
        try { r.run(); } catch (Throwable t) { /* partial events are enough */ }
    }

    public static void main(String[] args) throws Exception {
        final String xml = "<?xml version=\"1.0\"?>\n"
                + "<!-- top comment -->\n"
                + "<root xmlns:x=\"urn:x\" x:a=\"v\"><![CDATA[ body & < text ]]>\n"
                + "<child x:b=\"2\"/><!-- inner comment --></root>";
        final MxmlScanner s = new MxmlScanner(
                new ByteArrayInputStream(xml.getBytes("UTF-8")), true, true);

        attempt(new Runnable() {
            public void run() {
                try {
                    for (int i = 0; i < 200; i++) {
                        if (s.getNextToken() == null) break;
                    }
                } catch (Throwable t) { /* token stream may end with an error */ }
            }
        });

        attempt(new Runnable() {
            public void run() {
                try {
                    s.startDocument();
                    s.startPrefixMapping("x", "urn:x");
                    AttributesImpl at = new AttributesImpl();
                    at.addAttribute("urn:x", "a", "x:a", "CDATA", "v");
                    s.startElement("urn:x", "root", "x:root", at);
                    s.characters("text".toCharArray(), 0, 4);
                    s.processingInstruction("target", "data");
                    s.startElement("", "child", "child", new AttributesImpl());
                    s.endElement("", "child", "child");
                    s.endElement("urn:x", "root", "x:root");
                    s.endPrefixMapping("x");
                    s.endDocument();
                } catch (Throwable t) { /* SAX sequence is synthetic */ }
            }
        });

        final SAXParseException spe = new SAXParseException("sample", null);
        attempt(new Runnable() { public void run() {
            try { s.warning(spe); } catch (Throwable t) {}
        }});
        attempt(new Runnable() { public void run() {
            try { s.error(spe); } catch (Throwable t) {}
        }});
        attempt(new Runnable() { public void run() {
            try { s.fatalError(spe); } catch (Throwable t) {}
        }});

        // Reach the asdoc-only comment processor (three-dash MXML comments with
        // a /** ... */ body); it is not reachable from a stock mxmlc input.
        Field f = MxmlScanner.class.getDeclaredField("cdataHandler");
        f.setAccessible(true);
        Object handler = f.get(s);
        Method comment = handler.getClass().getDeclaredMethod(
                "comment", char[].class, int.class, int.class);
        comment.setAccessible(true);
        char[] doc = ("---/**\n- first item\n- @private \n- last item\n*/").toCharArray();
        comment.invoke(handler, doc, 0, doc.length);

        s.close();
        System.out.println("scanner ok");
    }
}
