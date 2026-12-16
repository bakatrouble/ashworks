import flex2.compiler.swc.catalog.CatalogReader;
import java.io.ByteArrayInputStream;
import java.lang.reflect.Method;
import org.xml.sax.helpers.AttributesImpl;

/** Residual SWC catalog-reader helper paths. */
public class CatalogReaderProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static Object invoke(String name, Class<?>[] types, Object... args) throws Exception {
        Method m = CatalogReader.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(null, args);
    }

    public static void main(String[] args) throws Exception {
        call("read-null-stream", () -> {
            new CatalogReader(null, null, null).read();
        });

        call("read-catalog", () -> {
            String xml = "<?xml version=\"1.0\"?>"
                + "<swc xmlns=\"http://www.adobe.com/flash/swc\">"
                + "<version major=\"1\" minor=\"2\"/>"
                + "<features><feature>something</feature></features>"
                + "<unknownTag value=\"x\"/>"
                + "</swc>";
            CatalogReader cr = new CatalogReader(
                new ByteArrayInputStream(xml.getBytes("UTF-8")), null, null);
            try { cr.read(); } catch (Throwable t) { /* catalog has no swc graph */ }
            cr.getVersions(); cr.getFeatures(); cr.getComponents();
            cr.getLibraries(); cr.getFiles(); cr.getDigests();
        });

        call("read-attribute", () -> {
            AttributesImpl attrs = new AttributesImpl();
            attrs.addAttribute("", "name", "name", "CDATA", "value");
            System.out.println("attr=" + CatalogReader.readAttribute("name", attrs, true));
            System.out.println("opt=" + CatalogReader.readAttribute("missing", attrs, false));
        });

        call("read-attribute-required", () -> {
            CatalogReader.readAttribute("missing", new AttributesImpl(), true);
        });

        call("read-attribute-long", () -> {
            AttributesImpl attrs = new AttributesImpl();
            attrs.addAttribute("", "n", "n", "CDATA", "42");
            System.out.println("long=" + CatalogReader.readAttributeLong("n", attrs, true));
            System.out.println("longopt=" + CatalogReader.readAttributeLong("missing", attrs, false));
        });

        call("digest-hash", () -> {
            System.out.println(CatalogReader.createDigestHashValue("SHA-256", true));
            System.out.println(CatalogReader.createDigestHashValue("SHA-256", false));
            CatalogReader cr = new CatalogReader(null, null, null);
            Method m = CatalogReader.class.getDeclaredMethod("IsNewerLibVersion", String.class);
            m.setAccessible(true);
            m.invoke(cr, "1.2");
            m.invoke(cr, "2.0");
        });

        call("handle-unknown", () -> {
            CatalogReader cr = new CatalogReader(null, null, null);
            Method m = CatalogReader.class.getDeclaredMethod("handleUnknownRecord",
                                                             String.class, String.class);
            m.setAccessible(true);
            m.invoke(cr, "container", "record");
        });

        System.out.println("catalog reader probe done");
    }
}
