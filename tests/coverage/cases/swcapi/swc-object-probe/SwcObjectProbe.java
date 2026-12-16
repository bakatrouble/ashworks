import flex2.compiler.swc.*;
import flex2.compiler.util.MultiName;
import flex2.compiler.util.Name;
import flex2.compiler.util.QName;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Map;

/** Direct exercise of Swc object-graph methods not driven by stock compc. */
public class SwcObjectProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static Object call(Class<?> cls, Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = cls.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static void field(Object target, String name, Object value) throws Exception {
        Field f = target.getClass().getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    static final String CATALOG =
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"
        + "<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n"
        + "  <versions><swc version=\"1.2\"/><flex version=\"4.16.1\" build=\"20171115\"/></versions>\n"
        + "  <features><feature-debug/><feature-files/></features>\n"
        + "  <files><file path=\"library.swf\" mod=\"123\"/></files>\n"
        + "</swc>\n";

    public static void main(String[] args) throws Exception {
        final ByteArrayOutputStream bos = new ByteArrayOutputStream();
        final SwcDynamicArchive archive = new SwcDynamicArchive(bos, "object-probe.swc");
        archive.putFile(Swc.CATALOG_XML, CATALOG.getBytes("UTF-8"), System.currentTimeMillis());
        archive.putFile(Swc.LIBRARY_SWF, "abc-bytes".getBytes("UTF-8"), System.currentTimeMillis());
        final Swc swc = new Swc(archive);

        call("read-from-archive", () -> {
            Swc.class.getDeclaredMethod("read").setAccessible(true);
            Swc.class.getDeclaredMethod("read").invoke(swc);
            swc.getVersions().getLibVersion();
            swc.getFeatures().isDebug();
            swc.getComponentIterator().hasNext();
            swc.getLibraryIterator().hasNext();
        });

        call("old-version-message", () -> {
            Swc.OldVersion v = new Swc.OldVersion("old.swc", "1.0", "1.2");
            v.getMessage(); v.toString();
        });

        call("digests", () -> {
            Digest d = new Digest();
            d.setType(Digest.SHA_256); d.setValue("deadbeef"); d.setSigned(false);
            SwcLibrary lib = new SwcLibrary(swc, Swc.LIBRARY_SWF);
            lib.setDigest(d);
            Map<String, SwcLibrary> libs = (Map<String, SwcLibrary>) fieldValue(swc, "libraries");
            libs.put(Swc.LIBRARY_SWF, lib);
            swc.getDigest(Swc.LIBRARY_SWF, false);
            swc.getDigest(Swc.LIBRARY_SWF, Digest.SHA_256, false);
            swc.setDigest(Swc.LIBRARY_SWF, d);
            swc.getDigest("missing.swf", false);
            call("null-libpath", () -> swc.getDigest(null, false));
            call("null-hashtype", () -> swc.getDigest(Swc.LIBRARY_SWF, null, false));
            call("null-set-libpath", () -> swc.setDigest(null, d));
            call("null-set-digest", () -> swc.setDigest(Swc.LIBRARY_SWF, null));
        });

        call("components", () -> {
            swc.addComponent(new SwcComponent("p.C", "C", "uri:test"));
            swc.getComponent("p.C").getClassName();
        });

        call("check-defs", () -> {
            java.lang.reflect.Method check = Swc.class.getDeclaredMethod("checkDefs", java.util.Set.class, String.class);
            check.setAccessible(true);
            check.invoke(swc, new HashSet<String>(Arrays.asList("a.Def", "a.Other")), "a/Def.as");
            call("duplicate-def", () -> check.invoke(swc, new HashSet<String>(Arrays.asList("a.Def")), "a/Def2.as"));
        });

        call("deps", () -> {
            SwcDependencySet deps = new SwcDependencySet();
            Name q = new QName("", "flash.display:Sprite");
            Name multi = new MultiName("pkg:Class");
            call("addDeps", () -> Swc.class.getDeclaredMethod("addDeps", SwcDependencySet.class, String.class, java.util.Set.class)
                .invoke(null, deps, SwcDependencySet.INHERITANCE, new HashSet<Name>(Arrays.asList(q, multi))));
            call("addExtraClassesDeps", () -> Swc.class.getDeclaredMethod("addExtraClassesDeps", SwcDependencySet.class, java.util.Set.class)
                .invoke(null, deps, new HashSet<String>(Arrays.asList("p.Extra"))));
            deps.getTypeIterator().hasNext();
        });

        call("version-and-metadata", () -> {
            call("determineSwcLibraryVersion", () -> Swc.class.getDeclaredMethod("determineSwcLibraryVersion").invoke(swc));
            field(swc, "forceLibraryVersion1", Boolean.TRUE);
            call("determineSwcLibraryVersion-v1", () -> Swc.class.getDeclaredMethod("determineSwcLibraryVersion").invoke(swc));
            SwcLibrary lib = new SwcLibrary(swc, "lib.swf");
            flex2.tools.CompcConfiguration cfg = new flex2.tools.CompcConfiguration();
            call("initMetadata-null", () -> Swc.class.getDeclaredMethod("initMetadata", SwcLibrary.class, flex2.linker.LinkerConfiguration.class)
                .invoke(swc, lib, cfg));
            cfg.getCompilerConfiguration().cfgKeepAs3Metadata(null, new String[]{"Bindable", "SkinPart"});
            call("initMetadata-values", () -> Swc.class.getDeclaredMethod("initMetadata", SwcLibrary.class, flex2.linker.LinkerConfiguration.class)
                .invoke(swc, lib, cfg));
            call("generateSizeReport-off", () -> Swc.class.getDeclaredMethod("generateSizeReport",
                    flex2.linker.LinkerConfiguration.class, flash.swf.Movie.class, flash.swf.TagEncoder.class)
                .invoke(null, cfg, null, null));
        });

        call("files", () -> {
            swc.getCatalogFiles().size();
            swc.getFile(Swc.LIBRARY_SWF).size();
            swc.addFile(new flex2.compiler.io.InMemoryFile("x".getBytes("UTF-8"), "x.txt", "text/plain", 1L));
            swc.close();
        });

        call("save", () -> {
            boolean ok = (Boolean) Swc.class.getDeclaredMethod("save").invoke(swc);
            System.out.println("save ok=" + ok);
            swc.getCatalogFiles().containsKey(Swc.CATALOG_XML);
        });

        System.out.println("swc object probe done");
    }

    static Object fieldValue(Object target, String name) throws Exception {
        Field f = target.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(target);
    }
}
