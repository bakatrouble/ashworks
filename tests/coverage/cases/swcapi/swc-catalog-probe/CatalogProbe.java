import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.swc.*;
import flex2.compiler.swc.catalog.CatalogWriter;
import java.io.StringWriter;
import java.lang.reflect.Method;
import java.util.*;

/** Direct exercise of CatalogWriter branches not driven by the basic compc export. */
public class CatalogProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static Object priv(Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = CatalogWriter.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static Versions versions(String libVersion) {
        Versions v = new Versions();
        v.setLibVersion(libVersion);
        v.setFlexVersion("4.16.1");
        v.setFlexBuild("20171115");
        v.setMinimumVersion("3.0.0");
        return v;
    }

    static SwcFeatures features(boolean on) {
        SwcFeatures f = new SwcFeatures();
        f.setComponents(on); f.setFiles(on); f.setDebug(on);
        f.setExternalDeps(on); f.setScriptDeps(on);
        return f;
    }

    static SwcLibrary library(Swc swc, boolean duplicate) {
        SwcLibrary lib = new SwcLibrary(swc, "library.swf");
        lib.getExterns().add("ext.Type");
        SwcDependencySet deps = new SwcDependencySet();
        deps.addDependency(SwcDependencySet.INHERITANCE, "base.Type");
        lib.addScript("p/First.as", new HashSet<String>(Arrays.asList("p.First")), deps, 123L, 456L);
        lib.addScript(duplicate ? "p/First.as" : "p/Second.as",
                      new HashSet<String>(Arrays.asList("p.Second")), deps, 124L, null);
        lib.addMetadata(Arrays.asList("Bindable", "SkinPart"));
        Digest d = new Digest();
        d.setType(Digest.SHA_256); d.setValue("cafebabe"); d.setSigned(false);
        lib.setDigest(d);
        return lib;
    }

    public static void main(String[] args) throws Exception {
        final Swc swc = new Swc(new flex2.compiler.swc.SwcDirectoryArchive("catalog-probe-dir"));

        call("full-write", () -> {
            SwcComponent comp = new SwcComponent("p.C", "C", "uri:test");
            comp.setIcon("assets/icon.png");
            comp.setDocs("docs.xml");
            comp.setPreview("preview.png");
            Map<String, VirtualFile> files = new LinkedHashMap<String, VirtualFile>();
            files.put(Swc.CATALOG_XML, new InMemoryFile("x".getBytes("UTF-8"), Swc.CATALOG_XML, "text/xml", 1L));
            files.put(Swc.LIBRARY_SWF, new InMemoryFile("y".getBytes("UTF-8"), Swc.LIBRARY_SWF, "application/x-shockwave-flash", 2L));
            files.put("assets/data.txt", new InMemoryFile("z".getBytes("UTF-8"), "data.txt", "text/plain", 3L));
            StringWriter out = new StringWriter();
            CatalogWriter w = new CatalogWriter(out, versions("1.2"), features(true),
                    Arrays.asList(comp), Arrays.asList(library(swc, false)), files.entrySet());
            w.write();
            System.out.println("full-write bytes=" + out.toString().length());
        });

        call("v1-force-no-metadata-digests", () -> {
            StringWriter out = new StringWriter();
            CatalogWriter w = new CatalogWriter(out, versions("1.0"), features(false),
                    Collections.emptyList(), Arrays.asList(library(swc, false)), Collections.emptyList());
            w.write();
        });

        call("duplicate-script", () -> {
            StringWriter out = new StringWriter();
            CatalogWriter w = new CatalogWriter(out, versions("1.2"), features(false),
                    Collections.emptyList(), Arrays.asList(library(swc, true)), Collections.emptyList());
            w.write();
        });

        call("null-required-attribute", () -> {
            StringWriter out = new StringWriter();
            CatalogWriter w = new CatalogWriter(out, versions("1.2"), features(false),
                    Arrays.asList(new SwcComponent()), Collections.emptyList(), Collections.emptyList());
            w.write();
        });

        call("writeAttribute-direct", () -> {
            StringWriter out = new StringWriter();
            CatalogWriter w = new CatalogWriter(out, versions("1.2"), features(false),
                    Collections.emptyList(), Collections.emptyList(), Collections.emptyList());
            priv(w, "writeAttribute", new Class<?>[]{String.class, Object.class, String.class, boolean.class, java.io.Writer.class},
                 "name", "value", "c", true, out);
            priv(w, "writeAttribute", new Class<?>[]{String.class, Object.class, String.class, boolean.class, java.io.Writer.class},
                 "name", null, "c", false, out);
            call("required-null", () -> priv(w, "writeAttribute", new Class<?>[]{String.class, Object.class, String.class, boolean.class, java.io.Writer.class},
                 "name", null, "c", true, out));
            priv(w, "writeFeature", new Class<?>[]{java.io.Writer.class, String.class, boolean.class}, out, "feature-debug", false);
            priv(w, "writeFeature", new Class<?>[]{java.io.Writer.class, String.class, boolean.class}, out, "feature-debug", true);
        });

        System.out.println("catalog probe done");
    }
}
