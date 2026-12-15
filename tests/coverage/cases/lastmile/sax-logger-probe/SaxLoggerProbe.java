import java.io.ByteArrayInputStream;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

import com.adobe.fxg.dom.FXGNode;
import com.adobe.fxg.util.FXGLogger;
import com.adobe.internal.fxg.dom.CDATANode;
import com.adobe.internal.fxg.sax.AbstractFXGVersionHandler;
import com.adobe.internal.fxg.sax.FXGSAXParser;

import flex2.compiler.Logger;
import flex2.compiler.fxg.FlexLoggerAdapter;
import flex2.compiler.util.ThreadLocalToolkit;

/** Cover residual FXG SAX parser/handler and FlexLoggerAdapter branches. */
public class SaxLoggerProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) {
        // ---- AbstractFXGVersionHandler (bare subclass: base init() is empty) ----
        AbstractFXGVersionHandler handler = new AbstractFXGVersionHandler() { };
        t(() -> handler.getSkippedElements("urn:x"));   // null-map return arm + init()
        t(() -> handler.getElementNodes("urn:x"));      // null-map return arm
        t(() -> handler.getUnsupportedElements("urn:x"));
        Map<String, Class<? extends FXGNode>> m1 = new HashMap<String, Class<? extends FXGNode>>();
        m1.put("Rect", CDATANode.class);
        Map<String, Class<? extends FXGNode>> m2 = new HashMap<String, Class<? extends FXGNode>>();
        m2.put("Ellipse", CDATANode.class);
        t(() -> handler.registerElementNodes("urn:one", m1));  // first-insert arm
        t(() -> handler.registerElementNodes("urn:two", m2));  // new-URI arm
        t(() -> handler.registerElementNodes("urn:one", m2));  // existing-URI merge arm
        t(() -> handler.getElementNodes("urn:one"));
        t(() -> handler.getElementNodes("urn:absent"));
        Set<String> skipped = new HashSet<String>();
        skipped.add("Private");
        t(() -> handler.registerSkippedElements("urn:one", skipped));
        t(() -> handler.getSkippedElements("urn:one"));
        t(handler::getVersion);

        // ---- FXGSAXParser: malformed XML -> SAXException catch ----
        t(() -> {
            try {
                FXGSAXParser parser = new FXGSAXParser("desktop");
                parser.parse(new ByteArrayInputStream(
                    "<Graphic><unclosed>".getBytes(StandardCharsets.UTF_8)), "bad.fxg");
            } catch (Exception ignored) { }
        });
        // valid-ish empty stream also goes through the SAX path
        t(() -> {
            try {
                FXGSAXParser parser = new FXGSAXParser("desktop");
                parser.parse(new ByteArrayInputStream(new byte[0]), "empty.fxg");
            } catch (Exception ignored) { }
        });

        // ---- FlexLoggerAdapter over a proxy Logger installed in ThreadLocalToolkit ----
        InvocationHandler rec = new InvocationHandler() {
            public Object invoke(Object proxy, Method method, Object[] a) {
                Class<?> rt = method.getReturnType();
                if (rt == int.class) return Integer.valueOf(0);
                if (rt == long.class) return Long.valueOf(0L);
                if (rt == boolean.class) return Boolean.FALSE;
                return null;
            }
        };
        Logger proxyLogger = (Logger) Proxy.newProxyInstance(
            SaxLoggerProbe.class.getClassLoader(), new Class<?>[] { Logger.class }, rec);
        t(() -> ThreadLocalToolkit.setLogger(proxyLogger));
        FlexLoggerAdapter adapter = new FlexLoggerAdapter(FXGLogger.DEBUG);
        t(() -> adapter.log(FXGLogger.ERROR, "UnknownNodeAttribute", null, "doc.fxg", 3, 4, "arg"));
        t(() -> adapter.log(FXGLogger.WARN, "UnknownNodeAttribute", null, "doc.fxg", 3, 4));
        t(() -> adapter.log(FXGLogger.INFO, "SomeInfo", null, "doc.fxg", 5, 6));
        t(() -> adapter.log(FXGLogger.DEBUG, "SomeDebug", null, "doc.fxg", 7, 8));
        t(() -> adapter.log(FXGLogger.ERROR, null, null, "doc.fxg", 9, 10));
        t(() -> adapter.log(999999, "OtherLevel", null, "doc.fxg", 1, 2));
        t(() -> ThreadLocalToolkit.setLogger(null));

        // ---- FXGSAXParser: ParserConfigurationException catch via a stub factory ----
        // SAXParserFactory.newInstance() consults the javax.xml.parsers.SAXParserFactory
        // system property first; pointing it at BogusFactory makes newSAXParser()
        // throw ParserConfigurationException, entering the parse() catch arm.
        String prev = System.getProperty("javax.xml.parsers.SAXParserFactory");
        System.setProperty("javax.xml.parsers.SAXParserFactory", "SaxLoggerProbe$BogusFactory");
        t(() -> {
            try {
                FXGSAXParser parser = new FXGSAXParser("desktop");
                parser.parse(new ByteArrayInputStream(
                    "<Graphic/>".getBytes(StandardCharsets.UTF_8)), "cfg.fxg");
            } catch (Exception ignored) { }
        });
        if (prev == null) {
            System.clearProperty("javax.xml.parsers.SAXParserFactory");
        } else {
            System.setProperty("javax.xml.parsers.SAXParserFactory", prev);
        }

        System.out.println("SaxLoggerProbe done");
    }

    /** Stub SAXParserFactory whose newSAXParser always fails configuration. */
    public static class BogusFactory extends javax.xml.parsers.SAXParserFactory {
        public javax.xml.parsers.SAXParser newSAXParser() throws javax.xml.parsers.ParserConfigurationException {
            throw new javax.xml.parsers.ParserConfigurationException("probe bogus factory");
        }
        public void setFeature(String name, boolean value) throws javax.xml.parsers.ParserConfigurationException { }
        public boolean getFeature(String name) throws javax.xml.parsers.ParserConfigurationException { return false; }
    }
}
